//! Modpack จาก CurseForge: ค้นหา ดูรายละเอียด และติดตั้งเป็น instance ใหม่
//!
//! API ของ CurseForge ต้องใช้ API key (ขอได้ฟรีที่ console.curseforge.com)
//! ฝังไว้ตอน build ผ่าน `STARMC_CURSEFORGE_KEY` หรือใส่เองในหน้าตั้งค่า
//!
//! ไฟล์ที่ผู้สร้างปิดการดาวน์โหลดผ่าน launcher อื่น (downloadUrl = null) จะไม่ถูกโหลดแทน
//! แต่แจ้งรายชื่อให้ผู้เล่นกดโหลดเองจากเว็บ CurseForge ตามเงื่อนไขของผู้สร้าง
use crate::error::{Error, Result};
use crate::instance::{self, Instance, PackSource};
use crate::modpack::{self, Pack};
use crate::progress::Progress;
use crate::projects::{Image, Link, ProjectDetail, VersionInfo};
use crate::modrinth::{Hit, SearchResult};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Cursor, Read};

const API: &str = "https://api.curseforge.com/v1";
const MINECRAFT: u32 = 432;
pub const CLASS_MODPACK: u64 = 4471;
const CLASS_MOD: u64 = 6;
const CLASS_RESOURCEPACK: u64 = 12;
const CLASS_SHADER: u64 = 6552;
const CLASS_WORLD: u64 = 17;
const MAX_PACK_BYTES: u64 = 1024 * 1024 * 1024;

/// API key ที่ใช้ (ค่าที่ใส่ในหน้าตั้งค่ามาก่อน แล้วค่อยค่าที่ฝังตอน build)
pub fn api_key() -> Option<String> {
    crate::settings::load()
        .curseforge_key
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .or_else(|| option_env!("STARMC_CURSEFORGE_KEY").filter(|k| !k.is_empty()).map(String::from))
}

pub fn available() -> bool {
    api_key().is_some()
}

fn key() -> Result<String> {
    api_key().ok_or_else(|| {
        Error::msg("ยังไม่ได้ตั้งค่า CurseForge API key — ขอ key ฟรีได้ที่ console.curseforge.com แล้วใส่ในหน้าตั้งค่า › บัญชีและ API")
    })
}

async fn send(req: reqwest::RequestBuilder) -> Result<Value> {
    let res = req.header("x-api-key", key()?).header("Accept", "application/json").send().await?;
    match res.status().as_u16() {
        401 | 403 => Err(Error::msg("CurseForge ปฏิเสธ API key (key ไม่ถูกต้องหรือถูกยกเลิก)")),
        404 => Err(Error::msg("ไม่พบข้อมูลบน CurseForge")),
        _ => Ok(res.error_for_status()?.json().await?),
    }
}

async fn get(http: &reqwest::Client, path: &str) -> Result<Value> {
    send(http.get(format!("{API}{path}"))).await
}

async fn post(http: &reqwest::Client, path: &str, body: Value) -> Result<Value> {
    send(http.post(format!("{API}{path}")).json(&body)).await
}

fn s(v: &Value) -> Option<String> {
    v.as_str().filter(|x| !x.is_empty()).map(String::from)
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(|a| a.as_slice()).unwrap_or_default()
}

// ---------- ค้นหา / รายละเอียด ----------

fn hit(m: &Value) -> Hit {
    Hit {
        project_id: m["id"].as_u64().map(|i| i.to_string()).unwrap_or_default(),
        slug: s(&m["slug"]).unwrap_or_default(),
        title: s(&m["name"]).unwrap_or_default(),
        description: s(&m["summary"]).unwrap_or_default(),
        author: arr(&m["authors"]).first().and_then(|a| s(&a["name"])).unwrap_or_default(),
        icon_url: s(&m["logo"]["thumbnailUrl"]).or_else(|| s(&m["logo"]["url"])),
        downloads: m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
        client_side: "required".into(),
        server_side: "unknown".into(),
    }
}

/// sort: relevance | downloads | updated | newest (ตามชื่อเดียวกับ Modrinth)
pub async fn search_modpacks(http: &reqwest::Client, query: &str, sort: &str, offset: u32) -> Result<SearchResult> {
    // sortField: 1 Featured, 2 Popularity, 3 LastUpdated, 6 TotalDownloads, 11 ReleasedDate
    let field = match sort {
        "downloads" => "6",
        "updated" => "3",
        "newest" => "11",
        _ => "2",
    };
    let v = send(http.get(format!("{API}/mods/search")).query(&[
        ("gameId", MINECRAFT.to_string().as_str()),
        ("classId", CLASS_MODPACK.to_string().as_str()),
        ("searchFilter", query.trim()),
        ("sortField", field),
        ("sortOrder", "desc"),
        ("index", offset.to_string().as_str()),
        ("pageSize", "20"),
    ]))
    .await?;
    Ok(SearchResult {
        hits: arr(&v["data"]).iter().map(hit).collect(),
        // CurseForge ให้เลื่อนดูได้ไม่เกิน 10,000 รายการ
        total: v["pagination"]["totalCount"].as_u64().unwrap_or(0).min(10_000),
    })
}

fn check_id(id: &str) -> Result<u64> {
    id.parse::<u64>().map_err(|_| Error::msg(format!("id ของ CurseForge ไม่ถูกต้อง: {id}")))
}

pub fn detail(m: &Value, description_html: String) -> ProjectDetail {
    let mut links = Vec::new();
    for (key, label) in [("sourceUrl", "ซอร์สโค้ด"), ("issuesUrl", "แจ้งปัญหา"), ("wikiUrl", "Wiki")] {
        if let Some(url) = s(&m["links"][key]).filter(|u| u.starts_with("https://")) {
            links.push(Link { label: label.into(), url });
        }
    }
    ProjectDetail {
        source: "curseforge",
        id: m["id"].as_u64().map(|i| i.to_string()).unwrap_or_default(),
        slug: s(&m["slug"]).unwrap_or_default(),
        title: s(&m["name"]).unwrap_or_default(),
        summary: s(&m["summary"]).unwrap_or_default(),
        body: description_html,
        body_format: "html",
        icon_url: s(&m["logo"]["thumbnailUrl"]).or_else(|| s(&m["logo"]["url"])),
        author: arr(&m["authors"]).first().and_then(|a| s(&a["name"])),
        downloads: m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
        followers: m["thumbsUpCount"].as_u64(),
        categories: arr(&m["categories"]).iter().filter_map(|c| s(&c["name"])).collect(),
        links,
        gallery: arr(&m["screenshots"])
            .iter()
            .filter_map(|i| Some(Image { url: s(&i["url"])?, title: s(&i["title"]) }))
            .collect(),
        license: None,
        client_side: None,
        server_side: None,
        updated: s(&m["dateModified"]),
        web_url: s(&m["links"]["websiteUrl"]).unwrap_or_else(|| "https://www.curseforge.com/minecraft".into()),
        source_url: s(&m["links"]["sourceUrl"]),
    }
}

pub async fn project(http: &reqwest::Client, id: &str) -> Result<ProjectDetail> {
    let id = check_id(id)?;
    let (a, b) = (format!("/mods/{id}"), format!("/mods/{id}/description"));
    let (m, desc) = tokio::join!(get(http, &a), get(http, &b));
    Ok(detail(&m?["data"], desc.ok().and_then(|d| s(&d["data"])).unwrap_or_default()))
}

const LOADER_NAMES: [&str; 4] = ["forge", "fabric", "quilt", "neoforge"];

pub fn version(f: &Value) -> VersionInfo {
    let gv = arr(&f["gameVersions"]).iter().filter_map(s);
    let (loaders, game_versions): (Vec<String>, Vec<String>) =
        gv.partition(|g| LOADER_NAMES.contains(&g.to_ascii_lowercase().as_str()));
    VersionInfo {
        id: f["id"].as_u64().map(|i| i.to_string()).unwrap_or_default(),
        name: s(&f["displayName"]).unwrap_or_default(),
        version_number: s(&f["displayName"]).unwrap_or_default(),
        // releaseType: 1 release, 2 beta, 3 alpha
        version_type: match f["releaseType"].as_u64() {
            Some(2) => "beta",
            Some(3) => "alpha",
            _ => "release",
        },
        game_versions: game_versions.into_iter().filter(|g| g.starts_with(|c: char| c.is_ascii_digit())).collect(),
        loaders: loaders.into_iter().map(|l| l.to_ascii_lowercase()).collect(),
        date: s(&f["fileDate"]).unwrap_or_default(),
        downloads: f["downloadCount"].as_u64().unwrap_or(0),
        file_name: s(&f["fileName"]),
        size: f["fileLength"].as_u64(),
        downloadable: s(&f["downloadUrl"]).is_some(),
    }
}

pub async fn versions(http: &reqwest::Client, id: &str) -> Result<Vec<VersionInfo>> {
    let id = check_id(id)?;
    let v = get(http, &format!("/mods/{id}/files?pageSize=50")).await?;
    // ไฟล์ server pack ไม่ใช่สิ่งที่ client ใช้
    Ok(arr(&v["data"]).iter().filter(|f| f["isServerPack"] != true).map(version).collect())
}

// ---------- แปลง modpack ของ CurseForge เป็น .mrpack ----------

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub minecraft: McInfo,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub files: Vec<ManifestFile>,
    #[serde(default = "default_overrides")]
    pub overrides: String,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct McInfo {
    pub version: String,
    #[serde(default)]
    pub mod_loaders: Vec<ModLoader>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModLoader {
    pub id: String,
    #[serde(default)]
    pub primary: bool,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFile {
    #[serde(rename = "projectID")]
    pub project_id: u64,
    #[serde(rename = "fileID")]
    pub file_id: u64,
    #[serde(default = "yes")]
    pub required: bool,
}

fn default_overrides() -> String {
    "overrides".into()
}
fn yes() -> bool {
    true
}

pub fn read_manifest(zip_bytes: &[u8]) -> Result<Manifest> {
    let mut zip = zip::ZipArchive::new(Cursor::new(zip_bytes)).map_err(|_| Error::msg("ไฟล์นี้ไม่ใช่ modpack ของ CurseForge"))?;
    let mut text = String::new();
    zip.by_name("manifest.json")
        .map_err(|_| Error::msg("ไม่พบ manifest.json — ไฟล์นี้ไม่ใช่ modpack ของ CurseForge"))?
        .read_to_string(&mut text)?;
    let m: Manifest = serde_json::from_str(&text).map_err(|e| Error::msg(format!("อ่าน manifest.json ไม่ได้: {e}")))?;
    if m.overrides.is_empty() || m.overrides.contains(['/', '\\', ':']) || m.overrides == ".." {
        return Err(Error::msg("manifest.json ระบุโฟลเดอร์ overrides ไม่ถูกต้อง"));
    }
    Ok(m)
}

/// "forge-47.3.0" → ("forge", "47.3.0") ในชื่อแบบที่ .mrpack ใช้
pub fn loader_dependency(id: &str) -> Option<(&'static str, String)> {
    let (name, ver) = id.split_once('-')?;
    let key = match name {
        "forge" => "forge",
        "neoforge" => "neoforge",
        "fabric" => "fabric-loader",
        "quilt" => "quilt-loader",
        _ => return None,
    };
    // NeoForge 1.20.1 บน CurseForge เขียนเป็น "neoforge-1.20.1-47.1.x"
    let ver = ver.rsplit_once('-').filter(|(mc, _)| mc.starts_with("1.")).map(|(_, v)| v).unwrap_or(ver);
    (!ver.is_empty()).then(|| (key, ver.to_string()))
}

/// ไฟล์ที่ต้องโหลดเองจากเว็บ CurseForge
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BlockedFile {
    pub name: String,
    pub file_name: String,
    pub folder: String,
    pub url: String,
}

fn folder_for(class_id: Option<u64>, file_name: &str) -> &'static str {
    match class_id {
        Some(CLASS_RESOURCEPACK) => "resourcepacks",
        Some(CLASS_SHADER) => "shaderpacks",
        Some(CLASS_WORLD) => "saves",
        Some(CLASS_MOD) => "mods",
        _ if file_name.to_ascii_lowercase().ends_with(".jar") => "mods",
        _ => "resourcepacks",
    }
}

/// สร้าง modrinth.index.json จาก manifest + ข้อมูลไฟล์/โปรเจกต์ที่ได้จาก API
/// files: fileId → file object, mods: modId → mod object
pub fn build_index(
    m: &Manifest,
    files: &HashMap<u64, Value>,
    mods: &HashMap<u64, Value>,
) -> Result<(Value, Vec<BlockedFile>)> {
    let mut deps = serde_json::Map::new();
    deps.insert("minecraft".into(), json!(m.minecraft.version));
    let loader = m.minecraft.mod_loaders.iter().find(|l| l.primary).or(m.minecraft.mod_loaders.first());
    if let Some(l) = loader {
        let (key, ver) = loader_dependency(&l.id).ok_or_else(|| Error::msg(format!("ไม่รองรับ mod loader {}", l.id)))?;
        deps.insert(key.into(), json!(ver));
    }
    let mut out = Vec::new();
    let mut blocked = Vec::new();
    for mf in m.files.iter().filter(|f| f.required) {
        let f = files
            .get(&mf.file_id)
            .ok_or_else(|| Error::msg(format!("ไม่พบไฟล์ {} ของโปรเจกต์ {} บน CurseForge", mf.file_id, mf.project_id)))?;
        let file_name = s(&f["fileName"]).ok_or_else(|| Error::msg("ไฟล์บน CurseForge ไม่มีชื่อ"))?;
        let project = mods.get(&mf.project_id);
        let folder = folder_for(project.and_then(|p| p["classId"].as_u64()), &file_name);
        let path = format!("{folder}/{file_name}");
        modpack::safe_rel(&path)?;
        let url = s(&f["downloadUrl"]).filter(|u| u.starts_with("https://"));
        let sha1 = arr(&f["hashes"]).iter().find(|h| h["algo"] == 1).and_then(|h| s(&h["value"]));
        match (url, sha1) {
            (Some(url), Some(sha1)) => out.push(json!({
                "path": path,
                "hashes": {"sha1": sha1},
                "env": {"client": "required", "server": "required"},
                "downloads": [url],
                "fileSize": f["fileLength"].as_u64().unwrap_or(0),
            })),
            _ => {
                let page = project
                    .and_then(|p| s(&p["links"]["websiteUrl"]))
                    .map(|u| format!("{}/files/{}", u.trim_end_matches('/'), mf.file_id))
                    .unwrap_or_else(|| format!("https://www.curseforge.com/projects/{}", mf.project_id));
                blocked.push(BlockedFile {
                    name: project.and_then(|p| s(&p["name"])).unwrap_or_else(|| file_name.clone()),
                    file_name,
                    folder: folder.into(),
                    url: page,
                });
            }
        }
    }
    let index = json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": if m.version.is_empty() { "1.0.0" } else { &m.version },
        "name": m.name,
        "files": out,
        "dependencies": deps,
    });
    Ok((index, blocked))
}

async fn fetch_bytes(http: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let res = http.get(url).send().await?.error_for_status()?;
    if res.content_length().is_some_and(|n| n > MAX_PACK_BYTES) {
        return Err(Error::msg("ไฟล์ modpack ใหญ่เกินไป"));
    }
    Ok(res.bytes().await?.to_vec())
}

fn map_by_id(list: Value) -> HashMap<u64, Value> {
    arr(&list["data"]).iter().filter_map(|x| Some((x["id"].as_u64()?, x.clone()))).collect()
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CfInstall {
    pub instance: Instance,
    /// ไฟล์ที่ผู้เล่นต้องโหลดเองแล้ววางในโฟลเดอร์ของ instance
    pub blocked: Vec<BlockedFile>,
}

/// ติดตั้ง modpack จาก CurseForge เป็น instance ใหม่ (file_id = None → ไฟล์ล่าสุด)
pub async fn install_modpack(
    http: &reqwest::Client,
    project_id: &str,
    file_id: Option<&str>,
    progress: &Progress,
) -> Result<CfInstall> {
    let pid = check_id(project_id)?;
    progress.report("modpack", 0, 0, true);
    let file = match file_id {
        Some(fid) => get(http, &format!("/mods/{pid}/files/{}", check_id(fid)?)).await?["data"].clone(),
        None => {
            let list = get(http, &format!("/mods/{pid}/files?pageSize=20")).await?;
            let files = arr(&list["data"]);
            files
                .iter()
                .filter(|f| f["isServerPack"] != true)
                .find(|f| f["releaseType"] == 1)
                .or_else(|| files.iter().find(|f| f["isServerPack"] != true))
                .cloned()
                .ok_or_else(|| Error::msg("modpack นี้ยังไม่มีไฟล์ให้ดาวน์โหลด"))?
        }
    };
    let url = s(&file["downloadUrl"]).filter(|u| u.starts_with("https://")).ok_or_else(|| {
        Error::msg("ผู้สร้าง modpack นี้ไม่อนุญาตให้ดาวน์โหลดผ่าน launcher อื่น — โหลดไฟล์ .zip จากเว็บ CurseForge แล้วนำเข้าเอง")
    })?;
    let zip_bytes = fetch_bytes(http, &url).await?;
    install_zip(http, zip_bytes, progress).await
}

/// ติดตั้งจากไฟล์ .zip ของ CurseForge (โหลดมาแล้ว หรือผู้เล่นโหลดเองจากเว็บ)
pub async fn install_zip(http: &reqwest::Client, zip_bytes: Vec<u8>, progress: &Progress) -> Result<CfInstall> {
    progress.report("modpack", 0, 0, true);
    let manifest = {
        let b = zip_bytes.clone();
        tokio::task::spawn_blocking(move || read_manifest(&b)).await.map_err(|e| Error::msg(e.to_string()))??
    };

    // ข้อมูลไฟล์และโปรเจกต์ของมอดทุกตัวใน pack (ขอครั้งละไม่เกิน 500 รายการ)
    let file_ids: Vec<u64> = manifest.files.iter().filter(|f| f.required).map(|f| f.file_id).collect();
    let mod_ids: Vec<u64> = manifest.files.iter().filter(|f| f.required).map(|f| f.project_id).collect();
    let mut files = HashMap::new();
    let mut mods = HashMap::new();
    for chunk in file_ids.chunks(500) {
        files.extend(map_by_id(post(http, "/mods/files", json!({"fileIds": chunk})).await?));
    }
    for chunk in mod_ids.chunks(500) {
        mods.extend(map_by_id(post(http, "/mods", json!({"modIds": chunk})).await?));
    }
    let (index, blocked) = build_index(&manifest, &files, &mods)?;
    let pack = {
        let prefix = format!("{}/", manifest.overrides);
        tokio::task::spawn_blocking(move || Pack::from_index(index, zip_bytes, vec![prefix]))
            .await
            .map_err(|e| Error::msg(e.to_string()))??
    };
    let mut inst = modpack::create_from_pack(http, &pack, None, progress).await?;
    inst.pack = Some(PackSource {
        url: None,
        name: pack.name().to_string(),
        version_id: pack.version_id().to_string(),
    });
    // เตรียมโฟลเดอร์ไว้ให้วางไฟล์ที่ต้องโหลดเอง
    for b in &blocked {
        let _ = std::fs::create_dir_all(instance::dir(&inst.id)?.join(&b.folder));
    }
    instance::save(&inst)?;
    Ok(CfInstall { instance: inst, blocked })
}

/// ไฟล์ zip นี้เป็น modpack ของ CurseForge หรือไม่ (มี manifest.json)
pub fn is_cf_zip(bytes: &[u8]) -> bool {
    zip::ZipArchive::new(Cursor::new(bytes)).is_ok_and(|mut z| z.by_name("manifest.json").is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_ids() {
        assert_eq!(loader_dependency("forge-47.3.0"), Some(("forge", "47.3.0".into())));
        assert_eq!(loader_dependency("fabric-0.16.9"), Some(("fabric-loader", "0.16.9".into())));
        assert_eq!(loader_dependency("neoforge-21.1.77"), Some(("neoforge", "21.1.77".into())));
        assert_eq!(loader_dependency("neoforge-1.20.1-47.1.106"), Some(("neoforge", "47.1.106".into())));
        assert_eq!(loader_dependency("quilt-0.26.0"), Some(("quilt-loader", "0.26.0".into())));
        assert_eq!(loader_dependency("liteloader-1"), None);
        assert_eq!(loader_dependency("forge"), None);
    }

    fn manifest() -> Manifest {
        serde_json::from_value(json!({
            "minecraft": {"version": "1.20.1", "modLoaders": [{"id": "forge-47.3.0", "primary": true}]},
            "manifestType": "minecraftModpack", "manifestVersion": 1, "name": "Test CF", "version": "2.0",
            "files": [
                {"projectID": 1, "fileID": 10, "required": true},
                {"projectID": 2, "fileID": 20, "required": true},
                {"projectID": 3, "fileID": 30, "required": true},
                {"projectID": 4, "fileID": 40, "required": false}
            ],
            "overrides": "overrides"
        }))
        .unwrap()
    }

    #[test]
    fn converts_manifest() {
        let files: HashMap<u64, Value> = [
            (10, json!({"id": 10, "fileName": "jei.jar", "downloadUrl": "https://edge.forgecdn.net/files/1/0/jei.jar",
                        "hashes": [{"algo": 2, "value": "md5"}, {"algo": 1, "value": "abc"}], "fileLength": 5})),
            (20, json!({"id": 20, "fileName": "pack.zip", "downloadUrl": "https://edge.forgecdn.net/files/2/0/pack.zip",
                        "hashes": [{"algo": 1, "value": "def"}]})),
            (30, json!({"id": 30, "fileName": "optifine.jar", "downloadUrl": null, "hashes": [{"algo": 1, "value": "x"}]})),
        ]
        .into();
        let mods: HashMap<u64, Value> = [
            (1, json!({"id": 1, "classId": 6, "name": "JEI"})),
            (2, json!({"id": 2, "classId": 12, "name": "Faithful"})),
            (3, json!({"id": 3, "classId": 6, "name": "OptiFine", "links": {"websiteUrl": "https://www.curseforge.com/minecraft/mc-mods/optifine/"}})),
        ]
        .into();
        let (index, blocked) = build_index(&manifest(), &files, &mods).unwrap();
        assert_eq!(index["dependencies"]["forge"], "47.3.0");
        assert_eq!(index["dependencies"]["minecraft"], "1.20.1");
        assert_eq!(index["versionId"], "2.0");
        let paths: Vec<&str> = index["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap()).collect();
        assert_eq!(paths, ["mods/jei.jar", "resourcepacks/pack.zip"]);
        assert_eq!(index["files"][0]["hashes"]["sha1"], "abc");
        assert_eq!(
            blocked,
            [BlockedFile {
                name: "OptiFine".into(),
                file_name: "optifine.jar".into(),
                folder: "mods".into(),
                url: "https://www.curseforge.com/minecraft/mc-mods/optifine/files/30".into(),
            }]
        );
        // index ที่สร้างต้องอ่านกลับเป็น Pack ได้
        let pack = Pack::from_index(index, zip_with(&[("overrides/config/a.txt", "x")]), vec!["overrides/".into()]).unwrap();
        assert_eq!(pack.name(), "Test CF");
        assert_eq!(pack.target().unwrap().loader, "forge");
    }

    #[test]
    fn rejects_bad_file_name() {
        let files: HashMap<u64, Value> =
            [(10, json!({"id": 10, "fileName": "../evil.jar", "downloadUrl": "https://x/y", "hashes": [{"algo": 1, "value": "a"}]}))].into();
        let mut m = manifest();
        m.files.truncate(1);
        assert!(build_index(&m, &files, &HashMap::new()).is_err());
    }

    fn zip_with(entries: &[(&str, &str)]) -> Vec<u8> {
        use std::io::Write;
        let mut buf = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            for (name, body) in entries {
                z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(body.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn reads_manifest() {
        let bytes = zip_with(&[(
            "manifest.json",
            r#"{"minecraft":{"version":"1.21.1","modLoaders":[{"id":"neoforge-21.1.1","primary":true}]},"name":"P","files":[],"overrides":"ov"}"#,
        )]);
        let m = read_manifest(&bytes).unwrap();
        assert_eq!(m.overrides, "ov");
        assert!(read_manifest(&zip_with(&[("manifest.json", r#"{"minecraft":{"version":"1"},"name":"P","overrides":"../x"}"#)])).is_err());
        assert!(read_manifest(&zip_with(&[("a.txt", "x")])).is_err());
    }

    #[test]
    fn parses_file_version() {
        let v = version(&json!({"id": 5, "displayName": "Pack 1.2", "releaseType": 2,
            "gameVersions": ["1.20.1", "Forge", "Client"], "fileDate": "2026-01-01", "downloadCount": 3,
            "fileName": "pack.zip", "fileLength": 10, "downloadUrl": null}));
        assert_eq!(v.game_versions, ["1.20.1"]);
        assert_eq!(v.loaders, ["forge"]);
        assert_eq!(v.version_type, "beta");
        assert!(!v.downloadable);
    }
}
