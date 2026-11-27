//! คำสั่งที่ UI เรียกผ่าน invoke()
use crate::error::{Error, Result};
use crate::instance::{self, Instance};
use crate::java::{self, JavaInfo};
use crate::launch::{self, Account, LaunchOptions};
use crate::mojang::{self, VersionEntry};
use crate::progress::Progress;
use crate::settings::{self, Settings};
use crate::{install, paths};
use md5::{Digest, Md5};
use serde::Serialize;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, State};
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

/// งานที่อ่าน/เขียนดิสก์แบบ sync ให้ไปทำนอก async runtime
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| Error::msg(e.to_string()))?
}

#[derive(Serialize, Clone)]
struct LogLine {
    line: String,
    error: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct GameExit {
    code: Option<i32>,
    instance_id: String,
}

// ---------- เวอร์ชัน ----------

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

// ---------- instances ----------

#[tauri::command]
pub async fn list_instances() -> Result<Vec<Instance>> {
    blocking(instance::list).await
}

#[tauri::command]
pub async fn create_instance(name: String, version: String) -> Result<Instance> {
    blocking(move || instance::create(&name, &version)).await
}

#[tauri::command]
pub async fn update_instance(instance: Instance) -> Result<Instance> {
    blocking(move || {
        // ห้ามเปลี่ยน id/created จาก UI
        let old = instance::load(&instance.id)?;
        let mut inst = instance;
        inst.created = old.created;
        inst.name = inst.name.trim().to_string();
        if inst.name.is_empty() {
            return Err(Error::msg("กรุณาตั้งชื่อ instance"));
        }
        if inst.java_path.as_deref().is_some_and(|p| p.trim().is_empty()) {
            inst.java_path = None;
        }
        instance::save(&inst)?;
        Ok(inst)
    })
    .await
}

#[tauri::command]
pub async fn delete_instance(state: State<'_, AppState>, id: String) -> Result<()> {
    if state.game_running.load(Ordering::SeqCst) {
        return Err(Error::msg("ปิดเกมก่อนลบ instance"));
    }
    blocking(move || instance::delete(&id)).await
}

#[tauri::command]
pub async fn open_instance_folder(id: String) -> Result<()> {
    let d = instance::dir(&id)?;
    tokio::fs::create_dir_all(&d).await?;
    tauri_plugin_opener::open_path(d, None::<&str>).map_err(|e| Error::msg(e.to_string()))
}

#[tauri::command]
pub async fn open_data_folder() -> Result<()> {
    tokio::fs::create_dir_all(paths::root()).await?;
    tauri_plugin_opener::open_path(paths::root(), None::<&str>).map_err(|e| Error::msg(e.to_string()))
}

// ---------- ตั้งค่า / ระบบ / Java ----------

#[tauri::command]
pub async fn get_settings() -> Result<Settings> {
    blocking(|| Ok(settings::load())).await
}

#[tauri::command]
pub async fn save_settings(settings: Settings) -> Result<Settings> {
    blocking(move || {
        let mut s = settings;
        if s.java_path.as_deref().is_some_and(|p| p.trim().is_empty()) {
            s.java_path = None;
        }
        settings::save(&s)?;
        Ok(s)
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    pub total_ram_mb: u64,
    pub data_dir: String,
}

#[tauri::command]
pub fn system_info() -> SystemInfo {
    // sysinfo 0.40: System::new() คืน Result
    let total = sysinfo::System::new()
        .map(|mut sys| {
            sys.refresh_memory();
            sys.total_memory() / 1024 / 1024
        })
        .unwrap_or(8192);
    SystemInfo {
        total_ram_mb: total,
        data_dir: paths::root().to_string_lossy().into_owned(),
    }
}

#[tauri::command]
pub async fn detect_javas() -> Result<Vec<JavaInfo>> {
    blocking(|| Ok(java::detect())).await
}

#[tauri::command]
pub async fn check_java(path: String) -> Result<JavaInfo> {
    blocking(move || java::inspect(&path)).await
}

// ---------- เปิดเกม ----------

/// UUID แบบออฟไลน์ตามที่ Minecraft ใช้: md5("OfflinePlayer:<ชื่อ>") เวอร์ชัน 3
fn offline_uuid(name: &str) -> String {
    let mut b: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}").as_bytes()).into();
    b[6] = (b[6] & 0x0f) | 0x30;
    b[8] = (b[8] & 0x3f) | 0x80;
    hex::encode(b)
}

#[tauri::command]
pub async fn launch_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    username: String,
) -> Result<()> {
    // ระหว่างที่ยังไม่มีระบบล็อกอิน Microsoft (milestone 4) อนุญาตชื่อออฟไลน์เฉพาะ debug build
    if !cfg!(debug_assertions) {
        return Err(Error::msg("กรุณาล็อกอินด้วยบัญชี Microsoft"));
    }
    let name = username.trim();
    if name.is_empty()
        || name.len() > 16
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(Error::msg("ชื่อผู้เล่นต้องเป็น a-z, 0-9 หรือ _ ไม่เกิน 16 ตัว"));
    }
    if state.game_running.swap(true, Ordering::SeqCst) {
        return Err(Error::msg("เกมกำลังทำงานอยู่แล้ว"));
    }

    let result = prepare_and_spawn(&app, &state, &id, name).await;
    if result.is_err() {
        state.game_running.store(false, Ordering::SeqCst);
    }
    result
}

async fn prepare_and_spawn(app: &AppHandle, state: &AppState, id: &str, name: &str) -> Result<()> {
    let mut inst = {
        let id = id.to_string();
        blocking(move || instance::load(&id)).await?
    };
    let cfg = settings::load();
    let progress = Progress::new(app.clone());

    let v = install::install(&state.http, &inst.version, &progress).await?;

    // Java: instance → ตั้งค่าหลัก → อัตโนมัติ
    let required = v.java_version.as_ref().map(|j| j.major_version).unwrap_or(8);
    let javaw = match inst.java_path.clone().or(cfg.java_path.clone()) {
        Some(custom) => {
            let info = {
                let c = custom.clone();
                blocking(move || java::inspect(&c)).await?
            };
            if info.major < required {
                return Err(Error::msg(format!(
                    "Minecraft {} ต้องใช้ Java {required} ขึ้นไป แต่ Java ที่เลือกเป็น {} — เปลี่ยนเป็น \"อัตโนมัติ\" ในตั้งค่า",
                    inst.version, info.major
                )));
            }
            java::prefer_javaw(&custom)
        }
        None => {
            let component = v
                .java_version
                .as_ref()
                .map(|j| j.component.clone())
                .unwrap_or_else(|| "jre-legacy".into());
            java::ensure_runtime(&state.http, &component, &progress).await?
        }
    };

    let game_dir = instance::dir(&inst.id)?;
    tokio::fs::create_dir_all(&game_dir).await?;
    let mut extra = instance::split_args(&cfg.jvm_args);
    extra.extend(instance::split_args(&inst.jvm_args));
    let resolution = match (inst.width.or(cfg.width), inst.height.or(cfg.height)) {
        (Some(w), Some(h)) if w > 0 && h > 0 => Some((w, h)),
        _ => None,
    };
    let opts = LaunchOptions {
        account: Account {
            username: name.to_string(),
            uuid: offline_uuid(name),
            access_token: "0".into(),
            xuid: "0".into(),
            user_type: "legacy".into(),
        },
        ram_mb: inst.ram_mb.unwrap_or(cfg.ram_mb).clamp(512, 65536),
        game_dir: game_dir.clone(),
        resolution,
        extra_jvm_args: extra,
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

    inst.last_played = Some(instance::now());
    let _ = blocking(move || instance::save(&inst)).await;

    type Pipe = Box<dyn tokio::io::AsyncRead + Unpin + Send>;
    let pipes: [(Option<Pipe>, bool); 2] = [
        (child.stdout.take().map(|p| Box::new(p) as Pipe), false),
        (child.stderr.take().map(|p| Box::new(p) as Pipe), true),
    ];
    for (pipe, error) in pipes {
        let Some(pipe) = pipe else { continue };
        let app = app.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(pipe).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let _ = app.emit("game-log", LogLine { line, error });
            }
        });
    }

    let window = app.get_webview_window("main");
    if cfg.minimize_on_launch {
        if let Some(w) = &window {
            let _ = w.minimize();
        }
    }

    let app = app.clone();
    let running = state.game_running.clone();
    let instance_id = id.to_string();
    tokio::spawn(async move {
        let code = child.wait().await.ok().and_then(|s| s.code());
        running.store(false, Ordering::SeqCst);
        if let Some(w) = window {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
        let _ = app.emit("game-exit", GameExit { code, instance_id });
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
            let comp = v
                .java_version
                .as_ref()
                .map(|j| j.component.clone())
                .unwrap_or("jre-legacy".into());
            let javaw = java::ensure_runtime(&state.http, &comp, &p).await.unwrap();
            let cp = launch::classpath(&v, &Default::default());
            for entry in cp.split(';') {
                assert!(std::path::Path::new(entry).exists(), "ไม่มีไฟล์ {entry}");
            }
            if comp != "jre-legacy" {
                assert!(javaw.with_file_name("jimage.dll").exists(), "ไม่มี jimage.dll");
            }
            let info = java::inspect(&javaw.to_string_lossy()).unwrap();
            println!(
                "{id}: {} libs, java {comp}: {} (major {}) ({:.1?})",
                cp.split(';').count(),
                info.version,
                info.major,
                t.elapsed()
            );
            if id == "1.8.9" {
                assert!(paths::natives(id).join("lwjgl64.dll").exists(), "natives 1.8.9 ไม่ถูกแตก");
            }
        }
        println!("detected: {:?}", java::detect());
    }

    #[test]
    fn offline_uuid_matches_java() {
        // UUID.nameUUIDFromBytes("OfflinePlayer:Notch") = b50ad385-829d-3141-a216-7e7d7539ba7f
        assert_eq!(super::offline_uuid("Notch"), "b50ad385829d3141a2167e7d7539ba7f");
    }
}
