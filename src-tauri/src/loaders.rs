//! Mod loaders: Fabric, Quilt (profile JSON จาก meta API) และ Forge, NeoForge (รัน installer ทางการแบบ headless)
use crate::download::{self, Task};
use crate::error::{Error, Result};
use crate::mojang::VersionJson;
use crate::paths;
use crate::progress::Progress;
use serde::Serialize;
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};

#[derive(Serialize, Clone, Debug)]
pub struct LoaderVersion {
    pub version: String,
    /// stable (Fabric) / recommended (Forge)
    pub stable: bool,
}

const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
const QUILT_META: &str = "https://meta.quiltmc.org/v3";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
const FORGE_PROMOS: &str = "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";

async fn get_json(http: &reqwest::Client, url: &str) -> Result<Value> {
    Ok(http.get(url).send().await?.error_for_status()?.json().await?)
}

async fn get_text(http: &reqwest::Client, url: &str) -> Result<String> {
    Ok(http.get(url).send().await?.error_for_status()?.text().await?)
}

/// ดึงค่า <version>...</version> ทั้งหมดจาก maven-metadata.xml
fn maven_versions(xml: &str) -> Vec<String> {
    xml.split("<version>")
        .skip(1)
        .filter_map(|s| s.split("</version>").next())
        .map(|s| s.trim().to_string())
        .collect()
}

/// MC 1.21.1 → "21.1." , 1.21 → "21.0." , 26.1 → "26.1." (รูปแบบเวอร์ชันของ NeoForge)
fn neoforge_prefix(mc: &str) -> String {
    let rest = mc.strip_prefix("1.").unwrap_or(mc);
    let mut parts = rest.split('.');
    let major = parts.next().unwrap_or("");
    let minor = parts.next().unwrap_or("0");
    format!("{major}.{minor}.")
}

/// เปรียบเทียบเวอร์ชันแบบตัวเลขทีละส่วน (ใหม่สุดก่อน)
fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let nums = |s: &str| -> Vec<u64> {
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    nums(b).cmp(&nums(a))
}

pub async fn list_versions(http: &reqwest::Client, loader: &str, mc: &str) -> Result<Vec<LoaderVersion>> {
    match loader {
        "fabric" | "quilt" => {
            let base = if loader == "fabric" { FABRIC_META } else { QUILT_META };
            let list = get_json(http, &format!("{base}/versions/loader/{mc}")).await?;
            Ok(list
                .as_array()
                .map(|a| a.as_slice())
                .unwrap_or_default()
                .iter()
                .filter_map(|e| {
                    let v = e["loader"]["version"].as_str()?.to_string();
                    let stable = e["loader"]["stable"]
                        .as_bool()
                        .unwrap_or_else(|| !v.contains("beta") && !v.contains("pre"));
                    Some(LoaderVersion { version: v, stable })
                })
                .collect())
        }
        "forge" => {
            let xml = get_text(http, &format!("{FORGE_MAVEN}/maven-metadata.xml")).await?;
            let promos = get_json(http, FORGE_PROMOS).await.unwrap_or_default();
            let recommended = promos["promos"][format!("{mc}-recommended")].as_str().map(String::from);
            let prefix = format!("{mc}-");
            let mut out: Vec<LoaderVersion> = maven_versions(&xml)
                .into_iter()
                .filter_map(|full| {
                    let v = full.strip_prefix(&prefix)?;
                    // บางเวอร์ชันมีชื่อ branch ต่อท้าย เช่น 1.7.10-10.13.4.1614-1.7.10
                    let v = v.split('-').next()?.to_string();
                    Some(LoaderVersion {
                        stable: recommended.as_deref() == Some(v.as_str()),
                        version: v,
                    })
                })
                .collect();
            out.sort_by(|a, b| version_cmp(&a.version, &b.version));
            out.dedup_by(|a, b| a.version == b.version);
            Ok(out)
        }
        "neoforge" => {
            let xml = get_text(http, &format!("{NEOFORGE_MAVEN}/maven-metadata.xml")).await?;
            let prefix = neoforge_prefix(mc);
            let mut out: Vec<LoaderVersion> = maven_versions(&xml)
                .into_iter()
                .filter(|v| v.starts_with(&prefix))
                .map(|v| LoaderVersion {
                    stable: !v.contains("beta") && !v.contains("alpha"),
                    version: v,
                })
                .collect();
            out.sort_by(|a, b| version_cmp(&a.version, &b.version));
            Ok(out)
        }
        _ => Ok(vec![]),
    }
}

/// คืน version JSON ที่รวม loader เข้ากับ vanilla แล้ว
pub async fn apply(
    http: &reqwest::Client,
    base: VersionJson,
    loader: &str,
    loader_version: Option<&str>,
    javaw: &Path,
    progress: &Progress,
    log: &(dyn Fn(String) + Sync),
) -> Result<VersionJson> {
    if loader == "vanilla" {
        return Ok(base);
    }
    let lv = loader_version.ok_or_else(|| Error::msg(format!("ยังไม่ได้เลือกเวอร์ชันของ {loader}")))?;
    progress.report("loader", 0, 0, true);
    let child = match loader {
        "fabric" | "quilt" => profile_json(http, loader, &base.id, lv).await?,
        "forge" | "neoforge" => run_installer(http, loader, &base.id, lv, javaw, log).await?,
        other => return Err(Error::msg(format!("ไม่รู้จัก mod loader: {other}"))),
    };
    if let Some(parent) = &child.inherits_from {
        if parent != &base.id {
            return Err(Error::msg(format!(
                "{loader} {lv} สร้างมาสำหรับ Minecraft {parent} ไม่ใช่ {}",
                base.id
            )));
        }
    }
    Ok(VersionJson::merge_inherited(base, child))
}

async fn profile_json(http: &reqwest::Client, loader: &str, mc: &str, lv: &str) -> Result<VersionJson> {
    let base = if loader == "fabric" { FABRIC_META } else { QUILT_META };
    let url = format!("{base}/versions/loader/{mc}/{lv}/profile/json");
    let id = format!("{loader}-loader-{lv}-{mc}");
    let path = paths::version_json(&id);
    // ออนไลน์: โหลดใหม่ทุกครั้ง (เล็กมาก) / ออฟไลน์: ใช้ไฟล์เดิม
    match get_text(http, &url).await {
        Ok(text) => download::write_atomic(&path, text.as_bytes()).await?,
        Err(e) if !path.exists() => return Err(e),
        Err(_) => {}
    }
    let mut v: VersionJson = serde_json::from_str(&tokio::fs::read_to_string(&path).await?)?;
    v.id = id;
    Ok(v)
}

fn installer_url(loader: &str, mc: &str, lv: &str) -> (String, String) {
    match loader {
        "forge" => {
            let full = format!("{mc}-{lv}");
            (format!("{FORGE_MAVEN}/{full}/forge-{full}-installer.jar"), format!("forge-{full}-installer.jar"))
        }
        _ => (
            format!("{NEOFORGE_MAVEN}/{lv}/neoforge-{lv}-installer.jar"),
            format!("neoforge-{lv}-installer.jar"),
        ),
    }
}

/// อ่าน version.json ที่ฝังอยู่ใน installer เพื่อรู้ id ของเวอร์ชันที่จะได้
fn installer_version_id(jar: &Path) -> Result<String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar)?)?;
    let mut s = String::new();
    zip.by_name("version.json")
        .map_err(|_| Error::msg("installer นี้เก่าเกินไป (Forge ก่อน 1.13 ยังไม่รองรับ)"))?
        .read_to_string(&mut s)?;
    let v: Value = serde_json::from_str(&s)?;
    v["id"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| Error::msg("installer ไม่มี id ของเวอร์ชัน"))
}

/// ติดตั้งครบหรือยัง: มี version JSON และ library ทุกตัวอยู่ในเครื่อง
fn forge_installed(id: &str) -> Option<VersionJson> {
    let text = std::fs::read_to_string(paths::version_json(id)).ok()?;
    let v: VersionJson = serde_json::from_str(&text).ok()?;
    let all_there = v
        .libraries
        .iter()
        .filter_map(crate::install::library_artifact)
        .all(|t| t.path.exists());
    all_there.then_some(v)
}

async fn run_installer(
    http: &reqwest::Client,
    loader: &str,
    mc: &str,
    lv: &str,
    javaw: &Path,
    log: &(dyn Fn(String) + Sync),
) -> Result<VersionJson> {
    let (url, file) = installer_url(loader, mc, lv);
    let jar = paths::root().join("cache").join("installers").join(file);
    download::fetch(http, &Task { url, path: jar.clone(), sha1: None, size: None })
        .await
        .map_err(|e| Error::msg(format!("ดาวน์โหลด installer ของ {loader} ไม่ได้: {e}")))?;
    let id = {
        let jar = jar.clone();
        tokio::task::spawn_blocking(move || installer_version_id(&jar))
            .await
            .map_err(|e| Error::msg(e.to_string()))??
    };
    if let Some(v) = forge_installed(&id) {
        return Ok(v);
    }

    // installer ต้องเห็น launcher_profiles.json ในโฟลเดอร์ปลายทาง
    let root = paths::root().clone();
    let profiles = root.join("launcher_profiles.json");
    if !profiles.exists() {
        tokio::fs::write(&profiles, r#"{"profiles":{}}"#).await?;
    }

    // ใช้ java.exe (installer พิมพ์ log ออก stdout) แต่ไม่ให้มีหน้าต่าง console โผล่
    let java = javaw.with_file_name("java.exe");
    let java = if java.exists() { java } else { javaw.to_path_buf() };
    let mut last_lines = Vec::new();
    let mut ok = false;
    for flag in ["--installClient", "--install-client"] {
        log(format!("[Star.mc] กำลังติดตั้ง {loader} {lv} ({flag})"));
        let (success, lines) = run_java(&java, &jar, flag, &root, log).await?;
        let unknown_flag = lines.iter().any(|l| l.contains("not a recognized option") || l.contains("UnrecognizedOption"));
        last_lines = lines;
        if success {
            ok = true;
            break;
        }
        if !unknown_flag {
            break;
        }
    }
    if !ok {
        let tail = last_lines.iter().rev().take(6).rev().cloned().collect::<Vec<_>>().join("\n");
        return Err(Error::msg(format!("ติดตั้ง {loader} ไม่สำเร็จ ดู log ในหน้า Console\n{tail}")));
    }
    forge_installed(&id).ok_or_else(|| Error::msg(format!("ติดตั้ง {loader} แล้วแต่ไม่พบไฟล์เวอร์ชัน {id}")))
}

async fn run_java(
    java: &Path,
    jar: &PathBuf,
    flag: &str,
    root: &Path,
    log: &(dyn Fn(String) + Sync),
) -> Result<(bool, Vec<String>)> {
    let mut cmd = tokio::process::Command::new(java);
    cmd.arg("-Djava.awt.headless=true")
        .arg("-jar")
        .arg(jar)
        .arg(flag)
        .arg(root)
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = cmd.spawn().map_err(|e| Error::msg(format!("รัน installer ไม่ได้: {e}")))?;

    let mut out = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut err = BufReader::new(child.stderr.take().unwrap()).lines();
    let mut lines = Vec::new();
    let (mut out_done, mut err_done) = (false, false);
    while !(out_done && err_done) {
        tokio::select! {
            l = out.next_line(), if !out_done => match l? {
                Some(l) => { log(l.clone()); lines.push(l); }
                None => out_done = true,
            },
            l = err.next_line(), if !err_done => match l? {
                Some(l) => { log(l.clone()); lines.push(l); }
                None => err_done = true,
            },
        }
    }
    let status = child.wait().await?;
    Ok((status.success(), lines))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ติดตั้ง loader จริงทุกตัว: `cargo test real_loaders -- --ignored --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn real_loaders() {
        let http = reqwest::Client::builder().user_agent("StarMC-Launcher-test").build().unwrap();
        let p = Progress::silent();
        let log = |l: String| {
            if l.contains("Exception") || l.contains("rror") {
                println!("  | {l}")
            }
        };
        for (loader, mc) in [("fabric", "1.21.1"), ("quilt", "1.21.1"), ("forge", "1.20.1"), ("neoforge", "1.21.1")] {
            let t = std::time::Instant::now();
            let versions = list_versions(&http, loader, mc).await.unwrap();
            let lv = versions.iter().find(|v| v.stable).or(versions.first()).unwrap().version.clone();
            let base = crate::install::fetch_version_json(&http, mc).await.unwrap();
            let comp = base.java_version.as_ref().unwrap().component.clone();
            let javaw = crate::java::ensure_runtime(&http, &comp, &p).await.unwrap();
            let v = apply(&http, base, loader, Some(&lv), &javaw, &p, &log).await.unwrap();
            crate::install::install_files(&http, &v, &p).await.unwrap();
            let cp = crate::launch::classpath(&v, &Default::default());
            for entry in cp.split(';') {
                assert!(Path::new(entry).exists(), "{loader}: ไม่มีไฟล์ {entry}");
            }
            println!(
                "{loader} {lv} for {mc}: id={} main={} libs={} ({} versions listed, {:.1?})",
                v.id,
                v.main_class,
                cp.split(';').count(),
                versions.len(),
                t.elapsed()
            );
        }
    }

    #[test]
    fn neoforge_prefixes() {
        assert_eq!(neoforge_prefix("1.21.1"), "21.1.");
        assert_eq!(neoforge_prefix("1.21"), "21.0.");
        assert_eq!(neoforge_prefix("1.20.4"), "20.4.");
        assert_eq!(neoforge_prefix("26.1"), "26.1.");
    }

    #[test]
    fn maven_xml() {
        let xml = "<versions><version>1.20.1-47.3.0</version><version>1.20.1-47.2.0</version></versions>";
        assert_eq!(maven_versions(xml), vec!["1.20.1-47.3.0", "1.20.1-47.2.0"]);
    }

    #[test]
    fn version_sorting() {
        let mut v = vec!["47.2.0", "47.10.1", "47.3.0"];
        v.sort_by(|a, b| version_cmp(a, b));
        assert_eq!(v, vec!["47.10.1", "47.3.0", "47.2.0"]);
    }

    #[test]
    fn merge_keeps_child_libs_first() {
        let parent: VersionJson = serde_json::from_str(r#"{
            "id":"1.21.1","mainClass":"net.minecraft.client.main.Main",
            "downloads":{"client":{"url":"u","sha1":"s","size":1}},
            "assetIndex":{"id":"17","url":"u","sha1":"s"},
            "arguments":{"game":["--username","${auth_player_name}"],"jvm":["-cp","${classpath}"]},
            "libraries":[{"name":"org.ow2.asm:asm:9.0"},{"name":"com.mojang:brigadier:1.0"}]
        }"#).unwrap();
        let child: VersionJson = serde_json::from_str(r#"{
            "id":"fabric-loader-0.16.9-1.21.1","inheritsFrom":"1.21.1",
            "mainClass":"net.fabricmc.loader.impl.launch.knot.KnotClient",
            "arguments":{"game":[],"jvm":["-DFabricMcEmu= net.minecraft.client.main.Main "]},
            "libraries":[{"name":"org.ow2.asm:asm:9.7","url":"https://maven.fabricmc.net/"}]
        }"#).unwrap();
        let m = VersionJson::merge_inherited(parent, child);
        assert_eq!(m.id, "fabric-loader-0.16.9-1.21.1");
        assert_eq!(m.main_class, "net.fabricmc.loader.impl.launch.knot.KnotClient");
        assert_eq!(m.client_jar_owner.as_deref(), Some("1.21.1"));
        let names: Vec<_> = m.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec!["org.ow2.asm:asm:9.7", "com.mojang:brigadier:1.0"]);
        let a = m.arguments.unwrap();
        assert_eq!(a.jvm.len(), 3);
        assert!(m.asset_index.is_some() && m.downloads.is_some());
    }
}
