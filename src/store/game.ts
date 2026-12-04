import { create } from "zustand";
import { api, events, LogLine, ProgressEvent, stageLabel } from "../lib/api";
import { useData } from "./instances";
import { canPlayOffline, useAccounts } from "./accounts";

type Phase = "idle" | "installing" | "running" | "error";

interface GameState {
  username: string;
  offline: boolean;
  phase: Phase;
  /** instance ที่กำลังติดตั้ง/เล่นอยู่ */
  activeId?: string;
  progress?: ProgressEvent;
  message?: string;
  logs: LogLine[];
  setUsername: (u: string) => void;
  setOffline: (o: boolean) => void;
  play: (instanceId: string, join?: string) => Promise<void>;
  stop: () => Promise<void>;
  clearLogs: () => void;
}

const MAX_LOGS = 3000;

function saved(key: string, fallback: string) {
  try {
    return localStorage.getItem(key) ?? fallback;
  } catch {
    return fallback;
  }
}

export const useGame = create<GameState>((set, get) => ({
  username: saved("username", "Player"),
  offline: false,
  phase: "idle",
  logs: [],

  setUsername: (username) => {
    try {
      localStorage.setItem("username", username);
    } catch {
      /* ไม่เป็นไร */
    }
    set({ username });
  },

  setOffline: (offline) => set({ offline }),

  stop: () => api.stopGame(),

  play: async (instanceId, join) => {
    const { username, phase } = get();
    const offline = get().offline && canPlayOffline(useAccounts.getState());
    if (phase === "installing" || phase === "running") return;
    set({ phase: "installing", activeId: instanceId, message: undefined, logs: [], progress: undefined });
    try {
      await api.launchInstance(instanceId, username, offline, join ?? null);
      set({ phase: "running", progress: undefined });
      // lastPlayed เปลี่ยน → รายการเรียงใหม่
      useData.getState().refreshInstances();
    } catch (e) {
      set({ phase: "error", message: String(e), progress: undefined });
    }
  },

  clearLogs: () => set({ logs: [] }),
}));

// ฟัง event จาก Rust ครั้งเดียวตอนโหลดแอป
events.onProgress((p) => {
  if (useGame.getState().phase === "installing") useGame.setState({ progress: p });
});

// รวม log เป็นชุด ๆ ทุก 100ms เพื่อไม่ให้ React render ทุกบรรทัด
let pending: LogLine[] = [];
let flushTimer: number | undefined;
events.onLog((l) => {
  pending.push(l);
  flushTimer ??= window.setTimeout(() => {
    const batch = pending;
    pending = [];
    flushTimer = undefined;
    useGame.setState((s) => ({ logs: [...s.logs, ...batch].slice(-MAX_LOGS) }));
  }, 100);
});

events.onExit((code) =>
  useGame.setState(
    code === 0 || code === null
      ? { phase: "idle", message: undefined }
      : { phase: "error", message: `เกมปิดตัวลงอย่างผิดปกติ (รหัส ${code}) — โปรดดูรายละเอียดที่หน้า Console` },
  ),
);

export function progressText(p?: ProgressEvent) {
  if (!p) return undefined;
  const label = stageLabel[p.stage] ?? p.stage;
  return p.total > 1 ? `${label} ${p.current}/${p.total}` : label;
}

export function progressRatio(p?: ProgressEvent) {
  if (!p) return 0;
  const order = ["modpack", "meta", "java", "loader", "libraries", "assets", "launching"];
  const i = Math.max(0, order.indexOf(p.stage));
  const within = p.total > 0 ? p.current / p.total : 0;
  return Math.min(1, (i + within) / order.length);
}
