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

#[derive(serde::Serialize, Clone, Debug)]
pub struct JavaInfo {
    pub path: String,
    pub version: String,
    pub major: u32,
}

/// "1.8.0_51" → 8, "21.0.7" → 21, "25" → 25
pub fn parse_major(version: &str) -> Option<u32> {
    let mut parts = version.split(|c: char| c == '.' || c == '_' || c == '-' || c == '+');
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 { parts.next()?.parse().ok() } else { Some(first) }
}

/// ถ้าผู้ใช้เลือก java.exe ให้ใช้ javaw.exe ข้าง ๆ แทน (ไม่มีหน้าต่าง console โผล่)
pub fn prefer_javaw(path: &str) -> PathBuf {
    let p = PathBuf::from(path);
    if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("java.exe")) {
        let w = p.with_file_name("javaw.exe");
        if w.exists() {
            return w;
        }
    }
    p
}

/// รัน `<java> -version` แล้วอ่านเวอร์ชันจากบรรทัดแรก
pub fn inspect(path: &str) -> Result<JavaInfo> {
    let exe = PathBuf::from(path);
    if !exe.is_file() {
        return Err(Error::msg(format!("ไม่พบไฟล์ {path}")));
    }
    // ใช้ java.exe ถ้ามี เพราะ javaw บางรุ่นไม่พิมพ์ -version
    let probe = if exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case("javaw.exe"))
        && exe.with_file_name("java.exe").exists()
    {
        exe.with_file_name("java.exe")
    } else {
        exe.clone()
    };
    let mut cmd = std::process::Command::new(&probe);
    cmd.arg("-version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd
        .output()
        .map_err(|e| Error::msg(format!("รัน Java ไม่ได้: {e}")))?;
    let text = String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout);
    let first = text.lines().next().unwrap_or_default();
    // บรรทัดแรก: openjdk version "21.0.7" 2025-04-15 LTS
    let version = first
        .split('"')
        .nth(1)
        .ok_or_else(|| Error::msg("ไฟล์นี้ไม่ใช่ Java"))?
        .to_string();
    let major = parse_major(&version).ok_or_else(|| Error::msg(format!("อ่านเวอร์ชัน Java ไม่ได้: {version}")))?;
    Ok(JavaInfo {
        path: path.to_string(),
        version,
        major,
    })
}

/// หา Java ที่ติดตั้งไว้ในเครื่อง: JAVA_HOME, Program Files ของผู้ผลิตหลัก ๆ และ runtime ของ launcher เอง
pub fn detect() -> Vec<JavaInfo> {
    let mut homes: Vec<PathBuf> = Vec::new();
    if let Ok(h) = std::env::var("JAVA_HOME") {
        homes.push(PathBuf::from(h));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        let Ok(pf) = std::env::var(var) else { continue };
        for vendor in [
            "Java",
            "Eclipse Adoptium",
            "Eclipse Foundation",
            "Microsoft",
            "Zulu",
            "BellSoft",
            "Amazon Corretto",
            "Semeru",
        ] {
            if let Ok(it) = std::fs::read_dir(PathBuf::from(&pf).join(vendor)) {
                homes.extend(it.flatten().map(|e| e.path()));
            }
        }
    }
    if let Ok(it) = std::fs::read_dir(paths::runtimes()) {
        homes.extend(it.flatten().map(|e| e.path()));
    }

    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<JavaInfo> = homes
        .into_iter()
        .map(|h| h.join("bin").join("javaw.exe"))
        .filter(|p| p.is_file())
        .filter(|p| seen.insert(p.to_string_lossy().to_lowercase()))
        .filter_map(|p| inspect(&p.to_string_lossy()).ok())
        .collect();
    out.sort_by(|a, b| b.major.cmp(&a.major));
    out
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

#[cfg(test)]
mod tests {
    use super::parse_major;

    #[test]
    fn majors() {
        assert_eq!(parse_major("1.8.0_51"), Some(8));
        assert_eq!(parse_major("21.0.7"), Some(21));
        assert_eq!(parse_major("17"), Some(17));
        assert_eq!(parse_major("25-ea"), Some(25));
        assert_eq!(parse_major("abc"), None);
    }
}
