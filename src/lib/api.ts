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

export type LoaderId = "vanilla" | "fabric" | "quilt" | "forge" | "neoforge";

export const loaderNames: Record<LoaderId, string> = {
  vanilla: "Vanilla",
  fabric: "Fabric",
  quilt: "Quilt",
  forge: "Forge",
  neoforge: "NeoForge",
};

export interface LoaderVersion {
  version: string;
  stable: boolean;
}

export interface Instance {
  id: string;
  name: string;
  version: string;
  loader: LoaderId;
  loaderVersion: string | null;
  /** null = ใช้ค่าจากตั้งค่าหลัก */
  ramMb: number | null;
  javaPath: string | null;
  jvmArgs: string;
  width: number | null;
  height: number | null;
  created: number;
  lastPlayed: number | null;
}

export interface Settings {
  ramMb: number;
  javaPath: string | null;
  jvmArgs: string;
  width: number | null;
  height: number | null;
  minimizeOnLaunch: boolean;
  showSnapshots: boolean;
  msClientId: string | null;
}

export interface Account {
  uuid: string;
  name: string;
  skinUrl: string | null;
  active: boolean;
  /** ผ่านการตรวจ entitlements แล้ว */
  ownsGame: boolean;
}

export interface SystemInfo {
  totalRamMb: number;
  dataDir: string;
}

export interface JavaInfo {
  path: string;
  version: string;
  major: number;
}

export type Stage =
  | "meta"
  | "libraries"
  | "assets"
  | "java"
  | "loader"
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

  listInstances: () => invoke<Instance[]>("list_instances"),
  listLoaderVersions: (loader: LoaderId, mc: string) =>
    invoke<LoaderVersion[]>("list_loader_versions", { loader, mc }),
  createInstance: (name: string, version: string, loader: LoaderId, loaderVersion: string | null) =>
    invoke<Instance>("create_instance", { name, version, loader, loaderVersion }),
  updateInstance: (instance: Instance) => invoke<Instance>("update_instance", { instance }),
  deleteInstance: (id: string) => invoke<void>("delete_instance", { id }),
  openInstanceFolder: (id: string) => invoke<void>("open_instance_folder", { id }),
  openDataFolder: () => invoke<void>("open_data_folder"),

  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  systemInfo: () => invoke<SystemInfo>("system_info"),
  detectJavas: () => invoke<JavaInfo[]>("detect_javas"),
  checkJava: (path: string) => invoke<JavaInfo>("check_java", { path }),

  launchInstance: (id: string, username: string, offline: boolean) =>
    invoke<void>("launch_instance", { id, username, offline }),

  listAccounts: () => invoke<Account[]>("list_accounts"),
  loginMicrosoft: () => invoke<Account>("login_microsoft"),
  cancelLogin: () => invoke<void>("cancel_login"),
  removeAccount: (uuid: string) => invoke<void>("remove_account", { uuid }),
  setActiveAccount: (uuid: string) => invoke<void>("set_active_account", { uuid }),
};

export const events = {
  onLoginStatus: (cb: (text: string) => void): Promise<UnlistenFn> =>
    listen<string>("login-status", (e) => cb(e.payload)),
  onProgress: (cb: (e: ProgressEvent) => void): Promise<UnlistenFn> =>
    listen<ProgressEvent>("install-progress", (e) => cb(e.payload)),
  onLog: (cb: (e: LogLine) => void): Promise<UnlistenFn> =>
    listen<LogLine>("game-log", (e) => cb(e.payload)),
  onExit: (cb: (code: number | null, instanceId: string) => void): Promise<UnlistenFn> =>
    listen<{ code: number | null; instanceId: string }>("game-exit", (e) =>
      cb(e.payload.code, e.payload.instanceId),
    ),
};

export const stageLabel: Record<Stage, string> = {
  meta: "กำลังโหลดข้อมูลเวอร์ชัน",
  libraries: "กำลังดาวน์โหลด libraries",
  assets: "กำลังดาวน์โหลด assets",
  java: "กำลังเตรียม Java",
  loader: "กำลังติดตั้ง mod loader (ครั้งแรกอาจใช้เวลา 1–2 นาที)",
  done: "ติดตั้งเสร็จแล้ว",
  launching: "กำลังเปิดเกม",
  running: "เกมกำลังทำงาน",
};
