import { create } from "zustand";
import { api, events, ProgressEvent, stageLabel, VersionEntry } from "../lib/api";

type Phase = "idle" | "installing" | "running" | "error";

interface GameState {
  versions: VersionEntry[];
  version: string;
  username: string;
  ramMb: number;
  phase: Phase;
  progress?: ProgressEvent;
  message?: string;
  logs: string[];
  loadVersions: () => Promise<void>;
  setVersion: (v: string) => void;
  setUsername: (u: string) => void;
  play: () => Promise<void>;
}

const MAX_LOGS = 400;

function saved(key: string, fallback: string) {
  try {
    return localStorage.getItem(key) ?? fallback;
  } catch {
    return fallback;
  }
}
function save(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* ไม่เป็นไร */
  }
}

export const useGame = create<GameState>((set, get) => ({
  versions: [],
  version: saved("version", ""),
  username: saved("username", "Player"),
  ramMb: 4096,
  phase: "idle",
  logs: [],

  loadVersions: async () => {
    try {
      const list = await api.listVersions(false);
      set((s) => ({
        versions: list.versions,
        version: s.version || list.latest_release,
      }));
    } catch (e) {
      set({ phase: "error", message: `โหลดรายการเวอร์ชันไม่ได้: ${e}` });
    }
  },
  setVersion: (version) => {
    save("version", version);
    set({ version });
  },
  setUsername: (username) => {
    save("username", username);
    set({ username });
  },

  play: async () => {
    const { version, username, ramMb, phase } = get();
    if (!version || phase === "installing" || phase === "running") return;
    set({ phase: "installing", message: undefined, logs: [], progress: undefined });
    try {
      await api.launchGame(version, username, ramMb);
      set({ phase: "running", progress: undefined });
    } catch (e) {
      set({ phase: "error", message: String(e), progress: undefined });
    }
  },
}));

// ฟัง event จาก Rust ครั้งเดียวตอนโหลดแอป
events.onProgress((p) => {
  if (useGame.getState().phase === "installing") useGame.setState({ progress: p });
});
events.onLog((l) =>
  useGame.setState((s) => ({ logs: [...s.logs.slice(-(MAX_LOGS - 1)), l.line] })),
);
events.onExit((code) =>
  useGame.setState(
    code === 0 || code === null
      ? { phase: "idle", message: undefined }
      : { phase: "error", message: `เกมปิดตัวผิดปกติ (code ${code})` },
  ),
);

export function progressText(p?: ProgressEvent) {
  if (!p) return undefined;
  const label = stageLabel[p.stage] ?? p.stage;
  return p.total > 1 ? `${label} ${p.current}/${p.total}` : label;
}

export function progressRatio(p?: ProgressEvent) {
  if (!p) return 0;
  const order = ["meta", "libraries", "assets", "java", "launching"];
  const i = Math.max(0, order.indexOf(p.stage));
  const within = p.total > 0 ? p.current / p.total : 0;
  return Math.min(1, (i + within) / order.length);
}
