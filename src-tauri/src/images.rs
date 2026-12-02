//! รูปที่ผู้ใช้เลือกเอง (พื้นหลังหน้าแรก, ไอคอน instance)
//!
//! คัดลอกเข้าโฟลเดอร์ข้อมูลเสมอ (ไฟล์ต้นฉบับย้าย/ลบได้) แล้วให้ UI โหลดผ่าน asset protocol
//! ชื่อไฟล์มีเวลาต่อท้ายทุกครั้งที่เปลี่ยน → WebView ไม่ใช้รูปเก่าจาก cache
use crate::error::{Error, Result};
use std::path::{Path, PathBuf};

/// ใหญ่กว่านี้ไม่รับ (GIF/APNG ยาว ๆ กิน RAM ของ WebView มาก)
const MAX_BYTES: u64 = 50 * 1024 * 1024;

/// นามสกุลจาก magic bytes — ไม่เชื่อนามสกุลไฟล์
/// APNG เป็น PNG ที่มี chunk acTL จึงได้ "png" ซึ่ง WebView2 เล่นแอนิเมชันให้เอง
pub fn detect(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("gif")
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// คัดลอก `src` ไปที่ `dir/<prefix>-<เวลา>.<ext>` แล้วลบไฟล์ `<prefix>-*` เก่าในโฟลเดอร์ คืนชื่อไฟล์ใหม่
pub fn import(src: &Path, dir: &Path, prefix: &str) -> Result<String> {
    let size = std::fs::metadata(src).map_err(|_| Error::msg("เปิดไฟล์รูปไม่ได้"))?.len();
    if size > MAX_BYTES {
        return Err(Error::msg(format!("รูปใหญ่เกินไป (สูงสุด {} MB)", MAX_BYTES / 1024 / 1024)));
    }
    let bytes = std::fs::read(src)?;
    let ext = detect(&bytes).ok_or_else(|| Error::msg("รองรับเฉพาะ PNG, APNG, JPG, WEBP และ GIF"))?;
    std::fs::create_dir_all(dir)?;
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let name = format!("{prefix}-{millis}.{ext}");
    std::fs::write(dir.join(&name), &bytes)?;
    remove_all(dir, prefix, Some(&name));
    Ok(name)
}

/// ลบไฟล์ `<prefix>-*` ทั้งหมดในโฟลเดอร์ (ยกเว้น `keep`)
pub fn remove_all(dir: &Path, prefix: &str, keep: Option<&str>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let start = format!("{prefix}-");
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(&start) && Some(name.as_str()) != keep && e.path().is_file() {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// ชื่อไฟล์ที่เก็บใน settings/instance.json ต้องเป็นชื่อเดี่ยว ๆ ที่เราสร้างเอง
pub fn valid_name(name: &str, prefix: &str) -> bool {
    name.starts_with(&format!("{prefix}-")) && !name.contains(['/', '\\', ':']) && !name.contains("..")
}

pub fn backgrounds_dir() -> PathBuf {
    crate::paths::root().join("backgrounds")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(detect(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"), Some("png"));
        // APNG = PNG ธรรมดาที่มี acTL
        assert_eq!(detect(b"\x89PNG\r\n\x1a\n\0\0\0\x08acTL"), Some("png"));
        assert_eq!(detect(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(detect(b"GIF89a..."), Some("gif"));
        assert_eq!(detect(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(detect(b"<svg xmlns="), None);
        assert_eq!(detect(b""), None);
    }

    #[test]
    fn names() {
        assert!(valid_name("bg-123.png", "bg"));
        assert!(!valid_name("../bg-1.png", "bg"));
        assert!(!valid_name("icon-1.png", "bg"));
        assert!(!valid_name("bg-..\\x", "bg"));
    }

    #[test]
    fn import_replaces_old() {
        let dir = std::env::temp_dir().join(format!("starmc-img-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("in.gif");
        std::fs::write(&src, b"GIF89a....").unwrap();
        let a = import(&src, &dir, "bg").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let b = import(&src, &dir, "bg").unwrap();
        assert_ne!(a, b);
        assert!(b.ends_with(".gif"));
        assert!(!dir.join(&a).exists() && dir.join(&b).exists());
        std::fs::write(&src, b"not an image").unwrap();
        assert!(import(&src, &dir, "bg").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
