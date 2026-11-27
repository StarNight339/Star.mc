//! คำสั่งที่ UI เรียกผ่าน invoke()
use crate::error::{Error, Result};
use crate::launch::{self, Account, LaunchOptions};
use crate::mojang::{self, VersionEntry};
use crate::progress::Progress;
use crate::{install, java, paths};
use md5::{Digest, Md5};
use serde::Serialize;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

pub struct AppState {
    pub http: reqwest::Client,
    pub game_running: Arc<AtomicBool>,
}

impl AppState {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("StarMC-Launcher/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("สร้าง HTTP client ไม่สำเร็จ");
        Self {
            http,
            game_running: Arc::new(AtomicBool::new(false)),
        }
    }
}

#[derive(Serialize, Clone)]
struct LogLine {
    line: String,
    error: bool,
}

#[derive(Serialize, Clone)]
struct GameExit {
    code: Option<i32>,
}

#[derive(Serialize)]
pub struct VersionList {
    pub latest_release: String,
    pub versions: Vec<VersionEntry>,
}

#[tauri::command]
pub async fn list_versions(state: State<'_, AppState>, snapshots: bool) -> Result<VersionList> {
    let m = mojang::fetch_manifest(&state.http).await?;
    let versions = m
        .versions
        .into_iter()
        .filter(|v| v.kind == "release" || (snapshots && v.kind == "snapshot"))
        .collect();
    Ok(VersionList {
        latest_release: m.latest.release,
        versions,
    })
}

/// UUID แบบออฟไลน์ตามที่ Minecraft ใช้: md5("OfflinePlayer:<ชื่อ>") เวอร์ชัน 3
fn offline_uuid(name: &str) -> String {
    let mut b: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    b[6] = (b[6] & 0x0f) | 0x30;
    b[8] = (b[8] & 0x3f) | 0x80;
    hex::encode(b)
}

#[tauri::command]
pub async fn launch_game(
    app: AppHandle,
    state: State<'_, AppState>,
    version: String,
    username: String,
    ram_mb: u32,
) -> Result<()> {
    // ระหว่างที่ยังไม่มีระบบล็อกอิน Microsoft (milestone 4) อนุญาตชื่อออฟไลน์เฉพาะ debug build
    if !cfg!(debug_assertions) {
        return Err(Error::msg("กรุณาล็อกอินด้วยบัญชี Microsoft"));
    }
    let name = username.trim();
    if name.is_empty() || name.len() > 16 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(Error::msg("ชื่อผู้เล่นต้องเป็น a-z, 0-9 หรือ _ ไม่เกิน 16 ตัว"));
    }
    if state.game_running.swap(true, Ordering::SeqCst) {
        return Err(Error::msg("เกมกำลังทำงานอยู่แล้ว"));
    }

    let result = prepare_and_spawn(&app, &state, &version, name, ram_mb).await;
    if result.is_err() {
        state.game_running.store(false, Ordering::SeqCst);
    }
    result
}

async fn prepare_and_spawn(
    app: &AppHandle,
    state: &AppState,
    version: &str,
    name: &str,
    ram_mb: u32,
) -> Result<()> {
    let progress = Progress::new(app.clone());
    let v = install::install(&state.http, version, &progress).await?;
    let component = v
        .java_version
        .as_ref()
        .map(|j| j.component.clone())
        .unwrap_or_else(|| "jre-legacy".into());
    let javaw = java::ensure_runtime(&state.http, &component, &progress).await?;

    let game_dir = paths::instances().join("default");
    tokio::fs::create_dir_all(&game_dir).await?;
    let opts = LaunchOptions {
        account: Account {
            username: name.to_string(),
            uuid: offline_uuid(name),
            access_token: "0".into(),
            xuid: "0".into(),
            user_type: "legacy".into(),
        },
        ram_mb: ram_mb.clamp(512, 65536),
        game_dir: game_dir.clone(),
        resolution: None,
        extra_jvm_args: vec![],
    };
    let args = launch::build_args(&v, &opts);

    progress.report("launching", 0, 0, true);
    let mut child = Command::new(&javaw)
        .args(&args)
        .current_dir(&game_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::msg(format!("เปิด Java ไม่สำเร็จ: {e}")))?;

    for (pipe, error) in [
        (child.stdout.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), false),
        (child.stderr.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), true),
    ] {
        let Some(pipe) = pipe else { continue };
        let app = app.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(pipe).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app.emit("game-log", LogLine { line, error });
            }
        });
    }

    let app = app.clone();
    let running = state.game_running.clone();
    tokio::spawn(async move {
        let code = child.wait().await.ok().and_then(|s| s.code());
        running.store(false, Ordering::SeqCst);
        let _ = app.emit("game-exit", GameExit { code });
    });
    progress.report("running", 1, 1, true);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ทดสอบกับเซิร์ฟเวอร์จริง: `cargo test -- --ignored --nocapture`
    /// ติดตั้งเวอร์ชัน + Java แล้วตรวจว่าไฟล์ใน classpath มีครบ และ java รันได้
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn install_real_versions() {
        let state = AppState::new();
        let p = Progress::silent();
        let latest = mojang::fetch_manifest(&state.http).await.unwrap().latest.release;
        for id in [latest.as_str(), "1.21.1", "1.8.9"] {
            let t = std::time::Instant::now();
            let v = install::install(&state.http, id, &p).await.unwrap();
            let comp = v.java_version.as_ref().map(|j| j.component.clone()).unwrap_or("jre-legacy".into());
            let javaw = java::ensure_runtime(&state.http, &comp, &p).await.unwrap();
            let cp = launch::classpath(&v, &Default::default());
            for entry in cp.split(';') {
                assert!(std::path::Path::new(entry).exists(), "ไม่มีไฟล์ {entry}");
            }
            if comp != "jre-legacy" {
                assert!(javaw.with_file_name("jimage.dll").exists(), "ไม่มี jimage.dll");
            }
            let java = javaw.with_file_name("java.exe");
            let out = std::process::Command::new(java).arg("-version").output().unwrap();
            println!(
                "{id}: {} libs, java {comp}: {} ({:.1?})",
                cp.split(';').count(),
                String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or(""),
                t.elapsed()
            );
            if id == "1.8.9" {
                assert!(paths::natives(id).join("lwjgl64.dll").exists(), "natives 1.8.9 ไม่ถูกแตก");
            }
        }
    }

    #[test]
    fn offline_uuid_matches_java() {
        // UUID.nameUUIDFromBytes("OfflinePlayer:Notch") = b50ad385-829d-3141-a216-7e7d7539ba7f
        assert_eq!(super::offline_uuid("Notch"), "b50ad385829d3141a2167e7d7539ba7f");
    }
}
