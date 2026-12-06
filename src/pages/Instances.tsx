import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Boxes, Check, FileArchive, FolderOpen, Link, PackageOpen, Pencil, Play, Plus, RefreshCw, Trash2 } from "lucide-react";
import { InstanceDetail } from "./InstanceDetail";
import { api, events, Instance, LoaderId, loaderNames, ProgressEvent } from "../lib/api";
import { progressText } from "../store/game";
import { useData } from "../store/instances";
import { useGame } from "../store/game";
import { useUi } from "../store/ui";
import { useModpackResult } from "../components/ModpackResult";
import {
  Button,
  Field,
  IconButton,
  inputClass,
  InstanceIcon,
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
  const [importing, setImporting] = useState(false);
  const [editing, setEditing] = useState<Instance | null>(null);
  const [deleting, setDeleting] = useState<Instance | null>(null);
  const { play, phase } = useGame();
  const { setPage, openInstance, setOpenInstance } = useUi();
  const busy = phase === "installing" || phase === "running";

  const opened = instances.find((i) => i.id === openInstance);
  if (opened) return <InstanceDetail key={opened.id} inst={opened} onBack={() => setOpenInstance(null)} />;

  return (
    <div className="p-5 lg:p-8">
      <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold">Instances</h1>
          <p className="text-sm text-muted">แต่ละ Instance มีโลก มอด และการตั้งค่าเป็นของตนเองแยกจากกัน</p>
        </div>
        <div className="flex gap-2">
          <Button onClick={() => setImporting(true)}>
            <PackageOpen size={16} /> Import modpack
          </Button>
          <Button variant="primary" onClick={() => setCreating(true)}>
            <Plus size={16} /> สร้าง Instance
          </Button>
        </div>
      </div>

      {instances.length === 0 ? (
        <div className="glass grid place-items-center gap-3 rounded-2xl p-12 text-center">
          <Boxes size={40} className="text-muted" />
          <p className="text-muted">ยังไม่มี Instance กรุณาสร้าง Instance แรกเพื่อเริ่มเล่น</p>
          <Button variant="primary" onClick={() => setCreating(true)}>
            <Plus size={16} /> สร้าง Instance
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
                  onClick={() => {
                    select(inst.id);
                    setOpenInstance(inst.id);
                  }}
                  title="จัดการ Instance"
                  className={`glass group cursor-pointer rounded-2xl p-4 transition-shadow hover:bg-white/[0.07] ${
                    active ? "ring-2 ring-accent/70 shadow-[0_0_30px_-8px] shadow-accent/60" : ""
                  }`}
                >
                  <div className="flex items-start gap-3">
                    <InstanceIcon inst={inst} size={48} />
                    <div className="min-w-0 flex-1">
                      <div className="truncate font-semibold">{inst.name}</div>
                      <div className="text-xs text-muted">
                        {loaderNames[inst.loader] ?? inst.loader} {inst.version}
                        {inst.loaderVersion && <span className="opacity-60"> · {inst.loaderVersion}</span>}
                      </div>
                      {inst.pack && (
                        <div
                          className="mt-1 flex items-center gap-1 truncate text-[11px] text-accent-2"
                          title={inst.pack.url ?? undefined}
                        >
                          {inst.pack.url ? <RefreshCw size={11} /> : <PackageOpen size={11} />}
                          <span className="truncate">
                            {inst.pack.name} {inst.pack.versionId}
                          </span>
                        </div>
                      )}
                      <div className="mt-1 text-[11px] text-muted">{timeAgo(inst.lastPlayed)}</div>
                    </div>
                  </div>
                  <div className="mt-4 flex items-center gap-1" onClick={(e) => e.stopPropagation()}>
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
      <ImportModal open={importing} onClose={() => setImporting(false)} />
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
    <Modal open={open} onClose={onClose} title="สร้าง Instance ใหม่">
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
        <Field label="Mod loader" hint="Fabric/Quilt มีน้ำหนักเบาและอัปเดตรวดเร็ว · Forge/NeoForge รองรับมอดขนาดใหญ่จำนวนมาก">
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

/** ฟัง progress จาก Rust ระหว่างที่ `active` เป็น true */
export function useProgress(active: boolean) {
  const [progress, setProgress] = useState<ProgressEvent>();
  useEffect(() => {
    if (!active) return setProgress(undefined);
    const off = events.onProgress(setProgress);
    return () => void off.then((f) => f());
  }, [active]);
  return progress;
}

function ImportModal({ open, onClose }: { open: boolean; onClose: () => void }) {
  const importModpack = useData((s) => s.importModpack);
  const [mode, setMode] = useState<"file" | "url">("file");
  const [file, setFile] = useState<string | null>(null);
  const [url, setUrl] = useState("");
  const [sync, setSync] = useState(true);
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const progress = useProgress(busy);

  useEffect(() => {
    if (open) {
      setFile(null);
      setUrl("");
      setSync(true);
      setError(undefined);
    }
  }, [open]);

  const source = mode === "file" ? file : url.trim();
  const validUrl = /^https?:\/\/\S+$/.test(url.trim());

  async function pick() {
    try {
      const path = await api.pickModpackFile();
      if (path) setFile(path);
    } catch (e) {
      setError(String(e));
    }
  }

  async function submit() {
    if (!source) return;
    setBusy(true);
    setError(undefined);
    try {
      const r = await importModpack(source, mode === "url" && sync);
      onClose();
      if (r.blocked.length > 0) useModpackResult.getState().show(r);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  const tab = (m: "file" | "url", icon: React.ReactNode, label: string) => (
    <button
      type="button"
      disabled={busy}
      onClick={() => setMode(m)}
      className={`flex flex-1 items-center justify-center gap-2 rounded-lg py-2 text-sm transition-colors ${
        mode === m ? "bg-white/15 font-medium" : "text-muted hover:bg-white/5"
      }`}
    >
      {icon} {label}
    </button>
  );

  return (
    <Modal open={open} onClose={busy ? () => {} : onClose} title="Import modpack">
      <div className="flex flex-col gap-4">
        <p className="text-sm text-muted">
          รองรับไฟล์ <b className="text-white">.mrpack</b> (Modrinth) และ <b className="text-white">.zip</b> ของ CurseForge
          (ต้องตั้งค่า CurseForge API key) — หรือค้นหาและติดตั้งได้โดยตรงที่หน้า มอด › Modpacks
        </p>
        <div className="flex gap-1 rounded-xl bg-white/5 p-1 ring-1 ring-white/10">
          {tab("file", <FileArchive size={15} />, "จากไฟล์")}
          {tab("url", <Link size={15} />, "จาก URL")}
        </div>

        {mode === "file" ? (
          <div className="flex items-center gap-2">
            <div className={`${inputClass} truncate ${file ? "" : "text-muted"}`} title={file ?? undefined}>
              {file ?? "ยังไม่ได้เลือกไฟล์"}
            </div>
            <Button onClick={pick} disabled={busy}>
              เลือกไฟล์
            </Button>
          </div>
        ) : (
          <>
            <Field label="ลิงก์ไฟล์ .mrpack" hint="GitHub: ใช้ลิงก์ .../releases/latest/download/<ชื่อไฟล์>.mrpack เพื่อรับเวอร์ชันล่าสุดเสมอ">
              <input
                autoFocus
                value={url}
                disabled={busy}
                onChange={(e) => setUrl(e.target.value)}
                placeholder="https://github.com/<user>/<repo>/releases/latest/download/pack.mrpack"
                className={`${inputClass} font-mono text-xs`}
              />
            </Field>
            <Toggle label="อัปเดตอัตโนมัติจากลิงก์นี้ก่อนเริ่มเล่นทุกครั้ง" checked={sync} onChange={setSync} />
          </>
        )}

        {busy && <p className="text-sm text-accent-2">{progressText(progress) ?? "กำลังโหลด Modpack..."}</p>}
        {error && <p className="text-sm text-red-300">{error}</p>}
        <div className="flex justify-end gap-2">
          <Button onClick={onClose} disabled={busy}>
            ยกเลิก
          </Button>
          <Button
            variant="primary"
            onClick={submit}
            disabled={busy || !source || (mode === "url" && !validUrl)}
          >
            <PackageOpen size={15} /> {busy ? "กำลังนำเข้า..." : "Import"}
          </Button>
        </div>
      </div>
    </Modal>
  );
}

function PackSection({ draft, patch }: { draft: Instance; patch: (p: Partial<Instance>) => void }) {
  const syncInstance = useData((s) => s.syncInstance);
  const phase = useGame((s) => s.phase);
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState<string>();
  const progress = useProgress(checking);
  // url ที่บันทึกไว้จริง (ร่างอาจถูกปิด sync ไปแล้วแต่ยังไม่ได้บันทึก)
  const savedUrl = useData((s) => s.instances.find((i) => i.id === draft.id)?.pack?.url ?? null);
  const pack = draft.pack;
  if (!pack) return null;

  async function check() {
    setChecking(true);
    setResult(undefined);
    try {
      const changed = await syncInstance(draft.id);
      // pack อาจเปลี่ยนเวอร์ชันเกม/loader — อัปเดตร่างด้วย กดบันทึกแล้วจะได้ไม่ทับค่าใหม่
      const fresh = useData.getState().instances.find((i) => i.id === draft.id);
      if (fresh) {
        patch({ version: fresh.version, loader: fresh.loader, loaderVersion: fresh.loaderVersion, pack: fresh.pack });
      }
      setResult(changed ? "อัปเดตเป็นเวอร์ชันใหม่แล้ว" : "เป็นเวอร์ชันล่าสุดอยู่แล้ว");
    } catch (e) {
      setResult(String(e));
    } finally {
      setChecking(false);
    }
  }

  return (
    <div className="flex flex-col gap-2 rounded-xl bg-white/5 p-3 ring-1 ring-white/10">
      <div className="flex items-center gap-2 text-sm">
        <PackageOpen size={15} className="text-accent-2" />
        <span className="font-medium">{pack.name}</span>
        <span className="text-muted">{pack.versionId}</span>
      </div>
      {savedUrl ? (
        <>
          <Toggle
            label="อัปเดตอัตโนมัติก่อนเริ่มเล่น"
            checked={pack.url !== null}
            onChange={(on) => patch({ pack: { ...pack, url: on ? savedUrl : null } })}
          />
          <span className="truncate font-mono text-[11px] text-muted" title={savedUrl}>
            {savedUrl}
          </span>
          <div className="flex items-center gap-3">
            <Button className="py-1.5" onClick={check} disabled={checking || phase === "running" || phase === "installing"}>
              <RefreshCw size={14} className={checking ? "animate-spin" : ""} /> ตรวจสอบอัปเดตทันที
            </Button>
            <span className="text-xs text-muted">{checking ? (progressText(progress) ?? "กำลังตรวจสอบ...") : result}</span>
          </div>
        </>
      ) : (
        <span className="text-xs text-muted">ติดตั้งจากไฟล์ จึงไม่มีการอัปเดตอัตโนมัติ</span>
      )}
    </div>
  );
}

export function InstanceEditor({ instance, onClose }: { instance: Instance | null; onClose: () => void }) {
  return (
    <Modal open={!!instance} onClose={onClose} title={`ตั้งค่า ${instance?.name ?? ""}`} width="max-w-xl">
      {instance && <InstanceSettingsForm instance={instance} onSaved={onClose} onCancel={onClose} />}
    </Modal>
  );
}

/** ฟอร์มตั้งค่า instance — ใช้ทั้งใน Modal และแท็บ "ตั้งค่า" ของหน้ารายละเอียด */
export function InstanceSettingsForm({
  instance,
  onSaved,
  onCancel,
}: {
  instance: Instance;
  onSaved?: () => void;
  onCancel?: () => void;
}) {
  const { settings, updateInstance } = useData();
  const [draft, setDraft] = useState<Instance>(instance);
  const [error, setError] = useState<string>();
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    setDraft(instance);
    setError(undefined);
  }, [instance.id]);

  const patch = (p: Partial<Instance>) => {
    setSaved(false);
    setDraft((d) => ({ ...d, ...p }));
  };

  async function save() {
    try {
      await updateInstance(draft);
      setError(undefined);
      setSaved(true);
      onSaved?.();
    } catch (e) {
      setError(String(e));
    }
  }

  return (
        <div className="flex flex-col gap-5">
          <Field label="ชื่อ">
            <input
              value={draft.name}
              onChange={(e) => patch({ name: e.target.value })}
              maxLength={40}
              className={inputClass}
            />
          </Field>
          <PackSection draft={draft} patch={patch} />
          {draft.pack?.url ? (
            <p className="text-xs text-muted">
              เวอร์ชันเกมและ Mod loader ({loaderNames[draft.loader]} {draft.version}
              {draft.loaderVersion && ` · ${draft.loaderVersion}`}) กำหนดโดย Modpack — หากต้องการเปลี่ยนเอง กรุณาปิดการอัปเดตอัตโนมัติก่อน
            </p>
          ) : (
            <>
              <Field label="เวอร์ชัน Minecraft" hint="การเปลี่ยนเป็นเวอร์ชันที่เก่ากว่าเดิมอาจทำให้โลกเสียหาย กรุณาสำรองข้อมูลก่อน">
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
            </>
          )}

          <div className="flex flex-col gap-2">
            <Toggle
              label="กำหนด RAM เฉพาะ Instance นี้"
              checked={draft.ramMb !== null}
              onChange={(on) => patch({ ramMb: on ? (settings?.ramMb ?? 4096) : null })}
            />
            {draft.ramMb !== null ? (
              <RamSlider value={draft.ramMb} onChange={(ramMb) => patch({ ramMb })} />
            ) : (
              <span className="text-xs text-muted">
                ใช้ค่าจากการตั้งค่าหลัก ({((settings?.ramMb ?? 4096) / 1024).toFixed(1)} GB)
              </span>
            )}
          </div>

          <Field label="Java">
            <JavaSelect
              value={draft.javaPath}
              onChange={(javaPath) => patch({ javaPath })}
              autoLabel="ใช้ค่าจากการตั้งค่าหลัก"
            />
          </Field>

          <Field label="ความละเอียดหน้าจอเกม" hint="เว้นว่างไว้เพื่อใช้ค่าจากการตั้งค่าหลัก">
            <ResolutionInput
              width={draft.width}
              height={draft.height}
              onChange={(width, height) => patch({ width, height })}
            />
          </Field>

          <Field label="JVM arguments เพิ่มเติม" hint="เพิ่มต่อท้ายค่าจากการตั้งค่าหลัก เช่น -XX:+UseZGC">
            <input
              value={draft.jvmArgs}
              onChange={(e) => patch({ jvmArgs: e.target.value })}
              placeholder="-XX:+UseG1GC"
              className={`${inputClass} font-mono`}
            />
          </Field>

          {error && <p className="text-sm text-red-300">{error}</p>}
          <div className="flex items-center justify-end gap-2">
            {saved && !onSaved && (
              <span className="mr-auto flex items-center gap-1 text-sm text-emerald-300">
                <Check size={15} /> บันทึกแล้ว
              </span>
            )}
            {onCancel ? (
              <Button onClick={onCancel}>ยกเลิก</Button>
            ) : (
              <Button onClick={() => patch(instance)}>คืนค่าเดิม</Button>
            )}
            <Button variant="primary" onClick={save}>
              บันทึก
            </Button>
          </div>
        </div>
  );
}

export function DeleteModal({ instance, onClose }: { instance: Instance | null; onClose: () => void }) {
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
    <Modal open={!!instance} onClose={onClose} title="ลบ Instance">
      <div className="flex flex-col gap-4">
        <p className="text-sm">
          ระบบจะลบ <b>{instance?.name}</b> รวมถึง <b className="text-red-300">โลกที่บันทึกไว้ มอด และไฟล์ทั้งหมด</b> ในโฟลเดอร์นี้
          อย่างถาวร และไม่สามารถกู้คืนได้
        </p>
        <Field label={`พิมพ์ "${instance?.name}" เพื่อยืนยันการลบ`}>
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
