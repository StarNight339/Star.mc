//! ข้อมูลโปรเจกต์ (มอด / pack / modpack) แบบเดียวกันทั้ง Modrinth และ CurseForge
//! ใช้แสดงหน้ารายละเอียด: คำอธิบาย, รายการเวอร์ชัน, README จาก GitHub และรูปภาพ
use crate::error::{Error, Result};
use crate::modrinth::{self, API};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    pub url: String,
    pub title: Option<String>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetail {
    /// "modrinth" | "curseforge"
    pub source: &'static str,
    pub id: String,
    pub slug: String,
    pub title: String,
    pub summary: String,
    /// คำอธิบายฉบับเต็ม
    pub body: String,
    /// "markdown" (Modrinth) | "html" (CurseForge)
    pub body_format: &'static str,
    pub icon_url: Option<String>,
    pub author: Option<String>,
    pub downloads: u64,
    pub followers: Option<u64>,
    pub categories: Vec<String>,
    pub links: Vec<Link>,
    pub gallery: Vec<Image>,
    pub license: Option<String>,
    pub client_side: Option<String>,
    pub server_side: Option<String>,
    /// ISO 8601
    pub updated: Option<String>,
    /// หน้าโปรเจกต์บนเว็บ
    pub web_url: String,
    /// ลิงก์ซอร์สโค้ด (ใช้ดึง README ถ้าเป็น GitHub)
    pub source_url: Option<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub id: String,
    pub name: String,
    pub version_number: String,
    /// "release" | "beta" | "alpha"
    pub version_type: &'static str,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    /// ISO 8601
    pub date: String,
    pub downloads: u64,
    pub file_name: Option<String>,
    pub size: Option<u64>,
    /// false = ผู้สร้างไม่อนุญาตให้ดาวน์โหลดผ่าน launcher อื่น (CurseForge)
    pub downloadable: bool,
}

fn s(v: &Value) -> Option<String> {
    v.as_str().filter(|x| !x.is_empty()).map(String::from)
}

fn version_type(t: &str) -> &'static str {
    match t {
        "beta" => "beta",
        "alpha" => "alpha",
        _ => "release",
    }
}

// ---------- Modrinth ----------

pub fn modrinth_detail(p: &Value, author: Option<String>) -> ProjectDetail {
    let mut links = Vec::new();
    for (key, label) in [
        ("source_url", "ซอร์สโค้ด"),
        ("issues_url", "แจ้งปัญหา"),
        ("wiki_url", "Wiki"),
        ("discord_url", "Discord"),
    ] {
        if let Some(url) = s(&p[key]).filter(|u| u.starts_with("https://")) {
            links.push(Link { label: label.into(), url });
        }
    }
    for d in p["donation_urls"].as_array().map(|a| a.as_slice()).unwrap_or_default() {
        if let Some(url) = s(&d["url"]).filter(|u| u.starts_with("https://")) {
            let platform = s(&d["platform"]).unwrap_or_else(|| "สนับสนุน".into());
            links.push(Link { label: format!("สนับสนุน ({platform})"), url });
        }
    }
    let mut gallery: Vec<(i64, bool, Image)> = p["gallery"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .filter_map(|g| {
            Some((
                g["ordering"].as_i64().unwrap_or(0),
                g["featured"].as_bool().unwrap_or(false),
                Image { url: s(&g["url"])?, title: s(&g["title"]) },
            ))
        })
        .collect();
    gallery.sort_by_key(|(o, featured, _)| (!featured, *o));
    let mut categories: Vec<String> = p["categories"]
        .as_array()
        .map(|a| a.iter().filter_map(s).collect())
        .unwrap_or_default();
    categories.extend(p["additional_categories"].as_array().map(|a| a.iter().filter_map(s).collect::<Vec<_>>()).unwrap_or_default());
    let slug = s(&p["slug"]).unwrap_or_default();
    let kind = s(&p["project_type"]).unwrap_or_else(|| "project".into());
    ProjectDetail {
        source: "modrinth",
        id: s(&p["id"]).unwrap_or_default(),
        web_url: format!("https://modrinth.com/{kind}/{slug}"),
        slug,
        title: s(&p["title"]).unwrap_or_default(),
        summary: s(&p["description"]).unwrap_or_default(),
        body: s(&p["body"]).unwrap_or_default(),
        body_format: "markdown",
        icon_url: s(&p["icon_url"]),
        author,
        downloads: p["downloads"].as_u64().unwrap_or(0),
        followers: p["followers"].as_u64(),
        categories,
        links,
        gallery: gallery.into_iter().map(|(_, _, i)| i).collect(),
        license: s(&p["license"]["name"]).or_else(|| s(&p["license"]["id"])),
        client_side: s(&p["client_side"]),
        server_side: s(&p["server_side"]),
        updated: s(&p["updated"]),
        source_url: s(&p["source_url"]),
    }
}

pub fn modrinth_version(v: &Value) -> VersionInfo {
    let files = v["files"].as_array().map(|a| a.as_slice()).unwrap_or_default();
    let primary = files.iter().find(|f| f["primary"] == true).or(files.first());
    VersionInfo {
        id: s(&v["id"]).unwrap_or_default(),
        name: s(&v["name"]).unwrap_or_default(),
        version_number: s(&v["version_number"]).unwrap_or_default(),
        version_type: version_type(v["version_type"].as_str().unwrap_or("release")),
        game_versions: v["game_versions"].as_array().map(|a| a.iter().filter_map(s).collect()).unwrap_or_default(),
        loaders: v["loaders"].as_array().map(|a| a.iter().filter_map(s).collect()).unwrap_or_default(),
        date: s(&v["date_published"]).unwrap_or_default(),
        downloads: v["downloads"].as_u64().unwrap_or(0),
        file_name: primary.and_then(|f| s(&f["filename"])),
        size: primary.and_then(|f| f["size"].as_u64()),
        downloadable: primary.is_some(),
    }
}

async fn get(http: &reqwest::Client, url: &str) -> Result<Value> {
    Ok(http.get(url).send().await?.error_for_status()?.json().await?)
}

/// id หรือ slug ของ Modrinth: a-z 0-9 - _ เท่านั้น (ใช้ต่อ URL)
fn check_modrinth_id(id: &str) -> Result<()> {
    let ok = !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok { Ok(()) } else { Err(Error::msg(format!("id โปรเจกต์ไม่ถูกต้อง: {id}"))) }
}

pub async fn modrinth_project(http: &reqwest::Client, id: &str) -> Result<ProjectDetail> {
    check_modrinth_id(id)?;
    let (a, b) = (format!("{API}/project/{id}"), format!("{API}/project/{id}/members"));
    let (project, members) = tokio::join!(get(http, &a), get(http, &b));
    let project = project?;
    // เจ้าของโปรเจกต์ (โปรเจกต์ขององค์กรอาจไม่มี)
    let author = members.ok().and_then(|m| {
        let list = m.as_array()?.clone();
        list.iter()
            .find(|x| x["role"] == "Owner")
            .or(list.first())
            .and_then(|x| s(&x["user"]["username"]))
    });
    Ok(modrinth_detail(&project, author))
}

pub async fn modrinth_versions(http: &reqwest::Client, id: &str) -> Result<Vec<VersionInfo>> {
    check_modrinth_id(id)?;
    let list = get(http, &format!("{API}/project/{id}/version")).await?;
    Ok(list.as_array().map(|a| a.iter().map(modrinth_version).collect()).unwrap_or_default())
}

// ---------- README จาก GitHub ----------

#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Readme {
    pub markdown: String,
    /// ใช้ต่อ path รูปภาพแบบสัมพัทธ์
    pub raw_base: String,
    /// ใช้ต่อลิงก์แบบสัมพัทธ์
    pub html_base: String,
    pub url: String,
}

/// https://github.com/<owner>/<repo>[/...] → (owner, repo)
pub fn github_repo(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("https://github.com/").or_else(|| url.strip_prefix("http://github.com/"))?;
    let mut parts = rest.split(['/', '?', '#']).filter(|p| !p.is_empty());
    let owner = parts.next()?;
    let repo = parts.next()?.trim_end_matches(".git");
    let ok = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (ok(owner) && ok(repo) && repo != "." && repo != "..").then(|| (owner.to_string(), repo.to_string()))
}

fn dir_of(url: &str) -> String {
    match url.rfind('/') {
        Some(i) => url[..=i].to_string(),
        None => url.to_string(),
    }
}

/// README ของ repo บน GitHub (None = ไม่ใช่ GitHub หรือไม่มี README)
pub async fn github_readme(http: &reqwest::Client, source_url: &str) -> Result<Option<Readme>> {
    use base64::Engine;
    let Some((owner, repo)) = github_repo(source_url) else { return Ok(None) };
    let res = http
        .get(format!("https://api.github.com/repos/{owner}/{repo}/readme"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?;
    match res.status().as_u16() {
        404 => return Ok(None),
        // API จำกัด 60 ครั้ง/ชั่วโมงถ้าไม่ล็อกอิน → ลองโหลดไฟล์ README.md ตรง ๆ แทน
        403 | 429 => return raw_readme(http, &owner, &repo).await,
        _ => {}
    }
    let v: Value = res.error_for_status()?.json().await?;
    let content: String = v["content"].as_str().unwrap_or_default().chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(content)
        .map_err(|e| Error::msg(format!("อ่าน README ไม่ได้: {e}")))?;
    let html_url = s(&v["html_url"]).unwrap_or_else(|| format!("https://github.com/{owner}/{repo}"));
    Ok(Some(Readme {
        markdown: String::from_utf8_lossy(&bytes).into_owned(),
        raw_base: s(&v["download_url"]).map(|u| dir_of(&u)).unwrap_or_default(),
        html_base: dir_of(&html_url),
        url: html_url,
    }))
}

async fn raw_readme(http: &reqwest::Client, owner: &str, repo: &str) -> Result<Option<Readme>> {
    for name in ["README.md", "readme.md", "Readme.md"] {
        let url = format!("https://raw.githubusercontent.com/{owner}/{repo}/HEAD/{name}");
        let res = http.get(&url).send().await?;
        if res.status().is_success() {
            return Ok(Some(Readme {
                markdown: res.text().await?,
                raw_base: format!("https://raw.githubusercontent.com/{owner}/{repo}/HEAD/"),
                html_base: format!("https://github.com/{owner}/{repo}/blob/HEAD/"),
                url: format!("https://github.com/{owner}/{repo}#readme"),
            }));
        }
    }
    Ok(None)
}

// ---------- ค้นหา modpack บน Modrinth ----------

pub async fn modrinth_search_modpacks(
    http: &reqwest::Client,
    query: &str,
    sort: &str,
    offset: u32,
) -> Result<modrinth::SearchResult> {
    let index = if ["relevance", "downloads", "follows", "newest", "updated"].contains(&sort) { sort } else { "relevance" };
    let v: Value = http
        .get(format!("{API}/search"))
        .query(&[
            ("query", query.trim()),
            ("facets", r#"[["project_type:modpack"]]"#),
            ("index", index),
            ("offset", &offset.to_string()),
            ("limit", "20"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(modrinth::parse_search(&v))
}

/// เวอร์ชันของ modpack บน Modrinth → URL ไฟล์ .mrpack (None = เวอร์ชันล่าสุด)
pub async fn modrinth_pack_url(http: &reqwest::Client, project: &str, version: Option<&str>) -> Result<(String, String)> {
    check_modrinth_id(project)?;
    let v = match version {
        Some(vid) => {
            check_modrinth_id(vid)?;
            get(http, &format!("{API}/version/{vid}")).await?
        }
        None => get(http, &format!("{API}/project/{project}/version"))
            .await?
            .as_array()
            .and_then(|a| a.iter().find(|v| v["version_type"] == "release").or(a.first()).cloned())
            .ok_or_else(|| Error::msg("modpack นี้ยังไม่มีเวอร์ชันให้ดาวน์โหลด"))?,
    };
    let files = v["files"].as_array().map(|a| a.as_slice()).unwrap_or_default();
    let f = files
        .iter()
        .find(|f| f["primary"] == true && f["filename"].as_str().is_some_and(|n| n.ends_with(".mrpack")))
        .or_else(|| files.iter().find(|f| f["filename"].as_str().is_some_and(|n| n.ends_with(".mrpack"))))
        .ok_or_else(|| Error::msg("เวอร์ชันนี้ไม่มีไฟล์ .mrpack"))?;
    let url = s(&f["url"]).filter(|u| u.starts_with("https://")).ok_or_else(|| Error::msg("ไม่มีลิงก์ดาวน์โหลด"))?;
    Ok((url, s(&v["version_number"]).unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_modrinth_project() {
        let p = json!({
            "id": "AANobbMI", "slug": "sodium", "title": "Sodium", "description": "fast", "body": "# Sodium",
            "project_type": "mod", "downloads": 10, "followers": 3, "categories": ["optimization"],
            "additional_categories": ["utility"], "source_url": "https://github.com/CaffeineMC/sodium",
            "issues_url": "https://github.com/CaffeineMC/sodium/issues", "wiki_url": null, "discord_url": "",
            "donation_urls": [{"platform": "Ko-fi", "url": "https://ko-fi.com/x"}],
            "license": {"id": "LGPL-3.0-only", "name": "GNU LGPL v3"},
            "gallery": [{"url": "https://cdn/b.png", "featured": false, "ordering": 0},
                        {"url": "https://cdn/a.png", "featured": true, "ordering": 5, "title": "Main"}],
            "client_side": "required", "server_side": "unsupported", "updated": "2026-01-01T00:00:00Z"
        });
        let d = modrinth_detail(&p, Some("jellysquid".into()));
        assert_eq!(d.web_url, "https://modrinth.com/mod/sodium");
        assert_eq!(d.categories, ["optimization", "utility"]);
        assert_eq!(d.links.len(), 3, "{:?}", d.links);
        assert_eq!(d.gallery[0].url, "https://cdn/a.png", "รูป featured ขึ้นก่อน");
        assert_eq!(d.license.as_deref(), Some("GNU LGPL v3"));
        assert_eq!(d.body_format, "markdown");
    }

    #[test]
    fn parses_modrinth_version() {
        let v = json!({"id": "v1", "name": "Sodium 0.6", "version_number": "0.6.0", "version_type": "beta",
            "game_versions": ["1.21.1"], "loaders": ["fabric", "neoforge"], "date_published": "2026-01-01",
            "downloads": 5, "files": [{"filename": "extra.jar", "size": 1}, {"filename": "sodium.jar", "size": 9, "primary": true}]});
        let i = modrinth_version(&v);
        assert_eq!(i.version_type, "beta");
        assert_eq!(i.file_name.as_deref(), Some("sodium.jar"));
        assert_eq!(i.size, Some(9));
        assert_eq!(i.loaders, ["fabric", "neoforge"]);
    }

    #[test]
    fn github_urls() {
        assert_eq!(github_repo("https://github.com/CaffeineMC/sodium"), Some(("CaffeineMC".into(), "sodium".into())));
        assert_eq!(github_repo("https://github.com/a/b.git"), Some(("a".into(), "b".into())));
        assert_eq!(github_repo("https://github.com/a/b/tree/main/x"), Some(("a".into(), "b".into())));
        assert_eq!(github_repo("https://gitlab.com/a/b"), None);
        assert_eq!(github_repo("https://github.com/a"), None);
        assert_eq!(github_repo("https://github.com/a/.."), None);
        assert_eq!(dir_of("https://raw.githubusercontent.com/a/b/main/README.md"), "https://raw.githubusercontent.com/a/b/main/");
    }

    /// `cargo test real_github_readme -- --ignored --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn real_github_readme() {
        let http = reqwest::Client::builder().user_agent("StarMC-Launcher/test").build().unwrap();
        let r = github_readme(&http, "https://github.com/CaffeineMC/sodium").await.unwrap().unwrap();
        println!("{} chars, raw base {}", r.markdown.len(), r.raw_base);
        assert!(r.markdown.to_lowercase().contains("sodium"));
        assert!(r.raw_base.starts_with("https://raw.githubusercontent.com/CaffeineMC/sodium/"));
        assert!(github_readme(&http, "https://github.com/StarNight339/does-not-exist-xyz").await.unwrap().is_none());
    }
}
