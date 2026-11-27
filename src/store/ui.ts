import { create } from "zustand";

export type Page = "home" | "instances" | "mods" | "console" | "settings";

interface UiState {
  page: Page;
  setPage: (page: Page) => void;
}

export const useUi = create<UiState>((set) => ({
  page: "home",
  setPage: (page) => set({ page }),
}));
