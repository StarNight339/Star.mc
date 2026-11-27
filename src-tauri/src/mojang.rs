//! โครงสร้างข้อมูลของ Mojang: version manifest และ version JSON
use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Manifest {
    pub latest: Latest,
    pub versions: Vec<VersionEntry>,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Latest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub sha1: String,
    pub release_time: String,
}

pub async fn fetch_manifest(client: &reqwest::Client) -> Result<Manifest> {
    Ok(client
        .get(MANIFEST_URL)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

impl Manifest {
    pub fn find(&self, id: &str) -> Result<&VersionEntry> {
        self.versions
            .iter()
            .find(|v| v.id == id)
            .ok_or_else(|| Error::msg(format!("ไม่พบเวอร์ชัน {id}")))
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    /// Fabric/Forge: สืบทอดจากเวอร์ชัน vanilla (ใช้ merge_inherited รวมกัน)
    pub inherits_from: Option<String>,
    #[serde(default)]
    pub main_class: String,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// รูปแบบเก่า (ก่อน 1.13)
    pub minecraft_arguments: Option<String>,
    /// รูปแบบใหม่ (1.13+)
    pub arguments: Option<Arguments>,
    pub asset_index: Option<AssetIndexRef>,
    pub assets: Option<String>,
    pub downloads: Option<Downloads>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    pub java_version: Option<JavaVersion>,
    pub logging: Option<Logging>,
    /// เวอร์ชันที่เป็นเจ้าของ client jar (vanilla) เมื่อ merge แล้ว
    #[serde(skip)]
    pub client_jar_owner: Option<String>,
}

/// ตัวตนของ library ไม่รวมเวอร์ชัน: group:artifact[:classifier]
fn library_key(name: &str) -> String {
    let coord = name.split('@').next().unwrap_or(name);
    let p: Vec<&str> = coord.split(':').collect();
    match p.len() {
        0..=2 => coord.to_string(),
        3 => format!("{}:{}", p[0], p[1]),
        _ => format!("{}:{}:{}", p[0], p[1], p[3]),
    }
}

impl VersionJson {
    /// รวม version ของ loader (child) เข้ากับ vanilla (parent) แบบเดียวกับ launcher ทางการ
    pub fn merge_inherited(parent: VersionJson, child: VersionJson) -> VersionJson {
        // library ของ child มาก่อน และทับตัวเดียวกันของ parent (เช่น asm/guava เวอร์ชันใหม่กว่า)
        let mut seen = std::collections::HashSet::new();
        let libraries = child
            .libraries
            .into_iter()
            .chain(parent.libraries)
            .filter(|l| seen.insert(library_key(&l.name)))
            .collect();

        let arguments = match (parent.arguments, child.arguments) {
            (Some(p), Some(c)) => Some(Arguments {
                game: p.game.into_iter().chain(c.game).collect(),
                jvm: p.jvm.into_iter().chain(c.jvm).collect(),
            }),
            (p, c) => c.or(p),
        };

        VersionJson {
            client_jar_owner: Some(parent.client_jar_owner.unwrap_or_else(|| parent.id.clone())),
            id: child.id,
            inherits_from: None,
            main_class: if child.main_class.is_empty() { parent.main_class } else { child.main_class },
            kind: child.kind.or(parent.kind),
            // Forge เก่า: minecraftArguments ของ child คือชุดเต็ม
            minecraft_arguments: child.minecraft_arguments.or(parent.minecraft_arguments),
            arguments,
            asset_index: child.asset_index.or(parent.asset_index),
            assets: child.assets.or(parent.assets),
            downloads: parent.downloads.or(child.downloads),
            libraries,
            java_version: child.java_version.or(parent.java_version),
            logging: child.logging.or(parent.logging),
        }
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Arg>,
    #[serde(default)]
    pub jvm: Vec<Arg>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum Arg {
    Plain(String),
    Ruled { rules: Vec<Rule>, value: ArgValue },
}

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

impl ArgValue {
    pub fn values(&self) -> Vec<String> {
        match self {
            ArgValue::One(s) => vec![s.clone()],
            ArgValue::Many(v) => v.clone(),
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct Rule {
    pub action: String,
    pub os: Option<OsRule>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
    #[allow(dead_code)] // regex ของ os.version: Windows 10/11 ถือว่าตรงเสมอ
    pub version: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
    pub sha1: String,
    pub size: Option<u64>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Downloads {
    pub client: Option<DownloadInfo>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct DownloadInfo {
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub path: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Library {
    pub name: String,
    pub downloads: Option<LibDownloads>,
    /// maven repo (ใช้กับ Fabric/Forge ที่ไม่มี downloads)
    pub url: Option<String>,
    pub rules: Option<Vec<Rule>>,
    /// natives แบบเก่า: { "windows": "natives-windows-${arch}" }
    pub natives: Option<HashMap<String, String>>,
    /// Fabric/Quilt ใส่ sha1/size ไว้ตรงนี้แทน downloads.artifact
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LibDownloads {
    pub artifact: Option<DownloadInfo>,
    pub classifiers: Option<HashMap<String, DownloadInfo>>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub component: String,
    pub major_version: u32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LogFile,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LogFile {
    pub id: String,
    pub url: String,
    pub sha1: String,
    pub size: Option<u64>,
}

#[derive(Deserialize, Debug)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Deserialize, Debug)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}
