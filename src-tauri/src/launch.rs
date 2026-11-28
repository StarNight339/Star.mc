//! สร้างคำสั่งเปิดเกม: JVM args, classpath, game args และการแทนค่า ${...}
use crate::install::{self, allowed_libraries, library_artifact};
use crate::mojang::{Arg, VersionJson};
use crate::paths;
use crate::rules::{self, Features};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

pub struct Account {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub xuid: String,
    /// "msa" สำหรับบัญชี Microsoft
    pub user_type: String,
}

pub struct LaunchOptions {
    pub account: Account,
    pub ram_mb: u32,
    pub game_dir: PathBuf,
    pub resolution: Option<(u32, u32)>,
    pub extra_jvm_args: Vec<String>,
    /// เข้าเซิร์ฟเวอร์นี้ทันทีหลังเปิดเกม (host หรือ host:port)
    pub join: Option<String>,
}

/// เวอร์ชันนี้รองรับ --quickPlayMultiplayer (1.20+) ไหม
fn supports_quick_play(v: &VersionJson) -> bool {
    v.arguments.as_ref().is_some_and(|a| {
        a.game.iter().any(|arg| match arg {
            Arg::Plain(s) => s == "--quickPlayMultiplayer",
            Arg::Ruled { value, .. } => value.values().iter().any(|s| s == "--quickPlayMultiplayer"),
        })
    })
}

pub fn classpath(v: &VersionJson, f: &Features) -> String {
    let mut seen = HashSet::new();
    let mut entries: Vec<String> = allowed_libraries(v, f)
        .filter_map(library_artifact)
        .map(|t| t.path.to_string_lossy().into_owned())
        .filter(|p| seen.insert(p.clone()))
        .collect();
    entries.push(paths::version_jar(&v.id).to_string_lossy().into_owned());
    entries.join(";")
}

fn expand(args: &[Arg], f: &Features) -> Vec<String> {
    let mut out = Vec::new();
    for a in args {
        match a {
            Arg::Plain(s) => out.push(s.clone()),
            Arg::Ruled { rules: r, value } => {
                if rules::allowed(Some(r), f) {
                    out.extend(value.values());
                }
            }
        }
    }
    out
}

fn substitute(arg: &str, vars: &HashMap<&str, String>) -> String {
    let mut s = arg.to_string();
    // แทนค่าเฉพาะตอนที่มี ${ อยู่ เพื่อไม่ต้องวนทุกตัวแปรโดยไม่จำเป็น
    if s.contains("${") {
        for (k, v) in vars {
            s = s.replace(&format!("${{{k}}}"), v);
        }
    }
    s
}

/// คืนรายการ argument ทั้งหมดที่ต้องส่งให้ javaw.exe
pub fn build_args(v: &VersionJson, o: &LaunchOptions) -> Vec<String> {
    let quick_play = o.join.is_some() && supports_quick_play(v);
    let features = Features {
        has_custom_resolution: o.resolution.is_some(),
        is_quick_play_multiplayer: quick_play,
    };
    let assets_index = v
        .asset_index
        .as_ref()
        .map(|a| a.id.clone())
        .or_else(|| v.assets.clone())
        .unwrap_or_else(|| "legacy".into());
    let natives = paths::natives(&v.id);
    let (width, height) = o.resolution.unwrap_or((854, 480));

    let s = |p: PathBuf| p.to_string_lossy().into_owned();
    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", o.account.username.clone());
    vars.insert("auth_uuid", o.account.uuid.clone());
    vars.insert("auth_access_token", o.account.access_token.clone());
    vars.insert("auth_session", o.account.access_token.clone());
    vars.insert("auth_xuid", o.account.xuid.clone());
    vars.insert("clientid", String::new());
    vars.insert("user_type", o.account.user_type.clone());
    vars.insert("user_properties", "{}".into());
    vars.insert("version_name", v.id.clone());
    vars.insert("version_type", v.kind.clone().unwrap_or_else(|| "release".into()));
    vars.insert("game_directory", s(o.game_dir.clone()));
    vars.insert("assets_root", s(paths::assets()));
    vars.insert("game_assets", s(install::virtual_assets_dir(&assets_index)));
    vars.insert("assets_index_name", assets_index);
    vars.insert("natives_directory", s(natives));
    vars.insert("library_directory", s(paths::libraries()));
    vars.insert("classpath_separator", ";".into());
    vars.insert("classpath", classpath(v, &features));
    vars.insert("launcher_name", "StarMC".into());
    vars.insert("launcher_version", env!("CARGO_PKG_VERSION").into());
    vars.insert("resolution_width", width.to_string());
    vars.insert("resolution_height", height.to_string());
    vars.insert("quick_play_multiplayer", o.join.clone().unwrap_or_default());

    let mut args = vec![
        format!("-Xmx{}M", o.ram_mb),
        format!("-Xms{}M", o.ram_mb.min(1024)),
    ];

    // JVM args
    match &v.arguments {
        Some(a) if !a.jvm.is_empty() => args.extend(expand(&a.jvm, &features)),
        _ => args.extend([
            "-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump".into(),
            "-Djava.library.path=${natives_directory}".into(),
            "-cp".into(),
            "${classpath}".into(),
        ]),
    }
    if let Some(log) = v.logging.as_ref().and_then(|l| l.client.as_ref()) {
        let path = s(install::log_config_path(&log.file.id));
        args.push(log.argument.replace("${path}", &path));
    }
    args.extend(o.extra_jvm_args.iter().cloned());
    args.push(v.main_class.clone());

    // game args
    match (&v.arguments, &v.minecraft_arguments) {
        (Some(a), _) if !a.game.is_empty() => args.extend(expand(&a.game, &features)),
        (_, Some(legacy)) => {
            args.extend(legacy.split_whitespace().map(String::from));
            if o.resolution.is_some() {
                args.extend([
                    "--width".into(),
                    "${resolution_width}".into(),
                    "--height".into(),
                    "${resolution_height}".into(),
                ]);
            }
        }
        _ => {}
    }

    // เวอร์ชันก่อน 1.20 ใช้ --server/--port แทน quick play
    if let (Some(join), false) = (&o.join, quick_play) {
        let (host, port) = crate::server::parse_address(join)
            .map(|(h, p)| (h, p.unwrap_or(25565)))
            .unwrap_or_else(|_| (join.clone(), 25565));
        args.extend(["--server".into(), host, "--port".into(), port.to_string()]);
    }

    args.iter().map(|a| substitute(a, &vars)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> LaunchOptions {
        LaunchOptions {
            account: Account {
                username: "Steve".into(),
                uuid: "uuid".into(),
                access_token: "token".into(),
                xuid: "0".into(),
                user_type: "msa".into(),
            },
            ram_mb: 4096,
            game_dir: PathBuf::from("C:/game"),
            resolution: None,
            extra_jvm_args: vec![],
            join: None,
        }
    }

    #[test]
    fn join_server() {
        let modern: VersionJson = serde_json::from_str(
            r#"{"id":"1.21","mainClass":"M","assetIndex":{"id":"17","url":"u","sha1":"s"},"libraries":[],
            "arguments":{"game":[{"rules":[{"action":"allow","features":{"is_quick_play_multiplayer":true}}],
              "value":["--quickPlayMultiplayer","${quick_play_multiplayer}"]}],"jvm":[]}}"#,
        )
        .unwrap();
        let mut o = opts();
        assert!(!build_args(&modern, &o).iter().any(|a| a == "--quickPlayMultiplayer"));
        o.join = Some("play.example.com:25570".into());
        let args = build_args(&modern, &o);
        let i = args.iter().position(|a| a == "--quickPlayMultiplayer").unwrap();
        assert_eq!(args[i + 1], "play.example.com:25570");
        assert!(!args.contains(&"--server".to_string()));

        let legacy: VersionJson = serde_json::from_str(
            r#"{"id":"1.12.2","mainClass":"M","assetIndex":{"id":"1.12","url":"u","sha1":"s"},"libraries":[],
            "minecraftArguments":"--username ${auth_player_name}"}"#,
        )
        .unwrap();
        o.join = Some("old.example.com".into());
        let args = build_args(&legacy, &o);
        let i = args.iter().position(|a| a == "--server").unwrap();
        assert_eq!(&args[i..i + 4], ["--server", "old.example.com", "--port", "25565"]);
    }

    #[test]
    fn modern_args() {
        let v: VersionJson = serde_json::from_str(
            r#"{
            "id": "1.21", "mainClass": "net.minecraft.client.main.Main", "type": "release",
            "assetIndex": {"id": "17", "url": "u", "sha1": "s"},
            "arguments": {
              "game": ["--username", "${auth_player_name}",
                {"rules":[{"action":"allow","features":{"is_demo_user":true}}],"value":"--demo"},
                {"rules":[{"action":"allow","features":{"has_custom_resolution":true}}],"value":["--width","${resolution_width}"]}],
              "jvm": [{"rules":[{"action":"allow","os":{"name":"osx"}}],"value":["-XstartOnFirstThread"]},
                "-Djava.library.path=${natives_directory}", "-cp", "${classpath}"]
            },
            "libraries": [{"name":"a:b:1","downloads":{"artifact":{"path":"a/b/1/b-1.jar","url":"x","sha1":"y","size":1}}}]
        }"#,
        )
        .unwrap();
        let args = build_args(&v, &opts());
        assert!(args.contains(&"Steve".to_string()));
        assert!(!args.iter().any(|a| a == "--demo" || a == "--width" || a == "-XstartOnFirstThread"));
        let cp = &args[args.iter().position(|a| a == "-cp").unwrap() + 1];
        assert!(cp.contains("b-1.jar") && cp.ends_with("1.21.jar"));
        assert!(args.iter().all(|a| !a.contains("${")));
        assert_eq!(args[0], "-Xmx4096M");
    }

    #[test]
    fn legacy_args() {
        let v: VersionJson = serde_json::from_str(
            r#"{
            "id": "1.8.9", "mainClass": "net.minecraft.client.main.Main",
            "assetIndex": {"id": "1.8", "url": "u", "sha1": "s"},
            "minecraftArguments": "--username ${auth_player_name} --assetIndex ${assets_index_name} --userProperties ${user_properties}",
            "libraries": []
        }"#,
        )
        .unwrap();
        let args = build_args(&v, &opts());
        assert!(args.iter().any(|a| a.starts_with("-Djava.library.path=")));
        assert!(args.contains(&"1.8".to_string()));
        assert!(args.contains(&"{}".to_string()));
        assert!(args.iter().all(|a| !a.contains("${")));
    }
}
