//! วิเคราะห์สาเหตุที่เกมปิดตัวผิดปกติ จาก log ของเกม, crash report และไฟล์ hs_err ของ JVM
//!
//! `retryable` = เปิดเกมใหม่แล้วน่าจะเล่นต่อได้ (เช่น เกมเด้งออกระหว่างเล่น)
//! ส่วนปัญหาที่เปิดใหม่ก็จะพังซ้ำ (มอดขาด, Java ผิดเวอร์ชัน, RAM ตั้งเกิน ฯลฯ) จะไม่เปิดใหม่ให้เอง
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// เกมปิดตัวก่อนเวลานี้ = เปิดไม่ขึ้นตั้งแต่แรก ซึ่งเปิดใหม่ก็มักพังซ้ำ
const STARTUP: Duration = Duration::from_secs(30);
/// เล่นไปนานขนาดนี้แล้ว RAM เต็ม = มีโอกาสเล่นต่อได้อีกพักใหญ่หลังเปิดใหม่
const LONG_SESSION: Duration = Duration::from_secs(300);
/// อ่านไฟล์รายงานไม่เกินขนาดนี้
const MAX_REPORT: u64 = 256 * 1024;
const MAX_EXCERPT: usize = 8;

/// ข้อความที่ Minecraft พิมพ์เมื่อเกมแครช (มีทั้งที่รหัสปิดเป็น 0 และไม่ใช่ 0)
const CRASH_MARKER: &str = "#@!@# Game crashed!";

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CrashInfo {
    /// รหัสของสาเหตุ เช่น out_of_memory, mod_dependency
    pub kind: &'static str,
    pub title: String,
    pub detail: String,
    /// วิธีแก้ที่แนะนำ
    pub fix: String,
    pub retryable: bool,
    /// บรรทัดสำคัญจาก log / crash report
    pub excerpt: Vec<String>,
    /// ชื่อไฟล์ใน crash-reports/ (ถ้ามี)
    pub report_file: Option<String>,
    /// เนื้อหา crash report (ไว้คัดลอกส่งให้คนช่วยดู)
    pub report_text: Option<String>,
    pub uptime_secs: u64,
    pub exit_code: Option<i32>,
}

/// เกมปิดแบบแครชไหม (ผู้เล่นกดบังคับปิดเองไม่นับ)
pub fn is_crash(code: Option<i32>, killed: bool, log: &[String]) -> bool {
    !killed && (code != Some(0) || log.iter().any(|l| l.contains(CRASH_MARKER)))
}

/// อ่าน crash report / hs_err ที่เกิดหลังเปิดเกม แล้ววิเคราะห์
pub fn diagnose(game_dir: &Path, launched: SystemTime, log: &[String], code: Option<i32>, uptime: Duration) -> CrashInfo {
    // เผื่อนาฬิกาไฟล์คลาดเล็กน้อย
    let since = launched.checked_sub(Duration::from_secs(5)).unwrap_or(launched);
    let report = newest_file(&game_dir.join("crash-reports"), since, |n| n.ends_with(".txt"));
    let hs_err = newest_file(game_dir, since, |n| n.starts_with("hs_err_pid") && n.ends_with(".log"));
    let report_text = report.as_ref().and_then(|p| read_capped(p));
    let hs_text = hs_err.as_ref().and_then(|p| read_capped(p));
    let mut info = analyze(log, report_text.as_deref(), hs_text.as_deref(), uptime);
    info.report_file = report.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
    info.report_text = report_text;
    info.exit_code = code;
    info
}

fn newest_file(dir: &Path, since: SystemTime, want: impl Fn(&str) -> bool) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| want(&e.file_name().to_string_lossy()))
        .filter_map(|e| {
            let modified = e.metadata().ok()?.modified().ok()?;
            (modified >= since && e.path().is_file()).then_some((modified, e.path()))
        })
        .max_by_key(|(m, _)| *m)
        .map(|(_, p)| p)
}

fn read_capped(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut buf = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_REPORT).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// บรรทัดที่มีคำใดคำหนึ่ง (ไม่ซ้ำกัน ไม่เกิน `max` บรรทัด)
fn lines_with<'a>(lines: impl Iterator<Item = &'a str>, needles: &[&str], max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in lines {
        let t = l.trim();
        if !t.is_empty() && needles.iter().any(|n| t.contains(n)) && !out.iter().any(|o| o == t) {
            out.push(t.chars().take(300).collect());
            if out.len() >= max {
                break;
            }
        }
    }
    out
}

/// ข้อความระหว่าง `start` กับ `end` ครั้งแรกที่เจอ
fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = text.find(start)? + start.len();
    let rest = &text[i..];
    let j = rest.find(end)?;
    let s = rest[..j].trim();
    (!s.is_empty() && s.len() <= 80).then_some(s)
}

/// "class file version 65.0" → Java 21
fn class_file_java(text: &str) -> Option<u32> {
    let v = between(text, "class file version ", ".")?;
    v.parse::<u32>().ok().filter(|n| *n > 44).map(|n| n - 44)
}

const GPU_DLLS: [&str; 12] = [
    "ig9icd64.dll",
    "ig7icd64.dll",
    "ig75icd64.dll",
    "ig8icd64.dll",
    "igxelpicd64.dll",
    "igc64.dll",
    "nvoglv64.dll",
    "nvwgf2umx.dll",
    "atio6axx.dll",
    "atioglxx.dll",
    "amdxc64.dll",
    "libgl",
];

struct Found {
    kind: &'static str,
    title: String,
    detail: String,
    fix: String,
    retryable: bool,
    excerpt: Vec<String>,
}

fn found(kind: &'static str, title: &str, detail: impl Into<String>, fix: &str, retryable: bool) -> Found {
    Found {
        kind,
        title: title.into(),
        detail: detail.into(),
        fix: fix.into(),
        retryable,
        excerpt: Vec::new(),
    }
}

/// วิเคราะห์จากข้อความล้วน ๆ (แยกจากการอ่านไฟล์เพื่อให้ทดสอบได้)
pub fn analyze(log: &[String], report: Option<&str>, hs_err: Option<&str>, uptime: Duration) -> CrashInfo {
    let mut all: Vec<&str> = log.iter().map(String::as_str).collect();
    if let Some(r) = report {
        all.extend(r.lines());
    }
    let hs_lines: Vec<&str> = hs_err.map(|h| h.lines().collect()).unwrap_or_default();
    let text = all.join("\n");
    let has = |needles: &[&str]| needles.iter().any(|n| text.contains(n));
    let hs_has = |needles: &[&str]| hs_err.is_some_and(|h| needles.iter().any(|n| h.contains(n)));
    let started = uptime >= STARTUP;
    let long = uptime >= LONG_SESSION;

    let f = if has(&["java.lang.OutOfMemoryError"]) {
        let mut f = found(
            "out_of_memory",
            "หน่วยความจำ (RAM) ที่กำหนดให้เกมไม่เพียงพอ",
            "เกมใช้ RAM จนเต็มจำนวนที่กำหนดไว้ จึงปิดตัวลง",
            "เพิ่ม RAM ในการตั้งค่าของ Instance หรือการตั้งค่าหลัก (Modpack ขนาดใหญ่มักต้องการ 6–8 GB) หรือลดระยะการมองเห็นและปิด Shader",
            long,
        );
        f.excerpt = lines_with(all.iter().copied(), &["OutOfMemoryError"], 2);
        f
    } else if has(&["Could not reserve enough space", "Invalid maximum heap size", "Invalid initial heap size"]) {
        found(
            "ram_too_high",
            "กำหนด RAM สูงเกินกว่าที่เครื่องรองรับ",
            "Java ไม่สามารถจองหน่วยความจำตามจำนวนที่กำหนดไว้ได้",
            "ลด RAM ในการตั้งค่าลง (ไม่ควรเกินครึ่งหนึ่งของ RAM ทั้งหมดในเครื่อง)",
            false,
        )
    } else if has(&["insufficient memory for the Java Runtime"]) || hs_has(&["insufficient memory for the Java Runtime"]) {
        found(
            "system_memory",
            "หน่วยความจำของเครื่องไม่เพียงพอ",
            "RAM ของเครื่องเต็ม ระบบจึงปิดเกมลง",
            "ปิดโปรแกรมอื่นที่ใช้ RAM มาก หรือลด RAM ที่กำหนดให้เกมลงเล็กน้อย",
            started,
        )
    } else if has(&["UnsupportedClassVersionError", "compiled by a more recent version of the Java Runtime"]) {
        let detail = match class_file_java(&text) {
            Some(v) => format!("เกมหรือมอดบางตัวต้องใช้ Java {v} ขึ้นไป แต่ Java ที่ใช้อยู่เก่ากว่านั้น"),
            None => "เกมหรือมอดบางตัวต้องใช้ Java เวอร์ชันใหม่กว่าที่ใช้อยู่".into(),
        };
        let mut f = found(
            "java_version",
            "Java ไม่ตรงกับที่เกมหรือมอดต้องการ",
            detail,
            "ตั้งค่า Java เป็น \"อัตโนมัติ\" ทั้งในการตั้งค่าหลักและของ Instance หรือเลือก Java เวอร์ชันที่ใหม่กว่า",
            false,
        );
        f.excerpt = lines_with(all.iter().copied(), &["UnsupportedClassVersionError", "more recent version"], 3);
        f
    } else if has(&["Unrecognized VM option", "Unrecognized option:", "Could not create the Java Virtual Machine"]) {
        let mut f = found(
            "jvm_args",
            "JVM arguments ไม่ถูกต้อง",
            "Java ไม่รู้จักตัวเลือกบางตัวที่ใส่ไว้ จึงเปิดเกมไม่ได้",
            "ตรวจสอบหรือลบ JVM arguments ในการตั้งค่าหลักและในการตั้งค่าของ Instance",
            false,
        );
        f.excerpt = lines_with(all.iter().copied(), &["Unrecognized", "Error:"], 3);
        f
    } else if has(&["DuplicateModsFoundException", "Found duplicate mods", "duplicate mods", "is provided by multiple", "Duplicate mods"]) {
        let mut f = found(
            "duplicate_mods",
            "มีมอดซ้ำกัน",
            "พบมอดตัวเดียวกันมากกว่าหนึ่งไฟล์ในโฟลเดอร์ mods",
            "ลบไฟล์มอดที่ซ้ำกันในแท็บมอด ให้เหลือเพียงเวอร์ชันเดียว แล้วเปิดเกมใหม่",
            false,
        );
        f.excerpt = lines_with(all.iter().copied(), &[".jar", "duplicate", "Duplicate"], MAX_EXCERPT);
        f
    } else if has(&[
        "Incompatible mods found",
        "Incompatible mod set",
        "Mod resolution failed",
        "Mod resolution encountered",
        "ModResolutionException",
        "Missing or unsupported mandatory dependencies",
        "which is missing!",
        "requires any version of",
    ]) {
        let mut f = found(
            "mod_dependency",
            "มอดขาดหรือเข้ากันไม่ได้",
            "มอดบางตัวต้องการมอดอื่นที่ยังไม่ได้ติดตั้ง หรือต้องการเวอร์ชันที่ต่างจากที่มีอยู่",
            "ติดตั้งมอดที่ขาดตามรายการด้านล่างจากแท็บมอด หรือเปลี่ยนเวอร์ชันมอดให้เข้ากัน แล้วเปิดเกมใหม่",
            false,
        );
        f.excerpt = lines_with(
            all.iter().copied(),
            &["requires", "which is missing", "Install ", "Replace ", "Remove ", "Mod ID:", "Requested by"],
            MAX_EXCERPT,
        );
        f
    } else if has(&[
        "MixinApplyError",
        "Mixin apply failed",
        "Mixin apply for mod",
        "InvalidInjectionException",
        "MixinTransformerError",
        "mixin.transformer.throwables",
    ]) {
        let culprit = between(&text, "Mixin apply for mod ", " failed")
            .or_else(|| between(&text, "[from mod ", "]"))
            .or_else(|| between(&text, "from mod ", "]"));
        let detail = match culprit {
            Some(m) => format!("มอด \"{m}\" แก้ไขโค้ดของเกมไม่สำเร็จ มักเกิดจากมอดไม่รองรับเวอร์ชันเกมนี้หรือชนกับมอดอื่น"),
            None => "มอดบางตัวแก้ไขโค้ดของเกมไม่สำเร็จ มักเกิดจากมอดไม่รองรับเวอร์ชันเกมนี้หรือชนกับมอดอื่น".into(),
        };
        let mut f = found(
            "mixin",
            "มอดเข้ากันไม่ได้กับเกมหรือมอดอื่น",
            detail,
            "อัปเดตหรือปิดมอดที่ระบุในแท็บมอด และตรวจว่ามอดรองรับ Minecraft และ Mod loader เวอร์ชันนี้",
            false,
        );
        f.excerpt = lines_with(all.iter().copied(), &["Mixin", "mixin"], 4);
        f
    } else if has(&[
        "java.util.zip.ZipException",
        "invalid LOC header",
        "zip END header not found",
        "error in opening zip file",
        "zip file is empty",
        "Unexpected end of ZLIB",
    ]) {
        let mut f = found(
            "corrupt_files",
            "ไฟล์บางไฟล์เสียหาย",
            "เกมอ่านไฟล์ .jar หรือ .zip บางไฟล์ไม่ได้ (อาจดาวน์โหลดไม่สมบูรณ์)",
            "ลบไฟล์ตามรายการด้านล่างแล้วติดตั้งใหม่ หากเป็นไฟล์ของเกม ให้ลบโฟลเดอร์เวอร์ชันนั้นใน versions/ แล้วกดเล่นใหม่",
            false,
        );
        f.excerpt = lines_with(all.iter().copied(), &[".jar", ".zip", "ZipException"], 4);
        f
    } else if has(&[
        "Pixel format not accelerated",
        "GLFW error 65542",
        "GLFW error 65543",
        "driver does not appear to support OpenGL",
        "No OpenGL context",
        "Could not create context",
    ]) {
        let mut f = found(
            "graphics_unsupported",
            "การ์ดจอหรือไดรเวอร์ไม่รองรับ",
            "เกมสร้างหน้าจอ OpenGL ไม่ได้ มักเกิดจากไดรเวอร์การ์ดจอเก่าหรือเกมไปใช้การ์ดจอผิดตัว",
            "อัปเดตไดรเวอร์การ์ดจอจากเว็บไซต์ของผู้ผลิต ถ้าเครื่องมีการ์ดจอสองตัว ให้ตั้ง javaw.exe ใช้การ์ดจอแยกใน Windows Settings → Display → Graphics",
            false,
        );
        f.excerpt = lines_with(all.iter().copied(), &["GLFW", "OpenGL", "Pixel format"], 3);
        f
    } else if let Some(dll) = hs_err.and_then(|h| {
        let lower = h.to_ascii_lowercase();
        GPU_DLLS.iter().find(|d| lower.contains(*d))
    }) {
        let mut f = found(
            "graphics_driver",
            "ไดรเวอร์การ์ดจอทำให้เกมปิดตัว",
            format!("เกมแครชในไดรเวอร์การ์ดจอ ({dll})"),
            "อัปเดตไดรเวอร์การ์ดจอ และถ้าใช้ Shader ลองปิดหรือเปลี่ยน Shader",
            started,
        );
        f.excerpt = lines_with(hs_lines.iter().copied(), &["Problematic frame", "EXCEPTION_", "# C  ["], 3);
        f
    } else if hs_err.is_some() || has(&["A fatal error has been detected by the Java Runtime", "EXCEPTION_ACCESS_VIOLATION"]) {
        let mut f = found(
            "jvm_crash",
            "Java ปิดตัวลงกะทันหัน",
            "Java เกิดข้อผิดพลาดร้ายแรงขณะรันเกม",
            "ถ้าเกิดบ่อย ลองอัปเดตไดรเวอร์การ์ดจอ ปิด Shader หรือมอดที่ติดตั้งล่าสุด",
            started,
        );
        f.excerpt = lines_with(hs_lines.iter().copied(), &["Problematic frame", "EXCEPTION_", "# C  [", "# J "], 3);
        f
    } else if has(&["ServerHangWatchdog", "Watching Server", "A single server tick took"]) {
        found(
            "server_hang",
            "เกมค้างนานเกินไปจึงถูกปิด",
            "โลกในเกมประมวลผลช้าเกินกำหนด (Watchdog) เกมจึงปิดตัวเองเพื่อป้องกันเซฟเสียหาย",
            "ถ้าเกิดซ้ำ ลองลดระยะการมองเห็น (Simulation distance) หรือเพิ่ม RAM",
            true,
        )
    } else if let Some(desc) = report.and_then(|r| between(r, "Description: ", "\n")) {
        let world = desc.contains("Ticking entity") || desc.contains("Ticking block entity");
        let suspects = report
            .map(|r| lines_with(r.lines(), &["Suspected Mod", "Suspected mod"], 3))
            .unwrap_or_default();
        let detail = if world {
            "เกมแครชขณะประมวลผล entity หรือบล็อกในโลก อาจเกิดซ้ำเมื่อเข้าโลกเดิม".to_string()
        } else if started {
            "เกมแครชระหว่างเล่น".to_string()
        } else {
            "เกมแครชระหว่างเปิด".to_string()
        };
        let mut f = found(
            if started { "game_crash" } else { "startup_crash" },
            &format!("เกมแครช: {desc}"),
            detail,
            if started {
                "หากเกิดซ้ำ ให้ตรวจมอดที่ระบุ หรือคัดลอกรายงานไปขอความช่วยเหลือ"
            } else {
                "ตรวจมอดที่เพิ่งติดตั้งหรืออัปเดต หรือคัดลอกรายงานไปขอความช่วยเหลือ"
            },
            started,
        );
        let mut ex = suspects;
        // บรรทัด exception แรกหลัง Description
        let first_error = report.and_then(|r| {
            let after = &r[r.find("Description: ")?..];
            after
                .lines()
                .skip(1)
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(|l| l.chars().take(300).collect::<String>())
        });
        ex.extend(first_error);
        f.excerpt = ex;
        f
    } else {
        let mut f = if started {
            found(
                "unexpected_exit",
                "เกมปิดตัวลงโดยไม่คาดคิด",
                "เกมปิดตัวระหว่างเล่นโดยไม่มีรายงานข้อผิดพลาด",
                "หากเกิดซ้ำบ่อย ให้ดูรายละเอียดในหน้า Console",
                true,
            )
        } else {
            found(
                "startup_failed",
                "เกมไม่สามารถเปิดได้",
                "เกมปิดตัวตั้งแต่ช่วงเปิด ซึ่งมักเกิดซ้ำทุกครั้งจนกว่าจะแก้สาเหตุ",
                "ดูบรรทัดข้อผิดพลาดด้านล่างหรือในหน้า Console และตรวจมอดที่เพิ่งติดตั้งหรืออัปเดต",
                false,
            )
        };
        f.excerpt = lines_with(all.iter().rev().copied(), &["Exception", "ERROR", "Caused by", "Error:"], 6)
            .into_iter()
            .rev()
            .collect();
        f
    };

    CrashInfo {
        kind: f.kind,
        title: f.title,
        detail: f.detail,
        fix: f.fix,
        retryable: f.retryable,
        excerpt: f.excerpt,
        report_file: None,
        report_text: None,
        uptime_secs: uptime.as_secs(),
        exit_code: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|s| s.to_string()).collect()
    }
    const MID: Duration = Duration::from_secs(600);
    const EARLY: Duration = Duration::from_secs(5);

    #[test]
    fn crash_detection() {
        assert!(!is_crash(Some(0), false, &[]));
        assert!(is_crash(Some(1), false, &[]));
        assert!(is_crash(None, false, &[]));
        assert!(!is_crash(Some(1), true, &[]));
        assert!(is_crash(Some(0), false, &log(&["#@!@# Game crashed! Crash report saved to: #@!@# x.txt"])));
    }

    #[test]
    fn out_of_memory() {
        let l = log(&["[Render thread/ERROR]: oops", "java.lang.OutOfMemoryError: Java heap space"]);
        let c = analyze(&l, None, None, MID);
        assert_eq!(c.kind, "out_of_memory");
        assert!(c.retryable, "เล่นมานานแล้วค่อยเต็ม ให้เปิดใหม่ได้");
        assert!(!analyze(&l, None, None, EARLY).retryable);
    }

    #[test]
    fn java_version() {
        let l = log(&[
            "java.lang.UnsupportedClassVersionError: net/x/Mod has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0",
        ]);
        let c = analyze(&l, None, None, EARLY);
        assert_eq!(c.kind, "java_version");
        assert!(c.detail.contains("Java 21"), "{}", c.detail);
        assert!(!c.retryable);
    }

    #[test]
    fn fabric_missing_dependency() {
        let l = log(&[
            "[main/ERROR]: Incompatible mods found!",
            "net.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!",
            "A potential solution has been determined, this may resolve your problem:",
            "\t - Install fabric-api, any version.",
            "More details:",
            "\t - Mod 'Sodium Extra' (sodium-extra) 0.5.4 requires any version of fabric-api, which is missing!",
        ]);
        let c = analyze(&l, None, None, EARLY);
        assert_eq!(c.kind, "mod_dependency");
        assert!(!c.retryable);
        assert!(c.excerpt.iter().any(|e| e.contains("Install fabric-api")));
        assert!(c.excerpt.iter().any(|e| e.contains("Sodium Extra")));
    }

    #[test]
    fn mixin_culprit() {
        let l = log(&["org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: An unexpected critical error was encountered",
            "Caused by: org.spongepowered.asm.mixin.throwables.MixinApplyError: Mixin [foo.mixins.json:BarMixin] from phase [DEFAULT] in config [foo.mixins.json] FAILED during APPLY",
            "Mixin apply for mod coolmod failed foo.mixins.json:BarMixin"]);
        let c = analyze(&l, None, None, EARLY);
        assert_eq!(c.kind, "mixin");
        assert!(c.detail.contains("coolmod"), "{}", c.detail);
    }

    #[test]
    fn graphics_driver_crash() {
        let hs = "# A fatal error has been detected by the Java Runtime Environment:\n#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ff\n# Problematic frame:\n# C  [ig9icd64.dll+0x12345]\n";
        let c = analyze(&[], None, Some(hs), MID);
        assert_eq!(c.kind, "graphics_driver");
        assert!(c.retryable);
        assert!(c.excerpt.iter().any(|e| e.contains("ig9icd64.dll")));
        let c = analyze(&[], None, Some("# Problematic frame:\n# V  [jvm.dll+0x1]"), MID);
        assert_eq!(c.kind, "jvm_crash");
        assert!(c.retryable);
    }

    #[test]
    fn crash_report_mid_game() {
        let report = "---- Minecraft Crash Report ----\n// Uh... Did I do that?\n\nTime: 2026-01-01\nDescription: Ticking entity\n\njava.lang.NullPointerException: Cannot invoke \"x\"\n\tat net.minecraft.Foo.bar(Foo.java:1)\n\nSuspected Mods: Cool Mobs (coolmobs)\n";
        let c = analyze(&log(&["#@!@# Game crashed!"]), Some(report), None, MID);
        assert_eq!(c.kind, "game_crash");
        assert!(c.retryable);
        assert!(c.title.contains("Ticking entity"));
        assert!(c.excerpt.iter().any(|e| e.contains("Suspected Mods")));
        assert!(c.excerpt.iter().any(|e| e.contains("NullPointerException")));
        assert_eq!(analyze(&[], Some(report), None, EARLY).kind, "startup_crash");
    }

    #[test]
    fn unknown_exit() {
        let c = analyze(&log(&["[Render thread/INFO]: hello"]), None, None, MID);
        assert_eq!(c.kind, "unexpected_exit");
        assert!(c.retryable);
        let c = analyze(&log(&["Exception in thread \"main\" java.lang.RuntimeException: boom"]), None, None, EARLY);
        assert_eq!(c.kind, "startup_failed");
        assert!(!c.retryable);
        assert_eq!(c.excerpt.len(), 1);
    }

    #[test]
    fn reads_newest_report_since_launch() {
        let dir = std::env::temp_dir().join(format!("starmc-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("crash-reports")).unwrap();
        let launched = SystemTime::now();
        std::fs::write(dir.join("crash-reports/crash-new-client.txt"), "Description: Rendering overlay\n\njava.lang.IllegalStateException: x\n\tat a.b(c)\n").unwrap();
        let c = diagnose(&dir, launched, &[], Some(-1), MID);
        assert_eq!(c.report_file.as_deref(), Some("crash-new-client.txt"));
        assert!(c.title.contains("Rendering overlay"));
        assert_eq!(c.exit_code, Some(-1));
        // รายงานที่เกิดก่อนเปิดเกมรอบนี้ต้องไม่ถูกนับ
        let c = diagnose(&dir, launched + Duration::from_secs(60), &[], Some(1), MID);
        assert!(c.report_file.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
