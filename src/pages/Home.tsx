import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Check, ChevronDown, Image as ImageIcon, LogIn, Package, Plus, Terminal, User, Wifi, WifiOff } from "lucide-react";
import { BackgroundControls, BackgroundImage, useBackgroundUrl } from "../components/Background";
import { activeAccount, canPlayOffline, useAccounts } from "../store/accounts";
import { loaderNames } from "../lib/api";
import { SkinHead } from "../components/Accounts";
import { Servers } from "../components/Servers";
import { useParallax } from "../hooks/usePointer";
import { PlayButton } from "../components/PlayButton";
import { progressRatio, progressText, useGame } from "../store/game";
import { selectedInstance, useData } from "../store/instances";
import { useUi } from "../store/ui";
import { Button, InstanceIcon, timeAgo } from "../components/ui";
import { homeTexts } from "../lib/appearance";

export function Home() {
  const { username, setUsername, offline, setOffline, phase, progress, message, logs, play } = useGame();
  const current = useData(selectedInstance);
  const setPage = useUi((s) => s.setPage);
  const account = useAccounts(activeAccount);
  const offlineAllowed = useAccounts(canPlayOffline);
  const playOffline = offline && offlineAllowed;
  const openAccounts = useAccounts((s) => s.openModal);

  const settings = useData((s) => s.settings);
  const bg = useBackgroundUrl();
  const texts = homeTexts(settings?.appearance);

  const far = useParallax(8);
  const mid = useParallax(20);
  const near = useParallax(38);

  return (
    <div className="relative h-full overflow-hidden">
      {bg ? (
        // รูปที่ผู้ใช้ตั้ง: parallax เบา ๆ (ขยายเกินขอบไว้แล้ว เลื่อนแล้วไม่เห็นขอบ)
        <motion.div aria-hidden style={far} className="absolute -inset-10">
          <BackgroundImage src={bg} dim={settings?.backgroundDim ?? 40} blur={settings?.backgroundBlur ?? 0} />
        </motion.div>
      ) : (
        <>
          {/* เลเยอร์ parallax: ไกล → ใกล้ */}
          <motion.div aria-hidden style={far} className="starfield absolute -inset-10" />
          <motion.div aria-hidden style={mid} className="absolute -inset-16">
            <div className="absolute right-[8%] top-[6%] size-[420px] rounded-full bg-accent/25 blur-[110px]" />
            <div className="absolute bottom-[0%] left-[5%] size-[360px] rounded-full bg-accent-2/20 blur-[100px]" />
          </motion.div>
          <motion.div aria-hidden style={near} className="starfield-near absolute -inset-20" />
        </>
      )}

      <BackgroundMenu />

      {/* เนื้อหาที่กดได้ต้องอยู่นิ่ง: parallax ใช้เฉพาะพื้นหลัง */}
      <div className="relative h-full overflow-y-auto">
      <div className="flex min-h-full flex-col justify-end p-6 lg:p-10 2xl:p-14">
        <motion.div
          initial={{ opacity: 0, y: 24 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ type: "spring", stiffness: 160, damping: 20 }}
        >
          <p className="text-sm font-medium uppercase tracking-[0.25em] text-accent-2">{texts.greeting}</p>
          <h1 className="mt-2 bg-gradient-to-br from-white to-white/60 bg-clip-text text-5xl font-extrabold break-words text-transparent lg:text-6xl 2xl:text-7xl">
            {texts.title}
          </h1>
          <p className="mt-3 max-w-md text-muted">
            {texts.tagline}
          </p>
        </motion.div>

        <motion.div
          initial={{ opacity: 0, y: 30 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ type: "spring", stiffness: 140, damping: 18, delay: 0.08 }}
          className="mt-6 flex flex-wrap items-end gap-4 lg:mt-8 lg:gap-6"
        >
          <div className="min-w-0 flex-1">
          <div className="glass inline-flex max-w-full flex-wrap items-start gap-4 rounded-3xl p-4 pr-5">
            {current ? (
              <PlayButton
                onClick={() => play(current.id)}
                disabled={phase === "running"}
                progress={phase === "installing" ? progressRatio(progress) : undefined}
                label={phase === "running" ? "กำลังเล่น" : texts.playLabel}
                status={
                  phase === "installing"
                    ? (progressText(progress) ?? "กำลังเตรียมความพร้อม...")
                    : phase === "error"
                      ? message
                      : undefined
                }
              />
            ) : (
              <div className="flex min-w-64 flex-col gap-2">
                <Button variant="primary" className="py-4 text-lg" onClick={() => setPage("instances")}>
                  <Plus size={20} /> สร้าง Instance แรกของคุณ
                </Button>
                <p className="text-xs text-muted">ยังไม่มี Instance กรุณาสร้าง Instance ก่อนเริ่มเล่น</p>
              </div>
            )}
            <div className="flex flex-col gap-2">
              <InstancePicker />
              {playOffline ? (
                <label className="flex items-center gap-2 rounded-xl bg-white/5 px-3 py-2 ring-1 ring-white/10 focus-within:ring-accent/60">
                  <User size={15} className="text-muted" />
                  <input
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                    maxLength={16}
                    placeholder="ชื่อผู้เล่น (โหมดออฟไลน์)"
                    className="w-40 bg-transparent text-sm outline-none placeholder:text-muted"
                  />
                </label>
              ) : account ? (
                <button
                  onClick={() => openAccounts(true)}
                  className="flex items-center gap-2 rounded-xl bg-white/5 px-3 py-2 text-left text-sm ring-1 ring-white/10 hover:bg-white/10"
                >
                  <SkinHead url={account.skinUrl} size={20} />
                  <span className="max-w-36 truncate font-medium">{account.name}</span>
                </button>
              ) : (
                <Button onClick={() => openAccounts(true)}>
                  <LogIn size={15} /> เข้าสู่ระบบด้วย Microsoft
                </Button>
              )}
              {offlineAllowed && (
                <button
                  onClick={() => setOffline(!offline)}
                  disabled={phase === "installing" || phase === "running"}
                  className="flex items-center gap-1.5 self-start px-1 text-xs text-muted hover:text-white disabled:opacity-50"
                >
                  {playOffline ? <Wifi size={13} /> : <WifiOff size={13} />}
                  {playOffline ? "สลับไปใช้บัญชี Microsoft" : "เล่นในโหมดออฟไลน์"}
                </button>
              )}
            </div>
          </div>
          {phase === "error" && logs.length > 0 && (
            <div className="mt-3 max-w-3xl">
              <pre className="glass-strong max-h-40 overflow-auto rounded-xl p-3 text-[11px] leading-relaxed text-red-200 select-text">
                {logs
                  .slice(-30)
                  .map((l) => l.line)
                  .join("\n")}
              </pre>
              <button
                onClick={() => setPage("console")}
                className="mt-2 flex items-center gap-1 text-xs text-accent-2 hover:underline"
              >
                <Terminal size={13} /> เปิด Console เพื่อดูบันทึกทั้งหมด
              </button>
            </div>
          )}
          </div>
          <Servers />
        </motion.div>
      </div>
      </div>
    </div>
  );
}

/** ปุ่มมุมขวาบน: ตั้งค่าพื้นหลัง */
function BackgroundMenu() {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);

  return (
    <div ref={ref} className="absolute right-4 top-4 z-30">
      <button
        onClick={() => setOpen((o) => !o)}
        aria-label="ตั้งค่าภาพพื้นหลัง"
        title="ตั้งค่าภาพพื้นหลัง"
        className={`grid size-9 place-items-center rounded-xl ring-1 ring-white/10 backdrop-blur-md transition-colors ${
          open ? "bg-white/20 text-white" : "bg-black/20 text-muted hover:bg-white/10 hover:text-white"
        }`}
      >
        <ImageIcon size={17} />
      </button>
      <AnimatePresence>
        {open && (
          <motion.div
            initial={{ opacity: 0, y: -6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -6 }}
            transition={{ type: "spring", stiffness: 500, damping: 34 }}
            className="glass-strong absolute right-0 top-full mt-2 w-80 rounded-2xl p-4"
          >
            <h3 className="mb-3 text-sm font-semibold">ภาพพื้นหลังหน้าหลัก</h3>
            <BackgroundControls />
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function InstancePicker() {
  const { instances, select, selectedId } = useData();
  const current = useData(selectedInstance);
  const phase = useGame((s) => s.phase);
  const [open, setOpen] = useState(false);
  return (
    <div className="relative">
      <motion.button
        whileHover={{ scale: 1.02 }}
        whileTap={{ scale: 0.98 }}
        transition={{ type: "spring", stiffness: 500, damping: 30 }}
        disabled={phase === "installing" || instances.length === 0}
        onClick={() => setOpen((o) => !o)}
        className="flex w-full min-w-52 items-center gap-3 rounded-2xl bg-white/5 px-4 py-3 text-left ring-1 ring-white/10 hover:bg-white/10 disabled:opacity-60"
      >
        {current ? (
          <InstanceIcon inst={current} size={36} />
        ) : (
          <div className="grid size-9 place-items-center rounded-lg bg-white/10">
            <Package size={18} />
          </div>
        )}
        <div className="min-w-0 text-sm">
          <div className="text-xs text-muted">
            {current ? `${loaderNames[current.loader] ?? current.loader} ${current.version}` : "Instance"}
          </div>
          <div className="max-w-40 truncate font-semibold">{current?.name ?? "ยังไม่มี Instance"}</div>
        </div>
        <motion.span animate={{ rotate: open ? 180 : 0 }} className="ml-auto pl-2 text-muted">
          <ChevronDown size={16} />
        </motion.span>
      </motion.button>
      <AnimatePresence>
        {open && (
          <motion.ul
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 8 }}
            transition={{ type: "spring", stiffness: 500, damping: 34 }}
            className="glass-strong absolute bottom-full left-0 z-50 mb-2 max-h-72 w-72 overflow-y-auto rounded-xl p-1"
          >
            {instances.map((i) => (
              <li key={i.id}>
                <button
                  onClick={() => {
                    select(i.id);
                    setOpen(false);
                  }}
                  className="flex w-full items-center gap-3 rounded-lg px-3 py-2 text-left text-sm hover:bg-white/10"
                >
                  <span className="min-w-0 flex-1">
                    <span className={`block truncate ${i.id === selectedId ? "text-accent-2" : ""}`}>{i.name}</span>
                    <span className="block text-xs text-muted">
                      {i.version} · {timeAgo(i.lastPlayed)}
                    </span>
                  </span>
                  {i.id === selectedId && <Check size={14} className="text-accent-2" />}
                </button>
              </li>
            ))}
          </motion.ul>
        )}
      </AnimatePresence>
    </div>
  );
}
