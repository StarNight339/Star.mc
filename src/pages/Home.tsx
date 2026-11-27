import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { ChevronDown, Package, User } from "lucide-react";
import { useParallax } from "../hooks/usePointer";
import { PlayButton } from "../components/PlayButton";
import { progressRatio, progressText, useGame } from "../store/game";

export function Home() {
  const { version, username, setUsername, phase, progress, message, logs, play, loadVersions, versions } =
    useGame();
  useEffect(() => {
    if (versions.length === 0) loadVersions();
  }, [versions.length, loadVersions]);

  const far = useParallax(8);
  const mid = useParallax(20);
  const near = useParallax(38);

  return (
    <div className="relative h-full overflow-hidden">
      {/* เลเยอร์ parallax: ไกล → ใกล้ */}
      <motion.div aria-hidden style={far} className="starfield absolute -inset-10" />
      <motion.div aria-hidden style={mid} className="absolute -inset-16">
        <div className="absolute right-[8%] top-[6%] size-[420px] rounded-full bg-accent/25 blur-[110px]" />
        <div className="absolute bottom-[0%] left-[5%] size-[360px] rounded-full bg-accent-2/20 blur-[100px]" />
      </motion.div>
      <motion.div aria-hidden style={near} className="starfield-near absolute -inset-20" />

      {/* เนื้อหาที่กดได้ต้องอยู่นิ่ง: parallax ใช้เฉพาะพื้นหลัง */}
      <div className="relative flex h-full flex-col justify-end p-10">
        <motion.div
          initial={{ opacity: 0, y: 24 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ type: "spring", stiffness: 160, damping: 20 }}
        >
          <p className="text-sm font-medium uppercase tracking-[0.25em] text-accent-2">ยินดีต้อนรับ</p>
          <h1 className="mt-2 bg-gradient-to-br from-white to-white/60 bg-clip-text text-6xl font-extrabold text-transparent">
            Star.mc
          </h1>
          <p className="mt-3 max-w-md text-muted">
            เปิด Minecraft ได้เร็ว เบา และรองรับมอด เลือก instance แล้วกดเล่นได้เลย
          </p>
        </motion.div>

        <motion.div
          initial={{ opacity: 0, y: 30 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ type: "spring", stiffness: 140, damping: 18, delay: 0.08 }}
          className="mt-8"
        >
          {/* แผงที่มีปุ่ม: ไม่ใช้ tilt เพื่อให้ตำแหน่งคลิกนิ่ง */}
          <div className="glass inline-flex items-start gap-4 rounded-3xl p-4 pr-5">
            <PlayButton
              onClick={play}
              disabled={!version || phase === "running"}
              progress={phase === "installing" ? progressRatio(progress) : undefined}
              label={phase === "running" ? "กำลังเล่น" : "เล่น"}
              status={
                phase === "installing"
                  ? progressText(progress) ?? "กำลังเตรียม..."
                  : phase === "error"
                    ? message
                    : undefined
              }
            />
            <div className="flex flex-col gap-2">
              <VersionPicker />
              <label className="flex items-center gap-2 rounded-xl bg-white/5 px-3 py-2 ring-1 ring-white/10 focus-within:ring-accent/60">
                <User size={15} className="text-muted" />
                <input
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  maxLength={16}
                  placeholder="ชื่อผู้เล่น (dev)"
                  className="w-40 bg-transparent text-sm outline-none placeholder:text-muted"
                />
              </label>
            </div>
          </div>
          {phase === "error" && logs.length > 0 && <CrashLog lines={logs} />}
        </motion.div>
      </div>
    </div>
  );
}

function VersionPicker() {
  const { versions, version, setVersion, phase } = useGame();
  const [open, setOpen] = useState(false);
  return (
    <div className="relative">
      <motion.button
        whileHover={{ scale: 1.02 }}
        whileTap={{ scale: 0.98 }}
        transition={{ type: "spring", stiffness: 500, damping: 30 }}
        disabled={phase === "installing"}
        onClick={() => setOpen((o) => !o)}
        className="flex w-full items-center gap-3 rounded-2xl bg-white/5 px-4 py-3 text-left ring-1 ring-white/10 hover:bg-white/10"
      >
        <div className="grid size-9 place-items-center rounded-lg bg-white/10">
          <Package size={18} />
        </div>
        <div className="text-sm">
          <div className="text-xs text-muted">Vanilla</div>
          <div className="font-semibold">{version || "กำลังโหลด..."}</div>
        </div>
        <motion.span animate={{ rotate: open ? 180 : 0 }} className="ml-auto pl-2 text-muted">
          <ChevronDown size={16} />
        </motion.span>
      </motion.button>
      <AnimatePresence>
        {open && (
          <motion.ul
            initial={{ opacity: 0, y: 8, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 8, scale: 0.96 }}
            transition={{ type: "spring", stiffness: 500, damping: 32 }}
            className="glass-strong absolute bottom-full left-0 z-50 mb-2 max-h-72 w-full overflow-y-auto rounded-xl p-1"
          >
            {versions.map((v) => (
              <li key={v.id}>
                <button
                  onClick={() => {
                    setVersion(v.id);
                    setOpen(false);
                  }}
                  className={`w-full rounded-lg px-3 py-1.5 text-left text-sm hover:bg-white/10 ${
                    v.id === version ? "text-accent-2" : ""
                  }`}
                >
                  {v.id}
                </button>
              </li>
            ))}
          </motion.ul>
        )}
      </AnimatePresence>
    </div>
  );
}

function CrashLog({ lines }: { lines: string[] }) {
  return (
    <pre className="glass-strong mt-3 max-h-40 max-w-3xl overflow-auto rounded-xl p-3 text-[11px] leading-relaxed text-red-200 select-text">
      {lines.slice(-40).join("\n")}
    </pre>
  );
}
