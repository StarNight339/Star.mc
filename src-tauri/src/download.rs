//! ตัวดาวน์โหลดไฟล์พร้อมกันหลายไฟล์ ตรวจ sha1 และลองใหม่เมื่อพลาด
use crate::error::{Error, Result};
use crate::progress::Progress;
use futures::{StreamExt, stream};
use sha1::{Digest, Sha1};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const CONCURRENCY: usize = 32;
const RETRIES: u32 = 3;

#[derive(Clone, Debug)]
pub struct Task {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    hex::encode(Sha1::digest(bytes))
}

/// ไฟล์ต้องดาวน์โหลดไหม: ไม่มีไฟล์ / ขนาดไม่ตรง / (ไม่รู้ขนาด) sha1 ไม่ตรง
pub fn needs_download(t: &Task) -> bool {
    let Ok(meta) = std::fs::metadata(&t.path) else {
        return true;
    };
    if let Some(size) = t.size {
        return meta.len() != size;
    }
    if let Some(expected) = &t.sha1 {
        return match std::fs::read(&t.path) {
            Ok(bytes) => !sha1_hex(&bytes).eq_ignore_ascii_case(expected),
            Err(_) => true,
        };
    }
    false
}

async fn fetch_once(client: &reqwest::Client, t: &Task) -> Result<()> {
    let bytes = client
        .get(&t.url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    if let Some(expected) = &t.sha1 {
        let got = sha1_hex(&bytes);
        if !got.eq_ignore_ascii_case(expected) {
            return Err(Error::msg(format!("sha1 ไม่ตรง: {}", t.url)));
        }
    }
    write_atomic(&t.path, &bytes).await
}

pub async fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    // ต่อท้ายชื่อเต็ม + ตัวนับ (ห้ามใช้ with_extension: jimage.dll กับ jimage.exe จะได้ชื่อชั่วคราวเดียวกัน)
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut tmp_name = path.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(format!(".{}.part", COUNTER.fetch_add(1, Ordering::Relaxed)));
    let tmp = path.with_file_name(tmp_name);
    tokio::fs::write(&tmp, bytes).await?;
    tokio::fs::rename(&tmp, path).await?;
    Ok(())
}

/// ดาวน์โหลดไฟล์เดียว (ข้ามถ้ามีอยู่แล้วและถูกต้อง)
pub async fn fetch(client: &reqwest::Client, t: &Task) -> Result<()> {
    if !needs_download(t) {
        return Ok(());
    }
    let mut attempt = 0;
    loop {
        match fetch_once(client, t).await {
            Ok(()) => return Ok(()),
            Err(e) if attempt + 1 >= RETRIES => return Err(e),
            Err(_) => {
                attempt += 1;
                tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
            }
        }
    }
}

/// ดาวน์โหลดหลายไฟล์พร้อมกัน และรายงานความคืบหน้าในชื่อขั้น `stage`
pub async fn fetch_all(
    client: &reqwest::Client,
    tasks: Vec<Task>,
    stage: &str,
    progress: &Progress,
) -> Result<()> {
    let pending: Vec<Task> = tokio::task::spawn_blocking(move || {
        tasks.into_iter().filter(needs_download).collect()
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))?;

    let total = pending.len() as u64;
    progress.report(stage, 0, total, true);
    if total == 0 {
        return Ok(());
    }

    let done = AtomicU64::new(0);
    let paths_to_check: Vec<Task> = pending.clone();
    // แต่ละงานถือ client และ task ของตัวเอง (future ต้องเป็น 'static + Send สำหรับ tauri command)
    let mut results = stream::iter(pending)
        .map(|t| {
            let client = client.clone();
            async move { fetch(&client, &t).await }
        })
        .buffer_unordered(CONCURRENCY);
    while let Some(r) = results.next().await {
        r?;
        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
        progress.report(stage, n, total, n == total);
    }
    // ตรวจซ้ำว่าทุกไฟล์มีอยู่จริงและขนาดถูกต้อง
    if let Some(bad) = paths_to_check.iter().find(|t| needs_download(t)) {
        return Err(Error::msg(format!("ไฟล์ไม่สมบูรณ์: {}", bad.path.display())));
    }
    Ok(())
}
