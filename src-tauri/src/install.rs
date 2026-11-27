//! ติดตั้งเวอร์ชัน Vanilla: version JSON, client jar, libraries, natives และ assets
use crate::download::{self, Task};
use crate::error::{Error, Result};
use crate::mojang::{self, AssetIndex, Library, VersionJson};
use crate::paths;
use crate::progress::Progress;
use crate::rules::{self, Features};
use std::io::Read;
use std::path::{Path, PathBuf};

const RESOURCES_URL: &str = "https://resources.download.minecraft.net";

/// ไฟล์ jar ของ library ที่ต้องอยู่ใน classpath (ไม่รวม natives แบบเก่า)
pub fn library_artifact(lib: &Library) -> Option<Task> {
    if let Some(art) = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
        let rel = art.path.clone().or_else(|| paths::maven_path(&lib.name))?;
        return Some(Task {
            url: art.url.clone(),
            path: paths::libraries().join(rel),
            sha1: art.sha1.clone(),
            size: art.size,
        });
    }
    // libraries ไม่มี downloads.artifact: แบบ maven (Fabric) มี url เป็น repo หลัก
    // ส่วน library ที่มีแค่ natives แบบเก่าจะไม่มี artifact ให้ใส่ใน classpath
    if lib.natives.is_some() && lib.downloads.is_some() {
        return None;
    }
    let rel = paths::maven_path(&lib.name)?;
    let base = lib
        .url
        .clone()
        .unwrap_or_else(|| "https://libraries.minecraft.net/".into());
    let base = if base.ends_with('/') { base } else { format!("{base}/") };
    Some(Task {
        url: format!("{base}{rel}"),
        path: paths::libraries().join(rel),
        sha1: lib.sha1.clone(),
        size: lib.size,
    })
}

/// natives แบบเก่า (ก่อน 1.19): ใช้ classifier เช่น natives-windows / natives-windows-64
fn library_natives(lib: &Library) -> Option<Task> {
    let classifier = lib
        .natives
        .as_ref()?
        .get("windows")?
        .replace("${arch}", if cfg!(target_pointer_width = "64") { "64" } else { "32" });
    let info = lib.downloads.as_ref()?.classifiers.as_ref()?.get(&classifier)?;
    let rel = info
        .path
        .clone()
        .or_else(|| paths::maven_path(&format!("{}:{classifier}", lib.name)))?;
    Some(Task {
        url: info.url.clone(),
        path: paths::libraries().join(rel),
        sha1: info.sha1.clone(),
        size: info.size,
    })
}

pub fn allowed_libraries<'a>(v: &'a VersionJson, f: &Features) -> impl Iterator<Item = &'a Library> {
    v.libraries
        .iter()
        .filter(move |l| rules::allowed(l.rules.as_deref(), f))
}

pub fn log_config_path(file_id: &str) -> PathBuf {
    paths::assets().join("log_configs").join(file_id)
}

pub fn virtual_assets_dir(index_id: &str) -> PathBuf {
    paths::assets().join("virtual").join(index_id)
}

/// โหลด version JSON (จากเครื่องถ้ามี sha1 ตรง ไม่งั้นดาวน์โหลด)
pub async fn fetch_version_json(client: &reqwest::Client, id: &str) -> Result<VersionJson> {
    let path = paths::version_json(id);
    match mojang::fetch_manifest(client).await {
        Ok(manifest) => {
            let entry = manifest.find(id)?;
            download::fetch(
                client,
                &Task {
                    url: entry.url.clone(),
                    path: path.clone(),
                    sha1: Some(entry.sha1.clone()),
                    size: None,
                },
            )
            .await?;
        }
        // ออฟไลน์: ใช้ไฟล์ที่เคยโหลดไว้
        Err(e) if !path.exists() => return Err(e),
        Err(_) => {}
    }
    let text = tokio::fs::read_to_string(&path).await?;
    Ok(serde_json::from_str(&text)?)
}

/// ติดตั้ง vanilla เวอร์ชันเดียว (ใช้ในเทสต์)
#[cfg(test)]
pub async fn install(client: &reqwest::Client, id: &str, progress: &Progress) -> Result<VersionJson> {
    progress.report("meta", 0, 0, true);
    let v = fetch_version_json(client, id).await?;
    install_files(client, &v, progress).await?;
    Ok(v)
}

/// ดาวน์โหลดทุกไฟล์ที่ version (ที่ merge loader แล้ว) ต้องใช้
pub async fn install_files(client: &reqwest::Client, v: &VersionJson, progress: &Progress) -> Result<()> {
    let id = v.id.as_str();
    let features = Features::default();

    // 1) client jar + libraries + log config
    let mut tasks = Vec::new();
    let client_dl = v
        .downloads
        .as_ref()
        .and_then(|d| d.client.as_ref())
        .ok_or_else(|| Error::msg("version JSON ไม่มี client jar"))?;
    let jar_owner = v.client_jar_owner.clone().unwrap_or_else(|| id.to_string());
    tasks.push(Task {
        url: client_dl.url.clone(),
        path: paths::version_jar(&jar_owner),
        sha1: client_dl.sha1.clone(),
        size: client_dl.size,
    });
    let mut natives_jars = Vec::new();
    let mut local_only = Vec::new();
    for lib in allowed_libraries(v, &features) {
        if let Some(t) = library_artifact(lib) {
            // Forge: ไฟล์ที่ installer สร้างเองในเครื่อง (url ว่าง) ไม่ต้องดาวน์โหลด
            if t.url.is_empty() {
                local_only.push(t.path);
            } else {
                tasks.push(t);
            }
        }
        if let Some(t) = library_natives(lib) {
            natives_jars.push(t.path.clone());
            tasks.push(t);
        }
    }
    if let Some(log) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        tasks.push(Task {
            url: log.file.url.clone(),
            path: log_config_path(&log.file.id),
            sha1: Some(log.file.sha1.clone()),
            size: log.file.size,
        });
    }
    download::fetch_all(client, tasks, "libraries", progress).await?;
    if let Some(missing) = local_only.iter().find(|p| !p.exists()) {
        return Err(Error::msg(format!(
            "ไฟล์ของ mod loader หายไป: {} — ลองลบโฟลเดอร์ versions/{id} แล้วเล่นใหม่เพื่อติดตั้งอีกครั้ง",
            missing.display()
        )));
    }

    // jar ของ loader: classpath ใช้ versions/<id>/<id>.jar (Forge ต้องชื่อตรงกับ ${version_name})
    if jar_owner != id {
        let target = paths::version_jar(id);
        if !target.exists() {
            if let Some(parent) = target.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::copy(paths::version_jar(&jar_owner), &target).await?;
        }
    }

    // 2) natives แบบเก่า: แตก .dll ไปไว้ในโฟลเดอร์ natives
    let natives_dir = paths::natives(id);
    tokio::task::spawn_blocking(move || extract_natives(&natives_jars, &natives_dir))
        .await
        .map_err(|e| Error::msg(e.to_string()))??;

    // 3) assets
    if let Some(index_ref) = &v.asset_index {
        let index_path = paths::assets()
            .join("indexes")
            .join(format!("{}.json", index_ref.id));
        download::fetch(
            client,
            &Task {
                url: index_ref.url.clone(),
                path: index_path.clone(),
                sha1: Some(index_ref.sha1.clone()),
                size: index_ref.size,
            },
        )
        .await?;
        let index: AssetIndex = serde_json::from_str(&tokio::fs::read_to_string(&index_path).await?)?;
        let objects = paths::assets().join("objects");
        let tasks = index
            .objects
            .values()
            .map(|o| {
                let prefix = &o.hash[..2];
                Task {
                    url: format!("{RESOURCES_URL}/{prefix}/{}", o.hash),
                    path: objects.join(prefix).join(&o.hash),
                    sha1: Some(o.hash.clone()),
                    size: Some(o.size),
                }
            })
            .collect();
        download::fetch_all(client, tasks, "assets", progress).await?;

        // เวอร์ชันเก่ามาก (ก่อน 1.7) ต้องการไฟล์ assets แบบชื่อจริง
        if index.is_virtual || index.map_to_resources {
            let dest = virtual_assets_dir(&index_ref.id);
            tokio::task::spawn_blocking(move || copy_named_assets(&index, &objects, &dest))
                .await
                .map_err(|e| Error::msg(e.to_string()))??;
        }
    }

    progress.report("done", 1, 1, true);
    Ok(())
}

fn extract_natives(jars: &[PathBuf], dest: &Path) -> Result<()> {
    if jars.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(dest)?;
    for jar in jars {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(jar)?)?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let name = entry.name()?.to_string();
            if entry.is_dir() || name.starts_with("META-INF") {
                continue;
            }
            let Some(file_name) = Path::new(&name).file_name() else { continue };
            let out = dest.join(file_name);
            if out.exists() {
                continue;
            }
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            std::fs::write(out, buf)?;
        }
    }
    Ok(())
}

fn copy_named_assets(index: &AssetIndex, objects: &Path, dest: &Path) -> Result<()> {
    for (name, o) in &index.objects {
        let out = dest.join(name);
        if out.exists() {
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(objects.join(&o.hash[..2]).join(&o.hash), out)?;
    }
    Ok(())
}
