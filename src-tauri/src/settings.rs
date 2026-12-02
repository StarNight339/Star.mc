//! การตั้งค่าหลักของ launcher (ค่าเริ่มต้นของทุก instance) เก็บที่ settings.json
use crate::error::Result;
use crate::paths;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub ram_mb: u32,
    /// None = ให้ launcher เลือก Java ที่ถูกเวอร์ชันให้อัตโนมัติ
    pub java_path: Option<String>,
    pub jvm_args: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// ย่อหน้าต่าง launcher ตอนเกมเปิด และเด้งกลับมาตอนเกมปิด
    pub minimize_on_launch: bool,
    pub show_snapshots: bool,
    /// Azure App Registration Client ID (ถ้าไม่ได้ฝังไว้ตอน build)
    pub ms_client_id: Option<String>,
    /// เซิร์ฟเวอร์ที่บันทึกไว้ (แสดงสถานะที่หน้าแรก)
    pub servers: Vec<SavedServer>,
    /// ภาพพื้นหลังหน้าแรก: ชื่อไฟล์ใน backgrounds/ (None = พื้นหลังดาวเดิม)
    pub background: Option<String>,
    /// ความมืดของ overlay บนพื้นหลัง 0–90 (%)
    pub background_dim: u8,
    /// เบลอพื้นหลัง 0–20 (px)
    pub background_blur: u8,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SavedServer {
    pub name: String,
    pub address: String,
    /// instance ที่ใช้เข้าเซิร์ฟเวอร์นี้ (None = instance ที่เลือกอยู่)
    #[serde(default)]
    pub instance_id: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ram_mb: 4096,
            java_path: None,
            jvm_args: String::new(),
            width: None,
            height: None,
            minimize_on_launch: true,
            show_snapshots: false,
            ms_client_id: None,
            servers: Vec::new(),
            background: None,
            background_dim: 40,
            background_blur: 0,
        }
    }
}

fn path() -> std::path::PathBuf {
    paths::root().join("settings.json")
}

/// ไฟล์ไม่มีหรือเสีย → ใช้ค่าเริ่มต้น
pub fn load() -> Settings {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save(s: &Settings) -> Result<()> {
    std::fs::create_dir_all(paths::root())?;
    std::fs::write(path(), serde_json::to_string_pretty(s)?)?;
    Ok(())
}
