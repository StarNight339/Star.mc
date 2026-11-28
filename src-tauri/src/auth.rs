//! ล็อกอิน Microsoft → Xbox Live → XSTS → Minecraft
//! ใช้ OAuth authorization code + PKCE และรับ code ผ่าน http://localhost:<port> (loopback)
use crate::error::{Error, Result};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const AUTHORIZE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const TOKEN: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin offline_access";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

/// ผลลัพธ์ทั้งหมดจากการล็อกอิน
pub struct Session {
    pub ms_refresh_token: String,
    pub mc_access_token: String,
    /// วินาที unix ที่ token หมดอายุ
    pub mc_expires_at: u64,
    pub uuid: String,
    pub name: String,
    pub xuid: String,
    pub skin_url: Option<String>,
}

#[derive(Deserialize)]
struct MsToken {
    access_token: String,
    refresh_token: String,
}

fn random_url_safe(bytes: usize) -> Result<String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).map_err(|e| Error::msg(format!("สุ่มค่าไม่สำเร็จ: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(v) => {
                        out.push(v);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_param(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == key).then(|| url_decode(v))
    })
}

const DONE_HTML: &str = r#"<!doctype html><html lang="th"><meta charset="utf-8"><title>Star.mc</title>
<body style="font-family:Segoe UI,Leelawadee UI,sans-serif;background:#0b0d17;color:#e8eaf6;display:grid;place-items:center;height:100vh;margin:0">
<div style="text-align:center"><h1 style="margin:0 0 8px">✨ เข้าสู่ระบบแล้ว</h1><p style="color:#8a90ad">กลับไปที่ Star.mc ได้เลย ปิดแท็บนี้ได้</p></div></body></html>"#;

const FAIL_HTML: &str = r#"<!doctype html><html lang="th"><meta charset="utf-8"><title>Star.mc</title>
<body style="font-family:Segoe UI,Leelawadee UI,sans-serif;background:#0b0d17;color:#e8eaf6;display:grid;place-items:center;height:100vh;margin:0">
<div style="text-align:center"><h1 style="margin:0 0 8px">เข้าสู่ระบบไม่สำเร็จ</h1><p style="color:#8a90ad">กลับไปที่ Star.mc แล้วลองใหม่อีกครั้ง</p></div></body></html>"#;

/// เปิดเบราว์เซอร์ให้ผู้ใช้ล็อกอิน แล้วรอ code ที่ redirect กลับมาที่ localhost
/// `open_browser` รับ URL ไปเปิด (แยกออกมาเพื่อให้เทสต์ได้)
pub async fn authorize_interactive(
    client_id: &str,
    open_browser: impl FnOnce(&str) -> Result<()>,
) -> Result<(String, String, String)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let redirect = format!("http://localhost:{port}");
    let verifier = random_url_safe(48)?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state = random_url_safe(16)?;

    let url = format!(
        "{AUTHORIZE}?client_id={}&response_type=code&redirect_uri={}&scope={}&state={state}&code_challenge={challenge}&code_challenge_method=S256&prompt=select_account",
        url_encode(client_id),
        url_encode(&redirect),
        url_encode(SCOPE),
    );
    open_browser(&url)?;

    let wait = async {
        loop {
            let (mut sock, _) = listener.accept().await?;
            let mut buf = vec![0u8; 8192];
            let n = sock.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).into_owned();
            // บรรทัดแรก: GET /?code=...&state=... HTTP/1.1
            let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
            let query = path.split_once('?').map(|(_, q)| q.to_string()).unwrap_or_default();

            let code = query_param(&query, "code");
            let err = query_param(&query, "error_description").or_else(|| query_param(&query, "error"));
            if code.is_none() && err.is_none() {
                // favicon หรือคำขออื่น ๆ
                let _ = sock.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                continue;
            }
            let ok = code.is_some() && query_param(&query, "state").as_deref() == Some(state.as_str());
            let body = if ok { DONE_HTML } else { FAIL_HTML };
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = sock.write_all(resp.as_bytes()).await;
            let _ = sock.shutdown().await;

            return match (code, err) {
                (Some(c), _) if ok => Ok(c),
                (Some(_), _) => Err(Error::msg("state ไม่ตรง ยกเลิกการล็อกอินเพื่อความปลอดภัย")),
                (None, Some(e)) => Err(Error::msg(format!("Microsoft ปฏิเสธการล็อกอิน: {e}"))),
                (None, None) => unreachable!(),
            };
        }
    };
    let code = tokio::time::timeout(LOGIN_TIMEOUT, wait)
        .await
        .map_err(|_| Error::msg("หมดเวลารอการล็อกอิน (5 นาที)"))??;
    Ok((code, verifier, redirect))
}

async fn ms_token(http: &reqwest::Client, form: &[(&str, &str)]) -> Result<MsToken> {
    let res = http.post(TOKEN).form(form).send().await?;
    if !res.status().is_success() {
        let body: Value = res.json().await.unwrap_or_default();
        let desc = body["error_description"].as_str().unwrap_or("ไม่ทราบสาเหตุ");
        return Err(Error::msg(format!("ขอ token Microsoft ไม่สำเร็จ: {desc}")));
    }
    Ok(res.json().await?)
}

pub async fn exchange_code(
    http: &reqwest::Client,
    client_id: &str,
    code: &str,
    verifier: &str,
    redirect: &str,
) -> Result<(String, String)> {
    let t = ms_token(
        http,
        &[
            ("client_id", client_id),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect),
            ("code_verifier", verifier),
            ("scope", SCOPE),
        ],
    )
    .await?;
    Ok((t.access_token, t.refresh_token))
}

pub async fn refresh_ms(http: &reqwest::Client, client_id: &str, refresh_token: &str) -> Result<(String, String)> {
    let t = ms_token(
        http,
        &[
            ("client_id", client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("scope", SCOPE),
        ],
    )
    .await?;
    Ok((t.access_token, t.refresh_token))
}

fn xsts_error(code: u64) -> &'static str {
    match code {
        2148916233 => "บัญชีนี้ยังไม่มีโปรไฟล์ Xbox — เข้า xbox.com เพื่อสร้างก่อน แล้วลองใหม่",
        2148916235 => "Xbox Live ไม่รองรับในประเทศของบัญชีนี้",
        2148916236 | 2148916237 => "บัญชีนี้ต้องยืนยันอายุที่ xbox.com ก่อน",
        2148916238 => "บัญชีเด็ก ต้องให้ผู้ปกครองเพิ่มเข้า Microsoft Family ก่อน",
        _ => "Xbox Live ปฏิเสธการเข้าสู่ระบบ",
    }
}

/// เอา token Microsoft ไปแลก Minecraft token + ดึงโปรไฟล์
pub async fn minecraft_session(http: &reqwest::Client, ms_access: &str, ms_refresh: String) -> Result<Session> {
    // 1) Xbox Live
    let xbl: Value = http
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&json!({
            "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={ms_access}")},
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }))
        .send()
        .await?
        .error_for_status()
        .map_err(|e| Error::msg(format!("เข้าสู่ระบบ Xbox Live ไม่สำเร็จ: {e}")))?
        .json()
        .await?;
    let xbl_token = xbl["Token"].as_str().ok_or_else(|| Error::msg("Xbox Live ไม่ส่ง token กลับมา"))?;

    // 2) XSTS
    let res = http
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&json!({
            "Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl_token]},
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send()
        .await?;
    if res.status().as_u16() == 401 {
        let body: Value = res.json().await.unwrap_or_default();
        return Err(Error::msg(xsts_error(body["XErr"].as_u64().unwrap_or(0))));
    }
    let xsts: Value = res
        .error_for_status()
        .map_err(|e| Error::msg(format!("XSTS ผิดพลาด: {e}")))?
        .json()
        .await?;
    let xsts_token = xsts["Token"].as_str().ok_or_else(|| Error::msg("XSTS ไม่ส่ง token กลับมา"))?;
    let uhs = xsts["DisplayClaims"]["xui"][0]["uhs"]
        .as_str()
        .ok_or_else(|| Error::msg("XSTS ไม่ส่ง uhs กลับมา"))?;

    // 3) Minecraft
    let res = http
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&json!({ "identityToken": format!("XBL3.0 x={uhs};{xsts_token}") }))
        .send()
        .await?;
    match res.status().as_u16() {
        403 => {
            return Err(Error::msg(
                "Mojang ยังไม่อนุมัติ Client ID นี้ให้ใช้ Minecraft API — ส่งคำขอที่ aka.ms/mce-reviewappid แล้วรออนุมัติ",
            ));
        }
        429 => return Err(Error::msg("ล็อกอินถี่เกินไป รอสักครู่แล้วลองใหม่")),
        _ => {}
    }
    let mc: Value = res
        .error_for_status()
        .map_err(|e| Error::msg(format!("เข้าสู่ระบบ Minecraft ไม่สำเร็จ: {e}")))?
        .json()
        .await?;
    let mc_token = mc["access_token"]
        .as_str()
        .ok_or_else(|| Error::msg("Minecraft ไม่ส่ง token กลับมา"))?
        .to_string();
    let expires_in = mc["expires_in"].as_u64().unwrap_or(86400);

    // 4) ตรวจสิทธิ์: บัญชีต้องมี Minecraft: Java Edition (ซื้อเกมหรือผ่าน Game Pass)
    let ent: Value = http
        .get("https://api.minecraftservices.com/entitlements/mcstore")
        .bearer_auth(&mc_token)
        .send()
        .await?
        .error_for_status()
        .map_err(|e| Error::msg(format!("ตรวจสิทธิ์การเล่นไม่สำเร็จ: {e}")))?
        .json()
        .await?;
    if !owns_java(&ent) {
        return Err(Error::msg("บัญชีนี้ไม่มี Minecraft: Java Edition — ต้องซื้อเกมก่อนจึงจะเล่นได้"));
    }

    // 5) โปรไฟล์ (404 = ยังไม่ได้ตั้งชื่อผู้เล่น)
    let res = http
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(&mc_token)
        .send()
        .await?;
    if res.status().as_u16() == 404 {
        return Err(Error::msg(
            "บัญชีนี้ยังไม่มี Minecraft: Java Edition (หรือยังไม่ได้ตั้งชื่อผู้เล่นที่ minecraft.net)",
        ));
    }
    let profile: Value = res
        .error_for_status()
        .map_err(|e| Error::msg(format!("ดึงโปรไฟล์ไม่สำเร็จ: {e}")))?
        .json()
        .await?;
    let skin_url = profile["skins"]
        .as_array()
        .and_then(|s| s.iter().find(|k| k["state"] == "ACTIVE").or(s.first()))
        .and_then(|k| k["url"].as_str())
        .map(|u| u.replace("http://", "https://"));

    Ok(Session {
        xuid: jwt_claim(&mc_token, "xuid").unwrap_or_default(),
        ms_refresh_token: ms_refresh,
        mc_access_token: mc_token,
        mc_expires_at: crate::instance::now() + expires_in,
        uuid: profile["id"].as_str().unwrap_or_default().to_string(),
        name: profile["name"].as_str().unwrap_or_default().to_string(),
        skin_url,
    })
}

/// ผลจาก /entitlements/mcstore มีสิทธิ์ Java Edition หรือไม่
fn owns_java(ent: &Value) -> bool {
    ent["items"]
        .as_array()
        .is_some_and(|items| {
            items
                .iter()
                .any(|i| matches!(i["name"].as_str(), Some("product_minecraft" | "game_minecraft")))
        })
}

/// อ่านค่าจาก payload ของ JWT (ไม่ตรวจลายเซ็น ใช้แค่อ่าน xuid)
fn jwt_claim(jwt: &str, key: &str) -> Option<String> {
    let payload = jwt.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .or_else(|_| B64.decode(payload))
        .ok()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    match &v[key] {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entitlements_check() {
        let owned = json!({"items": [{"name": "product_minecraft"}, {"name": "game_minecraft"}]});
        assert!(owns_java(&owned));
        assert!(!owns_java(&json!({"items": []})));
        assert!(!owns_java(&json!({"items": [{"name": "product_dungeons"}]})));
        assert!(!owns_java(&json!({})));
    }

    #[test]
    fn query_parsing() {
        let q = "code=M.C123%21abc&state=xyz&session_state=1";
        assert_eq!(query_param(q, "code").unwrap(), "M.C123!abc");
        assert_eq!(query_param(q, "state").unwrap(), "xyz");
        assert!(query_param(q, "error").is_none());
        assert_eq!(url_decode("a+b%20c%"), "a b c%");
    }

    #[test]
    fn encoding() {
        assert_eq!(url_encode("XboxLive.signin offline_access"), "XboxLive.signin%20offline_access");
        assert_eq!(url_encode("http://localhost:1234"), "http%3A%2F%2Flocalhost%3A1234");
    }

    #[test]
    fn jwt() {
        let payload = URL_SAFE_NO_PAD.encode(br#"{"xuid":"2535400000000000","x":1}"#);
        let token = format!("aaa.{payload}.sig");
        assert_eq!(jwt_claim(&token, "xuid").unwrap(), "2535400000000000");
        assert!(jwt_claim("bad", "xuid").is_none());
    }

    /// จำลอง redirect จากเบราว์เซอร์ไปที่ localhost เพื่อทดสอบตัวรับ code
    #[tokio::test]
    async fn loopback_receives_code() {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let task = tokio::spawn(authorize_interactive("client", move |url| {
            tx.send(url.to_string()).unwrap();
            Ok(())
        }));
        let url = tokio::task::spawn_blocking(move || rx.recv().unwrap()).await.unwrap();
        let redirect = url_decode(&query_param(url.split_once('?').unwrap().1, "redirect_uri").unwrap());
        let state = query_param(url.split_once('?').unwrap().1, "state").unwrap();
        assert!(url.contains("code_challenge_method=S256"));

        let http = reqwest::Client::new();
        // คำขอ favicon ต้องไม่ทำให้จบ
        let _ = http.get(format!("{redirect}/favicon.ico")).send().await;
        let page = http
            .get(format!("{redirect}/?code=abc%21&state={state}"))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert!(page.contains("เข้าสู่ระบบแล้ว"));
        let (code, verifier, redir) = task.await.unwrap().unwrap();
        assert_eq!(code, "abc!");
        assert_eq!(redir, redirect);
        assert!(verifier.len() >= 43);
    }

    #[tokio::test]
    async fn loopback_rejects_wrong_state() {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let task = tokio::spawn(authorize_interactive("client", move |url| {
            tx.send(url.to_string()).unwrap();
            Ok(())
        }));
        let url = tokio::task::spawn_blocking(move || rx.recv().unwrap()).await.unwrap();
        let redirect = url_decode(&query_param(url.split_once('?').unwrap().1, "redirect_uri").unwrap());
        let _ = reqwest::get(format!("{redirect}/?code=abc&state=evil")).await;
        assert!(task.await.unwrap().is_err());
    }
}
