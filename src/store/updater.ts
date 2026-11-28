import { create } from "zustand";
import { check, Update } from "@tauri-apps/plugin-updater";

type Status = "idle" | "checking" | "none" | "available" | "downloading" | "error";

interface UpdaterState {
  status: Status;
  update: Update | null;
  /** ไบต์ที่โหลดแล้ว / ทั้งหมด (0 = ไม่ทราบขนาด) */
  done: number;
  total: number;
  error?: string;
  dismissed: boolean;
  check: () => Promise<void>;
  install: () => Promise<void>;
  dismiss: () => void;
}

export const useUpdater = create<UpdaterState>((set, get) => ({
  status: "idle",
  update: null,
  done: 0,
  total: 0,
  dismissed: false,

  async check() {
    const s = get().status;
    if (s === "checking" || s === "downloading") return;
    set({ status: "checking", error: undefined });
    try {
      const update = await check();
      set({ update, status: update ? "available" : "none", dismissed: false });
    } catch (e) {
      set({ status: "error", error: String(e) });
    }
  },

  async install() {
    const { update } = get();
    if (!update || get().status === "downloading") return;
    set({ status: "downloading", done: 0, total: 0, error: undefined });
    try {
      // Windows: ตัวติดตั้งจะปิด launcher แล้วเปิดเวอร์ชันใหม่ให้เอง
      await update.downloadAndInstall((e) => {
        if (e.event === "Started") set({ total: e.data.contentLength ?? 0 });
        else if (e.event === "Progress") set((st) => ({ done: st.done + e.data.chunkLength }));
      });
    } catch (e) {
      set({ status: "error", error: String(e) });
    }
  },

  dismiss: () => set({ dismissed: true }),
}));
