import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Check, Download, FolderOpen, RefreshCw } from "lucide-react";
import { getVersion } from "@tauri-apps/api/app";
import { useUpdater } from "../store/updater";
import { api, Settings as SettingsT } from "../lib/api";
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
