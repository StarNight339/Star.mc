import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Check, Download, FolderOpen, HardDrive, Loader2, RefreshCw, Trash2 } from "lucide-react";
import { getVersion } from "@tauri-apps/api/app";
import { useUpdater } from "../store/updater";
import { api, CleanupCategory, formatBytes, Settings as SettingsT } from "../lib/api";
import { useGame } from "../store/game";
import { useData } from "../store/instances";
import { BackgroundControls } from "../components/Background";
import { AppearanceEditor } from "../components/AppearanceEditor";
import { applyAppearance } from "../lib/appearance";
import { Button, Field, inputClass, JavaSelect, RamSlider, ResolutionInput, Toggle } from "../components/ui";

export function Settings() {
  const { settings, system, saveSettings } = useData();
  const [draft, setDraft] = useState<SettingsT>();
  const [savedFlash, setSavedFlash] = useState(false);
  const [error, setError] = useState<string>();
  const timer = useRef<number>(undefined);

  useEffect(() => {
    if (settings && !draft) setDraft(settings);
  }, [settings, draft]);

  // แสดงผลรูปลักษณ์ทันทีขณะแก้ ไม่ต้องรอบันทึก; ออกจากหน้านี้แล้วกลับไปใช้ค่าที่บันทึกไว้
  useEffect(() => {
    if (draft) applyAppearance(draft.appearance);
  }, [draft?.appearance]);
  useEffect(() => () => applyAppearance(useData.getState().settings?.appearance), []);

  // บันทึกอัตโนมัติ 400ms หลังแก้ล่าสุด
  function patch(p: Partial<SettingsT>) {
    setDraft((d) => {
      if (!d) return d;
      const next = { ...d, ...p };
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(async () => {
        try {
          // ค่าพื้นหลังแก้จากตัวควบคุมของมันเอง ใช้ค่าล่าสุดใน store แทนค่าในร่าง
          const cur = useData.getState().settings;
          await saveSettings(
            cur ? { ...next, backgroundDim: cur.backgroundDim, backgroundBlur: cur.backgroundBlur } : next,
          );
          setError(undefined);
          setSavedFlash(true);
          window.setTimeout(() => setSavedFlash(false), 1200);
        } catch (e) {
          setError(String(e));
        }
      }, 400);
      return next;
    });
  }

  if (!draft) return <div className="p-5 text-muted lg:p-8">กำลังโหลด...</div>;

  return (
    <div className="mx-auto flex max-w-2xl flex-col gap-5 p-5 lg:p-8 2xl:max-w-3xl">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold">ตั้งค่า</h1>
          <p className="text-sm text-muted">ค่าเริ่มต้นสำหรับทุก Instance (สามารถปรับแยกรายการได้ในหน้า Instances)</p>
        </div>
        <AnimatePresence>
          {savedFlash && (
            <motion.span
              initial={{ opacity: 0, y: -4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0 }}
              className="flex items-center gap-1 text-sm text-emerald-300"
            >
              <Check size={15} /> บันทึกแล้ว
            </motion.span>
          )}
        </AnimatePresence>
      </div>
      {error && <p className="text-sm text-red-300">{error}</p>}

      <Section title="รูปลักษณ์ — ภาพพื้นหลังหน้าหลัก">
        <BackgroundControls preview />
      </Section>

      <Section title="ปรับแต่ง — ข้อความ ฟอนต์ และสีปุ่ม">
        <AppearanceEditor
          value={draft.appearance}
          onChange={(p) => patch({ appearance: { ...draft.appearance, ...p } })}
        />
      </Section>

      <Section title="หน่วยความจำ (RAM)">
        <RamSlider value={draft.ramMb} onChange={(ramMb) => patch({ ramMb })} />
      </Section>

      <Section title="Java">
        <JavaSelect value={draft.javaPath} onChange={(javaPath) => patch({ javaPath })} />
      </Section>

      <Section title="เกม">
        <Toggle
          label="เปิดเกมใหม่อัตโนมัติเมื่อเกมแครชแบบที่เปิดใหม่แล้วเล่นต่อได้ (เช่น เกมเด้งออกระหว่างเล่น)"
          checked={draft.autoRestart}
          onChange={(autoRestart) => patch({ autoRestart })}
        />
        <Field label="ความละเอียดหน้าจอ" hint="เว้นว่างไว้เพื่อใช้ค่าเริ่มต้นของเกม (854×480)">
          <ResolutionInput
            width={draft.width}
            height={draft.height}
            onChange={(width, height) => patch({ width, height })}
          />
        </Field>
        <Field label="JVM arguments" hint="สำหรับผู้ใช้ขั้นสูง การระบุค่าไม่ถูกต้องอาจทำให้เกมไม่สามารถเปิดได้">
          <input
            value={draft.jvmArgs}
            onChange={(e) => patch({ jvmArgs: e.target.value })}
            placeholder="-XX:+UseG1GC -XX:MaxGCPauseMillis=50"
            className={`${inputClass} font-mono`}
          />
        </Field>
      </Section>

      <Section title="บัญชี (สำหรับนักพัฒนา)">
        <Field
          label="Azure Client ID"
          hint="รับได้จาก App Registration ที่ portal.azure.com (Personal Microsoft accounts, redirect http://localhost) และต้องได้รับการอนุมัติจาก Mojang ก่อนจึงจะเข้าสู่ระบบได้"
        >
          <input
            value={draft.msClientId ?? ""}
            onChange={(e) => patch({ msClientId: e.target.value.trim() || null })}
            placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
            className={`${inputClass} font-mono`}
          />
        </Field>
      </Section>

      <Section title="Launcher">
        <Toggle
          label="ย่อ Launcher ขณะเล่นเกม และแสดงกลับมาเมื่อปิดเกม"
          checked={draft.minimizeOnLaunch}
          onChange={(minimizeOnLaunch) => patch({ minimizeOnLaunch })}
        />
        <Toggle
          label="แสดงเวอร์ชัน Snapshot"
          checked={draft.showSnapshots}
          onChange={(showSnapshots) => patch({ showSnapshots })}
        />
        <div className="flex items-center justify-between gap-4 pt-1 text-sm">
          <span className="min-w-0">
            <span className="block">โฟลเดอร์ข้อมูล</span>
            <span className="block truncate text-xs text-muted">{system?.dataDir}</span>
          </span>
          <Button onClick={() => api.openDataFolder()}>
            <FolderOpen size={15} /> เปิดโฟลเดอร์
          </Button>
        </div>
        <UpdateRow />
      </Section>

      <Section title="พื้นที่จัดเก็บ">
        <StorageCleanup />
      </Section>
    </div>
  );
}

/** สแกนและลบไฟล์ที่ไม่มี instance ไหนใช้แล้ว */
function StorageCleanup() {
  const gameBusy = useGame((s) => s.phase === "running" || s.phase === "installing");
  const [cats, setCats] = useState<CleanupCategory[]>();
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<"scan" | "clean">();
  const [result, setResult] = useState<string>();
  const [error, setError] = useState<string>();

  async function scan() {
    setBusy("scan");
    setError(undefined);
    setResult(undefined);
    try {
      const list = await api.scanCleanup();
      setCats(list);
      setPicked(new Set(list.filter((c) => c.files > 0).map((c) => c.id)));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(undefined);
    }
  }

  async function clean() {
    setBusy("clean");
    setError(undefined);
    try {
      const r = await api.runCleanup([...picked]);
      setResult(`ลบแล้ว ${r.files.toLocaleString()} ไฟล์ ได้พื้นที่คืน ${formatBytes(r.bytes)}`);
      const list = await api.scanCleanup();
      setCats(list);
      setPicked(new Set());
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(undefined);
    }
  }

  const withFiles = cats?.filter((c) => c.files > 0) ?? [];
  const total = withFiles.filter((c) => picked.has(c.id)).reduce((a, c) => a + c.bytes, 0);

  return (
    <div className="flex flex-col gap-3 text-sm">
      <div className="flex items-center justify-between gap-4">
        <span className="min-w-0 text-muted">
          ค้นหาเวอร์ชันเกม ไลบรารี Java และไฟล์อื่นที่ไม่มี Instance ใดใช้แล้ว หากภายหลังต้องใช้อีก Launcher จะดาวน์โหลดให้ใหม่เมื่อกดเล่น
        </span>
        <Button onClick={scan} disabled={!!busy}>
          {busy === "scan" ? <Loader2 size={15} className="animate-spin" /> : <HardDrive size={15} />} สแกน
        </Button>
      </div>
      {cats && withFiles.length === 0 && <p className="text-emerald-300">ไม่พบไฟล์ที่ไม่ได้ใช้</p>}
      {withFiles.length > 0 && (
        <div className="flex flex-col gap-1 rounded-xl bg-white/5 p-2 ring-1 ring-white/10">
          {withFiles.map((c) => (
            <label key={c.id} className="flex cursor-pointer items-start gap-3 rounded-lg px-2 py-1.5 hover:bg-white/5">
              <input
                type="checkbox"
                className="mt-1 accent-[var(--color-accent)]"
                checked={picked.has(c.id)}
                onChange={(e) =>
                  setPicked((p) => {
                    const n = new Set(p);
                    if (e.target.checked) n.add(c.id);
                    else n.delete(c.id);
                    return n;
                  })
                }
              />
              <span className="min-w-0 flex-1">
                <span className="block">{c.label}</span>
                <span className="block truncate text-xs text-muted" title={c.items.join(", ")}>
                  {c.items.length > 0 ? c.items.join(", ") : `${c.files.toLocaleString()} ไฟล์`}
                </span>
              </span>
              <span className="shrink-0 tabular-nums text-muted">{formatBytes(c.bytes)}</span>
            </label>
          ))}
        </div>
      )}
      {withFiles.length > 0 && (
        <div className="flex items-center justify-end gap-3">
          {gameBusy && <span className="text-xs text-amber-200">กรุณาปิดเกมก่อนล้างไฟล์</span>}
          <Button variant="danger" onClick={clean} disabled={!!busy || picked.size === 0 || gameBusy}>
            {busy === "clean" ? <Loader2 size={15} className="animate-spin" /> : <Trash2 size={15} />} ลบ {formatBytes(total)}
          </Button>
        </div>
      )}
      {result && <p className="text-emerald-300">{result}</p>}
      {error && <p className="text-red-300">{error}</p>}
    </div>
  );
}

function UpdateRow() {
  const { status, update, error, check, install } = useUpdater();
  const [version, setVersion] = useState("");
  useEffect(() => {
    getVersion().then(setVersion).catch(() => {});
  }, []);

  const text =
    status === "checking"
      ? "กำลังตรวจหาอัปเดต..."
      : status === "none"
        ? "คุณใช้เวอร์ชันล่าสุดอยู่แล้ว"
        : status === "available" || status === "downloading"
          ? `พบเวอร์ชันใหม่ ${update?.version}`
          : status === "error"
            ? `ตรวจสอบไม่สำเร็จ: ${error}`
            : "รับอัปเดตอัตโนมัติจาก GitHub Releases";

  return (
    <div className="flex items-center justify-between gap-4 text-sm">
      <span className="min-w-0">
        <span className="block">Star.mc {version}</span>
        <span className={`block truncate text-xs ${status === "error" ? "text-red-300" : "text-muted"}`} title={text}>
          {text}
        </span>
      </span>
      {update && (status === "available" || status === "downloading") ? (
        <Button variant="primary" disabled={status === "downloading"} onClick={install}>
          <Download size={15} /> {status === "downloading" ? "กำลังอัปเดต..." : "อัปเดต"}
        </Button>
      ) : (
        <Button disabled={status === "checking"} onClick={check}>
          <RefreshCw size={15} className={status === "checking" ? "animate-spin" : ""} /> ตรวจหาอัปเดต
        </Button>
      )}
    </div>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="glass flex flex-col gap-4 rounded-2xl p-5">
      <h2 className="text-xs font-semibold uppercase tracking-[0.15em] text-accent-2">{title}</h2>
      {children}
    </section>
  );
}
