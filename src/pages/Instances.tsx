import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Boxes, FolderOpen, Pencil, Play, Plus, Trash2 } from "lucide-react";
import { api, Instance, LoaderId, loaderNames } from "../lib/api";
import { useData } from "../store/instances";
import { useGame } from "../store/game";
import { useUi } from "../store/ui";
import {
  Button,
  Field,
  IconButton,
  inputClass,
  JavaSelect,
  LoaderSelect,
  Modal,
  RamSlider,
  ResolutionInput,
  timeAgo,
  Toggle,
  VersionSelect,
} from "../components/ui";

export function Instances() {
  const { instances, selectedId, select } = useData();
  const [creating, setCreating] = useState(false);
  const [editing, setEditing] = useState<Instance | null>(null);
  const [deleting, setDeleting] = useState<Instance | null>(null);
  const { play, phase } = useGame();
  const setPage = useUi((s) => s.setPage);
  const busy = phase === "installing" || phase === "running";

  return (
    <div className="p-8">
      <div className="mb-6 flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold">Instances</h1>
          <p className="text-sm text-muted">แต่ละชุดมีเซฟ มอด และการตั้งค่าแยกกัน</p>
        </div>
        <Button variant="primary" onClick={() => setCreating(true)}>
          <Plus size={16} /> สร้าง instance
        </Button>
      </div>

      {instances.length === 0 ? (
        <div className="glass grid place-items-center gap-3 rounded-2xl p-12 text-center">
          <Boxes size={40} className="text-muted" />
          <p className="text-muted">ยังไม่มี instance สร้างชุดแรกเพื่อเริ่มเล่นได้เลย</p>
          <Button variant="primary" onClick={() => setCreating(true)}>
            <Plus size={16} /> สร้าง instance
          </Button>
        </div>
      ) : (
        <motion.div layout className="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-4">
          <AnimatePresence>
            {instances.map((inst) => {
              const active = inst.id === selectedId;
              return (
                <motion.div
                  key={inst.id}
                  layout
                  initial={{ opacity: 0, scale: 0.95 }}
                  animate={{ opacity: 1, scale: 1 }}
                  exit={{ opacity: 0, scale: 0.9 }}
                  transition={{ type: "spring", stiffness: 380, damping: 30 }}
                  onClick={() => select(inst.id)}
                  className={`glass group cursor-pointer rounded-2xl p-4 transition-shadow ${
                    active ? "ring-2 ring-accent/70 shadow-[0_0_30px_-8px] shadow-accent/60" : ""
                  }`}
                >
                  <div className="flex items-start gap-3">
                    <div className="grid size-11 shrink-0 place-items-center rounded-xl bg-gradient-to-br from-accent/40 to-accent-2/30 text-lg font-bold">
                      {inst.name.slice(0, 1).toUpperCase()}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="truncate font-semibold">{inst.name}</div>
                      <div className="text-xs text-muted">
                        {loaderNames[inst.loader] ?? inst.loader} {inst.version}
                        {inst.loaderVersion && <span className="opacity-60"> · {inst.loaderVersion}</span>}
                      </div>
                      <div className="mt-1 text-[11px] text-muted">{timeAgo(inst.lastPlayed)}</div>
                    </div>
                  </div>
                  <div className="mt-4 flex items-center gap-1">
                    <Button
                      variant={active ? "primary" : "ghost"}
                      className="flex-1 py-1.5"
                      disabled={busy}
                      onClick={() => {
                        select(inst.id);
                        play(inst.id);
                        setPage("home");
                      }}
                    >
                      <Play size={14} fill="currentColor" /> เล่น
                    </Button>
                    <IconButton label="แก้ไข" onClick={() => setEditing(inst)}>
                      <Pencil size={15} />
                    </IconButton>
                    <IconButton label="เปิดโฟลเดอร์" onClick={() => api.openInstanceFolder(inst.id)}>
                      <FolderOpen size={15} />
                    </IconButton>
                    <IconButton label="ลบ" danger onClick={() => setDeleting(inst)}>
                      <Trash2 size={15} />
                    </IconButton>
                  </div>
                </motion.div>
              );
            })}
          </AnimatePresence>
        </motion.div>
      )}

      <CreateModal open={creating} onClose={() => setCreating(false)} />
      <InstanceEditor instance={editing} onClose={() => setEditing(null)} />
      <DeleteModal instance={deleting} onClose={() => setDeleting(null)} />
    </div>
  );
}

function CreateModal({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { latestRelease, createInstance } = useData();
  const [name, setName] = useState("");
  const [version, setVersion] = useState("");
  const [loader, setLoader] = useState<LoaderId>("vanilla");
  const [loaderVersion, setLoaderVersion] = useState<string | null>(null);
  const [error, setError] = useState<string>();
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (open) {
      setName("");
      setVersion(latestRelease);
      setLoader("vanilla");
      setLoaderVersion(null);
      setError(undefined);
    }
  }, [open, latestRelease]);

  const fallbackName = `${loader === "vanilla" ? "Minecraft" : loaderNames[loader]} ${version}`;

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    try {
      await createInstance(name || fallbackName, version, loader, loaderVersion);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Modal open={open} onClose={onClose} title="สร้าง instance ใหม่">
      <form onSubmit={submit} className="flex flex-col gap-4">
        <Field label="ชื่อ">
          <input
            autoFocus
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={fallbackName}
            maxLength={40}
            className={inputClass}
          />
        </Field>
        <Field label="เวอร์ชัน Minecraft">
          <VersionSelect value={version} onChange={setVersion} />
        </Field>
        <Field label="Mod loader" hint="Fabric/Quilt เบาและอัปเดตไว · Forge/NeoForge มีมอดใหญ่ ๆ เยอะ">
          <LoaderSelect
            mc={version}
            loader={loader}
            loaderVersion={loaderVersion}
            onChange={(l, v) => {
              setLoader(l);
              setLoaderVersion(v);
            }}
          />
        </Field>
        {error && <p className="text-sm text-red-300">{error}</p>}
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>ยกเลิก</Button>
          <Button
            type="submit"
            variant="primary"
            disabled={!version || saving || (loader !== "vanilla" && !loaderVersion)}
          >
            สร้าง
          </Button>
        </div>
      </form>
    </Modal>
  );
}

export function InstanceEditor({ instance, onClose }: { instance: Instance | null; onClose: () => void }) {
  const { settings, updateInstance } = useData();
  const [draft, setDraft] = useState<Instance | null>(null);
  const [error, setError] = useState<string>();

  useEffect(() => {
    setDraft(instance);
    setError(undefined);
  }, [instance]);

  const patch = (p: Partial<Instance>) => setDraft((d) => (d ? { ...d, ...p } : d));

  async function save() {
    if (!draft) return;
    try {
      await updateInstance(draft);
      onClose();
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <Modal open={!!instance} onClose={onClose} title={`ตั้งค่า ${instance?.name ?? ""}`} width="max-w-xl">
      {draft && (
        <div className="flex flex-col gap-5">
          <Field label="ชื่อ">
            <input
              value={draft.name}
              onChange={(e) => patch({ name: e.target.value })}
              maxLength={40}
              className={inputClass}
            />
          </Field>
          <Field label="เวอร์ชัน Minecraft" hint="เปลี่ยนเป็นเวอร์ชันเก่ากว่าเดิมอาจทำให้ world เสียหาย สำรองเซฟก่อน">
            <VersionSelect value={draft.version} onChange={(version) => patch({ version })} />
          </Field>
          <Field label="Mod loader">
            <LoaderSelect
              mc={draft.version}
              loader={draft.loader}
              loaderVersion={draft.loaderVersion}
              onChange={(loader, loaderVersion) => patch({ loader, loaderVersion })}
            />
          </Field>

          <div className="flex flex-col gap-2">
            <Toggle
              label="กำหนด RAM เฉพาะ instance นี้"
              checked={draft.ramMb !== null}
              onChange={(on) => patch({ ramMb: on ? (settings?.ramMb ?? 4096) : null })}
            />
            {draft.ramMb !== null ? (
              <RamSlider value={draft.ramMb} onChange={(ramMb) => patch({ ramMb })} />
            ) : (
              <span className="text-xs text-muted">
                ใช้ค่าจากตั้งค่าหลัก ({((settings?.ramMb ?? 4096) / 1024).toFixed(1)} GB)
              </span>
            )}
          </div>

          <Field label="Java">
            <JavaSelect
              value={draft.javaPath}
              onChange={(javaPath) => patch({ javaPath })}
              autoLabel="ใช้ค่าจากตั้งค่าหลัก"
            />
          </Field>

          <Field label="ความละเอียดหน้าจอเกม" hint="เว้นว่าง = ใช้ค่าจากตั้งค่าหลัก">
            <ResolutionInput
              width={draft.width}
              height={draft.height}
              onChange={(width, height) => patch({ width, height })}
            />
          </Field>

          <Field label="JVM arguments เพิ่มเติม" hint="ต่อท้ายจากค่าในตั้งค่าหลัก เช่น -XX:+UseZGC">
            <input
              value={draft.jvmArgs}
              onChange={(e) => patch({ jvmArgs: e.target.value })}
              placeholder="-XX:+UseG1GC"
              className={`${inputClass} font-mono`}
            />
          </Field>

          {error && <p className="text-sm text-red-300">{error}</p>}
          <div className="flex justify-end gap-2">
            <Button onClick={onClose}>ยกเลิก</Button>
            <Button variant="primary" onClick={save}>
              บันทึก
            </Button>
          </div>
        </div>
      )}
    </Modal>
  );
}

function DeleteModal({ instance, onClose }: { instance: Instance | null; onClose: () => void }) {
  const deleteInstance = useData((s) => s.deleteInstance);
  const [confirm, setConfirm] = useState("");
  const [error, setError] = useState<string>();
  useEffect(() => {
    setConfirm("");
    setError(undefined);
  }, [instance]);

  async function remove() {
    if (!instance) return;
    try {
      await deleteInstance(instance.id);
      onClose();
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <Modal open={!!instance} onClose={onClose} title="ลบ instance">
      <div className="flex flex-col gap-4">
        <p className="text-sm">
          จะลบ <b>{instance?.name}</b> พร้อม <b className="text-red-300">เซฟ world มอด และไฟล์ทั้งหมด</b> ในโฟลเดอร์นี้
          ถาวร กู้คืนไม่ได้
        </p>
        <Field label={`พิมพ์ "${instance?.name}" เพื่อยืนยัน`}>
          <input value={confirm} onChange={(e) => setConfirm(e.target.value)} className={inputClass} />
        </Field>
        {error && <p className="text-sm text-red-300">{error}</p>}
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>ยกเลิก</Button>
          <Button variant="danger" disabled={confirm !== instance?.name} onClick={remove}>
            <Trash2 size={15} /> ลบถาวร
          </Button>
        </div>
      </div>
    </Modal>
  );
}
