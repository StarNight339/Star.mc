// ตัวเชื่อมกับคำสั่ง Rust (src-tauri/src/commands.rs)
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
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
  /** instance ที่สร้างจาก modpack */
  pack: PackSource | null;
  /** ชื่อไฟล์รูปในโฟลเดอร์ instance (null = ใช้ตัวอักษร) */
  icon: string | null;
}

export interface PackSource {
  /** มีค่า = อัปเดตอัตโนมัติจาก URL นี้ก่อนเล่น */
  url: string | null;
  name: string;
  versionId: string;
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
  servers: SavedServer[];
  /** ชื่อไฟล์ใน <dataDir>/backgrounds (เปลี่ยนผ่าน setBackground เท่านั้น) */
  background: string | null;
  /** 0–90 % */
  backgroundDim: number;
  /** 0–20 px */
  backgroundBlur: number;
  appearance: Appearance;
}

/** ปรับแต่งรูปลักษณ์ (null = ค่าเริ่มต้น) */
export interface Appearance {
  font: string | null;
  /** 80–130 % */
  fontScale: number;
  /** #rrggbb */
  accent: string | null;
  accent2: string | null;
  greeting: string | null;
  title: string | null;
  tagline: string | null;
  playLabel: string | null;
}

export interface SavedServer {
  name: string;
  address: string;
  /** null = ใช้ instance ที่เลือกอยู่ */
  instanceId: string | null;
}

export interface ServerStatus {
  address: string;
  motd: string;
  version: string;
  protocol: number;
  online: number;
  max: number;
  sample: string[];
  favicon: string | null;
  latencyMs: number;
}

export type ModKind = "mod" | "resourcepack" | "shader";

export interface ModHit {
  projectId: string;
  slug: string;
  title: string;
  description: string;
  author: string;
  iconUrl: string | null;
  downloads: number;
  clientSide: Side;
  serverSide: Side;
}

/** ต้องลงฝั่งไหน (ข้อมูลจาก Modrinth) */
export type Side = "required" | "optional" | "unsupported" | "unknown";

/** ตัวกรองฝั่งตอนค้นหา (ดู side_facets ใน modrinth.rs) */
export type SideFilter = "all" | "client" | "server" | "client_only" | "server_only" | "both";

export const sideFilters: { id: SideFilter; label: string }[] = [
  { id: "all", label: "ทั้งหมด" },
  { id: "client", label: "ใช้ได้ฝั่ง Client" },
  { id: "server", label: "ใช้ได้ฝั่ง Server" },
  { id: "client_only", label: "Client เท่านั้น" },
  { id: "server_only", label: "Server เท่านั้น" },
  { id: "both", label: "ต้องติดตั้งทั้งสองฝั่ง" },
];

/** ใช้กรองรายการที่ติดตั้งแล้วแบบเดียวกับ facet ของ Modrinth */
export function matchSide(f: SideFilter, client: Side | null, server: Side | null) {
  const ok = (s: Side | null) => s === "required" || s === "optional";
  switch (f) {
    case "all":
      return true;
    case "client":
      return ok(client);
    case "server":
      return ok(server);
    case "client_only":
      return ok(client) && server === "unsupported";
    case "server_only":
      return ok(server) && client === "unsupported";
    case "both":
      return client === "required" && server === "required";
  }
}

/** URL ของไฟล์รูปในโฟลเดอร์ข้อมูล ผ่าน asset protocol (ชื่อไฟล์เปลี่ยนทุกครั้ง จึงไม่ติด cache) */
export function localImage(dataDir: string | undefined, ...parts: string[]) {
  if (!dataDir) return undefined;
  return convertFileSrc([dataDir, ...parts].join("\\"));
}

export interface ModSearch {
  hits: ModHit[];
  total: number;
}

export interface InstalledMod {
  file: string;
  enabled: boolean;
  title: string | null;
  iconUrl: string | null;
  projectId: string | null;
  version: string | null;
  update: string | null;
  /** ติดตั้งโดย modpack */
  managed: boolean;
  clientSide: Side | null;
  serverSide: Side | null;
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
  | "modpack"
  | "mods"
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
  openInstanceFolder: (id: string, sub?: string) => invoke<void>("open_instance_folder", { id, sub }),

  searchMods: (id: string, kind: ModKind, query: string, sort: string, side: SideFilter, offset: number) =>
    invoke<ModSearch>("search_mods", { id, kind, query, sort, side, offset }),
  listMods: (id: string, kind: ModKind) => invoke<InstalledMod[]>("list_mods", { id, kind }),
  installMod: (id: string, kind: ModKind, projectId: string) =>
    invoke<string[]>("install_mod", { id, kind, projectId }),
  updateMod: (id: string, kind: ModKind, file: string) => invoke<void>("update_mod", { id, kind, file }),
  setModEnabled: (id: string, kind: ModKind, file: string, enabled: boolean) =>
    invoke<string>("set_mod_enabled", { id, kind, file, enabled }),
  removeMod: (id: string, kind: ModKind, file: string) => invoke<void>("remove_mod", { id, kind, file }),

  pingServer: (address: string) => invoke<ServerStatus>("ping_server", { address }),
  stopGame: () => invoke<void>("stop_game"),
  openDataFolder: () => invoke<void>("open_data_folder"),

  pickModpackFile: () => invoke<string | null>("pick_modpack_file"),
  /** source = URL หรือ path ของไฟล์ .mrpack */
  importModpack: (source: string, sync: boolean) => invoke<Instance>("import_modpack", { source, sync }),
  /** คืน true ถ้ามีเวอร์ชันใหม่ */
  syncInstance: (id: string) => invoke<boolean>("sync_instance", { id }),

  pickImage: () => invoke<string | null>("pick_image"),
  setBackground: (path: string) => invoke<Settings>("set_background", { path }),
  clearBackground: () => invoke<Settings>("clear_background"),
  setInstanceIcon: (id: string, path: string) => invoke<Instance>("set_instance_icon", { id, path }),
  clearInstanceIcon: (id: string) => invoke<Instance>("clear_instance_icon", { id }),

  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  systemInfo: () => invoke<SystemInfo>("system_info"),
  detectJavas: () => invoke<JavaInfo[]>("detect_javas"),
  checkJava: (path: string) => invoke<JavaInfo>("check_java", { path }),

  /** join = host[:port] ของเซิร์ฟเวอร์ที่จะเข้าทันทีหลังเปิดเกม */
  launchInstance: (id: string, username: string, offline: boolean, join: string | null = null) =>
    invoke<void>("launch_instance", { id, username, offline, join }),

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
  libraries: "กำลังดาวน์โหลดไลบรารี",
  assets: "กำลังดาวน์โหลดทรัพยากรของเกม",
  java: "กำลังเตรียมความพร้อมของ Java",
  loader: "กำลังติดตั้ง Mod loader (ครั้งแรกอาจใช้เวลา 1–2 นาที)",
  modpack: "กำลังติดตั้งไฟล์ Modpack",
  mods: "กำลังดาวน์โหลด",
  done: "ติดตั้งเสร็จสมบูรณ์",
  launching: "กำลังเปิดเกม",
  running: "เกมกำลังทำงาน",
};
