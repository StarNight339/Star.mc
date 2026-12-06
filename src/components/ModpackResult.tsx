// แจ้งผลหลังติดตั้ง modpack: ไปที่ instance ใหม่ และบอกไฟล์ที่ต้องโหลดเองจาก CurseForge (ถ้ามี)
import { create } from "zustand";
import { CheckCircle2, ExternalLink, FolderOpen, Settings2, TriangleAlert } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, ModpackInstall } from "../lib/api";
import { useUi } from "../store/ui";
import { Button, InstanceIcon, Modal } from "./ui";

export const useModpackResult = create<{
  result: ModpackInstall | null;
  show: (r: ModpackInstall) => void;
  close: () => void;
}>((set) => ({
  result: null,
  show: (result) => set({ result }),
  close: () => set({ result: null }),
}));

export function ModpackResultDialog() {
  const { result, close } = useModpackResult();
  const setOpenInstance = useUi((s) => s.setOpenInstance);
  const inst = result?.instance;
  const blocked = result?.blocked ?? [];
  const folders = [...new Set(blocked.map((b) => b.folder))];

  return (
    <Modal open={!!result} onClose={close} title="ติดตั้ง Modpack แล้ว" width="max-w-xl">
      {inst && (
        <div className="flex flex-col gap-4">
          <div className="flex items-center gap-3">
            <InstanceIcon inst={inst} size={48} />
            <div className="min-w-0 flex-1">
              <p className="flex items-center gap-1.5 font-semibold">
                <CheckCircle2 size={16} className="text-emerald-300" /> {inst.name}
              </p>
              <p className="text-sm text-muted">
                Minecraft {inst.version} · {inst.loader}
                {inst.pack && ` · ${inst.pack.versionId}`}
              </p>
            </div>
          </div>

          {blocked.length > 0 && (
            <div className="flex flex-col gap-3 rounded-xl bg-amber-500/10 p-3 ring-1 ring-amber-400/20">
              <div className="flex gap-2 text-sm">
                <TriangleAlert size={16} className="mt-0.5 shrink-0 text-amber-300" />
                <span>
                  มี {blocked.length} ไฟล์ที่ผู้สร้างไม่อนุญาตให้ launcher อื่นดาวน์โหลดแทน — กรุณาดาวน์โหลดจากเว็บ CurseForge
                  แล้ววางไฟล์ลงในโฟลเดอร์ที่ระบุก่อนเริ่มเล่น
                </span>
              </div>
              <div className="flex max-h-56 flex-col divide-y divide-white/5 overflow-y-auto rounded-lg bg-black/20">
                {blocked.map((b) => (
                  <div key={b.fileName} className="flex items-center gap-2 px-3 py-2">
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-sm font-medium">{b.name}</p>
                      <p className="truncate text-[11px] text-muted">
                        {b.folder}/{b.fileName}
                      </p>
                    </div>
                    <Button className="px-2.5 py-1 text-xs" onClick={() => openUrl(b.url)}>
                      <ExternalLink size={12} /> ดาวน์โหลด
                    </Button>
                  </div>
                ))}
              </div>
              <div className="flex flex-wrap gap-2">
                {folders.map((f) => (
                  <Button key={f} className="py-1.5 text-xs" onClick={() => api.openInstanceFolder(inst.id, f)}>
                    <FolderOpen size={13} /> เปิดโฟลเดอร์ {f}
                  </Button>
                ))}
              </div>
            </div>
          )}

          <div className="flex justify-end gap-2">
            <Button onClick={close}>ปิด</Button>
            <Button
              variant="primary"
              onClick={() => {
                close();
                setOpenInstance(inst.id);
              }}
            >
              <Settings2 size={15} /> ไปที่ Instance
            </Button>
          </div>
        </div>
      )}
    </Modal>
  );
}
