// ภาพพื้นหลังหน้าแรกที่ผู้ใช้ตั้งเอง + ตัวควบคุม (ใช้ทั้งหน้าแรกและหน้าตั้งค่า)
import { useEffect, useRef, useState } from "react";
import { ImageOff, ImagePlus, Loader2 } from "lucide-react";
import { localImage } from "../lib/api";
import { useData } from "../store/instances";
import { Button } from "./ui";

/** URL ของพื้นหลังปัจจุบัน (undefined = ไม่ได้ตั้ง) */
export function useBackgroundUrl() {
  const name = useData((s) => s.settings?.background);
  const dataDir = useData((s) => s.system?.dataDir);
  return name ? localImage(dataDir, "backgrounds", name) : undefined;
}

/** เลเยอร์รูปพื้นหลัง: รูป + เบลอ + overlay มืดไล่จากล่าง (ให้ตัวหนังสืออ่านง่าย) */
export function BackgroundImage({ src, dim, blur }: { src: string; dim: number; blur: number }) {
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [src]);
  if (failed) return null;
  const a = dim / 100;
  return (
    <div aria-hidden className="absolute inset-0 overflow-hidden">
      <img
        src={src}
        alt=""
        draggable={false}
        onError={() => setFailed(true)}
        className="absolute inset-0 size-full object-cover"
        // ขยายเล็กน้อยตอนเบลอ ขอบจะได้ไม่โปร่ง
        style={{ filter: blur ? `blur(${blur}px)` : undefined, transform: blur ? "scale(1.06)" : undefined }}
      />
      <div
        className="absolute inset-0"
        style={{
          background: `linear-gradient(to top, rgba(8,9,20,${Math.min(1, a + 0.35)}) 0%, rgba(8,9,20,${a}) 55%, rgba(8,9,20,${a * 0.7}) 100%)`,
        }}
      />
    </div>
  );
}

/** เลือก/ลบรูป + สไลเดอร์ความมืดและความเบลอ (บันทึกอัตโนมัติ) */
export function BackgroundControls({ preview = false }: { preview?: boolean }) {
  const { settings, saveSettings, pickBackground, clearBackground } = useData();
  const url = useBackgroundUrl();
  const [dim, setDim] = useState(settings?.backgroundDim ?? 40);
  const [blur, setBlur] = useState(settings?.backgroundBlur ?? 0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const timer = useRef<number>(undefined);

  useEffect(() => {
    if (!settings) return;
    setDim(settings.backgroundDim);
    setBlur(settings.backgroundBlur);
  }, [settings?.backgroundDim, settings?.backgroundBlur]);

  function change(p: { backgroundDim?: number; backgroundBlur?: number }) {
    if (p.backgroundDim !== undefined) setDim(p.backgroundDim);
    if (p.backgroundBlur !== undefined) setBlur(p.backgroundBlur);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      const cur = useData.getState().settings;
      if (cur) saveSettings({ ...cur, ...p }).catch((e) => setError(String(e)));
    }, 300);
  }

  async function run(fn: () => Promise<unknown>) {
    setBusy(true);
    setError(undefined);
    try {
      await fn();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex flex-col gap-3">
      {preview && (
        <div className="relative h-32 overflow-hidden rounded-xl bg-white/5 ring-1 ring-white/10">
          {url ? (
            <BackgroundImage src={url} dim={dim} blur={blur} />
          ) : (
            <div className="starfield absolute inset-0" />
          )}
          <span className="absolute bottom-2 left-3 text-sm font-bold">Star.mc</span>
        </div>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <Button onClick={() => run(pickBackground)} disabled={busy}>
          {busy ? <Loader2 size={15} className="animate-spin" /> : <ImagePlus size={15} />}
          {url ? "เปลี่ยนภาพ" : "เลือกภาพ"}
        </Button>
        {url && (
          <Button variant="danger" onClick={() => run(clearBackground)} disabled={busy}>
            <ImageOff size={15} /> คืนค่าพื้นหลังเริ่มต้น
          </Button>
        )}
      </div>
      <span className="text-xs text-muted">รองรับไฟล์ PNG, APNG, JPG, WEBP และ GIF (รวมถึงภาพเคลื่อนไหว) ขนาดไม่เกิน 50 MB</span>
      {url && (
        <>
          <Slider label="ระดับความมืด" value={dim} max={90} unit="%" onChange={(v) => change({ backgroundDim: v })} />
          <Slider label="ระดับความเบลอ" value={blur} max={20} unit="px" onChange={(v) => change({ backgroundBlur: v })} />
        </>
      )}
      {error && <p className="text-xs text-red-300">{error}</p>}
    </div>
  );
}

function Slider({
  label,
  value,
  max,
  unit,
  onChange,
}: {
  label: string;
  value: number;
  max: number;
  unit: string;
  onChange: (v: number) => void;
}) {
  return (
    <label className="flex items-center gap-3 text-sm">
      <span className="w-16 shrink-0 text-muted">{label}</span>
      <input
        type="range"
        min={0}
        max={max}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="ram-slider min-w-0 flex-1"
        style={{ "--pct": `${(value / max) * 100}%` } as React.CSSProperties}
      />
      <span className="w-12 shrink-0 text-right tabular-nums text-muted">
        {value}
        {unit}
      </span>
    </label>
  );
}
