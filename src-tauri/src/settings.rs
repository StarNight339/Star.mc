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
    /// เกมแครชแบบที่เปิดใหม่แล้วเล่นต่อได้ → เปิดเกมใหม่ให้อัตโนมัติ
    pub auto_restart: bool,
    /// Azure App Registration Client ID (ถ้าไม่ได้ฝังไว้ตอน build)
    pub ms_client_id: Option<String>,
    /// CurseForge API key (ถ้าไม่ได้ฝังไว้ตอน build) ใช้ค้นหา/ติดตั้ง modpack จาก CurseForge
    pub curseforge_key: Option<String>,
    /// เซิร์ฟเวอร์ที่บันทึกไว้ (แสดงสถานะที่หน้าแรก)
    pub servers: Vec<SavedServer>,
    /// ภาพพื้นหลังหน้าแรก: ชื่อไฟล์ใน backgrounds/ (None = พื้นหลังดาวเดิม)
    pub background: Option<String>,
    /// ความมืดของ overlay บนพื้นหลัง 0–90 (%)
    pub background_dim: u8,
    /// เบลอพื้นหลัง 0–20 (px)
    pub background_blur: u8,
    /// ปรับแต่งรูปลักษณ์: ข้อความหน้าหลัก ฟอนต์ และสีปุ่ม
    pub appearance: Appearance,
}

/// ค่า None = ใช้ค่าเริ่มต้นของ launcher
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Appearance {
    /// ชื่อฟอนต์ที่ติดตั้งในเครื่อง
    pub font: Option<String>,
    /// ขนาดตัวอักษร 80–130 (%)
    pub font_scale: u16,
    /// สีหลักของปุ่ม/ไฮไลต์ (#rrggbb)
    pub accent: Option<String>,
    /// สีรอง ใช้ไล่สีคู่กับสีหลัก (#rrggbb)
    pub accent2: Option<String>,
    pub greeting: Option<String>,
    pub title: Option<String>,
    pub tagline: Option<String>,
    pub play_label: Option<String>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            font: None,
            font_scale: 100,
            accent: None,
            accent2: None,
            greeting: None,
            title: None,
            tagline: None,
            play_label: None,
        }
    }
}

impl Appearance {
    /// ตัดช่องว่าง ค่าว่าง → None, จำกัดความยาว และตรวจรูปแบบสี
    pub fn sanitize(&mut self) {
        fn text(v: &mut Option<String>, max: usize) {
            *v = v
                .take()
                .map(|t| t.trim().chars().take(max).collect::<String>())
                .filter(|t| !t.is_empty());
        }
        fn color(v: &mut Option<String>) {
            let ok = v.as_deref().is_some_and(|c| {
                c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
            });
            if !ok {
                *v = None;
            }
        }
        text(&mut self.font, 64);
        if let Some(f) = &mut self.font {
            f.retain(|c| !matches!(c, '"' | '\\' | ';' | '{' | '}'));
        }
        text(&mut self.font, 64);
        self.font_scale = self.font_scale.clamp(80, 130);
        color(&mut self.accent);
        color(&mut self.accent2);
        text(&mut self.greeting, 40);
        text(&mut self.title, 40);
        text(&mut self.tagline, 200);
        text(&mut self.play_label, 16);
    }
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
            auto_restart: true,
            ms_client_id: None,
            curseforge_key: None,
            servers: Vec::new(),
            background: None,
            background_dim: 40,
            background_blur: 0,
            appearance: Appearance::default(),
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
