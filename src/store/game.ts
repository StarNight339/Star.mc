import { create } from "zustand";
import { api, CrashInfo, events, LogLine, ProgressEvent, stageLabel } from "../lib/api";
import { useData } from "./instances";
import { canPlayOffline, useAccounts } from "./accounts";

type Phase = "idle" | "installing" | "running" | "error";

/** เปิดเกมใหม่อัตโนมัติหลังแครชได้ติดกันไม่เกินกี่ครั้ง (กันวนเปิด-แครชไม่รู้จบ) */
export const MAX_AUTO_RESTARTS = 2;
/** นับถอยหลังก่อนเปิดใหม่ ให้มีเวลากดยกเลิก */
export const AUTO_RESTART_DELAY_MS = 3000;
/** เล่นได้นานเท่านี้ก่อนแครช = นับรอบใหม่ */
const STABLE_SECS = 600;

export interface CrashState {
  info: CrashInfo;
  instanceId: string;
  /** เวลาที่จะเปิดเกมใหม่อัตโนมัติ (ms) */
  restartAt?: number;
  /** เหตุที่ไม่เปิดใหม่ให้เอง ทั้งที่เปิดใหม่ได้ */
  noAutoReason?: "disabled" | "limit" | "cancelled";
}

interface GameState {
  username: string;
  offline: boolean;
  phase: Phase;
  /** instance ที่กำลังติดตั้ง/เล่นอยู่ */
  activeId?: string;
  progress?: ProgressEvent;
  message?: string;
  logs: LogLine[];
  /** แครชล่าสุด (แสดงหน้าต่างแจ้งเตือน) */
  crash?: CrashState;
  /** เซิร์ฟเวอร์ที่เข้าในการเล่นรอบล่าสุด (ใช้ตอนเปิดใหม่หลังแครช) */
  lastJoin?: string;
  setUsername: (u: string) => void;
  setOffline: (o: boolean) => void;
  play: (instanceId: string, join?: string) => Promise<void>;
  stop: () => Promise<void>;
  clearLogs: () => void;
  /** เปิดเกมใหม่หลังแครช (auto = มาจากการนับถอยหลัง) */
  restartAfterCrash: (auto?: boolean) => void;
  cancelAutoRestart: () => void;
  dismissCrash: () => void;
}

let restartTimer: number | undefined;
let autoRestarts = 0;
function clearRestartTimer() {
  if (restartTimer !== undefined) window.clearTimeout(restartTimer);
  restartTimer = undefined;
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
    clearRestartTimer();
    set({
      phase: "installing",
      activeId: instanceId,
      message: undefined,
      logs: [],
      progress: undefined,
      crash: undefined,
      lastJoin: join,
    });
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

  restartAfterCrash: (auto = false) => {
    const crash = get().crash;
    clearRestartTimer();
    if (!crash) return;
    if (auto) autoRestarts++;
    get().play(crash.instanceId, get().lastJoin);
  },

  cancelAutoRestart: () => {
    clearRestartTimer();
    set((s) => (s.crash ? { crash: { ...s.crash, restartAt: undefined, noAutoReason: "cancelled" } } : {}));
  },

  dismissCrash: () => {
    clearRestartTimer();
    set({ crash: undefined });
  },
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

events.onExit(({ instanceId, crash }) => {
  clearRestartTimer();
  if (!crash) {
    // ปิดเกมตามปกติหรือผู้เล่นกดบังคับปิดเอง
    autoRestarts = 0;
    useGame.setState({ phase: "idle", message: undefined, crash: undefined });
    return;
  }
  if (crash.uptimeSecs >= STABLE_SECS) autoRestarts = 0;
  const enabled = useData.getState().settings?.autoRestart ?? true;
  const auto = crash.retryable && enabled && autoRestarts < MAX_AUTO_RESTARTS;
  const state: CrashState = { info: crash, instanceId };
  if (auto) {
    state.restartAt = Date.now() + AUTO_RESTART_DELAY_MS;
    restartTimer = window.setTimeout(() => useGame.getState().restartAfterCrash(true), AUTO_RESTART_DELAY_MS);
  } else if (crash.retryable) {
    state.noAutoReason = enabled ? "limit" : "disabled";
  }
  useGame.setState({ phase: "error", message: crash.title, crash: state });
});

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
