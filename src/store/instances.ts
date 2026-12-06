import { create } from "zustand";
import { api, Instance, LoaderId, ModpackInstall, ProjectSource, Settings, SystemInfo, VersionEntry } from "../lib/api";

function saved(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function save(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* ไม่เป็นไร */
  }
}

interface DataState {
  instances: Instance[];
  selectedId: string | null;
  versions: VersionEntry[];
  latestRelease: string;
  versionsError?: string;
  settings?: Settings;
  system?: SystemInfo;

  loadAll: () => Promise<void>;
  loadVersions: (snapshots: boolean) => Promise<void>;
  refreshInstances: () => Promise<void>;
  select: (id: string) => void;
  createInstance: (name: string, version: string, loader: LoaderId, loaderVersion: string | null) => Promise<Instance>;
  importModpack: (source: string, sync: boolean) => Promise<ModpackInstall>;
  /** ติดตั้ง modpack จาก Modrinth/CurseForge เป็น instance ใหม่แล้วเลือกไว้ */
  installModpack: (source: ProjectSource, projectId: string, versionId?: string | null) => Promise<ModpackInstall>;
  syncInstance: (id: string) => Promise<boolean>;
  updateInstance: (inst: Instance) => Promise<void>;
  deleteInstance: (id: string) => Promise<void>;
  saveSettings: (s: Settings) => Promise<void>;
  /** เปิดหน้าต่างเลือกรูปแล้วตั้งเป็นพื้นหลัง (false = กดยกเลิก) */
  pickBackground: () => Promise<boolean>;
  clearBackground: () => Promise<void>;
  pickInstanceIcon: (id: string) => Promise<boolean>;
  clearInstanceIcon: (id: string) => Promise<void>;
}

function replaceInstance(list: Instance[], inst: Instance) {
  return list.map((i) => (i.id === inst.id ? inst : i));
}

export const useData = create<DataState>((set, get) => ({
  instances: [],
  selectedId: saved("instance"),
  versions: [],
  latestRelease: "",

  loadAll: async () => {
    const [settings, system] = await Promise.all([api.getSettings(), api.systemInfo()]);
    set({ settings, system });
    await Promise.all([get().refreshInstances(), get().loadVersions(settings.showSnapshots)]);
  },

  loadVersions: async (snapshots) => {
    try {
      const list = await api.listVersions(snapshots);
      set({ versions: list.versions, latestRelease: list.latest_release, versionsError: undefined });
    } catch (e) {
      set({ versionsError: `ไม่สามารถโหลดรายการเวอร์ชันได้: ${e}` });
    }
  },

  refreshInstances: async () => {
    const instances = await api.listInstances();
    const { selectedId } = get();
    const stillThere = instances.some((i) => i.id === selectedId);
    set({ instances, selectedId: stillThere ? selectedId : (instances[0]?.id ?? null) });
  },

  select: (id) => {
    save("instance", id);
    set({ selectedId: id });
  },

  createInstance: async (name, version, loader, loaderVersion) => {
    const inst = await api.createInstance(name, version, loader, loaderVersion);
    await get().refreshInstances();
    get().select(inst.id);
    return inst;
  },

  importModpack: async (source, sync) => {
    const r = await api.importModpack(source, sync);
    await get().refreshInstances();
    get().select(r.instance.id);
    return r;
  },

  installModpack: async (source, projectId, versionId = null) => {
    const r = await api.installModpack(source, projectId, versionId);
    await get().refreshInstances();
    get().select(r.instance.id);
    return r;
  },

  syncInstance: async (id) => {
    const changed = await api.syncInstance(id);
    await get().refreshInstances();
    return changed;
  },

  updateInstance: async (inst) => {
    const saved = await api.updateInstance(inst);
    set((s) => ({ instances: replaceInstance(s.instances, saved) }));
  },

  pickBackground: async () => {
    const path = await api.pickImage();
    if (!path) return false;
    set({ settings: await api.setBackground(path) });
    return true;
  },

  clearBackground: async () => {
    set({ settings: await api.clearBackground() });
  },

  pickInstanceIcon: async (id) => {
    const path = await api.pickImage();
    if (!path) return false;
    const inst = await api.setInstanceIcon(id, path);
    set((s) => ({ instances: replaceInstance(s.instances, inst) }));
    return true;
  },

  clearInstanceIcon: async (id) => {
    const inst = await api.clearInstanceIcon(id);
    set((s) => ({ instances: replaceInstance(s.instances, inst) }));
  },

  deleteInstance: async (id) => {
    await api.deleteInstance(id);
    await get().refreshInstances();
  },

  saveSettings: async (s) => {
    const prev = get().settings;
    const settings = await api.saveSettings(s);
    set({ settings });
    if (prev?.showSnapshots !== settings.showSnapshots) await get().loadVersions(settings.showSnapshots);
  },
}));

export function selectedInstance(s: DataState) {
  return s.instances.find((i) => i.id === s.selectedId);
}
