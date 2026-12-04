import { useEffect } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Download, Loader2, X } from "lucide-react";
import { useUpdater } from "../store/updater";
import { useGame } from "../store/game";
import { Button } from "./ui";

/** ตรวจอัปเดตตอนเปิดแอป (เฉพาะตัว release) แล้วแสดงการ์ดมุมขวาล่างเมื่อมีเวอร์ชันใหม่ */
export function UpdateBanner() {
  const { status, update, done, total, error, dismissed, check, install, dismiss } = useUpdater();
  const gameRunning = useGame((s) => s.phase === "running");

  useEffect(() => {
    if (!import.meta.env.DEV) check();
  }, [check]);

  const downloading = status === "downloading";
  const show = update && !dismissed && (status === "available" || downloading || (status === "error" && update));
  const pct = total > 0 ? Math.min(100, Math.round((done / total) * 100)) : null;

  return (
    <AnimatePresence>
      {show && (
        <motion.div
          initial={{ opacity: 0, y: 16 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: 16 }}
          className="glass fixed right-5 bottom-5 z-40 flex w-80 flex-col gap-2 rounded-2xl p-4 shadow-2xl"
        >
          <div className="flex items-start gap-2">
            <div className="min-w-0 flex-1">
              <p className="text-sm font-semibold">พบเวอร์ชันใหม่ {update.version}</p>
              <p className="text-xs text-muted">เวอร์ชันปัจจุบัน {update.currentVersion}</p>
            </div>
            {!downloading && (
              <button aria-label="ปิด" onClick={dismiss} className="rounded-lg p-1 text-muted hover:bg-white/10 hover:text-white">
                <X size={14} />
              </button>
            )}
          </div>
          {update.body && <p className="line-clamp-3 text-xs whitespace-pre-line text-muted">{update.body}</p>}
          {status === "error" && <p className="text-xs text-red-300">{error}</p>}
          {downloading ? (
            <div className="flex flex-col gap-1">
              <div className="h-1.5 overflow-hidden rounded-full bg-white/10">
                <div
                  className={`h-full bg-accent transition-[width] ${pct === null ? "w-1/3 animate-pulse" : ""}`}
                  style={pct === null ? undefined : { width: `${pct}%` }}
                />
              </div>
              <p className="flex items-center gap-1 text-xs text-muted">
                <Loader2 size={11} className="animate-spin" /> กำลังดาวน์โหลด{pct !== null && ` ${pct}%`} — Launcher
                จะรีสตาร์ทโดยอัตโนมัติ
              </p>
            </div>
          ) : (
            <Button variant="primary" className="py-1.5 text-sm" disabled={gameRunning} onClick={install}>
              <Download size={14} /> {gameRunning ? "กรุณาปิดเกมก่อนอัปเดต" : "อัปเดตทันที"}
            </Button>
          )}
        </motion.div>
      )}
    </AnimatePresence>
  );
}
