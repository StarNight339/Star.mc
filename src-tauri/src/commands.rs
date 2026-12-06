//! คำสั่งที่ UI เรียกผ่าน invoke()
use crate::accounts::{self, PublicAccount};
use crate::auth;
use crate::error::{Error, Result};
use crate::instance::{self, Instance};
use crate::java::{self, JavaInfo};
use crate::launch::{self, Account, LaunchOptions};
use crate::mojang::{self, VersionEntry};
use crate::progress::Progress;
use crate::settings::{self, Settings};
use crate::loaders::{self, LoaderVersion};
use crate::modrinth::{self, Installed, Kind, SearchResult};
use crate::crash::{self, CrashInfo};
use crate::{cleanup, curseforge, images, install, modpack, paths, projects, server, worlds};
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
    /// กดยกเลิกการล็อกอินที่ค้างรอเบราว์เซอร์อยู่
    pub login_cancel: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    /// สั่งปิดเกมที่เปิดอยู่
    pub game_kill: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    /// กำลังล้างไฟล์ (ห้ามเปิดเกมระหว่างนี้)
    pub cleaning: AtomicBool,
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
            login_cancel: std::sync::Mutex::new(None),
            game_kill: std::sync::Mutex::new(None),
            cleaning: AtomicBool::new(false),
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
    /// ผู้เล่นกดบังคับปิดเอง
    killed: bool,
    /// มีค่าเมื่อเกมแครช
    crash: Option<CrashInfo>,
}

/// เก็บ log ท้าย ๆ ไว้วิเคราะห์ตอนเกมแครช
const LOG_TAIL: usize = 4000;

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

#[tauri::command]
pub async fn list_loader_versions(
    state: State<'_, AppState>,
    loader: String,
    mc: String,
) -> Result<Vec<LoaderVersion>> {
    loaders::list_versions(&state.http, &loader, &mc).await
}

// ---------- instances ----------

#[tauri::command]
pub async fn list_instances() -> Result<Vec<Instance>> {
    blocking(instance::list).await
}

#[tauri::command]
pub async fn create_instance(
    name: String,
    version: String,
    loader: String,
    loader_version: Option<String>,
) -> Result<Instance> {
    blocking(move || instance::create(&name, &version, &loader, loader_version)).await
}

#[tauri::command]
pub async fn update_instance(app: AppHandle, instance: Instance) -> Result<Instance> {
    let progress = Progress::new(app);
    blocking(move || {
        // ห้ามเปลี่ยน id/created จาก UI
        let old = instance::load(&instance.id)?;
        let mut inst = instance;
        inst.created = old.created;
        // รูปเปลี่ยนผ่าน set_instance_icon เท่านั้น
        inst.icon = old.icon;
        // UI ปิดการอัปเดตอัตโนมัติได้อย่างเดียว เปลี่ยน URL/ข้อมูล pack เองไม่ได้
        let keep_sync = inst.pack.as_ref().is_some_and(|p| p.url.is_some());
        inst.pack = old.pack.map(|mut p| {
            if !keep_sync {
                p.url = None;
            }
            p
        });
        inst.name = inst.name.trim().to_string();
        if inst.name.is_empty() {
            return Err(Error::msg("กรุณาตั้งชื่อ instance"));
        }
        if inst.java_path.as_deref().is_some_and(|p| p.trim().is_empty()) {
            inst.java_path = None;
        }
        if !["vanilla", "fabric", "quilt", "forge", "neoforge"].contains(&inst.loader.as_str()) {
            return Err(Error::msg(format!("ไม่รู้จัก mod loader: {}", inst.loader)));
        }
        if inst.loader == "vanilla" {
            inst.loader_version = None;
        } else if inst.loader_version.as_deref().is_none_or(|v| v.trim().is_empty()) {
            return Err(Error::msg("กรุณาเลือกเวอร์ชันของ mod loader"));
        }
        // เปลี่ยนเวอร์ชันเกม: โลกอาจอัปเกรดแล้วย้อนกลับไม่ได้ จึงสำรองไว้ก่อน
        if old.version != inst.version {
            worlds::backup_all(&inst.id, &progress)
                .map_err(|e| Error::msg(format!("สำรองโลกก่อนเปลี่ยนเวอร์ชันไม่สำเร็จ: {e}")))?;
        }
        instance::save(&inst)?;
        Ok(inst)
    })
    .await
}

#[tauri::command]
pub async fn duplicate_instance(state: State<'_, AppState>, id: String, name: String) -> Result<Instance> {
    if state.game_running.load(Ordering::SeqCst) {
        return Err(Error::msg("ปิดเกมก่อนทำสำเนา instance"));
    }
    blocking(move || instance::duplicate(&id, &name)).await
}

// ---------- modpack ----------

/// เปิดหน้าต่างเลือกไฟล์ .mrpack
#[tauri::command]
pub async fn pick_modpack_file(app: AppHandle) -> Result<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let picked = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("เลือก modpack")
            .add_filter("Modpack (.mrpack, CurseForge .zip)", &["mrpack", "zip"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))?;
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn import_modpack(
    app: AppHandle,
    state: State<'_, AppState>,
    source: String,
    sync: bool,
) -> Result<curseforge::CfInstall> {
    let progress = Progress::new(app);
    let path = std::path::Path::new(source.trim());
    // ไฟล์ .zip ในเครื่อง → modpack ของ CurseForge
    let result = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) && path.is_file() {
        let p = path.to_path_buf();
        let bytes = blocking(move || Ok(std::fs::read(p)?)).await?;
        if !curseforge::is_cf_zip(&bytes) {
            return Err(Error::msg("ไฟล์ .zip นี้ไม่ใช่ modpack ของ CurseForge (ไม่มี manifest.json)"));
        }
        curseforge::install_zip(&state.http, bytes, &progress).await?
    } else {
        curseforge::CfInstall {
            instance: modpack::create_instance(&state.http, &source, sync, &progress).await?,
            blocked: vec![],
        }
    };
    progress.report("done", 1, 1, true);
    Ok(result)
}

/// ตรวจและติดตั้งอัปเดต modpack ตอนนี้เลย (ปกติจะทำเองก่อนเล่น) คืน true ถ้ามีเวอร์ชันใหม่
#[tauri::command]
pub async fn sync_instance(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<bool> {
    if state.game_running.load(Ordering::SeqCst) {
        return Err(Error::msg("ปิดเกมก่อนอัปเดต modpack"));
    }
    let mut inst = blocking(move || instance::load(&id)).await?;
    let progress = Progress::new(app.clone());
    let log = |line: String| {
        let _ = app.emit("game-log", LogLine { line, error: false });
    };
    let changed = modpack::sync(&state.http, &mut inst, &progress, &log).await?;
    progress.report("done", 1, 1, true);
    Ok(changed)
}

#[tauri::command]
pub async fn delete_instance(state: State<'_, AppState>, id: String) -> Result<()> {
    if state.game_running.load(Ordering::SeqCst) {
        return Err(Error::msg("ปิดเกมก่อนลบ instance"));
    }
    blocking(move || instance::delete(&id)).await
}

/// `sub` = โฟลเดอร์ย่อยที่อนุญาต เช่น mods, logs, crash-reports
#[tauri::command]
pub async fn open_instance_folder(id: String, sub: Option<String>) -> Result<()> {
    let mut d = instance::dir(&id)?;
    if let Some(s) = sub {
        const ALLOWED: [&str; 7] = ["mods", "resourcepacks", "shaderpacks", "saves", "logs", "crash-reports", "screenshots"];
        if !ALLOWED.contains(&s.as_str()) {
            return Err(Error::msg(format!("ไม่รู้จักโฟลเดอร์ {s}")));
        }
        d = d.join(s);
    }
    tokio::fs::create_dir_all(&d).await?;
    tauri_plugin_opener::open_path(d, None::<&str>).map_err(|e| Error::msg(e.to_string()))
}

#[tauri::command]
pub async fn open_data_folder() -> Result<()> {
    tokio::fs::create_dir_all(paths::root()).await?;
    tauri_plugin_opener::open_path(paths::root(), None::<&str>).map_err(|e| Error::msg(e.to_string()))
}

#[tauri::command]
pub async fn list_export_entries(id: String) -> Result<Vec<modpack::ExportEntry>> {
    blocking(move || modpack::list_export_entries(&id)).await
}

/// เปิดหน้าต่างเลือกที่บันทึกไฟล์ .mrpack
#[tauri::command]
pub async fn pick_export_path(app: AppHandle, default_name: String) -> Result<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let name: String = default_name
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_.()".contains(c) { c } else { '_' })
        .collect();
    let picked = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("ส่งออก modpack")
            .set_file_name(format!("{}.mrpack", name.trim()))
            .add_filter("Modrinth modpack", &["mrpack"])
            .blocking_save_file()
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))?;
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| {
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mrpack")) {
                p
            } else {
                p.with_extension("mrpack")
            }
        })
        .map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn export_modpack(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    options: modpack::ExportOptions,
    path: String,
) -> Result<modpack::ExportResult> {
    let progress = Progress::new(app);
    let r = modpack::export(&state.http, &id, options, std::path::PathBuf::from(path), &progress).await?;
    progress.report("done", 1, 1, true);
    Ok(r)
}

// ---------- โลกและไฟล์สำรอง ----------

#[tauri::command]
pub async fn list_worlds(id: String) -> Result<Vec<worlds::World>> {
    blocking(move || worlds::list_worlds(&id)).await
}

#[tauri::command]
pub async fn list_backups(id: String) -> Result<Vec<worlds::Backup>> {
    blocking(move || worlds::list_backups(&id)).await
}

fn ensure_closed(state: &AppState, what: &str) -> Result<()> {
    if state.game_running.load(Ordering::SeqCst) {
        return Err(Error::msg(format!("ปิดเกมก่อน{what} (โลกที่เปิดอยู่อาจบันทึกไม่ครบ)")));
    }
    Ok(())
}

#[tauri::command]
pub async fn backup_world(app: AppHandle, state: State<'_, AppState>, id: String, world: String) -> Result<worlds::Backup> {
    ensure_closed(&state, "สำรองโลก")?;
    let progress = Progress::new(app);
    blocking(move || worlds::backup(&id, &world, false, &progress)).await
}

#[tauri::command]
pub async fn restore_backup(app: AppHandle, state: State<'_, AppState>, id: String, file: String) -> Result<()> {
    ensure_closed(&state, "กู้คืนโลก")?;
    let progress = Progress::new(app);
    blocking(move || worlds::restore(&id, &file, &progress)).await
}

#[tauri::command]
pub async fn delete_backup(id: String, file: String) -> Result<()> {
    blocking(move || worlds::delete_backup(&id, &file)).await
}

#[tauri::command]
pub async fn open_backups_folder(id: String) -> Result<()> {
    let d = worlds::backups_dir(&id)?;
    tokio::fs::create_dir_all(&d).await?;
    tauri_plugin_opener::open_path(d, None::<&str>).map_err(|e| Error::msg(e.to_string()))
}

// ---------- ล้างไฟล์ที่ไม่ใช้ ----------

#[tauri::command]
pub async fn scan_cleanup() -> Result<Vec<cleanup::Category>> {
    blocking(cleanup::scan).await
}

#[tauri::command]
pub async fn run_cleanup(state: State<'_, AppState>, categories: Vec<String>) -> Result<cleanup::CleanResult> {
    if state.cleaning.swap(true, Ordering::SeqCst) {
        return Err(Error::msg("กำลังล้างไฟล์อยู่แล้ว"));
    }
    let result = if state.game_running.load(Ordering::SeqCst) {
        Err(Error::msg("ปิดเกมก่อนล้างไฟล์"))
    } else {
        blocking(move || cleanup::clean(&categories)).await
    };
    state.cleaning.store(false, Ordering::SeqCst);
    result
}

// ---------- ตั้งค่า / ระบบ / Java ----------

#[tauri::command]
pub async fn get_settings() -> Result<Settings> {
    blocking(|| {
        let mut s = settings::load();
        s.background = s.background.filter(|n| images::valid_name(n, "bg"));
        Ok(s)
    })
    .await
}

#[tauri::command]
pub async fn save_settings(settings: Settings) -> Result<Settings> {
    blocking(move || {
        let mut s = settings;
        if s.java_path.as_deref().is_some_and(|p| p.trim().is_empty()) {
            s.java_path = None;
        }
        // พื้นหลังเปลี่ยนผ่าน set_background/clear_background เท่านั้น
        s.background = settings::load().background;
        s.background_dim = s.background_dim.min(90);
        s.background_blur = s.background_blur.min(20);
        s.appearance.sanitize();
        settings::save(&s)?;
        Ok(s)
    })
    .await
}

// ---------- รูป (พื้นหลัง / ไอคอน instance) ----------

/// เปิดหน้าต่างเลือกรูป
#[tauri::command]
pub async fn pick_image(app: AppHandle) -> Result<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let picked = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("เลือกรูป")
            .add_filter("รูปภาพ", &["png", "apng", "jpg", "jpeg", "webp", "gif"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))?;
    Ok(picked
        .and_then(|p| p.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned()))
}

#[tauri::command]
pub async fn set_background(path: String) -> Result<Settings> {
    blocking(move || {
        let name = images::import(std::path::Path::new(&path), &images::backgrounds_dir(), "bg")?;
        let mut s = settings::load();
        s.background = Some(name);
        settings::save(&s)?;
        Ok(s)
    })
    .await
}

#[tauri::command]
pub async fn clear_background() -> Result<Settings> {
    blocking(|| {
        images::remove_all(&images::backgrounds_dir(), "bg", None);
        let mut s = settings::load();
        s.background = None;
        settings::save(&s)?;
        Ok(s)
    })
    .await
}

#[tauri::command]
pub async fn set_instance_icon(id: String, path: String) -> Result<Instance> {
    blocking(move || {
        let mut inst = instance::load(&id)?;
        let name = images::import(std::path::Path::new(&path), &instance::dir(&id)?, "icon")?;
        inst.icon = Some(name);
        instance::save(&inst)?;
        Ok(inst)
    })
    .await
}

#[tauri::command]
pub async fn clear_instance_icon(id: String) -> Result<Instance> {
    blocking(move || {
        let mut inst = instance::load(&id)?;
        images::remove_all(&instance::dir(&id)?, "icon", None);
        inst.icon = None;
        instance::save(&inst)?;
        Ok(inst)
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

// ---------- บัญชี Microsoft ----------

#[tauri::command]
pub async fn list_accounts() -> Vec<PublicAccount> {
    accounts::list().await
}

#[tauri::command]
pub async fn login_microsoft(app: AppHandle, state: State<'_, AppState>) -> Result<PublicAccount> {
    let client_id = accounts::client_id()?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    if let Ok(mut c) = state.login_cancel.lock() {
        *c = Some(tx);
    }
    let status = |s: &str| {
        let _ = app.emit("login-status", s.to_string());
    };

    let flow = async {
        status("เปิดเบราว์เซอร์แล้ว — ล็อกอินบัญชี Microsoft ในหน้าเว็บ");
        let (code, verifier, redirect) = auth::authorize_interactive(&client_id, |url| {
            tauri_plugin_opener::open_url(url, None::<&str>).map_err(|e| Error::msg(format!("เปิดเบราว์เซอร์ไม่ได้: {e}")))
        })
        .await?;
        status("กำลังยืนยันกับ Microsoft");
        let (ms_access, ms_refresh) = auth::exchange_code(&state.http, &client_id, &code, &verifier, &redirect).await?;
        status("กำลังเข้าสู่ระบบ Xbox Live และ Minecraft");
        let session = auth::minecraft_session(&state.http, &ms_access, ms_refresh).await?;
        accounts::upsert(session).await
    };

    let result = tokio::select! {
        r = flow => r,
        _ = rx => Err(Error::msg("ยกเลิกการล็อกอินแล้ว")),
    };
    if let Ok(mut c) = state.login_cancel.lock() {
        c.take();
    }
    // ดึง launcher กลับมาด้านหน้าหลังล็อกอินในเบราว์เซอร์
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    result
}

#[tauri::command]
pub fn cancel_login(state: State<'_, AppState>) {
    if let Some(tx) = state.login_cancel.lock().ok().and_then(|mut c| c.take()) {
        let _ = tx.send(());
    }
}

#[tauri::command]
pub async fn remove_account(uuid: String) -> Result<()> {
    accounts::remove(&uuid).await
}

#[tauri::command]
pub async fn set_active_account(uuid: String) -> Result<()> {
    accounts::set_active(&uuid).await
}

// ---------- มอดจาก Modrinth ----------

fn ensure_not_running(state: &AppState) -> Result<()> {
    if state.game_running.load(Ordering::SeqCst) {
        return Err(Error::msg("ปิดเกมก่อนแก้ไขมอด (Windows ล็อกไฟล์ที่เกมเปิดอยู่)"));
    }
    Ok(())
}

async fn load_instance(id: String) -> Result<Instance> {
    blocking(move || instance::load(&id)).await
}

#[tauri::command]
pub async fn search_mods(
    state: State<'_, AppState>,
    id: String,
    kind: Kind,
    query: String,
    sort: String,
    side: Option<String>,
    offset: u32,
) -> Result<SearchResult> {
    let inst = load_instance(id).await?;
    modrinth::search(&state.http, &inst, kind, &query, &sort, side.as_deref().unwrap_or("all"), offset).await
}

#[tauri::command]
pub async fn list_mods(state: State<'_, AppState>, id: String, kind: Kind) -> Result<Vec<Installed>> {
    let inst = load_instance(id).await?;
    modrinth::list_installed(&state.http, &inst, kind).await
}

#[tauri::command]
pub async fn install_mod(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    kind: Kind,
    project_id: String,
    version_id: Option<String>,
) -> Result<Vec<String>> {
    ensure_not_running(&state)?;
    let inst = load_instance(id).await?;
    let progress = Progress::new(app);
    let names = modrinth::install(&state.http, &inst, kind, &project_id, version_id.as_deref(), &progress).await?;
    progress.report("done", 1, 1, true);
    Ok(names)
}

// ---------- หน้ารายละเอียดโปรเจกต์ / modpack ----------

fn check_source(source: &str) -> Result<()> {
    match source {
        "modrinth" | "curseforge" => Ok(()),
        _ => Err(Error::msg(format!("ไม่รู้จักแหล่ง {source}"))),
    }
}

#[tauri::command]
pub async fn project_detail(state: State<'_, AppState>, source: String, id: String) -> Result<projects::ProjectDetail> {
    check_source(&source)?;
    if source == "curseforge" {
        curseforge::project(&state.http, &id).await
    } else {
        projects::modrinth_project(&state.http, &id).await
    }
}

#[tauri::command]
pub async fn project_versions(state: State<'_, AppState>, source: String, id: String) -> Result<Vec<projects::VersionInfo>> {
    check_source(&source)?;
    if source == "curseforge" {
        curseforge::versions(&state.http, &id).await
    } else {
        projects::modrinth_versions(&state.http, &id).await
    }
}

/// README จาก GitHub (None = ไม่ใช่ repo บน GitHub หรือไม่มี README)
#[tauri::command]
pub async fn project_readme(state: State<'_, AppState>, source_url: String) -> Result<Option<projects::Readme>> {
    projects::github_readme(&state.http, &source_url).await
}

#[tauri::command]
pub async fn curseforge_available() -> bool {
    blocking(|| Ok(curseforge::available())).await.unwrap_or(false)
}

#[tauri::command]
pub async fn search_modpacks(
    state: State<'_, AppState>,
    source: String,
    query: String,
    sort: String,
    offset: u32,
) -> Result<SearchResult> {
    check_source(&source)?;
    if source == "curseforge" {
        curseforge::search_modpacks(&state.http, &query, &sort, offset).await
    } else {
        projects::modrinth_search_modpacks(&state.http, &query, &sort, offset).await
    }
}

/// ติดตั้ง modpack เป็น instance ใหม่ (version_id = None → เวอร์ชันล่าสุด)
#[tauri::command]
pub async fn install_modpack(
    app: AppHandle,
    state: State<'_, AppState>,
    source: String,
    project_id: String,
    version_id: Option<String>,
) -> Result<curseforge::CfInstall> {
    check_source(&source)?;
    let progress = Progress::new(app);
    let result = if source == "curseforge" {
        curseforge::install_modpack(&state.http, &project_id, version_id.as_deref(), &progress).await?
    } else {
        progress.report("modpack", 0, 0, true);
        let (url, _) = projects::modrinth_pack_url(&state.http, &project_id, version_id.as_deref()).await?;
        let pack = modpack::fetch(&state.http, &url).await?;
        curseforge::CfInstall {
            instance: modpack::create_from_pack(&state.http, &pack, None, &progress).await?,
            blocked: vec![],
        }
    };
    progress.report("done", 1, 1, true);
    Ok(result)
}

#[tauri::command]
pub async fn update_all_mods(app: AppHandle, state: State<'_, AppState>, id: String, kind: Kind) -> Result<usize> {
    ensure_not_running(&state)?;
    let inst = load_instance(id).await?;
    let progress = Progress::new(app);
    let n = modrinth::update_all(&state.http, &inst, kind, &progress).await?;
    progress.report("done", 1, 1, true);
    Ok(n)
}

#[tauri::command]
pub async fn update_mod(app: AppHandle, state: State<'_, AppState>, id: String, kind: Kind, file: String) -> Result<()> {
    ensure_not_running(&state)?;
    let inst = load_instance(id).await?;
    modrinth::update(&state.http, &inst, kind, &file, &Progress::new(app)).await
}

#[tauri::command]
pub async fn set_mod_enabled(
    state: State<'_, AppState>,
    id: String,
    kind: Kind,
    file: String,
    enabled: bool,
) -> Result<String> {
    ensure_not_running(&state)?;
    blocking(move || modrinth::set_enabled(&instance::load(&id)?, kind, &file, enabled)).await
}

#[tauri::command]
pub async fn remove_mod(state: State<'_, AppState>, id: String, kind: Kind, file: String) -> Result<()> {
    ensure_not_running(&state)?;
    blocking(move || modrinth::remove(&instance::load(&id)?, kind, &file)).await
}

// ---------- เซิร์ฟเวอร์ ----------

#[tauri::command]
pub async fn ping_server(address: String) -> Result<server::Status> {
    server::ping(&address).await
}

// ---------- เปิดเกม ----------

#[tauri::command]
pub fn stop_game(state: State<'_, AppState>) {
    if let Some(tx) = state.game_kill.lock().ok().and_then(|mut k| k.take()) {
        let _ = tx.send(());
    }
}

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
    offline: bool,
    join: Option<String>,
) -> Result<()> {
    if state.game_running.swap(true, Ordering::SeqCst) {
        return Err(Error::msg("เกมกำลังทำงานอยู่แล้ว"));
    }
    if state.cleaning.load(Ordering::SeqCst) {
        state.game_running.store(false, Ordering::SeqCst);
        return Err(Error::msg("กำลังล้างไฟล์ที่ไม่ใช้ กรุณารอสักครู่แล้วกดเล่นอีกครั้ง"));
    }
    let join = join.map(|j| j.trim().to_string()).filter(|j| !j.is_empty());
    let result = async {
        if let Some(j) = &join {
            server::parse_address(j)?;
        }
        let account = resolve_account(&state, offline, &username).await?;
        prepare_and_spawn(&app, &state, &id, account, join).await
    }
    .await;
    if result.is_err() {
        state.game_running.store(false, Ordering::SeqCst);
    }
    result
}

/// บัญชีที่ใช้เปิดเกม: บัญชี Microsoft ที่เลือกไว้ หรือชื่อออฟไลน์
/// (ออฟไลน์ได้เฉพาะเมื่อเคยล็อกอินบัญชีที่มีเกมบนเครื่องนี้แล้ว)
async fn resolve_account(state: &AppState, offline: bool, offline_name: &str) -> Result<Account> {
    if !offline {
        let acc = accounts::active(&state.http)
            .await?
            .ok_or_else(|| Error::msg("กรุณาล็อกอินด้วยบัญชี Microsoft ก่อนเล่น"))?;
        return Ok(Account {
            username: acc.name,
            uuid: acc.uuid,
            access_token: acc.mc_token,
            xuid: acc.xuid,
            user_type: "msa".into(),
        });
    }
    if !accounts::can_play_offline().await {
        return Err(Error::msg(
            "โหมดออฟไลน์ใช้ได้หลังจากล็อกอินบัญชี Microsoft ที่มี Minecraft: Java Edition อย่างน้อยหนึ่งครั้ง",
        ));
    }
    let name = offline_name.trim();
    if name.is_empty() || name.len() > 16 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(Error::msg("ชื่อผู้เล่นต้องเป็น a-z, 0-9 หรือ _ ไม่เกิน 16 ตัว"));
    }
    Ok(Account {
        username: name.to_string(),
        uuid: offline_uuid(name),
        access_token: "0".into(),
        xuid: "0".into(),
        user_type: "legacy".into(),
    })
}

async fn prepare_and_spawn(
    app: &AppHandle,
    state: &AppState,
    id: &str,
    account: Account,
    join: Option<String>,
) -> Result<()> {
    let mut inst = {
        let id = id.to_string();
        blocking(move || instance::load(&id)).await?
    };
    let cfg = settings::load();
    let progress = Progress::new(app.clone());
    let log = |line: String| {
        let _ = app.emit("game-log", LogLine { line, error: false });
    };

    // modpack ที่ตั้งให้อัปเดตอัตโนมัติ: sync ก่อน (อาจเปลี่ยนเวอร์ชันเกม/loader)
    modpack::sync(&state.http, &mut inst, &progress, &log).await?;

    progress.report("meta", 0, 0, true);
    let base = install::fetch_version_json(&state.http, &inst.version).await?;
    let v = &base;

    // Java: instance → ตั้งค่าหลัก → อัตโนมัติ (ต้องได้ก่อน เพราะ installer ของ Forge ใช้ด้วย)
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

    // mod loader แล้วค่อยดาวน์โหลดไฟล์ทั้งหมด
    let v = loaders::apply(
        &state.http,
        base,
        &inst.loader,
        inst.loader_version.as_deref(),
        &javaw,
        &progress,
        &log,
    )
    .await?;
    install::install_files(&state.http, &v, &progress).await?;

    let game_dir = instance::dir(&inst.id)?;
    tokio::fs::create_dir_all(&game_dir).await?;
    let mut extra = instance::split_args(&cfg.jvm_args);
    extra.extend(instance::split_args(&inst.jvm_args));
    let resolution = match (inst.width.or(cfg.width), inst.height.or(cfg.height)) {
        (Some(w), Some(h)) if w > 0 && h > 0 => Some((w, h)),
        _ => None,
    };
    let opts = LaunchOptions {
        account,
        ram_mb: inst.ram_mb.unwrap_or(cfg.ram_mb).clamp(512, 65536),
        game_dir: game_dir.clone(),
        resolution,
        extra_jvm_args: extra,
        join,
    };
    let args = launch::build_args(&v, &opts);

    progress.report("launching", 0, 0, true);
    let launched_at = std::time::SystemTime::now();
    let mut child = Command::new(&javaw)
        .args(&args)
        .current_dir(&game_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::msg(format!("เปิด Java ไม่สำเร็จ: {e}")))?;
    let started = std::time::Instant::now();

    inst.last_played = Some(instance::now());
    let _ = blocking(move || instance::save(&inst)).await;

    // log ท้าย ๆ ของรอบนี้ ไว้วิเคราะห์ถ้าเกมแครช
    let tail = Arc::new(std::sync::Mutex::new(std::collections::VecDeque::<String>::with_capacity(LOG_TAIL)));
    type Pipe = Box<dyn tokio::io::AsyncRead + Unpin + Send>;
    let pipes: [(Option<Pipe>, bool); 2] = [
        (child.stdout.take().map(|p| Box::new(p) as Pipe), false),
        (child.stderr.take().map(|p| Box::new(p) as Pipe), true),
    ];
    let mut readers = Vec::new();
    for (pipe, error) in pipes {
        let Some(pipe) = pipe else { continue };
        let app = app.clone();
        let tail = tail.clone();
        readers.push(tokio::spawn(async move {
            let mut lines = BufReader::new(pipe).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Ok(mut t) = tail.lock() {
                    if t.len() >= LOG_TAIL {
                        t.pop_front();
                    }
                    t.push_back(line.clone());
                }
                let _ = app.emit("game-log", LogLine { line, error });
            }
        }));
    }

    let window = app.get_webview_window("main");
    if cfg.minimize_on_launch
        && let Some(w) = &window
    {
        let _ = w.minimize();
    }

    let app = app.clone();
    let running = state.game_running.clone();
    let instance_id = id.to_string();
    let (kill_tx, kill_rx) = tokio::sync::oneshot::channel::<()>();
    if let Ok(mut k) = state.game_kill.lock() {
        *k = Some(kill_tx);
    }
    tokio::spawn(async move {
        let (code, killed) = tokio::select! {
            s = child.wait() => (s.ok().and_then(|s| s.code()), false),
            _ = kill_rx => {
                let _ = child.kill().await;
                (None, true)
            }
        };
        let uptime = started.elapsed();
        // อ่าน log ที่ค้างอยู่ใน pipe ให้หมดก่อนวิเคราะห์
        for r in readers {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), r).await;
        }
        let lines: Vec<String> = tail.lock().map(|t| t.iter().cloned().collect()).unwrap_or_default();
        let crash = if crash::is_crash(code, killed, &lines) {
            tokio::task::spawn_blocking(move || crash::diagnose(&game_dir, launched_at, &lines, code, uptime))
                .await
                .ok()
        } else {
            None
        };
        running.store(false, Ordering::SeqCst);
        if let Some(w) = window {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
        let _ = app.emit("game-exit", GameExit { code, instance_id, killed, crash });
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
