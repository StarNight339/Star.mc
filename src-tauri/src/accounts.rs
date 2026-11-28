//! บัญชี Microsoft ที่ล็อกอินไว้: เก็บใน accounts.dat (JSON ที่เข้ารหัสด้วย DPAPI ทั้งไฟล์)
use crate::auth::{self, Session};
use crate::error::{Error, Result};
use crate::{instance, paths, secure};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

/// ต่ออายุ Minecraft token ล่วงหน้าถ้าเหลือน้อยกว่านี้ (วินาที)
const REFRESH_MARGIN: u64 = 600;

static LOCK: Mutex<()> = Mutex::const_new(());

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StoredAccount {
    pub uuid: String,
    pub name: String,
    pub xuid: String,
    pub skin_url: Option<String>,
    pub mc_token: String,
    pub mc_expires_at: u64,
    pub ms_refresh: String,
    /// ผ่านการตรวจ entitlements แล้ว (บัญชีที่บันทึกไว้ก่อนมีการตรวจจะเป็น false จนกว่าจะต่ออายุ)
    #[serde(default)]
    pub owns_game: bool,
}

#[derive(Serialize, Deserialize, Default, Debug)]
struct Store {
    active: Option<String>,
    accounts: Vec<StoredAccount>,
}

/// ข้อมูลที่ส่งให้ UI ได้ (ไม่มี token)
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublicAccount {
    pub uuid: String,
    pub name: String,
    pub skin_url: Option<String>,
    pub active: bool,
    pub owns_game: bool,
}

/// Azure Client ID เริ่มต้นของ Star.mc (ไม่ใช่ความลับ — public client + PKCE)
const DEFAULT_CLIENT_ID: &str = "097cf47c-30fd-40c9-abca-d3284816f98f";

/// Azure Client ID: env ตอน build (STARMC_MS_CLIENT_ID) > หน้าตั้งค่า > ค่าเริ่มต้น
pub fn client_id() -> Result<String> {
    if let Some(id) = option_env!("STARMC_MS_CLIENT_ID").filter(|s| !s.is_empty()) {
        return Ok(id.to_string());
    }
    Ok(crate::settings::load()
        .ms_client_id
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| DEFAULT_CLIENT_ID.to_string()))
}

fn file() -> std::path::PathBuf {
    paths::root().join("accounts.dat")
}

fn load() -> Store {
    let Ok(bytes) = std::fs::read(file()) else {
        return Store::default();
    };
    secure::unprotect(&bytes)
        .ok()
        .and_then(|plain| serde_json::from_slice(&plain).ok())
        .unwrap_or_default()
}

fn save(store: &Store) -> Result<()> {
    std::fs::create_dir_all(paths::root())?;
    let enc = secure::protect(&serde_json::to_vec(store)?)?;
    let tmp = file().with_file_name("accounts.dat.tmp");
    std::fs::write(&tmp, enc)?;
    std::fs::rename(tmp, file())?;
    Ok(())
}

fn public(store: &Store) -> Vec<PublicAccount> {
    store
        .accounts
        .iter()
        .map(|a| PublicAccount {
            uuid: a.uuid.clone(),
            name: a.name.clone(),
            skin_url: a.skin_url.clone(),
            active: store.active.as_deref() == Some(a.uuid.as_str()),
            owns_game: a.owns_game,
        })
        .collect()
}

fn from_session(s: Session) -> StoredAccount {
    StoredAccount {
        uuid: s.uuid,
        name: s.name,
        xuid: s.xuid,
        skin_url: s.skin_url,
        mc_token: s.mc_access_token,
        mc_expires_at: s.mc_expires_at,
        ms_refresh: s.ms_refresh_token,
        // minecraft_session ตรวจ entitlements แล้ว ถึงตรงนี้ได้แปลว่ามีเกม
        owns_game: true,
    }
}

/// เล่นออฟไลน์ได้เฉพาะเมื่อเคยล็อกอินบัญชีที่มี Minecraft: Java Edition บนเครื่องนี้
pub async fn can_play_offline() -> bool {
    let _g = LOCK.lock().await;
    load().accounts.iter().any(|a| a.owns_game)
}

pub async fn list() -> Vec<PublicAccount> {
    let _g = LOCK.lock().await;
    public(&load())
}

/// เพิ่ม/อัปเดตบัญชีจากการล็อกอินใหม่ และตั้งเป็นบัญชีที่ใช้งาน
pub async fn upsert(session: Session) -> Result<PublicAccount> {
    let _g = LOCK.lock().await;
    let mut store = load();
    let acc = from_session(session);
    let uuid = acc.uuid.clone();
    store.accounts.retain(|a| a.uuid != uuid);
    store.accounts.push(acc);
    store.active = Some(uuid.clone());
    save(&store)?;
    Ok(public(&store).into_iter().find(|a| a.uuid == uuid).unwrap())
}

pub async fn remove(uuid: &str) -> Result<()> {
    let _g = LOCK.lock().await;
    let mut store = load();
    store.accounts.retain(|a| a.uuid != uuid);
    if store.active.as_deref() == Some(uuid) {
        store.active = store.accounts.first().map(|a| a.uuid.clone());
    }
    save(&store)
}

pub async fn set_active(uuid: &str) -> Result<()> {
    let _g = LOCK.lock().await;
    let mut store = load();
    if !store.accounts.iter().any(|a| a.uuid == uuid) {
        return Err(Error::msg("ไม่พบบัญชีนี้"));
    }
    store.active = Some(uuid.to_string());
    save(&store)
}

/// บัญชีที่ใช้งานอยู่ พร้อม token ที่ยังไม่หมดอายุ (ต่ออายุให้ถ้าใกล้หมด)
pub async fn active(http: &reqwest::Client) -> Result<Option<StoredAccount>> {
    let _g = LOCK.lock().await;
    let mut store = load();
    let Some(uuid) = store.active.clone() else { return Ok(None) };
    let Some(acc) = store.accounts.iter().find(|a| a.uuid == uuid).cloned() else {
        return Ok(None);
    };
    if acc.mc_expires_at > instance::now() + REFRESH_MARGIN {
        return Ok(Some(acc));
    }

    let cid = client_id()?;
    let (ms_access, ms_refresh) = auth::refresh_ms(http, &cid, &acc.ms_refresh)
        .await
        .map_err(|e| Error::msg(format!("ต่ออายุการล็อกอินไม่สำเร็จ ลองล็อกอินใหม่ ({e})")))?;
    let fresh = from_session(auth::minecraft_session(http, &ms_access, ms_refresh).await?);
    store.accounts.retain(|a| a.uuid != fresh.uuid);
    store.accounts.push(fresh.clone());
    save(&store)?;
    Ok(Some(fresh))
}
