//! สำรองและกู้คืนโลก (saves/) ของ instance
//!
//! ไฟล์สำรองเก็บที่ backups/<instance id>/<โลก>__<วันเวลา>__<auto|manual>.zip นอกโฟลเดอร์ instance
//! ลบ instance แล้วไฟล์สำรองยังอยู่ และไม่ถูกคัดลอกไปตอนคัดลอก instance
//! ในไฟล์ zip ทุกไฟล์อยู่ใต้โฟลเดอร์ชื่อโลก เช่น `My World/level.dat`
use crate::error::{Error, Result};
use crate::progress::Progress;
use crate::{instance, modpack, paths};
use serde::Serialize;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// เก็บไฟล์สำรองอัตโนมัติไว้กี่ชุดต่อโลก (ที่กดสำรองเองไม่ถูกลบ)
const KEEP_AUTO: usize = 3;
const SEP: &str = "__";

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct World {
    /// ชื่อโฟลเดอร์ใน saves/
    pub folder: String,
    pub size: u64,
    /// วินาทีตั้งแต่ epoch
    pub modified: u64,
    pub has_icon: bool,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub file: String,
    pub world: String,
    pub created: u64,
    pub size: u64,
    /// สำรองอัตโนมัติ (ก่อนอัปเดต modpack / เปลี่ยนเวอร์ชันเกม)
    pub auto: bool,
}

/// ชื่อโฟลเดอร์/ไฟล์ต้องไม่พาออกนอกโฟลเดอร์ที่กำหนด
fn check_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '\0'])
        && name.len() <= 200;
    if ok { Ok(()) } else { Err(Error::msg(format!("ชื่อไม่ถูกต้อง: {name}"))) }
}

pub fn saves_dir(id: &str) -> Result<PathBuf> {
    Ok(instance::dir(id)?.join("saves"))
}

pub fn backups_dir(id: &str) -> Result<PathBuf> {
    instance::dir(id)?; // ตรวจ id
    Ok(paths::root().join("backups").join(id))
}

fn secs(t: std::io::Result<std::time::SystemTime>) -> u64 {
    t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

/// ทุกไฟล์ในโฟลเดอร์ (ไม่ตาม symlink): (path, ขนาด)
pub fn walk_files(dir: &Path) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let Ok(meta) = e.path().symlink_metadata() else { continue };
            if meta.is_dir() {
                stack.push(e.path());
            } else if meta.is_file() {
                out.push((e.path(), meta.len()));
            }
        }
    }
    out
}

pub fn list_worlds(id: &str) -> Result<Vec<World>> {
    let dir = saves_dir(id)?;
    let Ok(entries) = std::fs::read_dir(&dir) else { return Ok(vec![]) };
    let mut out: Vec<World> = entries
        .flatten()
        .filter(|e| e.path().join("level.dat").is_file())
        .filter_map(|e| {
            let folder = e.file_name().to_str()?.to_string();
            check_name(&folder).ok()?;
            let size = walk_files(&e.path()).iter().map(|(_, s)| s).sum();
            Some(World {
                modified: secs(e.path().join("level.dat").metadata().and_then(|m| m.modified())),
                has_icon: e.path().join("icon.png").is_file(),
                size,
                folder,
            })
        })
        .collect();
    out.sort_by_key(|w| std::cmp::Reverse(w.modified));
    Ok(out)
}

/// <โลก>__<วันเวลา>__<auto|manual>.zip → (โลก, auto)
fn parse_backup_name(file: &str) -> Option<(String, bool)> {
    let stem = file.strip_suffix(".zip")?;
    let mut parts = stem.rsplitn(3, SEP);
    let kind = parts.next()?;
    let _stamp = parts.next()?;
    let world = parts.next()?;
    let auto = match kind {
        "auto" => true,
        "manual" => false,
        _ => return None,
    };
    (!world.is_empty()).then(|| (world.to_string(), auto))
}

pub fn list_backups(id: &str) -> Result<Vec<Backup>> {
    let dir = backups_dir(id)?;
    let Ok(entries) = std::fs::read_dir(&dir) else { return Ok(vec![]) };
    // เรียงด้วยเวลาละเอียดถึงระดับย่อยของวินาที (สำรองหลายครั้งในวินาทีเดียวกันได้)
    let mut out: Vec<(std::time::SystemTime, Backup)> = entries
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().to_str()?.to_string();
            let (world, auto) = parse_backup_name(&file)?;
            let meta = e.metadata().ok()?;
            let modified = meta.modified().ok()?;
            meta.is_file().then(|| {
                (
                    modified,
                    Backup { created: secs(Ok(modified)), size: meta.len(), file, world, auto },
                )
            })
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.file.cmp(&a.1.file)));
    Ok(out.into_iter().map(|(_, b)| b).collect())
}

/// zip ทั้งโฟลเดอร์โลกไปที่ backups/<id>/
pub fn backup(id: &str, world: &str, auto: bool, progress: &Progress) -> Result<Backup> {
    check_name(world)?;
    let src = saves_dir(id)?.join(world);
    if !src.join("level.dat").is_file() {
        return Err(Error::msg(format!("ไม่พบโลก {world}")));
    }
    let out_dir = backups_dir(id)?;
    std::fs::create_dir_all(&out_dir)?;
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S");
    let kind = if auto { "auto" } else { "manual" };
    let mut name = format!("{world}{SEP}{stamp}{SEP}{kind}.zip");
    let mut n = 2;
    while out_dir.join(&name).exists() {
        name = format!("{world}{SEP}{stamp}-{n}{SEP}{kind}.zip");
        n += 1;
    }
    let target = out_dir.join(&name);
    let tmp = out_dir.join(format!(".{name}.part"));

    // session.lock: ไฟล์ล็อกของเกม ไม่ต้องสำรอง
    let files: Vec<(PathBuf, u64)> = walk_files(&src)
        .into_iter()
        .filter(|(p, _)| p.file_name().is_none_or(|n| n != "session.lock"))
        .collect();
    let write = || -> Result<()> {
        let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&tmp)?));
        let total = files.len() as u64;
        progress.report("backup", 0, total, true);
        for (i, (path, size)) in files.iter().enumerate() {
            let rel = path.strip_prefix(&src).map_err(|e| Error::msg(e.to_string()))?;
            let entry = format!("{world}/{}", rel.to_string_lossy().replace('\\', "/"));
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .large_file(*size >= u32::MAX as u64);
            zip.start_file(entry, opts)?;
            std::io::copy(&mut std::fs::File::open(path)?, &mut zip)?;
            progress.report("backup", i as u64 + 1, total, false);
        }
        zip.finish()?.flush()?;
        Ok(())
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, &target)?;
    if auto {
        prune_auto(id, world, &name);
    }
    let meta = target.metadata()?;
    Ok(Backup {
        file: name,
        world: world.to_string(),
        created: secs(meta.modified()),
        size: meta.len(),
        auto,
    })
}

/// ลบไฟล์สำรองอัตโนมัติที่เก่ากว่า KEEP_AUTO ชุดล่าสุดของโลกนั้น (ไม่แตะไฟล์ `just_made`)
fn prune_auto(id: &str, world: &str, just_made: &str) {
    let Ok(dir) = backups_dir(id) else { return };
    let Ok(list) = list_backups(id) else { return };
    let autos = list.iter().filter(|b| b.auto && b.world == world && b.file != just_made);
    for b in autos.skip(KEEP_AUTO - 1) {
        let _ = std::fs::remove_file(dir.join(&b.file));
    }
}

/// สำรองทุกโลกของ instance (ใช้ก่อนอัปเดต modpack / เปลี่ยนเวอร์ชันเกม) คืนจำนวนโลกที่สำรอง
pub fn backup_all(id: &str, progress: &Progress) -> Result<usize> {
    let worlds = list_worlds(id)?;
    for w in &worlds {
        backup(id, &w.folder, true, progress)?;
    }
    Ok(worlds.len())
}

/// กู้คืนโลกจากไฟล์สำรอง ถ้ามีโลกชื่อเดิมอยู่ จะสำรองโลกปัจจุบันไว้ก่อนแล้วค่อยแทนที่
pub fn restore(id: &str, file: &str, progress: &Progress) -> Result<()> {
    check_name(file)?;
    let (world, _) = parse_backup_name(file).ok_or_else(|| Error::msg("ชื่อไฟล์สำรองไม่ถูกต้อง"))?;
    check_name(&world)?;
    let zip_path = backups_dir(id)?.join(file);
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(
        std::fs::File::open(&zip_path).map_err(|_| Error::msg("ไม่พบไฟล์สำรอง"))?,
    ))?;

    let saves = saves_dir(id)?;
    std::fs::create_dir_all(&saves)?;
    let staging = saves.join(format!(".{world}.restoring"));
    let _ = std::fs::remove_dir_all(&staging);
    let prefix = format!("{world}/");
    let total = zip.len() as u64;
    progress.report("backup", 0, total, true);
    let extract = |zip: &mut zip::ZipArchive<_>| -> Result<()> {
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let name = entry.name().map(|n| n.to_string()).unwrap_or_default();
            let rel = name
                .strip_prefix(&prefix)
                .ok_or_else(|| Error::msg(format!("ไฟล์สำรองมีไฟล์นอกโฟลเดอร์โลก: {name}")))?;
            if entry.is_dir() || rel.is_empty() {
                continue;
            }
            let target = staging.join(modpack::safe_rel(rel)?);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&target)?;
            let mut buf = [0u8; 64 * 1024];
            loop {
                let n = entry.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
            }
            progress.report("backup", i as u64 + 1, total, false);
        }
        Ok(())
    };
    if let Err(e) = extract(&mut zip) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    if !staging.join("level.dat").is_file() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(Error::msg("ไฟล์สำรองนี้ไม่มี level.dat"));
    }

    let dest = saves.join(&world);
    if dest.join("level.dat").is_file() {
        // กันพลาด: เก็บโลกปัจจุบันไว้ก่อนแทนที่
        if let Err(e) = backup(id, &world, false, progress) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(Error::msg(format!("สำรองโลกปัจจุบันก่อนกู้คืนไม่สำเร็จ: {e}")));
        }
    }
    if dest.exists() {
        std::fs::remove_dir_all(&dest)?;
    }
    std::fs::rename(&staging, &dest)?;
    Ok(())
}

pub fn delete_backup(id: &str, file: &str) -> Result<()> {
    check_name(file)?;
    parse_backup_name(file).ok_or_else(|| Error::msg("ชื่อไฟล์สำรองไม่ถูกต้อง"))?;
    std::fs::remove_file(backups_dir(id)?.join(file))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_names() {
        assert_eq!(parse_backup_name("My World__2026-01-01_10-00-00__auto.zip"), Some(("My World".into(), true)));
        assert_eq!(parse_backup_name("a__b__2026-01-01_10-00-00__manual.zip"), Some(("a__b".into(), false)));
        assert_eq!(parse_backup_name("x__2026__other.zip"), None);
        assert_eq!(parse_backup_name("random.zip"), None);
        assert!(check_name("../x").is_err());
        assert!(check_name("a/b").is_err());
        assert!(check_name("ok world").is_ok());
    }

    #[test]
    fn walk_counts_nested_files() {
        let dir = std::env::temp_dir().join(format!("starmc-walk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("region")).unwrap();
        std::fs::write(dir.join("level.dat"), b"abc").unwrap();
        std::fs::write(dir.join("region/r.0.0.mca"), b"12345").unwrap();
        let files = walk_files(&dir);
        assert_eq!(files.len(), 2);
        assert_eq!(files.iter().map(|(_, s)| s).sum::<u64>(), 8);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// ใช้โฟลเดอร์ข้อมูลของ launcher จริง จึงรันเฉพาะเมื่อชี้ไปที่โฟลเดอร์ทดลอง:
    /// `XDG_DATA_HOME=/tmp/starmc-e2e cargo test sandbox_ -- --ignored` (Linux)
    #[test]
    #[ignore]
    fn sandbox_backup_restore_duplicate() {
        assert!(paths::root().to_string_lossy().contains("starmc-e2e"), "ต้องรันในโฟลเดอร์ทดลองเท่านั้น");
        let p = Progress::silent();
        let inst = instance::create("E2E Worlds", "1.21.1", "vanilla", None).unwrap();
        let w = saves_dir(&inst.id).unwrap().join("My World");
        std::fs::create_dir_all(w.join("region")).unwrap();
        std::fs::write(w.join("level.dat"), b"original").unwrap();
        std::fs::write(w.join("region/r.0.0.mca"), vec![7u8; 100_000]).unwrap();
        std::fs::write(w.join("session.lock"), b"lock").unwrap();
        assert_eq!(list_worlds(&inst.id).unwrap().len(), 1);

        let b = backup(&inst.id, "My World", false, &p).unwrap();
        assert!(!b.auto);
        std::fs::write(w.join("level.dat"), b"changed").unwrap();
        std::fs::write(w.join("extra.txt"), b"new file").unwrap();
        restore(&inst.id, &b.file, &p).unwrap();
        assert_eq!(std::fs::read(w.join("level.dat")).unwrap(), b"original");
        assert_eq!(std::fs::read(w.join("region/r.0.0.mca")).unwrap().len(), 100_000);
        assert!(!w.join("extra.txt").exists(), "ต้องได้โลกตามไฟล์สำรองเท่านั้น");
        assert!(!w.join("session.lock").exists());
        // โลกก่อนกู้คืนถูกสำรองไว้ด้วย
        assert_eq!(list_backups(&inst.id).unwrap().len(), 2);

        for _ in 0..5 {
            backup_all(&inst.id, &p).unwrap();
        }
        let autos = list_backups(&inst.id).unwrap().into_iter().filter(|b| b.auto).count();
        assert_eq!(autos, KEEP_AUTO);

        let copy = instance::duplicate(&inst.id, "E2E Worlds Copy").unwrap();
        assert_ne!(copy.id, inst.id);
        assert_eq!(copy.version, "1.21.1");
        assert_eq!(std::fs::read(saves_dir(&copy.id).unwrap().join("My World/level.dat")).unwrap(), b"original");
        assert!(list_backups(&copy.id).unwrap().is_empty(), "ไฟล์สำรองไม่ถูกคัดลอกไปด้วย");

        delete_backup(&inst.id, &b.file).unwrap();
        assert!(restore(&inst.id, "../../evil__x__manual.zip", &p).is_err());
        instance::delete(&inst.id).unwrap();
        instance::delete(&copy.id).unwrap();
    }
}
