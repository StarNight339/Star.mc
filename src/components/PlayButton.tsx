import { AnimatePresence, motion } from "motion/react";
import { Loader2, Play } from "lucide-react";

export interface PlayButtonProps {
  onClick?: () => void;
  disabled?: boolean;
  /** 0..1 แสดงแถบความคืบหน้า; undefined = ไม่แสดง */
  progress?: number;
  /** ข้อความใต้ปุ่ม เช่น "กำลังดาวน์โหลด assets 120/3400" */
  status?: string;
  /** ข้อความบนปุ่ม ค่าเริ่มต้น "เล่น" */
  label?: string;
}

export function PlayButton({ onClick, disabled, progress, status, label = "เล่น" }: PlayButtonProps) {
  const busy = progress !== undefined;
  return (
    <div className="flex min-w-64 flex-col gap-2">
      <motion.button
        onClick={onClick}
        disabled={disabled || busy}
        whileHover={disabled || busy ? undefined : { scale: 1.02 }}
        whileTap={disabled || busy ? undefined : { scale: 0.97 }}
        transition={{ type: "spring", stiffness: 500, damping: 30 }}
        className="group relative flex items-center justify-center gap-3 overflow-hidden rounded-2xl bg-gradient-to-r from-accent to-accent-2 px-12 py-4 text-lg font-bold text-white shadow-[0_10px_40px_-8px] shadow-accent/60 ring-1 ring-white/20 disabled:cursor-not-allowed disabled:opacity-60"
      >
        {/* แสงวิ่งผ่านตอน hover */}
        <span className="pointer-events-none absolute inset-y-0 -left-1/2 w-1/2 -skew-x-12 bg-white/25 blur-md transition-transform duration-700 group-hover:translate-x-[300%]" />
        {busy ? <Loader2 size={22} className="animate-spin" /> : <Play size={22} fill="currentColor" />}
        <span className="relative">{label}</span>
      </motion.button>

      <AnimatePresence>
        {(busy || status) && (
          <motion.div
            initial={{ opacity: 0, height: 0 }}
            animate={{ opacity: 1, height: "auto" }}
            exit={{ opacity: 0, height: 0 }}
            transition={{ type: "spring", stiffness: 300, damping: 30 }}
            className="overflow-hidden"
          >
            {busy && (
              <div className="h-1.5 overflow-hidden rounded-full bg-white/10">
                <motion.div
                  className="h-full rounded-full bg-gradient-to-r from-accent to-accent-2"
                  animate={{ width: `${Math.round(Math.min(1, Math.max(0, progress!)) * 100)}%` }}
                  transition={{ type: "spring", stiffness: 120, damping: 24 }}
                />
              </div>
            )}
            {status && <p className="mt-1.5 truncate text-xs text-muted">{status}</p>}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
