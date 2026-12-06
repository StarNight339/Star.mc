//! Modpack แบบ .mrpack (รูปแบบของ Modrinth)
//! ใช้ทั้ง import จากไฟล์/URL และ sync อัตโนมัติจาก URL (เช่น GitHub Releases) ก่อนเล่น
//!
//! ไฟล์ที่ pack ติดตั้งให้จะถูกจดไว้ใน `.starmc-pack.json` ในโฟลเดอร์ instance
//! ตอนอัปเดตจะลบเฉพาะไฟล์ที่ pack เคยติดตั้งเองแล้วหายไปจากเวอร์ชันใหม่ มอดที่ผู้เล่นใส่เองจะไม่ถูกแตะ
use crate::download::{self, Task};
use crate::error::{Error, Result};
use crate::instance::{self, Instance, PackSource};
use crate::progress::Progress;
use crate::{modrinth, worlds};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

const INDEX: &str = "modrinth.index.json";
const STATE_FILE: &str = ".starmc-pack.json";
/// กันไฟล์ใหญ่ผิดปกติ (pack ที่มี overrides เยอะ ๆ ก็ยังไม่ถึง)
const MAX_PACK_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Index {
    format_version: u32,
    game: String,
    version_id: String,
    name: String,
    #[serde(default)]
    files: Vec<PackFile>,
    dependencies: HashMap<String, String>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct PackFile {
    path: String,
    hashes: HashMap<String, String>,
    #[serde(default)]
    env: Option<Env>,
    downloads: Vec<String>,
}

#[derive(Deserialize, Debug)]
struct Env {
    #[serde(default)]
    client: String,
}

/// สิ่งที่ pack ติดตั้งไว้ใน instance ครั้งล่าสุด
#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
struct PackState {
    version_id: String,
    files: Vec<String>,
}

pub struct Pack {
    index: Index,
    bytes: Arc<Vec<u8>>,
    /// โฟลเดอร์ในไฟล์ zip ที่แตกทับลง instance (ตามลำดับ ตัวหลังทับตัวแรก)
    overrides: Vec<String>,
}

/// เวอร์ชันเกมและ mod loader ที่ pack ต้องการ: (minecraft, loader, loader_version)
#[derive(Debug, PartialEq)]
pub struct Target {
    pub mc: String,
    pub loader: String,
    pub loader_version: Option<String>,
}

impl Pack {
    pub fn parse(bytes: Vec<u8>) -> Result<Self> {
        let mut zip = zip::ZipArchive::new(Cursor::new(&bytes))
            .map_err(|_| Error::msg("ไฟล์นี้ไม่ใช่ modpack .mrpack"))?;
        let mut text = String::new();
        zip.by_name(INDEX)
            .map_err(|_| Error::msg("ไม่พบ modrinth.index.json — ไฟล์นี้ไม่ใช่ modpack ของ Modrinth"))?
            .read_to_string(&mut text)?;
        drop(zip);
        Self::from_index(serde_json::from_str::<Value>(&text)?, bytes, vec!["overrides/".into(), "client-overrides/".into()])
    }

    /// pack จาก index ที่สร้างเอง (เช่นแปลงจาก CurseForge) + ไฟล์ zip ที่มี overrides
    pub fn from_index(index: Value, bytes: Vec<u8>, overrides: Vec<String>) -> Result<Self> {
        let index: Index = serde_json::from_value(index)?;
        if index.game != "minecraft" {
            return Err(Error::msg(format!("modpack นี้เป็นของเกม {} ไม่ใช่ Minecraft", index.game)));
        }
        if index.format_version != 1 {
            return Err(Error::msg(format!("ไม่รองรับ .mrpack รุ่น {}", index.format_version)));
        }
        Ok(Self { index, bytes: Arc::new(bytes), overrides })
    }

    pub fn name(&self) -> &str {
        &self.index.name
    }

    pub fn version_id(&self) -> &str {
        &self.index.version_id
    }

    pub fn target(&self) -> Result<Target> {
        let deps = &self.index.dependencies;
        let mc = deps
            .get("minecraft")
            .ok_or_else(|| Error::msg("modpack ไม่ได้ระบุเวอร์ชัน Minecraft"))?
            .clone();
        let found = [
            ("fabric-loader", "fabric"),
            ("quilt-loader", "quilt"),
            ("forge", "forge"),
            ("neoforge", "neoforge"),
        ]
        .into_iter()
        .find_map(|(key, loader)| deps.get(key).map(|v| (loader, v.clone())));
        Ok(match found {
            Some((loader, v)) => Target { mc, loader: loader.into(), loader_version: Some(v) },
            None => Target { mc, loader: "vanilla".into(), loader_version: None },
        })
    }
}

/// path ใน pack ต้องเป็น path สัมพัทธ์ที่อยู่ในโฟลเดอร์ instance เท่านั้น (กัน ../ และ C:\)
pub(crate) fn safe_rel(p: &str) -> Result<PathBuf> {
    let path = Path::new(p);
    let ok = !p.is_empty()
        && !p.contains(':')
        && path.components().all(|c| matches!(c, Component::Normal(_)));
    if ok { Ok(path.to_path_buf()) } else { Err(Error::msg(format!("path ใน modpack ไม่ปลอดภัย: {p}"))) }
}

fn is_url(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

/// อ่าน .mrpack จาก URL หรือไฟล์ในเครื่อง
pub async fn fetch(http: &reqwest::Client, source: &str) -> Result<Pack> {
    let bytes = if is_url(source) {
        let res = http.get(source).send().await?.error_for_status()?;
        if res.content_length().is_some_and(|n| n > MAX_PACK_BYTES) {
            return Err(Error::msg("ไฟล์ modpack ใหญ่เกินไป"));
        }
        res.bytes().await?.to_vec()
    } else {
        let meta = tokio::fs::metadata(source)
            .await
            .map_err(|_| Error::msg(format!("ไม่พบไฟล์ {source}")))?;
        if meta.len() > MAX_PACK_BYTES {
            return Err(Error::msg("ไฟล์ modpack ใหญ่เกินไป"));
        }
        tokio::fs::read(source).await?
    };
    tokio::task::spawn_blocking(move || Pack::parse(bytes))
        .await
        .map_err(|e| Error::msg(e.to_string()))?
}

fn load_state(dir: &Path) -> Option<PackState> {
    serde_json::from_slice(&std::fs::read(dir.join(STATE_FILE)).ok()?).ok()
}

/// path (คั่นด้วย /) ของไฟล์ที่ modpack ติดตั้งไว้ใน instance นี้
pub fn managed_files(dir: &Path) -> HashSet<String> {
    load_state(dir).map(|s| s.files.into_iter().collect()).unwrap_or_default()
}

/// แตก overrides/ แล้วตามด้วย client-overrides/ (ตัวหลังทับตัวแรก)
fn extract_overrides(bytes: &[u8], prefixes: &[String], dir: &Path) -> Result<usize> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut count = 0;
    for prefix in prefixes {
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let name = entry.name().map(|n| n.to_string()).unwrap_or_default();
            let Some(rel) = name.strip_prefix(prefix.as_str()).map(str::to_string) else {
                continue;
            };
            if entry.is_dir() || rel.is_empty() {
                continue;
            }
            let target = dir.join(safe_rel(&rel)?);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut out)?;
            std::fs::write(target, out)?;
            count += 1;
        }
    }
    Ok(count)
}

/// ติดตั้ง/อัปเดตไฟล์ของ pack ลงโฟลเดอร์ instance
async fn install(http: &reqwest::Client, dir: &Path, pack: &Pack, progress: &Progress) -> Result<()> {
    let prev = load_state(dir);
    let mut tasks = Vec::new();
    let mut managed = Vec::new();
    for f in &pack.index.files {
        if f.env.as_ref().is_some_and(|e| e.client == "unsupported") {
            continue;
        }
        let rel = safe_rel(&f.path)?;
        let url = f
            .downloads
            .iter()
            .find(|u| u.starts_with("https://"))
            .ok_or_else(|| Error::msg(format!("ไม่มีลิงก์ดาวน์โหลด https สำหรับ {}", f.path)))?;
        let sha1 = f
            .hashes
            .get("sha1")
            .ok_or_else(|| Error::msg(format!("modpack ไม่มี sha1 ของ {}", f.path)))?;
        tasks.push(Task {
            url: url.clone(),
            path: dir.join(&rel),
            sha1: Some(sha1.clone()),
            // ไม่ใส่ขนาด: ให้ตรวจ sha1 ทุกครั้ง ไฟล์ที่อัปเดตแต่ขนาดเท่าเดิมจะได้ถูกโหลดใหม่
            size: None,
        });
        managed.push(f.path.replace('\\', "/"));
    }
    download::fetch_all(http, tasks, "modpack", progress).await?;

    // ลบไฟล์ที่ pack เวอร์ชันก่อนติดตั้งไว้แต่เวอร์ชันนี้ไม่มีแล้ว
    let keep: HashSet<&str> = managed.iter().map(String::as_str).collect();
    if let Some(prev) = &prev {
        for old in prev.files.iter().filter(|p| !keep.contains(p.as_str())) {
            if let Ok(rel) = safe_rel(old) {
                let _ = std::fs::remove_file(dir.join(rel));
            }
        }
    }

    // overrides (config ฯลฯ) ใส่เฉพาะตอนติดตั้งครั้งแรกหรือเมื่อ pack เปลี่ยนเวอร์ชัน
    // จะได้ไม่ทับการตั้งค่าที่ผู้เล่นแก้เองทุกครั้งที่เปิดเกม
    if prev.as_ref().is_none_or(|p| p.version_id != pack.index.version_id) {
        progress.report("modpack", 0, 0, true);
        let bytes = pack.bytes.clone();
        let prefixes = pack.overrides.clone();
        let d = dir.to_path_buf();
        tokio::task::spawn_blocking(move || extract_overrides(&bytes, &prefixes, &d))
            .await
            .map_err(|e| Error::msg(e.to_string()))??;
    }

    let state = PackState { version_id: pack.index.version_id.clone(), files: managed };
    tokio::fs::write(dir.join(STATE_FILE), serde_json::to_vec_pretty(&state)?).await?;
    Ok(())
}

/// สร้าง instance ใหม่จาก modpack — `sync` = จำ URL ไว้อัปเดตอัตโนมัติก่อนเล่น
pub async fn create_instance(
    http: &reqwest::Client,
    source: &str,
    sync: bool,
    progress: &Progress,
) -> Result<Instance> {
    let source = source.trim();
    if sync && !is_url(source) {
        return Err(Error::msg("อัปเดตอัตโนมัติได้เฉพาะ modpack ที่มาจาก URL"));
    }
    progress.report("modpack", 0, 0, true);
    let pack = fetch(http, source).await?;
    create_from_pack(http, &pack, sync.then(|| source.to_string()), progress).await
}

/// สร้าง instance จาก pack ที่อ่านแล้ว (ถ้าติดตั้งไม่สำเร็จจะลบ instance ทิ้ง)
pub async fn create_from_pack(
    http: &reqwest::Client,
    pack: &Pack,
    sync_url: Option<String>,
    progress: &Progress,
) -> Result<Instance> {
    let t = pack.target()?;
    let mut inst = {
        let name = pack.name().to_string();
        tokio::task::spawn_blocking(move || instance::create(&name, &t.mc, &t.loader, t.loader_version))
            .await
            .map_err(|e| Error::msg(e.to_string()))??
    };
    inst.pack = Some(PackSource {
        url: sync_url,
        name: pack.name().to_string(),
        version_id: pack.version_id().to_string(),
    });

    let dir = instance::dir(&inst.id)?;
    if let Err(e) = install(http, &dir, pack, progress).await {
        let _ = instance::delete(&inst.id);
        return Err(e);
    }
    instance::save(&inst)?;
    Ok(inst)
}

/// อัปเดต instance ให้ตรงกับ modpack ที่ URL ล่าสุด
/// ต่อเน็ตไม่ได้แต่เคยติดตั้งแล้ว → ข้ามไปเล่นด้วยไฟล์เดิม (คืน Ok(false))
pub async fn sync(
    http: &reqwest::Client,
    inst: &mut Instance,
    progress: &Progress,
    log: &(dyn Fn(String) + Sync),
) -> Result<bool> {
    let Some(url) = inst.pack.as_ref().and_then(|p| p.url.clone()) else {
        return Ok(false);
    };
    let dir = instance::dir(&inst.id)?;
    progress.report("modpack", 0, 0, true);
    let pack = match fetch(http, &url).await {
        Ok(p) => p,
        Err(e) if load_state(&dir).is_some() => {
            log(format!("[Star.mc] ตรวจอัปเดต modpack ไม่สำเร็จ ใช้ไฟล์เดิม: {e}"));
            return Ok(false);
        }
        Err(e) => return Err(e),
    };
    let t = pack.target()?;
    let changed = inst.pack.as_ref().is_none_or(|p| p.version_id != pack.version_id());
    if changed {
        log(format!("[Star.mc] อัปเดต modpack {} → {}", pack.name(), pack.version_id()));
        // pack เวอร์ชันใหม่อาจเปลี่ยนเวอร์ชันเกมหรือมอด: สำรองโลกไว้ก่อน
        if load_state(&dir).is_some() {
            let (id, p) = (inst.id.clone(), progress.clone());
            let n = tokio::task::spawn_blocking(move || worlds::backup_all(&id, &p))
                .await
                .map_err(|e| Error::msg(e.to_string()))?
                .map_err(|e| Error::msg(format!("สำรองโลกก่อนอัปเดต modpack ไม่สำเร็จ: {e}")))?;
            if n > 0 {
                log(format!("[Star.mc] สำรองโลก {n} โลกไว้ก่อนอัปเดตแล้ว"));
            }
        }
    }
    install(http, &dir, &pack, progress).await?;

    inst.version = t.mc;
    inst.loader = t.loader;
    inst.loader_version = t.loader_version;
    inst.pack = Some(PackSource {
        url: Some(url),
        name: pack.name().to_string(),
        version_id: pack.version_id().to_string(),
    });
    instance::save(inst)?;
    Ok(changed)
}

// ---------- ส่งออกเป็น .mrpack ----------

/// โฟลเดอร์ที่ระบุไฟล์บน Modrinth ได้ (ไฟล์ที่หาไม่เจอจะใส่ใน overrides แทน)
const CONTENT_DIRS: [&str; 3] = ["mods", "resourcepacks", "shaderpacks"];
/// ไม่ให้เลือกส่งออก: ข้อมูลของ launcher, log และไฟล์ชั่วคราวของเกม
const NEVER_EXPORT: [&str; 11] = [
    "instance.json",
    STATE_FILE,
    "logs",
    "crash-reports",
    "natives",
    ".fabric",
    ".mixin.out",
    "usercache.json",
    "usernamecache.json",
    "command_history.txt",
    ".cache",
];
/// เลือกไว้ให้ตั้งแต่แรก: การตั้งค่าของมอดและสคริปต์ที่ pack ส่วนใหญ่ต้องมี
const DEFAULT_EXPORT: [&str; 5] = ["config", "defaultconfigs", "kubejs", "scripts", "global_packs"];

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub summary: Option<String>,
    /// ไฟล์/โฟลเดอร์ระดับบนของ instance ที่จะใส่ใน overrides/ (จาก list_export_entries)
    #[serde(default)]
    pub include: Vec<String>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExportEntry {
    pub name: String,
    pub dir: bool,
    pub size: u64,
    /// ค่าเริ่มต้นของช่องเลือก
    pub default: bool,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    /// ไฟล์ที่ผู้เล่นจะดาวน์โหลดจาก Modrinth
    pub modrinth_files: usize,
    /// ไฟล์ที่ฝังอยู่ใน .mrpack
    pub override_files: usize,
}

fn exportable(name: &str) -> bool {
    !NEVER_EXPORT.contains(&name)
        && !CONTENT_DIRS.contains(&name)
        && !name.starts_with("icon-")
        && !name.starts_with("hs_err_pid")
        && !name.ends_with(".part")
}

/// ไฟล์/โฟลเดอร์ระดับบนที่เลือกใส่ใน overrides ได้
pub fn list_export_entries(id: &str) -> Result<Vec<ExportEntry>> {
    let dir = instance::dir(id)?;
    let mut out: Vec<ExportEntry> = std::fs::read_dir(&dir)?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_string();
            let meta = e.path().symlink_metadata().ok()?;
            if !exportable(&name) || !(meta.is_dir() || meta.is_file()) {
                return None;
            }
            let size = if meta.is_dir() {
                worlds::walk_files(&e.path()).iter().map(|(_, s)| s).sum()
            } else {
                meta.len()
            };
            Some(ExportEntry { default: DEFAULT_EXPORT.contains(&name.as_str()), dir: meta.is_dir(), size, name })
        })
        .collect();
    out.sort_by(|a, b| b.dir.cmp(&a.dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

/// ค่า client_side/server_side ของ Modrinth → env ของ .mrpack
fn env_side(s: &str) -> &'static str {
    match s {
        "optional" => "optional",
        "unsupported" => "unsupported",
        _ => "required",
    }
}

fn loader_key(loader: &str) -> Option<&'static str> {
    match loader {
        "fabric" => Some("fabric-loader"),
        "quilt" => Some("quilt-loader"),
        "forge" => Some("forge"),
        "neoforge" => Some("neoforge"),
        _ => None,
    }
}

/// สร้าง modrinth.index.json จากไฟล์ที่ระบุได้บน Modrinth
/// คืน (index, path ของไฟล์ที่อยู่ใน index)
fn build_index(
    inst: &Instance,
    opts: &ExportOptions,
    files: &[(String, String)],
    versions: &Value,
    projects: &HashMap<String, Value>,
) -> (Value, HashSet<String>) {
    let mut entries = Vec::new();
    let mut listed = HashSet::new();
    for (rel, sha1) in files {
        let Some(v) = versions.get(sha1) else { continue };
        let Some(f) = v["files"]
            .as_array()
            .and_then(|fs| fs.iter().find(|f| f["hashes"]["sha1"].as_str() == Some(sha1.as_str())))
        else {
            continue;
        };
        let (Some(url), Some(sha512), Some(size)) =
            (f["url"].as_str().filter(|u| u.starts_with("https://")), f["hashes"]["sha512"].as_str(), f["size"].as_u64())
        else {
            continue;
        };
        let mut entry = json!({
            "path": rel,
            "hashes": {"sha1": sha1, "sha512": sha512},
            "downloads": [url],
            "fileSize": size,
        });
        if let Some(p) = v["project_id"].as_str().and_then(|id| projects.get(id)) {
            entry["env"] = json!({
                "client": env_side(&modrinth::side(&p["client_side"])),
                "server": env_side(&modrinth::side(&p["server_side"])),
            });
        }
        entries.push(entry);
        listed.insert(rel.clone());
    }
    let mut deps = serde_json::Map::new();
    deps.insert("minecraft".into(), json!(inst.version));
    if let (Some(key), Some(lv)) = (loader_key(&inst.loader), &inst.loader_version) {
        deps.insert(key.into(), json!(lv));
    }
    let mut index = json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": opts.version.trim(),
        "name": opts.name.trim(),
        "files": entries,
        "dependencies": deps,
    });
    if let Some(s) = opts.summary.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        index["summary"] = json!(s);
    }
    (index, listed)
}

/// ส่งออก instance เป็น .mrpack ไปที่ `dest`
pub async fn export(
    http: &reqwest::Client,
    id: &str,
    opts: ExportOptions,
    dest: PathBuf,
    progress: &Progress,
) -> Result<ExportResult> {
    if opts.name.trim().is_empty() {
        return Err(Error::msg("กรุณาตั้งชื่อ Modpack"));
    }
    if opts.version.trim().is_empty() {
        return Err(Error::msg("กรุณาระบุเวอร์ชันของ Modpack"));
    }
    let inst = instance::load(id)?;
    let dir = instance::dir(id)?;
    let allowed: HashSet<String> = list_export_entries(id)?.into_iter().map(|e| e.name).collect();
    if let Some(bad) = opts.include.iter().find(|n| !allowed.contains(*n)) {
        return Err(Error::msg(format!("ส่งออก {bad} ไม่ได้")));
    }
    progress.report("export", 0, 0, true);

    // ไฟล์ใน mods/resourcepacks/shaderpacks (ข้ามที่ปิดไว้): (path สัมพัทธ์, sha1) เฉพาะไฟล์ระดับบน
    let (content, nested) = {
        let dir = dir.clone();
        tokio::task::spawn_blocking(move || {
            let mut top = Vec::new();
            let mut nested = Vec::new();
            for d in CONTENT_DIRS {
                let base = dir.join(d);
                for (path, _) in worlds::walk_files(&base) {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if name.ends_with(".disabled") || name.ends_with(".part") {
                        continue;
                    }
                    let Ok(rel) = path.strip_prefix(&dir) else { continue };
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    if path.parent() == Some(base.as_path()) {
                        let bytes = std::fs::read(&path)?;
                        top.push((rel, download::sha1_hex(&bytes)));
                    } else {
                        nested.push(rel); // เช่น shader ที่แตกเป็นโฟลเดอร์
                    }
                }
            }
            Ok::<_, Error>((top, nested))
        })
        .await
        .map_err(|e| Error::msg(e.to_string()))??
    };

    let (versions, projects) = if content.is_empty() {
        (json!({}), HashMap::new())
    } else {
        let hashes: Vec<&str> = content.iter().map(|(_, h)| h.as_str()).collect();
        let versions = modrinth::post_json(
            http,
            &format!("{}/version_files", modrinth::API),
            json!({"hashes": hashes, "algorithm": "sha1"}),
        )
        .await
        .map_err(|e| Error::msg(format!("ตรวจไฟล์กับ Modrinth ไม่สำเร็จ (ต้องเชื่อมต่ออินเทอร์เน็ต): {e}")))?;
        let ids: Vec<String> = versions
            .as_object()
            .map(|m| m.values().filter_map(|v| v["project_id"].as_str().map(String::from)).collect::<HashSet<_>>())
            .unwrap_or_default()
            .into_iter()
            .collect();
        let projects = if ids.is_empty() {
            HashMap::new()
        } else {
            modrinth::fetch_projects(http, &ids)
                .await
                .unwrap_or_default()
                .into_iter()
                .filter_map(|p| Some((p["id"].as_str()?.to_string(), p)))
                .collect()
        };
        (versions, projects)
    };
    let (index, listed) = build_index(&inst, &opts, &content, &versions, &projects);

    // overrides: ไฟล์ที่หาบน Modrinth ไม่เจอ + ไฟล์/โฟลเดอร์ที่เลือก
    let mut overrides: Vec<String> = content.iter().map(|(r, _)| r.clone()).filter(|r| !listed.contains(r)).collect();
    overrides.extend(nested);
    for name in &opts.include {
        let p = dir.join(name);
        if p.is_dir() {
            for (path, _) in worlds::walk_files(&p) {
                if let Ok(rel) = path.strip_prefix(&dir) {
                    overrides.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        } else if p.is_file() {
            overrides.push(name.clone());
        }
    }
    overrides.sort();
    overrides.dedup();

    let modrinth_files = listed.len();
    let override_files = overrides.len();
    let p = progress.clone();
    let dest_out = dest.clone();
    tokio::task::spawn_blocking(move || write_mrpack(&dir, &index, &overrides, &dest_out, &p))
        .await
        .map_err(|e| Error::msg(e.to_string()))??;
    Ok(ExportResult { path: dest.to_string_lossy().into_owned(), modrinth_files, override_files })
}

fn write_mrpack(dir: &Path, index: &Value, overrides: &[String], dest: &Path, progress: &Progress) -> Result<()> {
    use std::io::Write;
    let mut tmp_name = dest.file_name().unwrap_or_default().to_os_string();
    tmp_name.push(".part");
    let tmp = dest.with_file_name(tmp_name);
    let write = || -> Result<()> {
        let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&tmp)?));
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(INDEX, opts)?;
        zip.write_all(&serde_json::to_vec_pretty(index)?)?;
        let total = overrides.len() as u64;
        for (i, rel) in overrides.iter().enumerate() {
            let path = dir.join(safe_rel(rel)?);
            let large = path.metadata().map(|m| m.len() >= u32::MAX as u64).unwrap_or(false);
            zip.start_file(format!("overrides/{rel}"), opts.large_file(large))?;
            std::io::copy(&mut std::fs::File::open(&path)?, &mut zip)?;
            progress.report("export", i as u64 + 1, total, false);
        }
        zip.finish()?.flush()?;
        Ok(())
    };
    if let Err(e) = write() {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn std_prefixes() -> Vec<String> {
        vec!["overrides/".into(), "client-overrides/".into()]
    }
    use std::io::Write;

    fn make_pack(index: &str, extra: &[(&str, &str)]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file(INDEX, opts).unwrap();
            zip.write_all(index.as_bytes()).unwrap();
            for (name, body) in extra {
                zip.start_file(*name, opts).unwrap();
                zip.write_all(body.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
        }
        buf.into_inner()
    }

    const FABRIC_INDEX: &str = r#"{"formatVersion":1,"game":"minecraft","versionId":"1.2.0","name":"Test Pack",
        "files":[],"dependencies":{"minecraft":"1.21.1","fabric-loader":"0.16.5"}}"#;

    #[test]
    fn parses_target() {
        let pack = Pack::parse(make_pack(FABRIC_INDEX, &[])).unwrap();
        assert_eq!(pack.name(), "Test Pack");
        assert_eq!(
            pack.target().unwrap(),
            Target { mc: "1.21.1".into(), loader: "fabric".into(), loader_version: Some("0.16.5".into()) }
        );
        let vanilla = r#"{"formatVersion":1,"game":"minecraft","versionId":"1","name":"V","dependencies":{"minecraft":"1.20.1"}}"#;
        assert_eq!(Pack::parse(make_pack(vanilla, &[])).unwrap().target().unwrap().loader, "vanilla");
    }

    #[test]
    fn rejects_non_pack() {
        assert!(Pack::parse(b"not a zip".to_vec()).is_err());
        let wrong_game = r#"{"formatVersion":1,"game":"other","versionId":"1","name":"X","dependencies":{}}"#;
        assert!(Pack::parse(make_pack(wrong_game, &[])).is_err());
    }

    #[test]
    fn unsafe_paths() {
        assert!(safe_rel("mods/sodium.jar").is_ok());
        assert!(safe_rel("config/a/b.toml").is_ok());
        assert!(safe_rel("../evil.jar").is_err());
        assert!(safe_rel("mods/../../evil.jar").is_err());
        assert!(safe_rel("/etc/passwd").is_err());
        assert!(safe_rel("C:/Windows/evil.dll").is_err());
        assert!(safe_rel("mods/a.jar:stream").is_err());
        assert!(safe_rel("").is_err());
    }

    #[test]
    fn overrides_client_wins() {
        let bytes = make_pack(
            FABRIC_INDEX,
            &[
                ("overrides/config/a.txt", "common"),
                ("overrides/options.txt", "opts"),
                ("client-overrides/config/a.txt", "client"),
                ("server-overrides/config/a.txt", "server"),
            ],
        );
        let dir = std::env::temp_dir().join(format!("starmc-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(extract_overrides(&bytes, &std_prefixes(), &dir).unwrap(), 3);
        assert_eq!(std::fs::read_to_string(dir.join("config/a.txt")).unwrap(), "client");
        assert_eq!(std::fs::read_to_string(dir.join("options.txt")).unwrap(), "opts");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// ทดสอบกับ pack จริงบน Modrinth: `cargo test real_modpack -- --ignored --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn real_modpack() {
        let http = reqwest::Client::builder().user_agent("StarMC-Launcher/test").build().unwrap();
        let versions: serde_json::Value = http
            .get("https://api.modrinth.com/v2/project/fabulously-optimized/version")
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let url = versions[0]["files"][0]["url"].as_str().unwrap();
        println!("pack: {url}");
        let pack = fetch(&http, url).await.unwrap();
        println!("{} {} → {:?}", pack.name(), pack.version_id(), pack.target().unwrap());

        let dir = std::env::temp_dir().join(format!("starmc-real-pack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        install(&http, &dir, &pack, &Progress::silent()).await.unwrap();
        let state = load_state(&dir).unwrap();
        assert!(!state.files.is_empty());
        assert!(state.files.iter().all(|f| dir.join(f).is_file()));
        println!("ติดตั้ง {} ไฟล์", state.files.len());

        // ติดตั้งซ้ำ: ไม่ต้องโหลดใหม่ และไฟล์ที่ผู้เล่นใส่เองต้องไม่หาย
        std::fs::write(dir.join("mods/my-own-mod.jar"), b"x").unwrap();
        install(&http, &dir, &pack, &Progress::silent()).await.unwrap();
        assert!(dir.join("mods/my-own-mod.jar").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn export_index_uses_modrinth_files() {
        let inst: Instance = serde_json::from_value(json!({"id":"t","name":"t","version":"1.21.1","loader":"fabric","loaderVersion":"0.16.9"})).unwrap();
        let opts = ExportOptions { name: " My Pack ".into(), version: "1.0.0".into(), summary: Some("".into()), include: vec![] };
        let files = vec![("mods/sodium.jar".to_string(), "aaa".to_string()), ("mods/own.jar".to_string(), "bbb".to_string())];
        let versions = json!({"aaa": {"project_id":"P1","files":[
            {"hashes":{"sha1":"zzz","sha512":"x"},"url":"https://cdn.modrinth.com/other.jar","size":1},
            {"hashes":{"sha1":"aaa","sha512":"s512"},"url":"https://cdn.modrinth.com/sodium.jar","size":42}]}});
        let projects: HashMap<String, Value> = [("P1".to_string(), json!({"client_side":"required","server_side":"unsupported"}))].into();
        let (index, listed) = build_index(&inst, &opts, &files, &versions, &projects);
        assert_eq!(listed.len(), 1);
        assert!(listed.contains("mods/sodium.jar"));
        assert_eq!(index["name"], "My Pack");
        assert!(index.get("summary").is_none());
        assert_eq!(index["dependencies"]["fabric-loader"], "0.16.9");
        let f = &index["files"][0];
        assert_eq!(f["downloads"][0], "https://cdn.modrinth.com/sodium.jar");
        assert_eq!(f["hashes"]["sha512"], "s512");
        assert_eq!(f["fileSize"], 42);
        assert_eq!(f["env"]["server"], "unsupported");
        // ส่งออกแล้วต้องอ่านกลับเป็น pack ได้
        let bytes = make_pack(&serde_json::to_string(&index).unwrap(), &[]);
        let pack = Pack::parse(bytes).unwrap();
        assert_eq!(pack.target().unwrap().loader, "fabric");
        assert_eq!(pack.version_id(), "1.0.0");
    }

    #[test]
    fn export_entry_filter() {
        assert!(exportable("config"));
        assert!(exportable("options.txt"));
        assert!(!exportable("mods"));
        assert!(!exportable("instance.json"));
        assert!(!exportable(".starmc-pack.json"));
        assert!(!exportable("icon-1234.png"));
        assert!(!exportable("logs"));
    }

    #[test]
    fn overrides_reject_traversal() {
        let bytes = make_pack(FABRIC_INDEX, &[("overrides/../../evil.txt", "x")]);
        let dir = std::env::temp_dir().join(format!("starmc-test-trav-{}", std::process::id()));
        assert!(extract_overrides(&bytes, &std_prefixes(), &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
    /// `XDG_DATA_HOME=/tmp/starmc-e2e cargo test sandbox_ -- --ignored` (Linux)
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn sandbox_export_roundtrip() {
        assert!(crate::paths::root().to_string_lossy().contains("starmc-e2e"), "ต้องรันในโฟลเดอร์ทดลองเท่านั้น");
        let inst = instance::create("E2E Export", "1.20.1", "forge", Some("47.3.0".into())).unwrap();
        let dir = instance::dir(&inst.id).unwrap();
        std::fs::create_dir_all(dir.join("config/sub")).unwrap();
        std::fs::write(dir.join("config/sub/a.toml"), "x=1").unwrap();
        std::fs::write(dir.join("options.txt"), "fov:1").unwrap();
        std::fs::create_dir_all(dir.join("shaderpacks/MyShader/shaders")).unwrap();
        std::fs::write(dir.join("shaderpacks/MyShader/shaders/a.fsh"), "void main(){}").unwrap();
        std::fs::create_dir_all(dir.join("logs")).unwrap();
        let entries = list_export_entries(&inst.id).unwrap();
        assert!(entries.iter().any(|e| e.name == "config" && e.default && e.dir));
        assert!(entries.iter().any(|e| e.name == "options.txt" && !e.default));
        assert!(!entries.iter().any(|e| e.name == "logs" || e.name == "instance.json" || e.name == "shaderpacks"));

        let http = reqwest::Client::new();
        let dest = std::env::temp_dir().join(format!("starmc-export-{}.mrpack", std::process::id()));
        let opts = ExportOptions { name: "E2E".into(), version: "2.0".into(), summary: None, include: vec!["config".into()] };
        let r = export(&http, &inst.id, opts, dest.clone(), &Progress::silent()).await.unwrap();
        assert_eq!(r.modrinth_files, 0);
        assert_eq!(r.override_files, 2, "config/sub/a.toml + shader ที่แตกเป็นโฟลเดอร์");
        let pack = Pack::parse(std::fs::read(&dest).unwrap()).unwrap();
        assert_eq!(pack.target().unwrap(), Target { mc: "1.20.1".into(), loader: "forge".into(), loader_version: Some("47.3.0".into()) });
        let out = std::env::temp_dir().join(format!("starmc-export-out-{}", std::process::id()));
        extract_overrides(&pack.bytes, &pack.overrides, &out).unwrap();
        assert_eq!(std::fs::read_to_string(out.join("config/sub/a.toml")).unwrap(), "x=1");
        assert!(out.join("shaderpacks/MyShader/shaders/a.fsh").is_file());
        assert!(!out.join("options.txt").exists());

        let bad = ExportOptions { name: "E2E".into(), version: "2.0".into(), summary: None, include: vec!["../../etc".into()] };
        assert!(export(&http, &inst.id, bad, dest.clone(), &Progress::silent()).await.is_err());
        let _ = std::fs::remove_file(&dest);
        let _ = std::fs::remove_dir_all(&out);
        instance::delete(&inst.id).unwrap();
    }
}
