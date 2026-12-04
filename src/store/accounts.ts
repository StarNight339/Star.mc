import { create } from "zustand";
import { Account, api, events } from "../lib/api";

interface AccountState {
  accounts: Account[];
  loggingIn: boolean;
  status?: string;
  error?: string;
  modalOpen: boolean;
  refresh: () => Promise<void>;
  login: () => Promise<void>;
  cancel: () => Promise<void>;
  remove: (uuid: string) => Promise<void>;
  setActive: (uuid: string) => Promise<void>;
  openModal: (open: boolean) => void;
}

export const useAccounts = create<AccountState>((set, get) => ({
  accounts: [],
  loggingIn: false,
  modalOpen: false,

  refresh: async () => set({ accounts: await api.listAccounts() }),

  login: async () => {
    if (get().loggingIn) return;
    set({ loggingIn: true, error: undefined, status: "กำลังเปิดเว็บเบราว์เซอร์..." });
    try {
      await api.loginMicrosoft();
      await get().refresh();
      set({ status: undefined });
    } catch (e) {
      set({ error: String(e), status: undefined });
    } finally {
      set({ loggingIn: false });
    }
  },

  cancel: () => api.cancelLogin(),

  remove: async (uuid) => {
    await api.removeAccount(uuid);
    await get().refresh();
  },

  setActive: async (uuid) => {
    await api.setActiveAccount(uuid);
    await get().refresh();
  },

  openModal: (modalOpen) => set({ modalOpen, error: modalOpen ? get().error : undefined }),
}));

events.onLoginStatus((status) => {
  if (useAccounts.getState().loggingIn) useAccounts.setState({ status });
});

export const activeAccount = (s: AccountState) => s.accounts.find((a) => a.active);

/** เล่นออฟไลน์ได้เมื่อเคยล็อกอินบัญชีที่มีเกมบนเครื่องนี้ (backend ตรวจซ้ำอีกชั้น) */
export const canPlayOffline = (s: AccountState) => s.accounts.some((a) => a.ownsGame);
