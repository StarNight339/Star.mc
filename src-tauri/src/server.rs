//! ดูสถานะเซิร์ฟเวอร์ Minecraft: Java Edition ผ่านโปรโตคอล Server List Ping
//! https://minecraft.wiki/w/Java_Edition_protocol/Server_List_Ping
use crate::error::{Error, Result};
use serde::Serialize;
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const DEFAULT_PORT: u16 = 25565;
const TIMEOUT: Duration = Duration::from_secs(5);
/// protocol -1 = "ไม่ระบุ" เซิร์ฟเวอร์จะตอบด้วยเวอร์ชันของตัวเอง
const PROTOCOL: i32 = -1;
const MAX_RESPONSE: usize = 1024 * 1024;

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// host:port ที่ต่อได้จริง (หลังดู SRV) — ใช้ตอนกดเข้าเซิร์ฟเวอร์
    pub address: String,
    pub motd: String,
    pub version: String,
    pub protocol: i64,
    pub online: u64,
    pub max: u64,
    /// ชื่อผู้เล่นตัวอย่างที่เซิร์ฟเวอร์ส่งมา (บางที่ไม่ส่ง)
    pub sample: Vec<String>,
    /// data:image/png;base64,...
    pub favicon: Option<String>,
    pub latency_ms: u64,
}

/// แยก "host", "host:port", "[ipv6]:port"
pub fn parse_address(addr: &str) -> Result<(String, Option<u16>)> {
    let a = addr.trim();
    if a.is_empty() {
        return Err(Error::msg("กรุณาใส่ที่อยู่เซิร์ฟเวอร์"));
    }
    let bad = || Error::msg(format!("ที่อยู่เซิร์ฟเวอร์ไม่ถูกต้อง: {a}"));
    if let Some(rest) = a.strip_prefix('[') {
        let (host, tail) = rest.split_once(']').ok_or_else(bad)?;
        let port = match tail.strip_prefix(':') {
            Some(p) => Some(p.parse().map_err(|_| bad())?),
            None if tail.is_empty() => None,
            None => return Err(bad()),
        };
        return Ok((host.to_string(), port));
    }
    match a.rsplit_once(':') {
        // มี : มากกว่าหนึ่งตัว = IPv6 ไม่มีพอร์ต
        Some((host, _)) if host.contains(':') => Ok((a.to_string(), None)),
        Some((host, port)) => Ok((host.to_string(), Some(port.parse().map_err(|_| bad())?))),
        None => Ok((a.to_string(), None)),
    }
}

/// ไม่ได้ระบุพอร์ต → ดู SRV record _minecraft._tcp.<host> ก่อน (เหมือนตัวเกม)
async fn resolve(host: &str, port: Option<u16>) -> (String, u16) {
    if let Some(p) = port {
        return (host.to_string(), p);
    }
    if host.parse::<std::net::IpAddr>().is_err()
        && let Some(found) = srv_lookup(host).await
    {
        return found;
    }
    (host.to_string(), DEFAULT_PORT)
}

async fn srv_lookup(host: &str) -> Option<(String, u16)> {
    use hickory_resolver::Resolver;
    use hickory_resolver::proto::rr::RData;
    let resolver = Resolver::builder_tokio().ok()?.build().ok()?;
    let lookup = tokio::time::timeout(TIMEOUT, resolver.srv_lookup(format!("_minecraft._tcp.{host}.")))
        .await
        .ok()?
        .ok()?;
    lookup.answers().iter().find_map(|r| match &r.data {
        RData::SRV(srv) => {
            let target = srv.target.to_string();
            Some((target.trim_end_matches('.').to_string(), srv.port))
        }
        _ => None,
    })
}

fn write_varint(buf: &mut Vec<u8>, v: i32) {
    let mut v = v as u32;
    loop {
        if v & !0x7f == 0 {
            buf.push(v as u8);
            return;
        }
        buf.push((v as u8 & 0x7f) | 0x80);
        v >>= 7;
    }
}

fn write_string(buf: &mut Vec<u8>, s: &str) {
    write_varint(buf, s.len() as i32);
    buf.extend_from_slice(s.as_bytes());
}

/// ห่อด้วยความยาว packet
fn packet(id: i32, body: &[u8]) -> Vec<u8> {
    let mut inner = Vec::new();
    write_varint(&mut inner, id);
    inner.extend_from_slice(body);
    let mut out = Vec::new();
    write_varint(&mut out, inner.len() as i32);
    out.extend(inner);
    out
}

async fn read_varint(s: &mut TcpStream) -> Result<i32> {
    let mut value: u32 = 0;
    for i in 0..5 {
        let b = s.read_u8().await?;
        value |= ((b & 0x7f) as u32) << (7 * i);
        if b & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err(Error::msg("เซิร์ฟเวอร์ตอบกลับผิดรูปแบบ"))
}

/// แปลง chat component (string / {"text","extra"}) เป็นข้อความธรรมดา และตัดโค้ดสี §x ออก
fn flatten_text(v: &Value) -> String {
    fn walk(v: &Value, out: &mut String) {
        match v {
            Value::String(s) => out.push_str(s),
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::Object(o) => {
                if let Some(t) = o.get("text") {
                    walk(t, out);
                }
                if let Some(e) = o.get("extra") {
                    walk(e, out);
                }
            }
            _ => {}
        }
    }
    let mut raw = String::new();
    walk(v, &mut raw);
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

async fn ping_inner(host: &str, port: u16) -> Result<Status> {
    let mut s = TcpStream::connect((host, port)).await?;
    s.set_nodelay(true)?;

    let mut hs = Vec::new();
    write_varint(&mut hs, PROTOCOL);
    write_string(&mut hs, host);
    hs.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut hs, 1); // next state = status
    s.write_all(&packet(0x00, &hs)).await?;
    s.write_all(&packet(0x00, &[])).await?;

    let len = read_varint(&mut s).await? as usize;
    if len == 0 || len > MAX_RESPONSE {
        return Err(Error::msg("เซิร์ฟเวอร์ตอบกลับผิดรูปแบบ"));
    }
    let id = read_varint(&mut s).await?;
    if id != 0x00 {
        return Err(Error::msg("เซิร์ฟเวอร์ตอบกลับผิดรูปแบบ"));
    }
    let json_len = read_varint(&mut s).await? as usize;
    if json_len > MAX_RESPONSE {
        return Err(Error::msg("เซิร์ฟเวอร์ตอบกลับผิดรูปแบบ"));
    }
    let mut json = vec![0u8; json_len];
    s.read_exact(&mut json).await?;
    let v: Value = serde_json::from_slice(&json)?;

    // วัด ping ด้วย packet 0x01 (บางเซิร์ฟเวอร์ไม่ตอบ → ไม่ถือว่าล่ม)
    let start = Instant::now();
    let stamp = 0x5354_4152i64; // "STAR"
    s.write_all(&packet(0x01, &stamp.to_be_bytes())).await?;
    let latency = match tokio::time::timeout(Duration::from_secs(2), async {
        read_varint(&mut s).await?;
        read_varint(&mut s).await?;
        s.read_i64().await.map_err(Error::from)
    })
    .await
    {
        Ok(Ok(_)) => start.elapsed().as_millis() as u64,
        _ => 0,
    };

    Ok(Status {
        address: if port == DEFAULT_PORT { host.to_string() } else { format!("{host}:{port}") },
        motd: flatten_text(&v["description"]),
        version: flatten_text(&v["version"]["name"]),
        protocol: v["version"]["protocol"].as_i64().unwrap_or(0),
        online: v["players"]["online"].as_u64().unwrap_or(0),
        max: v["players"]["max"].as_u64().unwrap_or(0),
        sample: v["players"]["sample"]
            .as_array()
            .map(|a| a.iter().filter_map(|p| p["name"].as_str().map(flatten_name)).take(12).collect())
            .unwrap_or_default(),
        favicon: v["favicon"].as_str().filter(|f| f.starts_with("data:image/")).map(String::from),
        latency_ms: latency,
    })
}

fn flatten_name(s: &str) -> String {
    flatten_text(&Value::String(s.to_string()))
}

pub async fn ping(address: &str) -> Result<Status> {
    let (host, port) = parse_address(address)?;
    let (host, port) = resolve(&host, port).await;
    match tokio::time::timeout(TIMEOUT, ping_inner(&host, port)).await {
        Ok(Ok(s)) => Ok(s),
        Ok(Err(Error::Io(_))) | Err(_) => Err(Error::msg("เซิร์ฟเวอร์ออฟไลน์หรือเชื่อมต่อไม่ได้")),
        Ok(Err(e)) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn addresses() {
        assert_eq!(parse_address("play.example.com").unwrap(), ("play.example.com".into(), None));
        assert_eq!(parse_address(" mc.test:25570 ").unwrap(), ("mc.test".into(), Some(25570)));
        assert_eq!(parse_address("[::1]:25566").unwrap(), ("::1".into(), Some(25566)));
        assert_eq!(parse_address("::1").unwrap(), ("::1".into(), None));
        assert!(parse_address("host:abc").is_err());
        assert!(parse_address("").is_err());
    }

    #[test]
    fn varints() {
        let enc = |v| {
            let mut b = Vec::new();
            write_varint(&mut b, v);
            b
        };
        assert_eq!(enc(0), [0x00]);
        assert_eq!(enc(300), [0xac, 0x02]);
        assert_eq!(enc(-1), [0xff, 0xff, 0xff, 0xff, 0x0f]);
    }

    #[test]
    fn motd_text() {
        assert_eq!(flatten_text(&json!("§aHello §lWorld")), "Hello World");
        assert_eq!(
            flatten_text(&json!({"text":"A","extra":[{"text":"B","color":"red"},"C"]})),
            "ABC"
        );
    }

    /// `cargo test real_server -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn real_server() {
        let s = ping("mc.hypixel.net").await.unwrap();
        println!("{} | {} | {}/{} | {}ms", s.address, s.version, s.online, s.max, s.latency_ms);
        assert!(s.max > 0);
    }
}
