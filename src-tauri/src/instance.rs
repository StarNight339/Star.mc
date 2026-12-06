//! Instances: แต่ละชุดมีโฟลเดอร์เกม (เซฟ มอด config) และการตั้งค่าของตัวเอง
//! เก็บที่ instances/<id>/instance.json
use crate::error::{Error, Result};
use crate::paths;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "instance.json";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default = "vanilla")]
    pub loader: String,
    /// เวอร์ชันของ Fabric/Quilt/Forge/NeoForge (vanilla = None)
    #[serde(default)]
    pub loader_version: Option<String>,
    /// None = ใช้ค่าจากหน้าตั้งค่าหลัก
    #[serde(default)]
    pub ram_mb: Option<u32>,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub jvm_args: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub last_played: Option<u64>,
    /// instance ที่สร้างจาก modpack
    #[serde(default)]
    pub pack: Option<PackSource>,
    /// รูปของ instance: ชื่อไฟล์ icon-*.ext ในโฟลเดอร์ instance
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PackSource {
    /// Some = อัปเดตอัตโนมัติจาก URL นี้ก่อนเล่น
    pub url: Option<String>,
    pub name: String,
    pub version_id: String,
}

fn vanilla() -> String {
    "vanilla".into()
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// id ต้องเป็น a-z 0-9 - _ เท่านั้น (กันการลบ/เขียนออกนอกโฟลเดอร์ instances)
fn check_id(id: &str) -> Result<()> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if ok { Ok(()) } else { Err(Error::msg(format!("id ไม่ถูกต้อง: {id}"))) }
}

pub fn dir(id: &str) -> Result<PathBuf> {
    check_id(id)?;
    Ok(paths::instances().join(id))
}

pub fn load(id: &str) -> Result<Instance> {
    let text = std::fs::read_to_string(dir(id)?.join(FILE))
        .map_err(|_| Error::msg(format!("ไม่พบ instance {id}")))?;
    Ok(serde_json::from_str(&text)?)
}

pub fn save(inst: &Instance) -> Result<()> {
    let d = dir(&inst.id)?;
    std::fs::create_dir_all(&d)?;
    std::fs::write(d.join(FILE), serde_json::to_string_pretty(inst)?)?;
    Ok(())
}

pub fn list() -> Result<Vec<Instance>> {
    migrate_legacy_default()?;
    let root = paths::instances();
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&root) {
        for e in entries.flatten() {
            let path = e.path().join(FILE);
            if let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(mut inst) = serde_json::from_str::<Instance>(&text)
            {
                // ชื่อไฟล์รูปที่แก้มือจนแปลก ๆ → ไม่แสดง
                inst.icon = inst.icon.filter(|n| crate::images::valid_name(n, "icon"));
                out.push(inst);
            }
        }
    }
    // เล่นล่าสุดขึ้นก่อน แล้วตามด้วยที่สร้างใหม่สุด
    out.sort_by(|a, b| {
        b.last_played
            .unwrap_or(0)
            .cmp(&a.last_played.unwrap_or(0))
            .then(b.created.cmp(&a.created))
    });
    Ok(out)
}

fn slugify(name: &str) -> String {
    let mut s = String::new();
    for c in name.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-').chars().take(40).collect::<String>();
    if s.is_empty() { "instance".into() } else { s }
}

/// id ใหม่จากชื่อ ที่ยังไม่ซ้ำกับโฟลเดอร์ที่มีอยู่
fn unique_id(name: &str) -> String {
    let base = slugify(name);
    let mut id = base.clone();
    let mut n = 2;
    while paths::instances().join(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

pub fn create(name: &str, version: &str, loader: &str, loader_version: Option<String>) -> Result<Instance> {
    if !["vanilla", "fabric", "quilt", "forge", "neoforge"].contains(&loader) {
        return Err(Error::msg(format!("ไม่รู้จัก mod loader: {loader}")));
    }
    if loader != "vanilla" && loader_version.is_none() {
        return Err(Error::msg("กรุณาเลือกเวอร์ชันของ mod loader"));
    }
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::msg("กรุณาตั้งชื่อ instance"));
    }
    let inst = Instance {
        id: unique_id(name),
        name: name.to_string(),
        version: version.to_string(),
        loader: loader.to_string(),
        loader_version: if loader == "vanilla" { None } else { loader_version },
        ram_mb: None,
        java_path: None,
        jvm_args: String::new(),
        width: None,
        height: None,
        created: now(),
        last_played: None,
        pack: None,
        icon: None,
    };
    save(&inst)?;
    Ok(inst)
}

/// ไม่คัดลอกตอนทำสำเนา instance
const SKIP_ON_COPY: [&str; 3] = ["logs", "crash-reports", FILE];

/// ทำสำเนา instance ทั้งโฟลเดอร์ (โลก มอด config) เป็นชื่อใหม่
pub fn duplicate(id: &str, name: &str) -> Result<Instance> {
    let src = load(id)?;
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::msg("กรุณาตั้งชื่อ instance"));
    }
    let new_id = unique_id(name);
    let from = dir(id)?;
    let to = dir(&new_id)?;
    let copy = || -> Result<()> {
        std::fs::create_dir_all(&to)?;
        for e in std::fs::read_dir(&from)?.flatten() {
            let name = e.file_name();
            let n = name.to_string_lossy();
            if SKIP_ON_COPY.contains(&n.as_ref()) || n.starts_with("hs_err_pid") {
                continue;
            }
            copy_tree(&e.path(), &to.join(&name))?;
        }
        save(&Instance {
            id: new_id.clone(),
            name: name.to_string(),
            created: now(),
            last_played: None,
            ..src
        })
    };
    if let Err(e) = copy() {
        let _ = std::fs::remove_dir_all(&to);
        return Err(e);
    }
    load(&new_id)
}

/// คัดลอกไฟล์หรือโฟลเดอร์ (ไม่ตาม symlink; session.lock ของโลกที่เปิดอยู่ข้ามไป)
fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> Result<()> {
    let meta = from.symlink_metadata()?;
    if meta.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
    } else if meta.is_file() && from.file_name().is_none_or(|n| n != "session.lock") {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

pub fn delete(id: &str) -> Result<()> {
    let d = dir(id)?;
    if d.join(FILE).exists() {
        std::fs::remove_dir_all(d)?;
    }
    Ok(())
}

/// milestone 2 เล่นใน instances/default โดยไม่มี instance.json — สร้างให้ เซฟเดิมจะได้ไม่หาย
fn migrate_legacy_default() -> Result<()> {
    let d = paths::instances().join("default");
    if !d.is_dir() || d.join(FILE).exists() {
        return Ok(());
    }
    // ใช้เวอร์ชันที่ติดตั้งล่าสุด
    let version = std::fs::read_dir(paths::root().join("versions"))
        .ok()
        .and_then(|it| {
            it.flatten()
                .filter(|e| e.path().is_dir())
                .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
        });
    let Some(version) = version else { return Ok(()) };
    save(&Instance {
        id: "default".into(),
        name: "Default".into(),
        version,
        loader: vanilla(),
        loader_version: None,
        ram_mb: None,
        java_path: None,
        jvm_args: String::new(),
        width: None,
        height: None,
        created: now(),
        last_played: None,
        pack: None,
        icon: None,
    })
}

/// แยก JVM args แบบง่าย รองรับเครื่องหมายคำพูด: -Dfoo="a b" -Xss2M
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut has = false;
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                has = true;
            }
            (None, c) if c.is_whitespace() => {
                if has || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if has || !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slugify("My Survival 1.21!"), "my-survival-1-21");
        assert_eq!(slugify("เซิร์ฟเวอร์"), "instance");
        assert_eq!(slugify("  Fabric  Mods "), "fabric-mods");
    }

    #[test]
    fn ids() {
        assert!(check_id("my-pack_2").is_ok());
        assert!(check_id("../evil").is_err());
        assert!(check_id("a\\b").is_err());
        assert!(check_id("").is_err());
    }

    #[test]
    fn args() {
        assert_eq!(split_args("  -Xss2M   -XX:+UseG1GC "), vec!["-Xss2M", "-XX:+UseG1GC"]);
        assert_eq!(split_args(r#"-Dname="a b" -x"#), vec!["-Dname=a b", "-x"]);
        assert!(split_args("").is_empty());
    }
}
