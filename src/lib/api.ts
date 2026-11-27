// ตัวเชื่อมกับคำสั่ง Rust (src-tauri/src/commands.rs)
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";

export interface VersionEntry {
  id: string;
  type: "release" | "snapshot" | "old_beta" | "old_alpha";
  url: string;
  sha1: string;
  releaseTime: string;
}

export interface VersionList {
  latest_release: string;
  versions: VersionEntry[];
}

export type Stage =
  | "meta"
  | "libraries"
  | "assets"
  | "java"
  | "done"
  | "launching"
  | "running";

export interface ProgressEvent {
  stage: Stage;
  current: number;
  total: number;
}

export interface LogLine {
  line: string;
  error: boolean;
}

export const api = {
  listVersions: (snapshots = false) => invoke<VersionList>("list_versions", { snapshots }),
  launchGame: (version: string, username: string, ramMb: number) =>
    invoke<void>("launch_game", { version, username, ramMb }),
};

export const events = {
  onProgress: (cb: (e: ProgressEvent) => void): Promise<UnlistenFn> =>
    listen<ProgressEvent>("install-progress", (e) => cb(e.payload)),
  onLog: (cb: (e: LogLine) => void): Promise<UnlistenFn> =>
    listen<LogLine>("game-log", (e) => cb(e.payload)),
  onExit: (cb: (code: number | null) => void): Promise<UnlistenFn> =>
    listen<{ code: number | null }>("game-exit", (e) => cb(e.payload.code)),
};

export const stageLabel: Record<Stage, string> = {
  meta: "กำลังโหลดข้อมูลเวอร์ชัน",
  libraries: "กำลังดาวน์โหลด libraries",
  assets: "กำลังดาวน์โหลด assets",
  java: "กำลังเตรียม Java",
  done: "ติดตั้งเสร็จแล้ว",
  launching: "กำลังเปิดเกม",
  running: "เกมกำลังทำงาน",
};
