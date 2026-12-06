// เครื่องมือของ instance: โลกและไฟล์สำรอง, ส่งออก .mrpack, ทำสำเนา, อัปเดตมอดทั้งหมด
import { useCallback, useEffect, useState } from "react";
import {
  ArrowUpCircle,
  Archive,
  Check,
  Copy,
  FolderOpen,
  Globe,
  History,
  Loader2,
  RefreshCw,
  RotateCcw,
  Trash2,
  Upload,
} from "lucide-react";
import {
  api,
  ExportEntry,
  ExportResult,
  formatBytes,
  Instance,
  localImage,
  ModKind,
  World,
  WorldBackup,
} from "../lib/api";
import { progressText, useGame } from "../store/game";
import { useData } from "../store/instances";
import { useUi } from "../store/ui";
import { useProgress } from "../pages/Instances";
import { Button, Field, IconButton, inputClass, Modal, timeAgo } from "./ui";
import { kinds } from "./ModManager";

const fmtDate = (secs: number) =>
  new Date(secs * 1000).toLocaleString("th-TH", { dateStyle: "medium", timeStyle: "short" });

function useGameBusy() {
  return useGame((s) => s.phase === "running" || s.phase === "installing");
}

// ---------- โลกและไฟล์สำรอง ----------

function WorldIcon({ inst, world }: { inst: Instance; world: World }) {
  const dataDir = useData((s) => s.system?.dataDir);
  const [broken, setBroken] = useState(false);
  const src = world.hasIcon && !broken ? localImage(dataDir, "instances", inst.id, "saves", world.folder, "icon.png") : undefined;
  return src ? (
    <img src={src} alt="" onError={() => setBroken(true)} className="size-11 shrink-0 rounded-lg bg-white/5 [image-rendering:pixelated]" />
  ) : (
    <div className="grid size-11 shrink-0 place-items-center rounded-lg bg-white/5 text-muted">
      <Globe size={20} />
    </div>
  );
}

export function WorldsPanel({ inst }: { inst: Instance }) {
  const gameBusy = useGameBusy();
  const [worlds, setWorlds] = useState<World[]>([]);
  const [backups, setBackups] = useState<WorldBackup[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string>();
  const [error, setError] = useState<string>();
  const [done, setDone] = useState<string>();
  const [restoring, setRestoring] = useState<WorldBackup | null>(null);
  const progress = useProgress(busy !== undefined);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [w, b] = await Promise.all([api.listWorlds(inst.id), api.listBackups(inst.id)]);
      setWorlds(w);
      setBackups(b);
      setError(undefined);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [inst.id]);

  useEffect(() => {
    load();
  }, [load]);

  async function run(key: string, fn: () => Promise<unknown>, ok?: string) {
    setBusy(key);
    setError(undefined);
    setDone(undefined);
    try {
      await fn();
      if (ok) setDone(ok);
      await load();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(undefined);
    }
  }

  const names = new Set(worlds.map((w) => w.folder));
  const orphans = backups.filter((b) => !names.has(b.world));

  const backupRow = (b: WorldBackup, showWorld = false) => (
    <div key={b.file} className="flex items-center gap-3 rounded-lg px-2 py-1.5 text-sm hover:bg-white/5">
      <History size={14} className="shrink-0 text-muted" />
      <span className="min-w-0 flex-1 truncate">
        {showWorld && <b className="mr-2">{b.world}</b>}
        {fmtDate(b.created)}
        {b.auto && (
          <span
            className="ml-2 rounded-md bg-white/10 px-1.5 py-px text-[10px] text-muted"
            title="สำรองอัตโนมัติก่อนอัปเดต Modpack หรือเปลี่ยนเวอร์ชันเกม"
          >
            อัตโนมัติ
          </span>
        )}
      </span>
      <span className="shrink-0 text-xs tabular-nums text-muted">{formatBytes(b.size)}</span>
      <Button className="px-2.5 py-1 text-xs" disabled={gameBusy || !!busy} onClick={() => setRestoring(b)}>
        <RotateCcw size={13} /> กู้คืน
      </Button>
      <IconButton label="ลบไฟล์สำรอง" danger onClick={() => !busy && run(b.file, () => api.deleteBackup(inst.id, b.file))}>
        <Trash2 size={14} />
      </IconButton>
    </div>
  );

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-2">
        <p className="min-w-0 flex-1 text-sm text-muted">
          ระบบจะสำรองทุกโลกให้อัตโนมัติก่อนอัปเดต Modpack หรือเปลี่ยนเวอร์ชันเกม (เก็บ 3 ชุดล่าสุดต่อโลก) ไฟล์สำรองเก็บแยกจาก
          Instance จึงไม่หายแม้ลบ Instance
        </p>
        <IconButton label="รีเฟรช" onClick={load}>
          <RefreshCw size={15} className={loading ? "animate-spin" : ""} />
        </IconButton>
        <Button className="py-1.5 text-xs" onClick={() => api.openInstanceFolder(inst.id, "saves")}>
          <FolderOpen size={14} /> โฟลเดอร์โลก
        </Button>
        <Button className="py-1.5 text-xs" onClick={() => api.openBackupsFolder(inst.id)}>
          <Archive size={14} /> โฟลเดอร์สำรอง
        </Button>
      </div>

      {gameBusy && (
        <p className="rounded-xl bg-amber-500/10 px-4 py-2 text-sm text-amber-200 ring-1 ring-amber-400/20">
          เกมกำลังทำงานอยู่ — กรุณาปิดเกมก่อนสำรองหรือกู้คืนโลก
        </p>
      )}
      {busy && <p className="text-sm text-accent-2">{progressText(progress) ?? "กำลังดำเนินการ..."}</p>}
      {done && (
        <p className="flex items-center gap-1.5 text-sm text-emerald-300">
          <Check size={15} /> {done}
        </p>
      )}
      {error && <p className="text-sm text-red-300">{error}</p>}

      {!loading && worlds.length === 0 && orphans.length === 0 && (
        <div className="glass grid place-items-center gap-2 rounded-2xl p-10 text-center text-muted">
          <Globe size={32} />
          ยังไม่มีโลกใน Instance นี้
        </div>
      )}

      {worlds.map((w) => {
        const list = backups.filter((b) => b.world === w.folder);
        return (
          <section key={w.folder} className="glass flex flex-col gap-2 rounded-2xl p-4">
            <div className="flex items-center gap-3">
              <WorldIcon inst={inst} world={w} />
              <div className="min-w-0 flex-1">
                <div className="truncate font-semibold">{w.folder}</div>
                <div className="text-xs text-muted">
                  {formatBytes(w.size)} · เล่นล่าสุด {timeAgo(w.modified)}
                </div>
              </div>
              <Button
                className="py-1.5"
                disabled={gameBusy || !!busy}
                onClick={() => run(w.folder, () => api.backupWorld(inst.id, w.folder), `สำรอง "${w.folder}" เรียบร้อยแล้ว`)}
              >
                {busy === w.folder ? <Loader2 size={14} className="animate-spin" /> : <Archive size={14} />} สำรองตอนนี้
              </Button>
            </div>
            {list.length > 0 ? (
              <div className="flex flex-col">{list.map((b) => backupRow(b))}</div>
            ) : (
              <p className="px-2 text-xs text-muted">ยังไม่มีไฟล์สำรอง</p>
            )}
          </section>
        );
      })}

      {orphans.length > 0 && (
        <section className="glass flex flex-col gap-2 rounded-2xl p-4">
          <h3 className="text-xs font-semibold uppercase tracking-[0.15em] text-accent-2">ไฟล์สำรองของโลกที่ไม่มีแล้ว</h3>
          {orphans.map((b) => backupRow(b, true))}
        </section>
      )}

      <Modal open={!!restoring} onClose={() => setRestoring(null)} title="กู้คืนโลก">
        {restoring && (
          <div className="flex flex-col gap-4 text-sm">
            <p>
              กู้คืน <b>{restoring.world}</b> เป็นสถานะเมื่อ <b>{fmtDate(restoring.created)}</b>
            </p>
            {names.has(restoring.world) && (
              <p className="text-muted">โลกปัจจุบันจะถูกสำรองเก็บไว้ก่อนโดยอัตโนมัติ จึงย้อนกลับมาได้หากเปลี่ยนใจ</p>
            )}
            <div className="flex justify-end gap-2">
              <Button onClick={() => setRestoring(null)}>ยกเลิก</Button>
              <Button
                variant="primary"
                onClick={() => {
                  const b = restoring;
                  setRestoring(null);
                  run(b.file, () => api.restoreBackup(inst.id, b.file), `กู้คืน "${b.world}" เรียบร้อยแล้ว`);
                }}
              >
                <RotateCcw size={14} /> กู้คืน
              </Button>
            </div>
          </div>
        )}
      </Modal>
    </div>
  );
}

// ---------- ส่งออก .mrpack ----------

export function ExportModal({ inst, open, onClose }: { inst: Instance; open: boolean; onClose: () => void }) {
  const [name, setName] = useState("");
  const [version, setVersion] = useState("");
  const [summary, setSummary] = useState("");
  const [entries, setEntries] = useState<ExportEntry[]>([]);
  const [include, setInclude] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [result, setResult] = useState<ExportResult>();
  const progress = useProgress(busy);

  useEffect(() => {
    if (!open) return;
    setName(inst.pack?.name ?? inst.name);
    setVersion(inst.pack?.versionId ?? "1.0.0");
    setSummary("");
    setError(undefined);
    setResult(undefined);
    api
      .listExportEntries(inst.id)
      .then((list) => {
        setEntries(list);
        setInclude(new Set(list.filter((e) => e.default).map((e) => e.name)));
      })
      .catch((e) => setError(String(e)));
  }, [open, inst.id]);

  async function submit() {
    setError(undefined);
    try {
      const path = await api.pickExportPath(`${name.trim()} ${version.trim()}`);
      if (!path) return;
      setBusy(true);
      setResult(
        await api.exportModpack(inst.id, { name, version, summary: summary || null, include: [...include] }, path),
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal open={open} onClose={busy ? () => {} : onClose} title="ส่งออกเป็น Modpack (.mrpack)" width="max-w-xl">
      {result ? (
        <div className="flex flex-col gap-4 text-sm">
          <p className="flex items-center gap-2 text-emerald-300">
            <Check size={16} /> ส่งออกเรียบร้อยแล้ว
          </p>
          <p className="break-all font-mono text-xs text-muted">{result.path}</p>
          <p>
            ไฟล์จาก Modrinth (ดาวน์โหลดตอนติดตั้ง) <b>{result.modrinthFiles}</b> ไฟล์ · ไฟล์ที่ฝังใน .mrpack{" "}
            <b>{result.overrideFiles}</b> ไฟล์
          </p>
          <p className="text-xs text-muted">
            นำไฟล์นี้ไปแชร์ หรืออัปโหลดเป็น GitHub Release แล้วให้ผู้เล่น Import จาก URL เพื่อรับอัปเดตอัตโนมัติ
          </p>
          <div className="flex justify-end">
            <Button variant="primary" onClick={onClose}>
              เสร็จสิ้น
            </Button>
          </div>
        </div>
      ) : (
        <div className="flex flex-col gap-4">
          <div className="grid gap-4 sm:grid-cols-[1fr_9rem]">
            <Field label="ชื่อ Modpack">
              <input value={name} onChange={(e) => setName(e.target.value)} maxLength={60} className={inputClass} disabled={busy} />
            </Field>
            <Field label="เวอร์ชัน">
              <input value={version} onChange={(e) => setVersion(e.target.value)} maxLength={30} className={inputClass} disabled={busy} />
            </Field>
          </div>
          <Field label="คำอธิบาย (ไม่บังคับ)">
            <input value={summary} onChange={(e) => setSummary(e.target.value)} maxLength={200} className={inputClass} disabled={busy} />
          </Field>
          <Field
            label="ไฟล์เพิ่มเติมที่จะรวมไว้"
            hint="มอด, Resource packs และ Shaders ที่เปิดใช้อยู่จะถูกรวมให้เสมอ — ไฟล์ที่มาจาก Modrinth จะอ้างอิงด้วยลิงก์ดาวน์โหลด ไฟล์อื่นจะถูกฝังไว้ใน .mrpack"
          >
            <div className="flex max-h-52 flex-col overflow-y-auto rounded-xl bg-white/5 p-1.5 ring-1 ring-white/10">
              {entries.length === 0 && <span className="px-2 py-1.5 text-xs text-muted">ไม่มีไฟล์เพิ่มเติม</span>}
              {entries.map((e) => (
                <label key={e.name} className="flex cursor-pointer items-center gap-3 rounded-lg px-2 py-1.5 text-sm hover:bg-white/5">
                  <input
                    type="checkbox"
                    disabled={busy}
                    className="accent-[var(--color-accent)]"
                    checked={include.has(e.name)}
                    onChange={(ev) =>
                      setInclude((s) => {
                        const n = new Set(s);
                        if (ev.target.checked) n.add(e.name);
                        else n.delete(e.name);
                        return n;
                      })
                    }
                  />
                  <span className="min-w-0 flex-1 truncate">
                    {e.name}
                    {e.dir && "/"}
                  </span>
                  <span className="text-xs tabular-nums text-muted">{formatBytes(e.size)}</span>
                </label>
              ))}
            </div>
          </Field>
          {include.has("saves") && (
            <p className="text-xs text-amber-200">การรวมโลก (saves) จะทำให้ไฟล์มีขนาดใหญ่ และผู้เล่นจะได้โลกนี้ตอนติดตั้งครั้งแรก</p>
          )}
          {busy && <p className="text-sm text-accent-2">{progressText(progress) ?? "กำลังส่งออก..."}</p>}
          {error && <p className="text-sm text-red-300">{error}</p>}
          <div className="flex justify-end gap-2">
            <Button onClick={onClose} disabled={busy}>
              ยกเลิก
            </Button>
            <Button variant="primary" onClick={submit} disabled={busy || !name.trim() || !version.trim()}>
              {busy ? <Loader2 size={15} className="animate-spin" /> : <Upload size={15} />} ส่งออก
            </Button>
          </div>
        </div>
      )}
    </Modal>
  );
}

// ---------- ทำสำเนา instance ----------

export function DuplicateModal({ inst, open, onClose }: { inst: Instance; open: boolean; onClose: () => void }) {
  const refreshInstances = useData((s) => s.refreshInstances);
  const select = useData((s) => s.select);
  const setOpenInstance = useUi((s) => s.setOpenInstance);
  const gameBusy = useGameBusy();
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  useEffect(() => {
    if (open) {
      setName(`${inst.name} (สำเนา)`.slice(0, 40));
      setError(undefined);
    }
  }, [open, inst.name]);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    try {
      const copy = await api.duplicateInstance(inst.id, name);
      await refreshInstances();
      select(copy.id);
      onClose();
      setOpenInstance(copy.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal open={open} onClose={busy ? () => {} : onClose} title="ทำสำเนา Instance">
      <form onSubmit={submit} className="flex flex-col gap-4">
        <p className="text-sm text-muted">คัดลอกโลก มอด การตั้งค่า และไฟล์ทั้งหมดของ {inst.name} ไปเป็น Instance ใหม่</p>
        <Field label="ชื่อ Instance ใหม่">
          <input autoFocus value={name} onChange={(e) => setName(e.target.value)} maxLength={40} className={inputClass} />
        </Field>
        {gameBusy && <p className="text-xs text-amber-200">กรุณาปิดเกมก่อนทำสำเนา</p>}
        {error && <p className="text-sm text-red-300">{error}</p>}
        <div className="flex justify-end gap-2">
          <Button onClick={onClose} disabled={busy}>
            ยกเลิก
          </Button>
          <Button type="submit" variant="primary" disabled={busy || !name.trim() || gameBusy}>
            {busy ? <Loader2 size={15} className="animate-spin" /> : <Copy size={15} />} {busy ? "กำลังคัดลอก..." : "ทำสำเนา"}
          </Button>
        </div>
      </form>
    </Modal>
  );
}

// ---------- ตรวจและอัปเดตทุกอย่างในครั้งเดียว ----------

export function UpdatesCard({ inst }: { inst: Instance }) {
  const gameBusy = useGameBusy();
  const [counts, setCounts] = useState<Partial<Record<ModKind, number>>>();
  const [state, setState] = useState<"checking" | "updating">();
  const [message, setMessage] = useState<string>();
  const [error, setError] = useState<string>();
  const progress = useProgress(state === "updating");
  const usable = kinds.filter((k) => !(k.id === "mod" && inst.loader === "vanilla"));

  async function check() {
    setState("checking");
    setError(undefined);
    setMessage(undefined);
    try {
      const found: Partial<Record<ModKind, number>> = {};
      for (const k of usable) {
        const list = await api.listMods(inst.id, k.id);
        found[k.id] = list.filter((m) => m.update && !m.managed).length;
      }
      setCounts(found);
    } catch (e) {
      setError(String(e));
    } finally {
      setState(undefined);
    }
  }

  async function updateAll() {
    setState("updating");
    setError(undefined);
    try {
      let n = 0;
      for (const k of usable) {
        if (counts?.[k.id]) n += await api.updateAllMods(inst.id, k.id);
      }
      setMessage(`อัปเดตแล้ว ${n} รายการ`);
      setCounts(undefined);
    } catch (e) {
      setError(String(e));
    } finally {
      setState(undefined);
    }
  }

  const total = counts ? Object.values(counts).reduce((a, b) => a + (b ?? 0), 0) : 0;

  return (
    <section className="glass flex flex-col gap-3 rounded-2xl p-5 md:col-span-2">
      <h2 className="text-xs font-semibold uppercase tracking-[0.15em] text-accent-2">อัปเดตมอดและแพ็ก</h2>
      <div className="flex flex-wrap items-center gap-3 text-sm">
        {counts ? (
          total > 0 ? (
            <span className="flex flex-wrap gap-x-3 gap-y-1">
              {usable
                .filter((k) => counts[k.id])
                .map((k) => (
                  <span key={k.id} className="flex items-center gap-1">
                    <k.icon size={13} className="text-muted" /> {k.label} <b>{counts[k.id]}</b>
                  </span>
                ))}
            </span>
          ) : (
            <span className="flex items-center gap-1.5 text-emerald-300">
              <Check size={15} /> ทุกรายการเป็นเวอร์ชันล่าสุดแล้ว
            </span>
          )
        ) : (
          <span className="text-muted">
            {message ?? "ตรวจหาเวอร์ชันใหม่ของมอด, Resource packs และ Shaders ทั้งหมดจาก Modrinth (ไม่รวมไฟล์ที่ Modpack จัดการ)"}
          </span>
        )}
        <div className="ml-auto flex gap-2">
          <Button className="py-1.5" onClick={check} disabled={!!state}>
            <RefreshCw size={14} className={state === "checking" ? "animate-spin" : ""} /> ตรวจหาอัปเดต
          </Button>
          {total > 0 && (
            <Button variant="primary" className="py-1.5" onClick={updateAll} disabled={!!state || gameBusy}>
              {state === "updating" ? <Loader2 size={14} className="animate-spin" /> : <ArrowUpCircle size={14} />} อัปเดตทั้งหมด ({total})
            </Button>
          )}
        </div>
      </div>
      {state === "updating" && <p className="text-sm text-accent-2">{progressText(progress) ?? "กำลังอัปเดต..."}</p>}
      {gameBusy && total > 0 && <p className="text-xs text-amber-200">กรุณาปิดเกมก่อนอัปเดต</p>}
      {error && <p className="text-sm text-red-300">{error}</p>}
    </section>
  );
}

