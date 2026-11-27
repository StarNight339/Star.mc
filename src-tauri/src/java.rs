//! ดาวน์โหลด Java runtime ตัวเดียวกับที่ launcher ทางการของ Mojang ใช้ ตามที่ version JSON ระบุ
use crate::download::{self, Task};
use crate::error::{Error, Result};
use crate::paths;
use crate::progress::Progress;
use serde_json::Value;
use std::path::PathBuf;

const RUNTIMES_URL: &str = "https://piston-meta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

fn platform() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "windows-arm64"
    } else if cfg!(target_arch = "x86") {
        "windows-x86"
    } else {
        "windows-x64"
    }
}

pub fn javaw_path(component: &str) -> PathBuf {
    paths::runtimes().join(component).join("bin").join("javaw.exe")
}

/// คืน path ของ javaw.exe ของ component ที่ระบุ (เช่น "java-runtime-delta", "jre-legacy")
pub async fn ensure_runtime(
    client: &reqwest::Client,
    component: &str,
    progress: &Progress,
) -> Result<PathBuf> {
    progress.report("java", 0, 0, true);
    let all: Value = client
        .get(RUNTIMES_URL)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let manifest_url = all[platform()][component][0]["manifest"]["url"]
        .as_str()
        .ok_or_else(|| Error::msg(format!("ไม่มี Java {component} สำหรับ {}", platform())))?;

    let manifest: Value = client
        .get(manifest_url)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let files = manifest["files"]
        .as_object()
        .ok_or_else(|| Error::msg("Java manifest ไม่ถูกต้อง"))?;

    let base = paths::runtimes().join(component);
    let mut tasks = Vec::new();
    for (rel, f) in files {
        let path = base.join(rel);
        match f["type"].as_str() {
            Some("directory") => std::fs::create_dir_all(&path)?,
            Some("file") => {
                let raw = &f["downloads"]["raw"];
                if let Some(url) = raw["url"].as_str() {
                    tasks.push(Task {
                        url: url.to_string(),
                        path,
                        sha1: raw["sha1"].as_str().map(String::from),
                        size: raw["size"].as_u64(),
                    });
                }
            }
            _ => {} // link: Windows ไม่ใช้
        }
    }
    download::fetch_all(client, tasks, "java", progress).await?;

    let javaw = javaw_path(component);
    if !javaw.exists() {
        return Err(Error::msg("ติดตั้ง Java ไม่สำเร็จ: ไม่พบ javaw.exe"));
    }
    Ok(javaw)
}
