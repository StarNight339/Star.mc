//! ล้างไฟล์ที่ไม่มี instance ไหนใช้แล้ว: เวอร์ชันเกม, ไลบรารี, assets, Java, installer ของ mod loader และไฟล์ดาวน์โหลดค้าง
//!
//! คิดจาก instance ที่มีอยู่ทั้งหมด: เวอร์ชันที่ instance ใช้ (รวม loader) จะถูกเก็บไว้
//! แล้วไลบรารี/assets/Java ที่เวอร์ชันเหล่านั้นอ้างถึงก็จะถูกเก็บไว้ด้วย ที่เหลือคือของที่ลบได้
//! ไฟล์ที่ลบไปถ้าต้องใช้อีก launcher จะดาวน์โหลดให้ใหม่ตอนกดเล่น
use crate::error::{Error, Result};
use crate::instance::{self, Instance};
use crate::worlds::walk_files;
use crate::{paths, settings};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// ไฟล์ที่ installer ของ Forge/NeoForge สร้างเองในเครื่อง (ไม่อยู่ใน version JSON)
/// เก็บไว้เสมอถ้ายังมี instance ที่ใช้ Forge/NeoForge
const FORGE_GENERATED: [&str; 4] = ["net/minecraftforge/", "net/neoforged/", "net/minecraft/", "de/oceanlabs/mcp/"];

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: &'static str,
    pub label: &'static str,
    pub files: u64,
    pub bytes: u64,
    /// ชื่อรายการที่จะลบ (เช่น เวอร์ชัน/Java) แสดงให้ผู้ใช้เห็น
    pub items: Vec<String>,
}

#[derive(Serialize, Debug, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct CleanResult {
    pub files: u64,
    pub bytes: u64,
}

/// สิ่งที่ลบได้ในแต่ละหมวด (path ที่เป็นโฟลเดอร์จะถูกลบทั้งโฟลเดอร์)
#[derive(Default, Debug)]
struct Plan {
    versions: Vec<PathBuf>,
    libraries: Vec<PathBuf>,
    assets: Vec<PathBuf>,
    runtimes: Vec<PathBuf>,
    cache: Vec<PathBuf>,
    temp: Vec<PathBuf>,
}

const CATEGORIES: [(&str, &str); 6] = [
    ("versions", "เวอร์ชันเกมที่ไม่มี Instance ใช้"),
    ("libraries", "ไลบรารีที่ไม่ได้ใช้"),
    ("assets", "ทรัพยากรของเกม (assets) ที่ไม่ได้ใช้"),
    ("runtimes", "Java ที่ไม่ได้ใช้"),
    ("cache", "ไฟล์ติดตั้ง Mod loader ที่ไม่ได้ใช้"),
    ("temp", "ไฟล์ดาวน์โหลดที่ค้างอยู่"),
];

impl Plan {
    fn get(&self, id: &str) -> &[PathBuf] {
        match id {
            "versions" => &self.versions,
            "libraries" => &self.libraries,
            "assets" => &self.assets,
            "runtimes" => &self.runtimes,
            "cache" => &self.cache,
            "temp" => &self.temp,
            _ => &[],
        }
    }
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn dir_names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|it| {
            it.flatten()
                .filter(|e| e.path().is_dir())
                .filter_map(|e| e.file_name().to_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn is_forge_like(loader: &str) -> bool {
    loader == "forge" || loader == "neoforge"
}

/// id ของเวอร์ชันที่ instance ใช้ (รวม vanilla ที่ loader สืบทอด)
fn kept_versions(instances: &[Instance], jsons: &HashMap<String, Value>) -> HashSet<String> {
    let mut keep = HashSet::new();
    for inst in instances {
        keep.insert(inst.version.clone());
        let Some(lv) = inst.loader_version.as_deref() else { continue };
        match inst.loader.as_str() {
            "fabric" | "quilt" => {
                keep.insert(format!("{}-loader-{lv}-{}", inst.loader, inst.version));
            }
            // id ของ Forge/NeoForge มาจาก installer เช่น 1.20.1-forge-47.3.0, neoforge-21.1.77
            l if is_forge_like(l) => {
                for (id, v) in jsons {
                    if id.contains(lv) && v["inheritsFrom"].as_str() == Some(inst.version.as_str()) {
                        keep.insert(id.clone());
                    }
                }
            }
            _ => {}
        }
    }
    // เวอร์ชันแม่ที่ถูกสืบทอด
    let parents: Vec<String> = keep
        .iter()
        .filter_map(|id| jsons.get(id)?["inheritsFrom"].as_str().map(String::from))
        .collect();
    keep.extend(parents);
    keep
}

/// path (สัมพัทธ์กับ libraries/) ของทุกไฟล์ที่ version JSON อ้างถึง ไม่สนกฎ OS เพื่อความปลอดภัย
fn referenced_libraries(v: &Value, out: &mut HashSet<String>) {
    let Some(libs) = v["libraries"].as_array() else { return };
    for lib in libs {
        let name = lib["name"].as_str().unwrap_or_default();
        match lib["downloads"]["artifact"]["path"].as_str() {
            Some(p) => {
                out.insert(p.to_string());
            }
            None => {
                if let Some(p) = paths::maven_path(name) {
                    out.insert(p);
                }
            }
        }
        if let Some(cls) = lib["downloads"]["classifiers"].as_object() {
            out.extend(cls.values().filter_map(|c| c["path"].as_str().map(String::from)));
        }
        if let Some(natives) = lib["natives"].as_object() {
            for classifier in natives.values().filter_map(Value::as_str) {
                for arch in ["64", "32"] {
                    let c = classifier.replace("${arch}", arch);
                    out.extend(paths::maven_path(&format!("{name}:{c}")));
                }
            }
        }
    }
}

fn rel_slash(path: &Path, base: &Path) -> Option<String> {
    Some(path.strip_prefix(base).ok()?.to_string_lossy().replace('\\', "/"))
}

fn plan() -> Result<Plan> {
    let root = paths::root();
    let instances = instance::list()?;
    let cfg = settings::load();
    let mut plan = Plan::default();

    // ---------- เวอร์ชัน ----------
    let versions_dir = root.join("versions");
    let all_ids = dir_names(&versions_dir);
    let jsons: HashMap<String, Value> = all_ids
        .iter()
        .filter_map(|id| Some((id.clone(), read_json(&paths::version_json(id))?)))
        .collect();
    let keep = kept_versions(&instances, &jsons);
    for id in &all_ids {
        if !keep.contains(id) {
            plan.versions.push(versions_dir.join(id));
        }
    }
    let kept_jsons: Vec<&Value> = jsons.iter().filter(|(id, _)| keep.contains(*id)).map(|(_, v)| v).collect();

    // ---------- ไลบรารี ----------
    let mut libs = HashSet::new();
    for v in &kept_jsons {
        referenced_libraries(v, &mut libs);
    }
    let forge_in_use = instances.iter().any(|i| is_forge_like(&i.loader));
    let lib_dir = paths::libraries();
    for (path, _) in walk_files(&lib_dir) {
        let Some(rel) = rel_slash(&path, &lib_dir) else { continue };
        if rel.ends_with(".part") {
            continue; // หมวด temp
        }
        if forge_in_use && FORGE_GENERATED.iter().any(|p| rel.starts_with(p)) {
            continue;
        }
        if !libs.contains(&rel) {
            plan.libraries.push(path);
        }
    }

    // ---------- assets ----------
    let assets = paths::assets();
    let kept_indexes: HashSet<String> = kept_jsons
        .iter()
        .filter_map(|v| v["assetIndex"]["id"].as_str().map(String::from))
        .collect();
    let kept_logs: HashSet<String> = kept_jsons
        .iter()
        .filter_map(|v| v["logging"]["client"]["file"]["id"].as_str().map(String::from))
        .collect();
    let mut objects = HashSet::new();
    let mut indexes_ok = true;
    for id in &kept_indexes {
        let path = assets.join("indexes").join(format!("{id}.json"));
        if !path.exists() {
            continue; // ยังไม่เคยติดตั้ง: ใช้ object ไหนก็โหลดใหม่ได้
        }
        match read_json(&path) {
            Some(idx) => {
                if let Some(objs) = idx["objects"].as_object() {
                    objects.extend(objs.values().filter_map(|o| o["hash"].as_str().map(String::from)));
                }
            }
            // index อ่านไม่ได้: ไม่รู้ว่าใช้ object ไหนบ้าง จึงไม่ลบ object เลย
            None => indexes_ok = false,
        }
    }
    if indexes_ok {
        for (path, _) in walk_files(&assets.join("objects")) {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if !name.ends_with(".part") && !objects.contains(&name) {
                plan.assets.push(path);
            }
        }
    }
    if let Ok(it) = std::fs::read_dir(assets.join("indexes")) {
        for e in it.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(id) = name.strip_suffix(".json")
                && !kept_indexes.contains(id)
            {
                plan.assets.push(e.path());
            }
        }
    }
    for id in dir_names(&assets.join("virtual")) {
        if !kept_indexes.contains(&id) {
            plan.assets.push(assets.join("virtual").join(id));
        }
    }
    if let Ok(it) = std::fs::read_dir(assets.join("log_configs")) {
        for e in it.flatten() {
            if !kept_logs.contains(&*e.file_name().to_string_lossy()) && e.path().is_file() {
                plan.assets.push(e.path());
            }
        }
    }

    // ---------- Java ----------
    let runtimes = paths::runtimes();
    let mut kept_runtimes: HashSet<String> = kept_jsons
        .iter()
        .filter(|v| v["inheritsFrom"].is_null())
        .map(|v| v["javaVersion"]["component"].as_str().unwrap_or("jre-legacy").to_string())
        .collect();
    // Java ที่ผู้ใช้เลือกเอง (path อยู่ใน runtimes/)
    let custom: Vec<String> = instances
        .iter()
        .filter_map(|i| i.java_path.clone())
        .chain(cfg.java_path.clone())
        .collect();
    for comp in dir_names(&runtimes) {
        let dir = runtimes.join(&comp);
        if custom.iter().any(|p| Path::new(p).starts_with(&dir)) {
            kept_runtimes.insert(comp.clone());
        }
        if !kept_runtimes.contains(&comp) {
            plan.runtimes.push(dir);
        }
    }

    // ---------- installer ของ Forge/NeoForge ----------
    let forge_versions: Vec<&str> = instances
        .iter()
        .filter(|i| is_forge_like(&i.loader))
        .filter_map(|i| i.loader_version.as_deref())
        .collect();
    if let Ok(it) = std::fs::read_dir(root.join("cache").join("installers")) {
        for e in it.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.path().is_file() && !forge_versions.iter().any(|lv| name.contains(&format!("-{lv}-"))) {
                plan.cache.push(e.path());
            }
        }
    }

    // ---------- ไฟล์ .part ที่ค้างจากการดาวน์โหลดที่ไม่เสร็จ ----------
    let mut temp_roots = vec![lib_dir.clone(), assets.clone(), runtimes.clone(), versions_dir.clone(), root.join("cache")];
    for inst in &instances {
        if let Ok(d) = instance::dir(&inst.id) {
            temp_roots.extend(["mods", "resourcepacks", "shaderpacks"].map(|s| d.join(s)));
        }
    }
    for dir in temp_roots {
        for (path, _) in walk_files(&dir) {
            if path.extension().is_some_and(|e| e == "part") {
                plan.temp.push(path);
            }
        }
    }
    Ok(plan)
}

fn size_of(path: &Path) -> (u64, u64) {
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() => {
            let files = walk_files(path);
            (files.len() as u64, files.iter().map(|(_, s)| s).sum())
        }
        Ok(m) => (1, m.len()),
        Err(_) => (0, 0),
    }
}

pub fn scan() -> Result<Vec<Category>> {
    let plan = plan()?;
    Ok(CATEGORIES
        .iter()
        .map(|(id, label)| {
            let paths = plan.get(id);
            let (files, bytes) = paths.iter().map(|p| size_of(p)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            let items = match *id {
                "versions" | "runtimes" => paths
                    .iter()
                    .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                    .collect(),
                _ => vec![],
            };
            Category { id, label, files, bytes, items }
        })
        .collect())
}

/// ลบโฟลเดอร์ว่างที่เหลือ (ไม่ลบตัว `dir` เอง)
fn prune_empty(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            prune_empty(&p);
            let _ = std::fs::remove_dir(&p); // ลบได้เฉพาะโฟลเดอร์ว่าง
        }
    }
}

/// ลบหมวดที่เลือก (คำนวณใหม่ทุกครั้ง ไม่เชื่อรายการจาก UI)
pub fn clean(ids: &[String]) -> Result<CleanResult> {
    if let Some(bad) = ids.iter().find(|id| !CATEGORIES.iter().any(|(c, _)| c == id)) {
        return Err(Error::msg(format!("ไม่รู้จักหมวด {bad}")));
    }
    let plan = plan()?;
    let root = paths::root();
    let mut result = CleanResult::default();
    for id in ids {
        for path in plan.get(id) {
            // กันพลาด: ลบได้เฉพาะของในโฟลเดอร์ข้อมูลของ launcher
            if !path.starts_with(root) || path == root {
                continue;
            }
            let (files, bytes) = size_of(path);
            let removed = if path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                std::fs::remove_dir_all(path)
            } else {
                std::fs::remove_file(path)
            };
            if removed.is_ok() {
                result.files += files;
                result.bytes += bytes;
            }
        }
    }
    prune_empty(&paths::libraries());
    prune_empty(&paths::assets().join("objects"));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn inst(version: &str, loader: &str, lv: Option<&str>) -> Instance {
        serde_json::from_value(json!({"id":"t","name":"t","version":version,"loader":loader,"loaderVersion":lv})).unwrap()
    }

    #[test]
    fn keeps_versions_in_use() {
        let jsons: HashMap<String, Value> = [
            ("1.20.1", json!({})),
            ("1.21.1", json!({})),
            ("1.19.2", json!({})),
            ("fabric-loader-0.16.9-1.21.1", json!({"inheritsFrom":"1.21.1"})),
            ("fabric-loader-0.15.0-1.21.1", json!({"inheritsFrom":"1.21.1"})),
            ("1.20.1-forge-47.3.0", json!({"inheritsFrom":"1.20.1"})),
            ("1.20.1-forge-47.2.0", json!({"inheritsFrom":"1.20.1"})),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        let keep = kept_versions(
            &[inst("1.21.1", "fabric", Some("0.16.9")), inst("1.20.1", "forge", Some("47.3.0"))],
            &jsons,
        );
        let mut k: Vec<_> = keep.into_iter().collect();
        k.sort();
        assert_eq!(k, ["1.20.1", "1.20.1-forge-47.3.0", "1.21.1", "fabric-loader-0.16.9-1.21.1"]);
    }

    #[test]
    fn library_paths() {
        let v = json!({"libraries":[
            {"name":"a.b:c:1.0","downloads":{"artifact":{"path":"a/b/c/1.0/c-1.0.jar"},
                "classifiers":{"natives-windows":{"path":"a/b/c/1.0/c-1.0-natives-windows.jar"}}}},
            {"name":"net.fabricmc:fabric-loader:0.16.9"},
            {"name":"org.lwjgl:lwjgl:2.9","natives":{"windows":"natives-windows-${arch}"}}
        ]});
        let mut out = HashSet::new();
        referenced_libraries(&v, &mut out);
        assert!(out.contains("a/b/c/1.0/c-1.0.jar"));
        assert!(out.contains("a/b/c/1.0/c-1.0-natives-windows.jar"));
        assert!(out.contains("net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar"));
        assert!(out.contains("org/lwjgl/lwjgl/2.9/lwjgl-2.9-natives-windows-64.jar"));
    }
    /// `XDG_DATA_HOME=/tmp/starmc-e2e cargo test sandbox_ -- --ignored` (Linux)
    #[test]
    #[ignore]
    fn sandbox_cleanup() {
        let root = paths::root().clone();
        assert!(root.to_string_lossy().contains("starmc-e2e"), "ต้องรันในโฟลเดอร์ทดลองเท่านั้น");
        let w = |rel: &str, body: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
        };
        w("versions/1.21.1/1.21.1.json", r#"{"assetIndex":{"id":"17"},"javaVersion":{"component":"java-runtime-delta"},
            "libraries":[{"name":"com.mojang:brigadier:1.3.10","downloads":{"artifact":{"path":"com/mojang/brigadier/1.3.10/brigadier-1.3.10.jar"}}}]}"#);
        w("versions/1.21.1/1.21.1.jar", "jar");
        w("versions/fabric-loader-0.16.9-1.21.1/fabric-loader-0.16.9-1.21.1.json",
            r#"{"inheritsFrom":"1.21.1","libraries":[{"name":"net.fabricmc:fabric-loader:0.16.9"}]}"#);
        w("versions/1.8.9/1.8.9.json", r#"{"assetIndex":{"id":"1.8"},"libraries":[{"name":"old:lib:1.0"}]}"#);
        w("versions/1.8.9/1.8.9.jar", "old jar");
        w("libraries/com/mojang/brigadier/1.3.10/brigadier-1.3.10.jar", "keep");
        w("libraries/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar", "keep");
        w("libraries/old/lib/1.0/lib-1.0.jar", "drop");
        w("libraries/x/y.jar.3.part", "temp");
        w("assets/indexes/17.json", r#"{"objects":{"a":{"hash":"aa11","size":1}}}"#);
        w("assets/indexes/1.8.json", r#"{"objects":{"b":{"hash":"bb22","size":1}}}"#);
        w("assets/objects/aa/aa11", "k");
        w("assets/objects/bb/bb22", "d");
        w("runtimes/java-runtime-delta/bin/javaw.exe", "k");
        w("runtimes/jre-legacy/bin/javaw.exe", "d");
        w("cache/installers/forge-1.20.1-47.3.0-installer.jar", "d");
        let inst = instance::create("E2E Cleanup", "1.21.1", "fabric", Some("0.16.9".into())).unwrap();

        let cats = scan().unwrap();
        let get = |id: &str| cats.iter().find(|c| c.id == id).unwrap().clone();
        assert_eq!(get("versions").items, ["1.8.9"]);
        assert_eq!(get("libraries").files, 1);
        assert_eq!(get("assets").files, 2, "object bb22 + index 1.8.json");
        assert_eq!(get("runtimes").items, ["jre-legacy"]);
        assert_eq!(get("cache").files, 1);
        assert_eq!(get("temp").files, 1);

        let all: Vec<String> = CATEGORIES.iter().map(|(id, _)| id.to_string()).collect();
        let r = clean(&all).unwrap();
        assert!(r.files >= 8, "{r:?}");
        assert!(root.join("libraries/com/mojang/brigadier/1.3.10/brigadier-1.3.10.jar").exists());
        assert!(root.join("libraries/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar").exists());
        assert!(!root.join("libraries/old").exists(), "โฟลเดอร์ว่างต้องถูกลบด้วย");
        assert!(root.join("assets/objects/aa/aa11").exists());
        assert!(!root.join("assets/objects/bb").exists());
        assert!(root.join("versions/1.21.1/1.21.1.jar").exists());
        assert!(!root.join("versions/1.8.9").exists());
        assert!(root.join("runtimes/java-runtime-delta").exists());
        assert!(!root.join("runtimes/jre-legacy").exists());
        assert!(scan().unwrap().iter().all(|c| c.files == 0), "สแกนซ้ำต้องไม่เหลืออะไรให้ลบ");
        assert!(clean(&["../x".into()]).is_err());
        instance::delete(&inst.id).unwrap();
    }
}
