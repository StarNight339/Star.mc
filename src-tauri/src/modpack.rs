//! Modpack แบบ .mrpack (รูปแบบของ Modrinth)
//! ใช้ทั้ง import จากไฟล์/URL และ sync อัตโนมัติจาก URL (เช่น GitHub Releases) ก่อนเล่น
//!
//! ไฟล์ที่ pack ติดตั้งให้จะถูกจดไว้ใน `.starmc-pack.json` ในโฟลเดอร์ instance
//! ตอนอัปเดตจะลบเฉพาะไฟล์ที่ pack เคยติดตั้งเองแล้วหายไปจากเวอร์ชันใหม่ มอดที่ผู้เล่นใส่เองจะไม่ถูกแตะ
use crate::download::{self, Task};
use crate::error::{Error, Result};
use crate::instance::{self, Instance, PackSource};
use crate::progress::Progress;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

const INDEX: &str = "modrinth.index.json";
const STATE_FILE: &str = ".starmc-pack.json";
/// กันไฟล์ใหญ่ผิดปกติ (pack ที่มี overrides เยอะ ๆ ก็ยังไม่ถึง)
const MAX_PACK_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Index {
    format_version: u32,
    game: String,
    version_id: String,
    name: String,
    #[serde(default)]
    files: Vec<PackFile>,
    dependencies: HashMap<String, String>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct PackFile {
    path: String,
    hashes: HashMap<String, String>,
    #[serde(default)]
    env: Option<Env>,
    downloads: Vec<String>,
}

#[derive(Deserialize, Debug)]
struct Env {
    #[serde(default)]
    client: String,
}

/// สิ่งที่ pack ติดตั้งไว้ใน instance ครั้งล่าสุด
#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
struct PackState {
    version_id: String,
    files: Vec<String>,
}

pub struct Pack {
    index: Index,
    bytes: Arc<Vec<u8>>,
}

/// เวอร์ชันเกมและ mod loader ที่ pack ต้องการ: (minecraft, loader, loader_version)
#[derive(Debug, PartialEq)]
pub struct Target {
    pub mc: String,
    pub loader: String,
    pub loader_version: Option<String>,
}

impl Pack {
    pub fn parse(bytes: Vec<u8>) -> Result<Self> {
        let mut zip = zip::ZipArchive::new(Cursor::new(&bytes))
            .map_err(|_| Error::msg("ไฟล์นี้ไม่ใช่ modpack .mrpack"))?;
        let mut text = String::new();
        zip.by_name(INDEX)
            .map_err(|_| Error::msg("ไม่พบ modrinth.index.json — ไฟล์นี้ไม่ใช่ modpack ของ Modrinth"))?
            .read_to_string(&mut text)?;
        let index: Index = serde_json::from_str(&text)?;
        if index.game != "minecraft" {
            return Err(Error::msg(format!("modpack นี้เป็นของเกม {} ไม่ใช่ Minecraft", index.game)));
        }
        if index.format_version != 1 {
            return Err(Error::msg(format!("ไม่รองรับ .mrpack รุ่น {}", index.format_version)));
        }
        Ok(Self { index, bytes: Arc::new(bytes) })
    }

    pub fn name(&self) -> &str {
        &self.index.name
    }

    pub fn version_id(&self) -> &str {
        &self.index.version_id
    }

    pub fn target(&self) -> Result<Target> {
        let deps = &self.index.dependencies;
        let mc = deps
            .get("minecraft")
            .ok_or_else(|| Error::msg("modpack ไม่ได้ระบุเวอร์ชัน Minecraft"))?
            .clone();
        let found = [
            ("fabric-loader", "fabric"),
            ("quilt-loader", "quilt"),
            ("forge", "forge"),
            ("neoforge", "neoforge"),
        ]
        .into_iter()
        .find_map(|(key, loader)| deps.get(key).map(|v| (loader, v.clone())));
        Ok(match found {
            Some((loader, v)) => Target { mc, loader: loader.into(), loader_version: Some(v) },
            None => Target { mc, loader: "vanilla".into(), loader_version: None },
        })
    }
}

/// path ใน pack ต้องเป็น path สัมพัทธ์ที่อยู่ในโฟลเดอร์ instance เท่านั้น (กัน ../ และ C:\)
fn safe_rel(p: &str) -> Result<PathBuf> {
    let path = Path::new(p);
    let ok = !p.is_empty()
        && !p.contains(':')
        && path.components().all(|c| matches!(c, Component::Normal(_)));
    if ok { Ok(path.to_path_buf()) } else { Err(Error::msg(format!("path ใน modpack ไม่ปลอดภัย: {p}"))) }
}

fn is_url(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

/// อ่าน .mrpack จาก URL หรือไฟล์ในเครื่อง
pub async fn fetch(http: &reqwest::Client, source: &str) -> Result<Pack> {
    let bytes = if is_url(source) {
        let res = http.get(source).send().await?.error_for_status()?;
        if res.content_length().is_some_and(|n| n > MAX_PACK_BYTES) {
            return Err(Error::msg("ไฟล์ modpack ใหญ่เกินไป"));
        }
        res.bytes().await?.to_vec()
    } else {
        let meta = tokio::fs::metadata(source)
            .await
            .map_err(|_| Error::msg(format!("ไม่พบไฟล์ {source}")))?;
        if meta.len() > MAX_PACK_BYTES {
            return Err(Error::msg("ไฟล์ modpack ใหญ่เกินไป"));
        }
        tokio::fs::read(source).await?
    };
    tokio::task::spawn_blocking(move || Pack::parse(bytes))
        .await
        .map_err(|e| Error::msg(e.to_string()))?
}

fn load_state(dir: &Path) -> Option<PackState> {
    serde_json::from_slice(&std::fs::read(dir.join(STATE_FILE)).ok()?).ok()
}

/// path (คั่นด้วย /) ของไฟล์ที่ modpack ติดตั้งไว้ใน instance นี้
pub fn managed_files(dir: &Path) -> HashSet<String> {
    load_state(dir).map(|s| s.files.into_iter().collect()).unwrap_or_default()
}

/// แตก overrides/ แล้วตามด้วย client-overrides/ (ตัวหลังทับตัวแรก)
fn extract_overrides(bytes: &[u8], dir: &Path) -> Result<usize> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut count = 0;
    for prefix in ["overrides/", "client-overrides/"] {
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let name = entry.name().map(|n| n.to_string()).unwrap_or_default();
            let Some(rel) = name.strip_prefix(prefix).map(str::to_string) else {
                continue;
            };
            if entry.is_dir() || rel.is_empty() {
                continue;
            }
            let target = dir.join(safe_rel(&rel)?);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut out)?;
            std::fs::write(target, out)?;
            count += 1;
        }
    }
    Ok(count)
}

/// ติดตั้ง/อัปเดตไฟล์ของ pack ลงโฟลเดอร์ instance
async fn install(http: &reqwest::Client, dir: &Path, pack: &Pack, progress: &Progress) -> Result<()> {
    let prev = load_state(dir);
    let mut tasks = Vec::new();
    let mut managed = Vec::new();
    for f in &pack.index.files {
        if f.env.as_ref().is_some_and(|e| e.client == "unsupported") {
            continue;
        }
        let rel = safe_rel(&f.path)?;
        let url = f
            .downloads
            .iter()
            .find(|u| u.starts_with("https://"))
            .ok_or_else(|| Error::msg(format!("ไม่มีลิงก์ดาวน์โหลด https สำหรับ {}", f.path)))?;
        let sha1 = f
            .hashes
            .get("sha1")
            .ok_or_else(|| Error::msg(format!("modpack ไม่มี sha1 ของ {}", f.path)))?;
        tasks.push(Task {
            url: url.clone(),
            path: dir.join(&rel),
            sha1: Some(sha1.clone()),
            // ไม่ใส่ขนาด: ให้ตรวจ sha1 ทุกครั้ง ไฟล์ที่อัปเดตแต่ขนาดเท่าเดิมจะได้ถูกโหลดใหม่
            size: None,
        });
        managed.push(f.path.replace('\\', "/"));
    }
    download::fetch_all(http, tasks, "modpack", progress).await?;

    // ลบไฟล์ที่ pack เวอร์ชันก่อนติดตั้งไว้แต่เวอร์ชันนี้ไม่มีแล้ว
    let keep: HashSet<&str> = managed.iter().map(String::as_str).collect();
    if let Some(prev) = &prev {
        for old in prev.files.iter().filter(|p| !keep.contains(p.as_str())) {
            if let Ok(rel) = safe_rel(old) {
                let _ = std::fs::remove_file(dir.join(rel));
            }
        }
    }

    // overrides (config ฯลฯ) ใส่เฉพาะตอนติดตั้งครั้งแรกหรือเมื่อ pack เปลี่ยนเวอร์ชัน
    // จะได้ไม่ทับการตั้งค่าที่ผู้เล่นแก้เองทุกครั้งที่เปิดเกม
    if prev.as_ref().is_none_or(|p| p.version_id != pack.index.version_id) {
        progress.report("modpack", 0, 0, true);
        let bytes = pack.bytes.clone();
        let d = dir.to_path_buf();
        tokio::task::spawn_blocking(move || extract_overrides(&bytes, &d))
            .await
            .map_err(|e| Error::msg(e.to_string()))??;
    }

    let state = PackState { version_id: pack.index.version_id.clone(), files: managed };
    tokio::fs::write(dir.join(STATE_FILE), serde_json::to_vec_pretty(&state)?).await?;
    Ok(())
}

/// สร้าง instance ใหม่จาก modpack — `sync` = จำ URL ไว้อัปเดตอัตโนมัติก่อนเล่น
pub async fn create_instance(
    http: &reqwest::Client,
    source: &str,
    sync: bool,
    progress: &Progress,
) -> Result<Instance> {
    let source = source.trim();
    if sync && !is_url(source) {
        return Err(Error::msg("อัปเดตอัตโนมัติได้เฉพาะ modpack ที่มาจาก URL"));
    }
    progress.report("modpack", 0, 0, true);
    let pack = fetch(http, source).await?;
    let t = pack.target()?;
    let mut inst = {
        let name = pack.name().to_string();
        tokio::task::spawn_blocking(move || instance::create(&name, &t.mc, &t.loader, t.loader_version))
            .await
            .map_err(|e| Error::msg(e.to_string()))??
    };
    inst.pack = Some(PackSource {
        url: sync.then(|| source.to_string()),
        name: pack.name().to_string(),
        version_id: pack.version_id().to_string(),
    });

    let dir = instance::dir(&inst.id)?;
    if let Err(e) = install(http, &dir, &pack, progress).await {
        let _ = instance::delete(&inst.id);
        return Err(e);
    }
    instance::save(&inst)?;
    Ok(inst)
}

/// อัปเดต instance ให้ตรงกับ modpack ที่ URL ล่าสุด
/// ต่อเน็ตไม่ได้แต่เคยติดตั้งแล้ว → ข้ามไปเล่นด้วยไฟล์เดิม (คืน Ok(false))
pub async fn sync(
    http: &reqwest::Client,
    inst: &mut Instance,
    progress: &Progress,
    log: &(dyn Fn(String) + Sync),
) -> Result<bool> {
    let Some(url) = inst.pack.as_ref().and_then(|p| p.url.clone()) else {
        return Ok(false);
    };
    let dir = instance::dir(&inst.id)?;
    progress.report("modpack", 0, 0, true);
    let pack = match fetch(http, &url).await {
        Ok(p) => p,
        Err(e) if load_state(&dir).is_some() => {
            log(format!("[Star.mc] ตรวจอัปเดต modpack ไม่สำเร็จ ใช้ไฟล์เดิม: {e}"));
            return Ok(false);
        }
        Err(e) => return Err(e),
    };
    let t = pack.target()?;
    let changed = inst.pack.as_ref().is_none_or(|p| p.version_id != pack.version_id());
    if changed {
        log(format!("[Star.mc] อัปเดต modpack {} → {}", pack.name(), pack.version_id()));
    }
    install(http, &dir, &pack, progress).await?;

    inst.version = t.mc;
    inst.loader = t.loader;
    inst.loader_version = t.loader_version;
    inst.pack = Some(PackSource {
        url: Some(url),
        name: pack.name().to_string(),
        version_id: pack.version_id().to_string(),
    });
    instance::save(inst)?;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_pack(index: &str, extra: &[(&str, &str)]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file(INDEX, opts).unwrap();
            zip.write_all(index.as_bytes()).unwrap();
            for (name, body) in extra {
                zip.start_file(*name, opts).unwrap();
                zip.write_all(body.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        }
        buf.into_inner()
    }

    const FABRIC_INDEX: &str = r#"{"formatVersion":1,"game":"minecraft","versionId":"1.2.0","name":"Test Pack",
        "files":[],"dependencies":{"minecraft":"1.21.1","fabric-loader":"0.16.5"}}"#;

    #[test]
    fn parses_target() {
        let pack = Pack::parse(make_pack(FABRIC_INDEX, &[])).unwrap();
        assert_eq!(pack.name(), "Test Pack");
        assert_eq!(
            pack.target().unwrap(),
            Target { mc: "1.21.1".into(), loader: "fabric".into(), loader_version: Some("0.16.5".into()) }
        );
        let vanilla = r#"{"formatVersion":1,"game":"minecraft","versionId":"1","name":"V","dependencies":{"minecraft":"1.20.1"}}"#;
        assert_eq!(Pack::parse(make_pack(vanilla, &[])).unwrap().target().unwrap().loader, "vanilla");
    }

    #[test]
    fn rejects_non_pack() {
        assert!(Pack::parse(b"not a zip".to_vec()).is_err());
        let wrong_game = r#"{"formatVersion":1,"game":"other","versionId":"1","name":"X","dependencies":{}}"#;
        assert!(Pack::parse(make_pack(wrong_game, &[])).is_err());
    }

    #[test]
    fn unsafe_paths() {
        assert!(safe_rel("mods/sodium.jar").is_ok());
        assert!(safe_rel("config/a/b.toml").is_ok());
        assert!(safe_rel("../evil.jar").is_err());
        assert!(safe_rel("mods/../../evil.jar").is_err());
        assert!(safe_rel("/etc/passwd").is_err());
        assert!(safe_rel("C:/Windows/evil.dll").is_err());
        assert!(safe_rel("mods/a.jar:stream").is_err());
        assert!(safe_rel("").is_err());
    }

    #[test]
    fn overrides_client_wins() {
        let bytes = make_pack(
            FABRIC_INDEX,
            &[
                ("overrides/config/a.txt", "common"),
                ("overrides/options.txt", "opts"),
                ("client-overrides/config/a.txt", "client"),
                ("server-overrides/config/a.txt", "server"),
            ],
        );
        let dir = std::env::temp_dir().join(format!("starmc-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(extract_overrides(&bytes, &dir).unwrap(), 3);
        assert_eq!(std::fs::read_to_string(dir.join("config/a.txt")).unwrap(), "client");
        assert_eq!(std::fs::read_to_string(dir.join("options.txt")).unwrap(), "opts");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// ทดสอบกับ pack จริงบน Modrinth: `cargo test real_modpack -- --ignored --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn real_modpack() {
        let http = reqwest::Client::builder().user_agent("StarMC-Launcher/test").build().unwrap();
        let versions: serde_json::Value = http
            .get("https://api.modrinth.com/v2/project/fabulously-optimized/version")
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let url = versions[0]["files"][0]["url"].as_str().unwrap();
        println!("pack: {url}");
        let pack = fetch(&http, url).await.unwrap();
        println!("{} {} → {:?}", pack.name(), pack.version_id(), pack.target().unwrap());

        let dir = std::env::temp_dir().join(format!("starmc-real-pack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        install(&http, &dir, &pack, &Progress::silent()).await.unwrap();
        let state = load_state(&dir).unwrap();
        assert!(!state.files.is_empty());
        assert!(state.files.iter().all(|f| dir.join(f).is_file()));
        println!("ติดตั้ง {} ไฟล์", state.files.len());

        // ติดตั้งซ้ำ: ไม่ต้องโหลดใหม่ และไฟล์ที่ผู้เล่นใส่เองต้องไม่หาย
        std::fs::write(dir.join("mods/my-own-mod.jar"), b"x").unwrap();
        install(&http, &dir, &pack, &Progress::silent()).await.unwrap();
        assert!(dir.join("mods/my-own-mod.jar").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn overrides_reject_traversal() {
        let bytes = make_pack(FABRIC_INDEX, &[("overrides/../../evil.txt", "x")]);
        let dir = std::env::temp_dir().join(format!("starmc-test-trav-{}", std::process::id()));
        assert!(extract_overrides(&bytes, &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
