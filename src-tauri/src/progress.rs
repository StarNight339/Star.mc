//! ส่งความคืบหน้าไปที่ UI ผ่าน event "install-progress" (จำกัดความถี่ไม่ให้ UI ทำงานหนัก)
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone)]
pub struct ProgressEvent {
    pub stage: String,
    pub current: u64,
    pub total: u64,
}

pub struct Progress {
    app: Option<AppHandle>,
    last: Mutex<Instant>,
}

impl Clone for Progress {
    fn clone(&self) -> Self {
        Self {
            app: self.app.clone(),
            last: Mutex::new(Instant::now() - Duration::from_secs(1)),
        }
    }
}

impl Progress {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app: Some(app),
            last: Mutex::new(Instant::now() - Duration::from_secs(1)),
        }
    }

    /// ไม่ส่ง event (ใช้ในเทสต์)
    #[cfg(test)]
    pub fn silent() -> Self {
        Self {
            app: None,
            last: Mutex::new(Instant::now()),
        }
    }

    /// `force` = ส่งทันทีไม่สนใจการจำกัดความถี่ (ใช้ตอนเริ่ม/จบแต่ละขั้น)
    pub fn report(&self, stage: &str, current: u64, total: u64, force: bool) {
        {
            let mut last = self.last.lock().unwrap();
            if !force && last.elapsed() < Duration::from_millis(80) {
                return;
            }
            *last = Instant::now();
        }
        let Some(app) = &self.app else { return };
        let _ = app.emit(
            "install-progress",
            ProgressEvent {
                stage: stage.to_string(),
                current,
                total,
            },
        );
    }
}
