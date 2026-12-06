import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  ArrowLeft,
  Check,
  ChevronRight,
  Download,
  FolderOpen,
  Gamepad2,
  HardDrive,
  KeyRound,
  Loader2,
  MemoryStick,
  Palette,
  RefreshCw,
  Rocket,
  Trash2,
} from "lucide-react";
import { getVersion } from "@tauri-apps/api/app";
import { useUpdater } from "../store/updater";
import { api, CleanupCategory, formatBytes, Settings as SettingsT } from "../lib/api";
import { useGame } from "../store/game";
import { useData } from "../store/instances";
import { useUi } from "../store/ui";
import { BackgroundControls } from "../components/Background";
import { AppearanceEditor } from "../components/AppearanceEditor";
import { applyAppearance } from "../lib/appearance";
import { Button, Field, IconButton, inputClass, JavaSelect, RamSlider, ResolutionInput, Toggle } from "../components/ui";

export function Settings() {
  const { settings, system, saveSettings } = useData();
  const [draft, setDraft] = useState<SettingsT>();
  const [savedFlash, setSavedFlash] = useState(false);
  const [error, setError] = useState<string>();
  const timer = useRef<number>(undefined);
  const [category, setCategory] = useState<CategoryId | null>(() => {
    // เปิดหมวดที่หน้าอื่นขอไว้ (เช่นปุ่ม "ตั้งค่า API key" ในหน้า Modpack)
    const target = useUi.getState().settingsTarget as CategoryId | null;
    if (target) useUi.setState({ settingsTarget: null });
    return target;
  });
  const [version, setVersion] = useState("");
  const updateReady = useUpdater((s) => !!s.update && (s.status === "available" || s.status === "downloading"));
  useEffect(() => {
    getVersion().then((v) => setVersion(v ?? "")).catch(() => {});
  }, []);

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

  // Esc = กลับไปหน้าเมนู
  useEffect(() => {
    if (!category) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setCategory(null);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [category]);

  if (!draft) return <div className="p-5 text-muted lg:p-8">กำลังโหลด...</div>;

  const gb = (mb: number) => `${(mb / 1024).toFixed(mb % 1024 === 0 ? 0 : 1)} GB`;
  const categories: CategoryDef[] = [
    {
      id: "appearance",
      title: "รูปลักษณ์",
      description: "ภาพพื้นหลัง ข้อความหน้าหลัก ฟอนต์ และสีปุ่ม",
      summary: [draft.background ? "ภาพพื้นหลังของคุณ" : "พื้นหลังเริ่มต้น", draft.appearance.font ?? "ฟอนต์เริ่มต้น"].join(" · "),
      icon: Palette,
      color: "from-fuchsia-500/30 to-violet-500/20 text-fuchsia-200",
    },
    {
      id: "performance",
      title: "หน่วยความจำและ Java",
      description: "RAM ที่ให้เกมใช้ และ Java ที่ใช้เปิดเกม",
      summary: `RAM ${gb(draft.ramMb)} · ${draft.javaPath ? "Java ที่เลือกเอง" : "Java อัตโนมัติ"}`,
      icon: MemoryStick,
      color: "from-emerald-500/30 to-teal-500/20 text-emerald-200",
    },
    {
      id: "game",
      title: "เกม",
      description: "ความละเอียดหน้าจอ JVM arguments และการเปิดเกมใหม่เมื่อแครช",
      summary: [
        draft.width && draft.height ? `${draft.width}×${draft.height}` : "ความละเอียดเริ่มต้น",
        draft.autoRestart ? "เปิดใหม่อัตโนมัติเมื่อแครช" : "ไม่เปิดใหม่อัตโนมัติ",
      ].join(" · "),
      icon: Gamepad2,
      color: "from-sky-500/30 to-blue-500/20 text-sky-200",
    },
    {
      id: "launcher",
      title: "Launcher",
      description: "การทำงานของ Launcher โฟลเดอร์ข้อมูล และการอัปเดต",
      summary: version ? `Star.mc ${version}` : "Star.mc",
      badge: updateReady ? "มีอัปเดต" : undefined,
      icon: Rocket,
      color: "from-amber-500/30 to-orange-500/20 text-amber-200",
    },
    {
      id: "storage",
      title: "พื้นที่จัดเก็บ",
      description: "ค้นหาและลบไฟล์ที่ไม่มี Instance ใดใช้แล้ว",
      summary: "สแกนเพื่อดูพื้นที่ที่คืนได้",
      icon: HardDrive,
      color: "from-rose-500/30 to-red-500/20 text-rose-200",
    },
    {
      id: "account",
      title: "บัญชีและ API",
      description: "Azure Client ID ของ Microsoft และ CurseForge API key",
      summary: draft.curseforgeKey ? "ตั้งค่า CurseForge API key แล้ว" : draft.msClientId ? "ใช้ Client ID ที่กำหนดเอง" : "ใช้ค่าเริ่มต้น",
      icon: KeyRound,
      color: "from-slate-400/30 to-slate-500/20 text-slate-200",
    },
  ];
  const current = categories.find((c) => c.id === category);

  const saved = (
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
  );

  return (
    <div className="mx-auto flex max-w-4xl flex-col gap-5 p-5 lg:p-8 2xl:max-w-5xl">
      <AnimatePresence mode="wait" initial={false}>
        {!current ? (
          <motion.div
            key="menu"
            initial={{ opacity: 0, x: -24 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: -24 }}
            transition={{ type: "spring", stiffness: 380, damping: 32 }}
            className="flex flex-col gap-5"
          >
            <div className="flex items-center justify-between">
              <div>
                <h1 className="text-2xl font-bold">ตั้งค่า</h1>
                <p className="text-sm text-muted">ค่าเริ่มต้นสำหรับทุก Instance (สามารถปรับแยกรายการได้ในหน้า Instances)</p>
              </div>
              {saved}
            </div>
            <div className="grid grid-cols-[repeat(auto-fill,minmax(250px,1fr))] gap-4">
              {categories.map((c) => (
                <motion.button
                  key={c.id}
                  onClick={() => setCategory(c.id)}
                  whileHover={{ y: -3 }}
                  whileTap={{ scale: 0.98 }}
                  transition={{ type: "spring", stiffness: 500, damping: 30 }}
                  className="glass group flex flex-col gap-3 rounded-2xl p-5 text-left transition-colors hover:bg-white/[0.07]"
                >
                  <div className="flex items-start justify-between gap-2">
                    <span className={`grid size-11 place-items-center rounded-xl bg-gradient-to-br ring-1 ring-white/10 ${c.color}`}>
                      <c.icon size={21} />
                    </span>
                    {c.badge ? (
                      <span className="rounded-full bg-accent/25 px-2 py-0.5 text-[11px] font-medium text-white ring-1 ring-accent/40">
                        {c.badge}
                      </span>
                    ) : (
                      <ChevronRight size={18} className="text-muted transition-transform group-hover:translate-x-0.5 group-hover:text-white" />
                    )}
                  </div>
                  <div>
                    <div className="font-semibold">{c.title}</div>
                    <div className="mt-0.5 text-xs text-muted">{c.description}</div>
                  </div>
                  <div className="mt-auto truncate border-t border-white/5 pt-2.5 text-xs text-accent-2">{c.summary}</div>
                </motion.button>
              ))}
            </div>
            {error && <p className="text-sm text-red-300">{error}</p>}
          </motion.div>
        ) : (
          <motion.div
            key={current.id}
            initial={{ opacity: 0, x: 24 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: 24 }}
            transition={{ type: "spring", stiffness: 380, damping: 32 }}
            className="mx-auto flex w-full max-w-2xl flex-col gap-5 2xl:max-w-3xl"
          >
            <div className="flex items-center gap-3">
              <IconButton label="กลับไปหน้าตั้งค่า" onClick={() => setCategory(null)}>
                <ArrowLeft size={18} />
              </IconButton>
              <span className={`grid size-10 place-items-center rounded-xl bg-gradient-to-br ring-1 ring-white/10 ${current.color}`}>
                <current.icon size={19} />
              </span>
              <div className="min-w-0 flex-1">
                <div className="text-xs text-muted">ตั้งค่า</div>
                <h1 className="truncate text-xl font-bold">{current.title}</h1>
              </div>
              {saved}
            </div>
            {error && <p className="text-sm text-red-300">{error}</p>}

            {current.id === "appearance" && (
              <>
                <Section title="ภาพพื้นหลังหน้าหลัก">
                  <BackgroundControls preview />
                </Section>
                <Section title="ข้อความ ฟอนต์ และสีปุ่ม">
                  <AppearanceEditor
                    value={draft.appearance}
                    onChange={(p) => patch({ appearance: { ...draft.appearance, ...p } })}
                  />
                </Section>
              </>
            )}

            {current.id === "performance" && (
              <>
                <Section title="หน่วยความจำ (RAM)">
                  <RamSlider value={draft.ramMb} onChange={(ramMb) => patch({ ramMb })} />
                  <span className="text-xs text-muted">Instance ที่กำหนด RAM ไว้เองจะใช้ค่าของตัวเองแทนค่านี้</span>
                </Section>
                <Section title="Java">
                  <JavaSelect value={draft.javaPath} onChange={(javaPath) => patch({ javaPath })} />
                </Section>
              </>
            )}

            {current.id === "game" && (
              <>
                <Section title="เมื่อเกมแครช">
                  <Toggle
                    label="เปิดเกมใหม่อัตโนมัติเมื่อเกมแครชแบบที่เปิดใหม่แล้วเล่นต่อได้ (เช่น เกมเด้งออกระหว่างเล่น)"
                    checked={draft.autoRestart}
                    onChange={(autoRestart) => patch({ autoRestart })}
                  />
                </Section>
                <Section title="หน้าจอเกม">
                  <Field label="ความละเอียดหน้าจอ" hint="เว้นว่างไว้เพื่อใช้ค่าเริ่มต้นของเกม (854×480)">
                    <ResolutionInput
                      width={draft.width}
                      height={draft.height}
                      onChange={(width, height) => patch({ width, height })}
                    />
                  </Field>
                </Section>
                <Section title="ขั้นสูง">
                  <Field label="JVM arguments" hint="สำหรับผู้ใช้ขั้นสูง การระบุค่าไม่ถูกต้องอาจทำให้เกมไม่สามารถเปิดได้">
                    <input
                      value={draft.jvmArgs}
                      onChange={(e) => patch({ jvmArgs: e.target.value })}
                      placeholder="-XX:+UseG1GC -XX:MaxGCPauseMillis=50"
                      className={`${inputClass} font-mono`}
                    />
                  </Field>
                </Section>
              </>
            )}

            {current.id === "launcher" && (
              <>
                <Section title="การทำงาน">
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
                </Section>
                <Section title="โฟลเดอร์และอัปเดต">
                  <div className="flex items-center justify-between gap-4 text-sm">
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
              </>
            )}

            {current.id === "storage" && (
              <Section title="ล้างไฟล์ที่ไม่ใช้">
                <StorageCleanup />
              </Section>
            )}

            {current.id === "account" && (
              <Section title="Microsoft">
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
            )}
            {current.id === "account" && (
              <Section title="CurseForge">
                <Field
                  label="CurseForge API key"
                  hint="ใช้ค้นหาและติดตั้ง Modpack จาก CurseForge — ขอ key ได้ฟรีที่ console.curseforge.com (ปล่อยว่าง = ใช้ key ที่ฝังมากับตัวติดตั้ง ถ้ามี)"
                >
                  <input
                    type="password"
                    autoComplete="off"
                    spellCheck={false}
                    value={draft.curseforgeKey ?? ""}
                    onChange={(e) => patch({ curseforgeKey: e.target.value.trim() || null })}
                    placeholder="$2a$10$..."
                    className={`${inputClass} font-mono`}
                  />
                </Field>
              </Section>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

type CategoryId = "appearance" | "performance" | "game" | "launcher" | "storage" | "account";

interface CategoryDef {
  id: CategoryId;
  title: string;
  description: string;
  summary: string;
  badge?: string;
  icon: typeof Palette;
  /** สีพื้นไอคอน */
  color: string;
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
