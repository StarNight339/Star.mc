//! ประเมิน rules ใน version JSON (ระบบปฏิบัติการ, สถาปัตยกรรม, features)
use crate::mojang::Rule;

#[derive(Default, Clone, Debug)]
pub struct Features {
    pub has_custom_resolution: bool,
    /// เปิดเกมแล้วเข้าเซิร์ฟเวอร์ทันที (1.20+)
    pub is_quick_play_multiplayer: bool,
}

impl Features {
    fn get(&self, name: &str) -> bool {
        match name {
            "has_custom_resolution" => self.has_custom_resolution,
            "is_quick_play_multiplayer" => self.is_quick_play_multiplayer,
            // is_demo_user, has_quick_plays_support, is_quick_play_singleplayer/realms : ไม่ใช้
            _ => false,
        }
    }
}

fn matches(rule: &Rule, features: &Features) -> bool {
    if let Some(os) = &rule.os {
        if let Some(name) = &os.name {
            if name != "windows" {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            let ok = match arch.as_str() {
                "x86" => cfg!(target_arch = "x86"),
                "x86_64" => cfg!(target_arch = "x86_64"),
                "arm64" => cfg!(target_arch = "aarch64"),
                _ => false,
            };
            if !ok {
                return false;
            }
        }
        // os.version (regex เช่น "^10\\.") — Windows 10/11 ถือว่าตรง
    }
    if let Some(feats) = &rule.features {
        for (k, v) in feats {
            if features.get(k) != *v {
                return false;
            }
        }
    }
    true
}

/// ไม่มี rules = อนุญาต; มี rules = ใช้ action ของ rule สุดท้ายที่ตรง (ค่าเริ่มต้นคือไม่อนุญาต)
pub fn allowed(rules: Option<&[Rule]>, features: &Features) -> bool {
    let Some(rules) = rules else { return true };
    if rules.is_empty() {
        return true;
    }
    let mut allow = false;
    for r in rules {
        if matches(r, features) {
            allow = r.action == "allow";
        }
    }
    allow
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mojang::Rule;

    fn rules(json: &str) -> Vec<Rule> {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn os_rules() {
        let f = Features::default();
        assert!(allowed(None, &f));
        // เฉพาะ osx → ไม่อนุญาตบน windows
        assert!(!allowed(Some(&rules(r#"[{"action":"allow","os":{"name":"osx"}}]"#)), &f));
        // อนุญาตทุกที่ยกเว้น osx
        assert!(allowed(
            Some(&rules(r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#)),
            &f
        ));
        assert!(allowed(Some(&rules(r#"[{"action":"allow","os":{"name":"windows"}}]"#)), &f));
    }

    #[test]
    fn feature_rules() {
        let r = rules(r#"[{"action":"allow","features":{"has_custom_resolution":true}}]"#);
        assert!(!allowed(Some(&r), &Features::default()));
        assert!(allowed(Some(&r), &Features { has_custom_resolution: true, ..Default::default() }));
        let demo = rules(r#"[{"action":"allow","features":{"is_demo_user":true}}]"#);
        assert!(!allowed(Some(&demo), &Features::default()));
    }
}
