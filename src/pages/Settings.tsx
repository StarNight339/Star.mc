import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Check, FolderOpen } from "lucide-react";
import { api, Settings as SettingsT } from "../lib/api";
import { useData } from "../store/instances";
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

  // บันทึกอัตโนมัติ 400ms หลังแก้ล่าสุด
  function patch(p: Partial<SettingsT>) {
    setDraft((d) => {
      if (!d) return d;
      const next = { ...d, ...p };
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(async () => {
        try {
          await saveSettings(next);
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

  if (!draft) return <div className="p-8 text-muted">กำลังโหลด...</div>;

  return (
    <div className="mx-auto flex max-w-2xl flex-col gap-5 p-8">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-2xl font-bold">ตั้งค่า</h1>
          <p className="text-sm text-muted">ค่าเริ่มต้นของทุก instance (แก้แยกรายชุดได้ในหน้า Instances)</p>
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

      <Section title="หน่วยความจำ (RAM)">
        <RamSlider value={draft.ramMb} onChange={(ramMb) => patch({ ramMb })} />
      </Section>

      <Section title="Java">
        <JavaSelect value={draft.javaPath} onChange={(javaPath) => patch({ javaPath })} />
      </Section>

      <Section title="เกม">
        <Field label="ความละเอียดหน้าจอ" hint="เว้นว่าง = ค่าเริ่มต้นของเกม (854×480)">
          <ResolutionInput
            width={draft.width}
            height={draft.height}
            onChange={(width, height) => patch({ width, height })}
          />
        </Field>
        <Field label="JVM arguments" hint="สำหรับผู้ใช้ขั้นสูง ใส่ผิดอาจทำให้เกมเปิดไม่ได้">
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
          hint="ได้จาก App Registration ที่ portal.azure.com (Personal Microsoft accounts, redirect http://localhost) และต้องได้รับอนุมัติจาก Mojang ก่อนจึงจะล็อกอินได้"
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
          label="ย่อ launcher ตอนเกมเปิด แล้วเด้งกลับมาตอนปิดเกม"
          checked={draft.minimizeOnLaunch}
          onChange={(minimizeOnLaunch) => patch({ minimizeOnLaunch })}
        />
        <Toggle
          label="แสดงเวอร์ชัน snapshot"
          checked={draft.showSnapshots}
          onChange={(showSnapshots) => patch({ showSnapshots })}
        />
        <div className="flex items-center justify-between gap-4 pt-1 text-sm">
          <span className="min-w-0">
            <span className="block">โฟลเดอร์ข้อมูล</span>
            <span className="block truncate text-xs text-muted">{system?.dataDir}</span>
          </span>
          <Button onClick={() => api.openDataFolder()}>
            <FolderOpen size={15} /> เปิด
          </Button>
        </div>
      </Section>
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
