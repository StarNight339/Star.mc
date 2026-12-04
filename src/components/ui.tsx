// ชิ้นส่วน UI ที่ใช้ซ้ำ: ทุกตัวที่กดได้ "อยู่นิ่ง" (ไม่มี tilt/parallax) มีแค่ spring ตอน hover/กดเบา ๆ
import { ReactNode, useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { Check, ChevronDown, Coffee, Loader2, Search, X } from "lucide-react";
import { api, Instance, JavaInfo, LoaderId, loaderNames, LoaderVersion, localImage } from "../lib/api";
import { useData } from "../store/instances";

const press = {
  whileHover: { scale: 1.02 },
  whileTap: { scale: 0.97 },
  transition: { type: "spring", stiffness: 500, damping: 30 },
} as const;

export function Button({
  children,
  onClick,
  variant = "ghost",
  disabled,
  type = "button",
  className = "",
  title,
}: {
  children: ReactNode;
  onClick?: () => void;
  variant?: "primary" | "ghost" | "danger";
  disabled?: boolean;
  type?: "button" | "submit";
  className?: string;
  title?: string;
}) {
  const styles = {
    primary:
      "bg-gradient-to-r from-accent to-accent-2 text-white shadow-lg shadow-accent/30 ring-1 ring-white/20",
    ghost: "bg-white/5 ring-1 ring-white/10 hover:bg-white/10",
    danger: "bg-red-500/15 text-red-200 ring-1 ring-red-400/30 hover:bg-red-500/25",
  }[variant];
  return (
    <motion.button
      type={type}
      title={title}
      onClick={onClick}
      disabled={disabled}
      {...(disabled ? {} : press)}
      className={`inline-flex items-center justify-center gap-2 rounded-xl px-4 py-2 text-sm font-medium disabled:cursor-not-allowed disabled:opacity-50 ${styles} ${className}`}
    >
      {children}
    </motion.button>
  );
}

export function IconButton({
  children,
  onClick,
  label,
  danger,
}: {
  children: ReactNode;
  onClick: () => void;
  label: string;
  danger?: boolean;
}) {
  return (
    <motion.button
      aria-label={label}
      title={label}
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      {...press}
      className={`grid size-8 place-items-center rounded-lg text-muted hover:text-white ${
        danger ? "hover:bg-red-500/25" : "hover:bg-white/10"
      }`}
    >
      {children}
    </motion.button>
  );
}

export function Modal({
  open,
  onClose,
  title,
  children,
  width = "max-w-lg",
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  children: ReactNode;
  width?: string;
}) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  // portal ไปที่ body: หน้าเพจมี transform/filter ตอนเปลี่ยนหน้า ซึ่งจะทำให้ fixed ไม่เต็มจอ
  return createPortal(
    <AnimatePresence>
      {open && (
        <motion.div
          className="fixed inset-0 z-[100] grid place-items-center bg-black/50 p-3 backdrop-blur-sm sm:p-6"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          onMouseDown={onClose}
        >
          <motion.div
            role="dialog"
            aria-label={title}
            onMouseDown={(e) => e.stopPropagation()}
            initial={{ opacity: 0, scale: 0.94, y: 16 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: 8 }}
            transition={{ type: "spring", stiffness: 420, damping: 32 }}
            className={`glass-strong flex max-h-full w-full ${width} flex-col rounded-2xl`}
          >
            <div className="flex items-center justify-between border-b border-white/10 px-5 py-3">
              <h2 className="font-semibold">{title}</h2>
              <IconButton label="ปิด" onClick={onClose}>
                <X size={16} />
              </IconButton>
            </div>
            <div className="min-h-0 overflow-y-auto p-5">{children}</div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}

export function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1.5">
      <span className="text-sm font-medium">{label}</span>
      {children}
      {hint && <span className="text-xs text-muted">{hint}</span>}
    </div>
  );
}

export const inputClass =
  "w-full rounded-xl bg-white/5 px-3 py-2 text-sm ring-1 ring-white/10 outline-none placeholder:text-muted focus:ring-accent/60 select-text";

export function Toggle({
  checked,
  onChange,
  label,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      onClick={() => onChange(!checked)}
      className="flex items-center justify-between gap-4 py-1 text-left text-sm"
    >
      <span>{label}</span>
      <span
        className={`relative h-6 w-11 shrink-0 rounded-full transition-colors ${
          checked ? "bg-accent" : "bg-white/15"
        }`}
      >
        <motion.span
          layout
          transition={{ type: "spring", stiffness: 600, damping: 34 }}
          className={`absolute top-1 size-4 rounded-full bg-white shadow ${checked ? "right-1" : "left-1"}`}
        />
      </span>
    </button>
  );
}

/** slider RAM: สูงสุด 75% ของ RAM เครื่อง ขยับทีละ 512 MB */
export function RamSlider({ value, onChange }: { value: number; onChange: (mb: number) => void }) {
  const total = useData((s) => s.system?.totalRamMb ?? 8192);
  const max = Math.max(2048, Math.floor((total * 0.75) / 512) * 512);
  const min = 1024;
  const v = Math.min(max, Math.max(min, value));
  const pct = ((v - min) / (max - min)) * 100;
  const heavy = v > total * 0.6;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-baseline justify-between">
        <span className={`text-2xl font-bold ${heavy ? "text-amber-300" : ""}`}>
          {(v / 1024).toFixed(v % 1024 === 0 ? 0 : 1)} GB
        </span>
        <span className="text-xs text-muted">RAM ของเครื่อง {(total / 1024).toFixed(1)} GB</span>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={512}
        value={v}
        onChange={(e) => onChange(Number(e.target.value))}
        className="ram-slider w-full"
        style={{ "--pct": `${pct}%` } as React.CSSProperties}
      />
      {heavy && (
        <span className="text-xs text-amber-300">
          การจัดสรร RAM มากเกินไปอาจทำให้ Windows และเกมทำงานช้าลง โดยทั่วไป 4–8 GB ก็เพียงพอ (Modpack ขนาดใหญ่ 6–10 GB)
        </span>
      )}
    </div>
  );
}

/** ตัวเลือกเวอร์ชัน Minecraft พร้อมช่องค้นหา */
export function VersionSelect({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const { versions, versionsError } = useData();
  const [open, setOpen] = useState(false);
  const [q, setQ] = useState("");
  const list = useMemo(
    () => versions.filter((v) => v.id.toLowerCase().includes(q.trim().toLowerCase())).slice(0, 200),
    [versions, q],
  );
  return (
    <div className="relative">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        className={`${inputClass} flex items-center justify-between`}
      >
        <span>{value || "เลือกเวอร์ชัน"}</span>
        <motion.span animate={{ rotate: open ? 180 : 0 }} className="text-muted">
          <ChevronDown size={16} />
        </motion.span>
      </button>
      {versionsError && <p className="mt-1 text-xs text-red-300">{versionsError}</p>}
      <AnimatePresence>
        {open && (
          <motion.div
            initial={{ opacity: 0, y: -6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -6 }}
            transition={{ type: "spring", stiffness: 500, damping: 34 }}
            className="glass-strong absolute left-0 right-0 top-full z-50 mt-1 rounded-xl p-1.5"
          >
            <label className="mb-1 flex items-center gap-2 rounded-lg bg-white/5 px-2 py-1.5">
              <Search size={14} className="text-muted" />
              <input
                autoFocus
                value={q}
                onChange={(e) => setQ(e.target.value)}
                placeholder="ค้นหาเวอร์ชัน เช่น 1.20"
                className="w-full bg-transparent text-sm outline-none placeholder:text-muted"
              />
            </label>
            <ul className="max-h-56 overflow-y-auto">
              {list.map((v) => (
                <li key={v.id}>
                  <button
                    type="button"
                    onClick={() => {
                      onChange(v.id);
                      setOpen(false);
                      setQ("");
                    }}
                    className="flex w-full items-center justify-between rounded-lg px-3 py-1.5 text-left text-sm hover:bg-white/10"
                  >
                    <span className={v.id === value ? "text-accent-2" : ""}>{v.id}</span>
                    {v.type === "snapshot" && <span className="text-[10px] text-amber-300">snapshot</span>}
                    {v.id === value && <Check size={14} className="text-accent-2" />}
                  </button>
                </li>
              ))}
              {list.length === 0 && <li className="px-3 py-2 text-sm text-muted">ไม่พบเวอร์ชันที่ค้นหา</li>}
            </ul>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

let javaCache: Promise<JavaInfo[]> | null = null;

/** เลือก Java: อัตโนมัติ / ที่ตรวจเจอในเครื่อง / ระบุ path เอง */
export function JavaSelect({
  value,
  onChange,
  autoLabel = "อัตโนมัติ (แนะนำ) — Launcher จะเลือก Java เวอร์ชันที่เหมาะสมให้",
}: {
  value: string | null;
  onChange: (path: string | null) => void;
  autoLabel?: string;
}) {
  const [found, setFound] = useState<JavaInfo[]>([]);
  const [custom, setCustom] = useState("");
  const [check, setCheck] = useState<{ ok: boolean; text: string }>();

  useEffect(() => {
    javaCache ??= api.detectJavas();
    javaCache.then(setFound).catch(() => setFound([]));
  }, []);

  const isCustom = value !== null && !found.some((j) => j.path === value);
  useEffect(() => {
    if (isCustom && value) setCustom(value);
  }, [isCustom, value]);

  async function verify() {
    try {
      const info = await api.checkJava(custom.trim());
      setCheck({ ok: true, text: `Java ${info.major} (${info.version})` });
      onChange(info.path);
    } catch (e) {
      setCheck({ ok: false, text: String(e) });
    }
  }

  const option = (active: boolean, onClick: () => void, title: string, sub?: string) => (
    <button
      type="button"
      onClick={onClick}
      className={`flex w-full items-center gap-3 rounded-xl px-3 py-2 text-left text-sm ring-1 transition-colors ${
        active ? "bg-accent/15 ring-accent/50" : "bg-white/5 ring-white/10 hover:bg-white/10"
      }`}
    >
      <Coffee size={16} className={active ? "text-accent-2" : "text-muted"} />
      <span className="min-w-0 flex-1">
        <span className="block">{title}</span>
        {sub && <span className="block truncate text-xs text-muted">{sub}</span>}
      </span>
      {active && <Check size={15} className="text-accent-2" />}
    </button>
  );

  return (
    <div className="flex flex-col gap-1.5">
      {option(value === null, () => onChange(null), autoLabel)}
      {found.map((j) =>
        option(value === j.path, () => onChange(j.path), `Java ${j.major} (${j.version})`, j.path),
      )}
      <div className="mt-1 flex gap-2">
        <input
          value={custom}
          onChange={(e) => {
            setCustom(e.target.value);
            setCheck(undefined);
          }}
          placeholder="หรือระบุตำแหน่งไฟล์ javaw.exe ด้วยตนเอง"
          className={inputClass}
        />
        <Button onClick={verify} disabled={!custom.trim()}>
          ตรวจสอบ
        </Button>
      </div>
      {check && <span className={`text-xs ${check.ok ? "text-emerald-300" : "text-red-300"}`}>{check.text}</span>}
    </div>
  );
}

/** ความละเอียดหน้าจอเกม: ว่าง = ค่าเริ่มต้นของเกม */
export function ResolutionInput({
  width,
  height,
  onChange,
}: {
  width: number | null;
  height: number | null;
  onChange: (w: number | null, h: number | null) => void;
}) {
  const num = (s: string) => (s.trim() === "" ? null : Math.max(0, Math.floor(Number(s)) || 0) || null);
  return (
    <div className="flex items-center gap-2">
      <input
        inputMode="numeric"
        value={width ?? ""}
        onChange={(e) => onChange(num(e.target.value), height)}
        placeholder="ความกว้าง"
        className={`${inputClass} w-28`}
      />
      <span className="text-muted">×</span>
      <input
        inputMode="numeric"
        value={height ?? ""}
        onChange={(e) => onChange(width, num(e.target.value))}
        placeholder="ความสูง"
        className={`${inputClass} w-28`}
      />
    </div>
  );
}

/** รูปของ instance (ถ้ามี) ไม่งั้นเป็นตัวอักษรแรกบนพื้นไล่สี */
export function InstanceIcon({
  inst,
  size = 44,
  className = "",
}: {
  inst: Pick<Instance, "id" | "name" | "icon">;
  size?: number;
  className?: string;
}) {
  const dataDir = useData((s) => s.system?.dataDir);
  const [broken, setBroken] = useState<string | null>(null);
  const src = inst.icon && broken !== inst.icon ? localImage(dataDir, "instances", inst.id, inst.icon) : undefined;
  const box = { width: size, height: size, borderRadius: Math.round(size * 0.27) };
  return src ? (
    <img
      src={src}
      alt=""
      draggable={false}
      onError={() => setBroken(inst.icon)}
      style={box}
      className={`shrink-0 bg-white/5 object-cover ${className}`}
    />
  ) : (
    <div
      style={{ ...box, fontSize: size * 0.4 }}
      className={`grid shrink-0 place-items-center bg-gradient-to-br from-accent/40 to-accent-2/30 font-bold ${className}`}
    >
      {inst.name.slice(0, 1).toUpperCase()}
    </div>
  );
}

export function timeAgo(secs: number | null) {
  if (!secs) return "ยังไม่เคยเล่น";
  const d = Date.now() / 1000 - secs;
  if (d < 60) return "เมื่อครู่นี้";
  if (d < 3600) return `${Math.floor(d / 60)} นาทีที่แล้ว`;
  if (d < 86400) return `${Math.floor(d / 3600)} ชั่วโมงที่แล้ว`;
  return `${Math.floor(d / 86400)} วันที่แล้ว`;
}

const LOADERS: LoaderId[] = ["vanilla", "fabric", "quilt", "forge", "neoforge"];

/** เลือก mod loader + เวอร์ชัน (เลือกเวอร์ชัน stable/recommended ล่าสุดให้อัตโนมัติ) */
export function LoaderSelect({
  mc,
  loader,
  loaderVersion,
  onChange,
}: {
  mc: string;
  loader: LoaderId;
  loaderVersion: string | null;
  onChange: (loader: LoaderId, loaderVersion: string | null) => void;
}) {
  const [list, setList] = useState<LoaderVersion[]>([]);
  const [state, setState] = useState<"idle" | "loading" | "error">("idle");
  const [error, setError] = useState<string>();
  const [showAll, setShowAll] = useState(false);

  useEffect(() => {
    if (loader === "vanilla" || !mc) {
      setList([]);
      return;
    }
    let alive = true;
    setState("loading");
    api
      .listLoaderVersions(loader, mc)
      .then((l) => {
        if (!alive) return;
        setList(l);
        setState("idle");
        // เวอร์ชันเดิมใช้กับ MC นี้ไม่ได้ → เลือกตัวที่แนะนำให้ใหม่
        if (!l.some((v) => v.version === loaderVersion)) {
          const pick = l.find((v) => v.stable) ?? l[0];
          onChange(loader, pick?.version ?? null);
        }
      })
      .catch((e) => {
        if (!alive) return;
        setError(String(e));
        setState("error");
      });
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [loader, mc]);

  const shown = showAll ? list : list.filter((v) => v.stable || v.version === loaderVersion).slice(0, 30);

  return (
    <div className="flex flex-col gap-2">
      <div className="grid grid-cols-5 gap-1 rounded-xl bg-white/5 p-1 ring-1 ring-white/10">
        {LOADERS.map((l) => (
          <button
            key={l}
            type="button"
            onClick={() => onChange(l, l === loader ? loaderVersion : null)}
            className={`relative rounded-lg px-2 py-1.5 text-xs font-medium transition-colors ${
              l === loader ? "text-white" : "text-muted hover:text-text"
            }`}
          >
            {l === loader && (
              <motion.span
                layoutId="loader-pill"
                transition={{ type: "spring", stiffness: 500, damping: 34 }}
                className="absolute inset-0 rounded-lg bg-accent/30 ring-1 ring-accent/50"
              />
            )}
            <span className="relative">{loaderNames[l]}</span>
          </button>
        ))}
      </div>

      {loader !== "vanilla" && (
        <div className="flex items-center gap-2">
          {state === "loading" ? (
            <span className="flex items-center gap-2 text-xs text-muted">
              <Loader2 size={13} className="animate-spin" /> กำลังโหลดรายการเวอร์ชันของ {loaderNames[loader]}...
            </span>
          ) : state === "error" ? (
            <span className="text-xs text-red-300">{error}</span>
          ) : list.length === 0 ? (
            <span className="text-xs text-amber-300">
              {loaderNames[loader]} ยังไม่รองรับ Minecraft เวอร์ชัน {mc}
            </span>
          ) : (
            <>
              <select
                value={loaderVersion ?? ""}
                onChange={(e) => onChange(loader, e.target.value)}
                className={`${inputClass} flex-1 [&>option]:bg-surface`}
              >
                {shown.map((v) => (
                  <option key={v.version} value={v.version}>
                    {v.version}
                    {v.stable ? (loader === "forge" ? " (แนะนำ)" : "") : " (beta)"}
                  </option>
                ))}
              </select>
              <label className="flex shrink-0 items-center gap-1.5 text-xs text-muted">
                <input type="checkbox" checked={showAll} onChange={(e) => setShowAll(e.target.checked)} />
                แสดงทั้งหมด
              </label>
            </>
          )}
        </div>
      )}
    </div>
  );
}
