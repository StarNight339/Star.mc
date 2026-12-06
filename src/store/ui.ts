import { create } from "zustand";

export type Page = "home" | "instances" | "mods" | "console" | "settings";

interface UiState {
  page: Page;
  setPage: (page: Page) => void;
  /** instance ที่เปิดหน้ารายละเอียดอยู่ในหน้า Instances (null = หน้ารวม) */
  openInstance: string | null;
  setOpenInstance: (id: string | null) => void;
  /** หมวดในหน้าตั้งค่าที่จะเปิดให้ทันที */
  settingsTarget: string | null;
  openSettings: (category: string) => void;
}

export const useUi = create<UiState>((set) => ({
  page: "home",
  setPage: (page) => set({ page }),
  openInstance: null,
  settingsTarget: null,
  openSettings: (settingsTarget) => set({ settingsTarget, page: "settings" }),
  setOpenInstance: (openInstance) => set(openInstance ? { openInstance, page: "instances" } : { openInstance }),
}));
