//! ค้นหา/ติดตั้ง/อัปเดต มอด resource pack และ shader จาก Modrinth ลง instance
//!
//! ไม่เก็บฐานข้อมูลของตัวเอง: ไฟล์ที่ติดตั้งอยู่ระบุตัวตนด้วย sha1 ผ่าน API ของ Modrinth
//! มอดที่ผู้เล่นลากใส่เองก็จะเห็นชื่อ/ไอคอนและอัปเดตได้ ถ้าไฟล์นั้นมาจาก Modrinth
use crate::download::{self, Task};
use crate::error::{Error, Result};
use crate::instance::{self, Instance};
use crate::modpack;
use crate::progress::Progress;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

pub(crate) const API: &str = "https://api.modrinth.com/v2";
/// กันการวนติดตั้ง dependency ไม่รู้จบ
const MAX_INSTALL: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mod,
    Resourcepack,
    Shader,
}

impl Kind {
    pub fn folder(self) -> &'static str {
        match self {
            Kind::Mod => "mods",
            Kind::Resourcepack => "resourcepacks",
            Kind::Shader => "shaderpacks",
        }
    }

    fn project_type(self) -> &'static str {
        match self {
            Kind::Mod => "mod",
            Kind::Resourcepack => "resourcepack",
            Kind::Shader => "shader",
        }
    }

    fn file_ok(self, name: &str) -> bool {
        let n = name.to_ascii_lowercase();
        let n = n.strip_suffix(".disabled").unwrap_or(&n);
        match self {
            Kind::Mod => n.ends_with(".jar"),
            Kind::Resourcepack | Kind::Shader => n.ends_with(".zip"),
        }
    }
}

/// loader ที่ใช้กรองไฟล์บน Modrinth (None = ไม่กรอง)
fn loaders(inst: &Instance, kind: Kind) -> Result<Option<Vec<&'static str>>> {
    Ok(match kind {
        Kind::Mod => Some(match inst.loader.as_str() {
            "fabric" => vec!["fabric"],
            // Quilt ใช้มอด Fabric ได้เกือบทั้งหมด
            "quilt" => vec!["quilt", "fabric"],
            "forge" => vec!["forge"],
            "neoforge" => vec!["neoforge"],
            _ => return Err(Error::msg("instance แบบ Vanilla ลงมอดไม่ได้ — เปลี่ยนเป็น Fabric/Forge ก่อน")),
        }),
        Kind::Resourcepack => Some(vec!["minecraft"]),
        Kind::Shader => None,
    })
}

// ---------- ค้นหา ----------

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    /// "required" | "optional" | "unsupported" | "unknown"
    pub client_side: String,
    pub server_side: String,
}

pub(crate) fn side(v: &Value) -> String {
    v.as_str().unwrap_or("unknown").to_string()
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub hits: Vec<Hit>,
    pub total: u64,
}

/// facet ของฝั่งที่ใช้ได้ (ใน array เดียวกัน = OR, คนละ array = AND)
/// side: "client" | "server" (ใช้ได้ฝั่งนั้น), "client_only" | "server_only", "both" (ต้องลงทั้งสองฝั่ง)
fn side_facets(side: &str) -> Vec<Vec<String>> {
    let usable = |s: &str| vec![format!("{s}_side:required"), format!("{s}_side:optional")];
    let is = |s: &str, v: &str| vec![format!("{s}_side:{v}")];
    match side {
        "client" => vec![usable("client")],
        "server" => vec![usable("server")],
        "client_only" => vec![usable("client"), is("server", "unsupported")],
        "server_only" => vec![usable("server"), is("client", "unsupported")],
        "both" => vec![is("client", "required"), is("server", "required")],
        _ => vec![],
    }
}

fn facets(inst: &Instance, kind: Kind, side: &str) -> Result<String> {
    let mut f: Vec<Vec<String>> = vec![
        vec![format!("project_type:{}", kind.project_type())],
        vec![format!("versions:{}", inst.version)],
    ];
    if kind == Kind::Mod
        && let Some(l) = loaders(inst, kind)?
    {
        f.push(l.iter().map(|l| format!("categories:{l}")).collect());
    }
    if kind == Kind::Mod {
        f.extend(side_facets(side));
    }
    Ok(serde_json::to_string(&f)?)
}

pub async fn search(
    http: &reqwest::Client,
    inst: &Instance,
    kind: Kind,
    query: &str,
    sort: &str,
    side_filter: &str,
    offset: u32,
) -> Result<SearchResult> {
    let index = if ["relevance", "downloads", "follows", "newest", "updated"].contains(&sort) { sort } else { "relevance" };
    let v: Value = http
        .get(format!("{API}/search"))
        .query(&[
            ("query", query.trim()),
            ("facets", &facets(inst, kind, side_filter)?),
            ("index", index),
            ("offset", &offset.to_string()),
            ("limit", "20"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(parse_search(&v))
}

pub(crate) fn parse_search(v: &Value) -> SearchResult {
    let hits = v["hits"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|h| Hit {
            project_id: h["project_id"].as_str().unwrap_or_default().into(),
            slug: h["slug"].as_str().unwrap_or_default().into(),
            title: h["title"].as_str().unwrap_or_default().into(),
            description: h["description"].as_str().unwrap_or_default().into(),
            author: h["author"].as_str().unwrap_or_default().into(),
            icon_url: h["icon_url"].as_str().filter(|s| !s.is_empty()).map(String::from),
            downloads: h["downloads"].as_u64().unwrap_or(0),
            client_side: side(&h["client_side"]),
            server_side: side(&h["server_side"]),
        })
        .collect();
    SearchResult { hits, total: v["total_hits"].as_u64().unwrap_or(0) }
}

// ---------- ไฟล์ที่ติดตั้งอยู่ ----------

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    /// ชื่อไฟล์จริงบนดิสก์ (อาจลงท้าย .disabled)
    pub file: String,
    pub enabled: bool,
    pub title: Option<String>,
    pub icon_url: Option<String>,
    pub project_id: Option<String>,
    pub version: Option<String>,
    /// id เวอร์ชันบน Modrinth (ใช้บอกว่าติดตั้งเวอร์ชันไหนอยู่)
    pub version_id: Option<String>,
    /// เวอร์ชันใหม่ที่อัปเดตได้
    pub update: Option<String>,
    /// ติดตั้งโดย modpack (จัดการผ่าน modpack เท่านั้น)
    pub managed: bool,
    pub client_side: Option<String>,
    pub server_side: Option<String>,
}

/// ชื่อไฟล์ต้องไม่มีตัวคั่น path (กันการลบ/ย้ายไฟล์นอกโฟลเดอร์)
fn check_file(kind: Kind, file: &str) -> Result<()> {
    let ok = !file.is_empty() && !file.contains(['/', '\\', ':']) && file != "." && file != ".." && kind.file_ok(file);
    if ok { Ok(()) } else { Err(Error::msg(format!("ชื่อไฟล์ไม่ถูกต้อง: {file}"))) }
}

fn folder(inst: &Instance, kind: Kind) -> Result<PathBuf> {
    Ok(instance::dir(&inst.id)?.join(kind.folder()))
}

/// (ชื่อไฟล์, sha1) ของทุกไฟล์ในโฟลเดอร์
fn scan(dir: &Path, kind: Kind) -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<(String, String)> = entries
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !kind.file_ok(&name) {
                return None;
            }
            let bytes = std::fs::read(e.path()).ok()?;
            Some((name, download::sha1_hex(&bytes)))
        })
        .collect();
    out.sort_by_key(|(n, _)| n.to_lowercase());
    out
}

pub(crate) async fn post_json(http: &reqwest::Client, url: &str, body: Value) -> Result<Value> {
    Ok(http.post(url).json(&body).send().await?.error_for_status()?.json().await?)
}

pub(crate) async fn fetch_projects(http: &reqwest::Client, ids: &[String]) -> Result<Vec<Value>> {
    Ok(http
        .get(format!("{API}/projects"))
        .query(&[("ids", serde_json::to_string(ids)?)])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

pub async fn list_installed(http: &reqwest::Client, inst: &Instance, kind: Kind) -> Result<Vec<Installed>> {
    let dir = folder(inst, kind)?;
    let inst_dir = instance::dir(&inst.id)?;
    let files = {
        let d = dir.clone();
        tokio::task::spawn_blocking(move || scan(&d, kind)).await.map_err(|e| Error::msg(e.to_string()))?
    };
    let managed = modpack::managed_files(&inst_dir);
    let mut out: Vec<Installed> = files
        .iter()
        .map(|(name, _)| Installed {
            file: name.clone(),
            enabled: !name.ends_with(".disabled"),
            title: None,
            icon_url: None,
            project_id: None,
            version: None,
            version_id: None,
            update: None,
            managed: managed.contains(&format!("{}/{name}", kind.folder())),
            client_side: None,
            server_side: None,
        })
        .collect();
    if files.is_empty() {
        return Ok(out);
    }

    // ระบุตัวตนด้วย sha1 — ต่อเน็ตไม่ได้ก็ยังแสดงชื่อไฟล์ได้
    let hashes: Vec<&str> = files.iter().map(|(_, h)| h.as_str()).collect();
    let Ok(versions) = post_json(http, &format!("{API}/version_files"), json!({"hashes": hashes, "algorithm": "sha1"})).await
    else {
        return Ok(out);
    };
    let ids: Vec<String> = versions
        .as_object()
        .map(|m| m.values().filter_map(|v| v["project_id"].as_str().map(String::from)).collect::<HashSet<_>>())
        .unwrap_or_default()
        .into_iter()
        .collect();
    let projects: HashMap<String, Value> = if ids.is_empty() {
        HashMap::new()
    } else {
        fetch_projects(http, &ids)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter_map(|p| Some((p["id"].as_str()?.to_string(), p)))
            .collect()
    };

    // อัปเดต: เวอร์ชันล่าสุดที่เข้ากับเวอร์ชันเกม/loader ของ instance
    let mut body = json!({"hashes": hashes, "algorithm": "sha1", "game_versions": [inst.version]});
    if let Some(l) = loaders(inst, kind).ok().flatten() {
        body["loaders"] = json!(l);
    }
    let latest = post_json(http, &format!("{API}/version_files/update"), body).await.unwrap_or_default();

    for (item, (_, hash)) in out.iter_mut().zip(&files) {
        let Some(v) = versions.get(hash) else { continue };
        let pid = v["project_id"].as_str().map(String::from);
        if let Some(p) = pid.as_ref().and_then(|id| projects.get(id)) {
            item.title = p["title"].as_str().map(String::from);
            item.icon_url = p["icon_url"].as_str().filter(|s| !s.is_empty()).map(String::from);
            item.client_side = Some(side(&p["client_side"]));
            item.server_side = Some(side(&p["server_side"]));
        }
        item.project_id = pid;
        item.version = v["version_number"].as_str().map(String::from);
        item.version_id = v["id"].as_str().map(String::from);
        let new = &latest[hash.as_str()];
        if new["id"].as_str().is_some_and(|id| Some(id) != v["id"].as_str()) {
            item.update = new["version_number"].as_str().map(String::from);
        }
    }
    Ok(out)
}

// ---------- ติดตั้ง ----------

/// เลือกเวอร์ชันล่าสุดของโปรเจกต์ที่เข้ากับ instance (release มาก่อน beta/alpha)
async fn best_version(http: &reqwest::Client, inst: &Instance, kind: Kind, project: &str) -> Result<Option<Value>> {
    let mut q = vec![("game_versions", serde_json::to_string(&[&inst.version])?)];
    if let Some(l) = loaders(inst, kind)? {
        q.push(("loaders", serde_json::to_string(&l)?));
    }
    let list: Vec<Value> = http
        .get(format!("{API}/project/{project}/version"))
        .query(&q)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(list
        .iter()
        .find(|v| v["version_type"] == "release")
        .or(list.first())
        .cloned())
}

fn primary_file(v: &Value) -> Option<&Value> {
    let files = v["files"].as_array()?;
    files.iter().find(|f| f["primary"] == true).or(files.first())
}

fn file_task(dir: &Path, kind: Kind, f: &Value) -> Result<Task> {
    let name = f["filename"].as_str().unwrap_or_default();
    check_file(kind, name)?;
    let url = f["url"].as_str().filter(|u| u.starts_with("https://")).ok_or_else(|| Error::msg("ไม่มีลิงก์ดาวน์โหลด"))?;
    Ok(Task {
        url: url.into(),
        path: dir.join(name),
        sha1: f["hashes"]["sha1"].as_str().map(String::from),
        size: f["size"].as_u64(),
    })
}

/// ติดตั้งโปรเจกต์พร้อม dependency ที่จำเป็น คืนชื่อไฟล์ที่ติดตั้งใหม่
pub async fn install(
    http: &reqwest::Client,
    inst: &Instance,
    kind: Kind,
    project_id: &str,
    version_id: Option<&str>,
    progress: &Progress,
) -> Result<Vec<String>> {
    let dir = folder(inst, kind)?;
    // โปรเจกต์ที่มีอยู่แล้ว (ทั้ง mods และอื่น ๆ ระบุด้วย sha1)
    let installed = list_installed(http, inst, kind).await?;
    let have: HashSet<String> = installed.iter().filter_map(|i| i.project_id.clone()).collect();

    let mut queue = VecDeque::from([(project_id.to_string(), version_id.map(String::from))]);
    let mut seen = HashSet::new();
    let mut tasks = Vec::new();
    while let Some((pid, version_id)) = queue.pop_front() {
        if !seen.insert(pid.clone()) || (pid != project_id && have.contains(&pid)) {
            continue;
        }
        if seen.len() > MAX_INSTALL {
            return Err(Error::msg("dependency เยอะผิดปกติ หยุดติดตั้ง"));
        }
        let v = match version_id {
            Some(id) => Some(http.get(format!("{API}/version/{id}")).send().await?.error_for_status()?.json::<Value>().await?),
            None => best_version(http, inst, kind, &pid).await?,
        };
        if pid == project_id
            && let Some(v) = &v
            && v["project_id"].as_str().is_some_and(|p| p != project_id)
        {
            return Err(Error::msg("เวอร์ชันนี้ไม่ใช่ของโปรเจกต์ที่เลือก"));
        }
        let Some(v) = v else {
            if pid == project_id {
                return Err(Error::msg(format!(
                    "ไม่มีเวอร์ชันที่รองรับ Minecraft {} ({})",
                    inst.version, inst.loader
                )));
            }
            // dependency ที่หาเวอร์ชันไม่ได้: ข้ามไป ให้เกมแจ้งเองถ้าขาดจริง
            continue;
        };
        let f = primary_file(&v).ok_or_else(|| Error::msg("เวอร์ชันนี้ไม่มีไฟล์ให้ดาวน์โหลด"))?;
        tasks.push(file_task(&dir, kind, f)?);
        for d in v["dependencies"].as_array().map(|a| a.as_slice()).unwrap_or_default() {
            if d["dependency_type"] != "required" {
                continue;
            }
            match (d["project_id"].as_str(), d["version_id"].as_str()) {
                (Some(p), vid) => queue.push_back((p.to_string(), vid.map(String::from))),
                (None, Some(vid)) => {
                    let dv: Value = http.get(format!("{API}/version/{vid}")).send().await?.error_for_status()?.json().await?;
                    if let Some(p) = dv["project_id"].as_str() {
                        queue.push_back((p.to_string(), Some(vid.to_string())));
                    }
                }
                _ => {}
            }
        }
    }
    let names: Vec<String> = tasks
        .iter()
        .filter_map(|t| t.path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let main_path = tasks.first().map(|t| t.path.clone());
    download::fetch_all(http, tasks, "mods", progress).await?;
    // เปลี่ยนเวอร์ชัน: วางไฟล์ใหม่แทนไฟล์เดิมของโปรเจกต์เดียวกัน (คงสถานะเปิด/ปิดไว้)
    if let Some(new_path) = main_path {
        let olds: Vec<&Installed> = installed.iter().filter(|i| i.project_id.as_deref() == Some(project_id)).collect();
        let mut new_path = Some(new_path);
        for old in olds {
            match new_path.take() {
                Some(p) => swap_in(&dir, &old.file, p)?,
                None if dir.join(&old.file) != dir.join(&names[0]) => {
                    let _ = std::fs::remove_file(dir.join(&old.file));
                }
                None => {}
            }
        }
    }
    Ok(names)
}

/// อัปเดตไฟล์เดียวเป็นเวอร์ชันล่าสุด (โหลดใหม่ก่อนแล้วค่อยลบไฟล์เก่า)
pub async fn update(http: &reqwest::Client, inst: &Instance, kind: Kind, file: &str, progress: &Progress) -> Result<()> {
    check_file(kind, file)?;
    let dir = folder(inst, kind)?;
    let path = dir.join(file);
    let hash = {
        let p = path.clone();
        tokio::task::spawn_blocking(move || std::fs::read(p).map(|b| download::sha1_hex(&b)))
            .await
            .map_err(|e| Error::msg(e.to_string()))??
    };
    let mut body = json!({"game_versions": [inst.version]});
    if let Some(l) = loaders(inst, kind)? {
        body["loaders"] = json!(l);
    }
    let res = http.post(format!("{API}/version_file/{hash}/update?algorithm=sha1")).json(&body).send().await?;
    if res.status().as_u16() == 404 {
        return Err(Error::msg("ไม่พบเวอร์ชันใหม่บน Modrinth"));
    }
    let v: Value = res.error_for_status()?.json().await?;
    let f = primary_file(&v).ok_or_else(|| Error::msg("เวอร์ชันใหม่ไม่มีไฟล์"))?;
    let task = file_task(&dir, kind, f)?;
    download::fetch_all(http, vec![task.clone()], "mods", progress).await?;
    swap_in(&dir, file, task.path)
}

/// วางไฟล์เวอร์ชันใหม่ (ที่ดาวน์โหลดแล้ว) แทนไฟล์เดิม
fn swap_in(dir: &Path, old_file: &str, mut new_path: PathBuf) -> Result<()> {
    if old_file.ends_with(".disabled") {
        // ไฟล์เดิมปิดอยู่ → ไฟล์ใหม่ก็ปิดไว้เหมือนเดิม
        let new_name = new_path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let off = dir.join(format!("{new_name}.disabled"));
        std::fs::rename(&new_path, &off)?;
        new_path = off;
    }
    let old = dir.join(old_file);
    if new_path != old {
        let _ = std::fs::remove_file(old);
    }
    Ok(())
}

/// อัปเดตทุกไฟล์ที่มีเวอร์ชันใหม่ในครั้งเดียว (ข้ามไฟล์ที่ modpack จัดการ) คืนจำนวนไฟล์ที่อัปเดต
pub async fn update_all(http: &reqwest::Client, inst: &Instance, kind: Kind, progress: &Progress) -> Result<usize> {
    let dir = folder(inst, kind)?;
    let managed = modpack::managed_files(&instance::dir(&inst.id)?);
    let files: Vec<(String, String)> = {
        let d = dir.clone();
        tokio::task::spawn_blocking(move || scan(&d, kind))
            .await
            .map_err(|e| Error::msg(e.to_string()))?
            .into_iter()
            .filter(|(name, _)| !managed.contains(&format!("{}/{name}", kind.folder())))
            .collect()
    };
    if files.is_empty() {
        return Ok(0);
    }
    let hashes: Vec<&str> = files.iter().map(|(_, h)| h.as_str()).collect();
    let current = post_json(http, &format!("{API}/version_files"), json!({"hashes": hashes, "algorithm": "sha1"})).await?;
    let mut body = json!({"hashes": hashes, "algorithm": "sha1", "game_versions": [inst.version]});
    if let Some(l) = loaders(inst, kind)? {
        body["loaders"] = json!(l);
    }
    let latest = post_json(http, &format!("{API}/version_files/update"), body).await?;

    // (ไฟล์เดิม, งานดาวน์โหลดไฟล์ใหม่)
    let mut plans: Vec<(String, Task)> = Vec::new();
    let mut targets = HashSet::new();
    for (name, hash) in &files {
        let new = &latest[hash.as_str()];
        let Some(new_id) = new["id"].as_str() else { continue };
        if current[hash.as_str()]["id"].as_str() == Some(new_id) {
            continue;
        }
        let Some(task) = primary_file(new).and_then(|f| file_task(&dir, kind, f).ok()) else { continue };
        if targets.insert(task.path.clone()) {
            plans.push((name.clone(), task));
        }
    }
    if plans.is_empty() {
        return Ok(0);
    }
    download::fetch_all(http, plans.iter().map(|(_, t)| t.clone()).collect(), "mods", progress).await?;
    for (old, task) in &plans {
        swap_in(&dir, old, task.path.clone())?;
    }
    Ok(plans.len())
}

pub fn set_enabled(inst: &Instance, kind: Kind, file: &str, enabled: bool) -> Result<String> {
    check_file(kind, file)?;
    let dir = folder(inst, kind)?;
    let base = file.strip_suffix(".disabled").unwrap_or(file);
    let new = if enabled { base.to_string() } else { format!("{base}.disabled") };
    if new != file {
        std::fs::rename(dir.join(file), dir.join(&new))?;
    }
    Ok(new)
}

pub fn remove(inst: &Instance, kind: Kind, file: &str) -> Result<()> {
    check_file(kind, file)?;
    std::fs::remove_file(folder(inst, kind)?.join(file))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inst(loader: &str) -> Instance {
        serde_json::from_value(json!({"id":"t","name":"t","version":"1.21.1","loader":loader})).unwrap()
    }

    #[test]
    fn file_names() {
        assert!(check_file(Kind::Mod, "sodium-0.6.jar").is_ok());
        assert!(check_file(Kind::Mod, "sodium-0.6.jar.disabled").is_ok());
        assert!(check_file(Kind::Mod, "../x.jar").is_err());
        assert!(check_file(Kind::Mod, "a\\x.jar").is_err());
        assert!(check_file(Kind::Mod, "pack.zip").is_err());
        assert!(check_file(Kind::Resourcepack, "faithful.zip").is_ok());
    }

    #[test]
    fn search_facets() {
        let f = facets(&inst("quilt"), Kind::Mod, "all").unwrap();
        assert_eq!(f, r#"[["project_type:mod"],["versions:1.21.1"],["categories:quilt","categories:fabric"]]"#);
        let f = facets(&inst("vanilla"), Kind::Resourcepack, "client").unwrap();
        assert_eq!(f, r#"[["project_type:resourcepack"],["versions:1.21.1"]]"#);
        assert!(facets(&inst("vanilla"), Kind::Mod, "all").is_err());
        let f = facets(&inst("fabric"), Kind::Mod, "client_only").unwrap();
        assert!(f.ends_with(r#"["client_side:required","client_side:optional"],["server_side:unsupported"]]"#), "{f}");
        let f = facets(&inst("fabric"), Kind::Mod, "both").unwrap();
        assert!(f.ends_with(r#"["client_side:required"],["server_side:required"]]"#), "{f}");
    }

    /// `cargo test real_modrinth -- --ignored --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn real_modrinth() {
        let http = reqwest::Client::builder().user_agent("StarMC-Launcher/test").build().unwrap();
        let i = inst("fabric");
        let r = search(&http, &i, Kind::Mod, "sodium", "relevance", "all", 0).await.unwrap();
        println!("ผลค้นหา {} รายการ, อันแรก {}", r.total, r.hits[0].title);
        assert!(r.hits.iter().any(|h| h.slug == "sodium"));
        // Fabric API ต้องมีเวอร์ชันสำหรับ 1.21.1 และมี dependency ที่ resolve ได้
        let v = best_version(&http, &i, Kind::Mod, "fabric-api").await.unwrap().unwrap();
        println!("fabric-api → {}", v["version_number"]);
        assert!(primary_file(&v).is_some());
    }
}
