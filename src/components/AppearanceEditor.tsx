import { Check, Play, RotateCcw } from "lucide-react";
import type { Appearance } from "../lib/api";
import {
  colorPresets,
  DEFAULT_ACCENT,
  DEFAULT_ACCENT_2,
  defaultAppearance,
  defaultTexts,
  fontPresets,
  fontStack,
  validColor,
} from "../lib/appearance";
import { Button, Field, inputClass } from "./ui";

type Props = { value: Appearance; onChange: (p: Partial<Appearance>) => void };

/** ข้อความหน้าหลัก ฟอนต์ และสีปุ่ม — แสดงผลทันทีขณะแก้ */
export function AppearanceEditor({ value, onChange }: Props) {
  const isDefault = JSON.stringify({ ...defaultAppearance, ...value }) === JSON.stringify(defaultAppearance);
  return (
    <div className="flex flex-col gap-6">
      <TextsEditor value={value} onChange={onChange} />
      <hr className="border-white/10" />
      <FontEditor value={value} onChange={onChange} />
      <hr className="border-white/10" />
      <ColorEditor value={value} onChange={onChange} />
      <Button className="self-start" disabled={isDefault} onClick={() => onChange(defaultAppearance)}>
        <RotateCcw size={15} /> คืนค่ารูปลักษณ์เริ่มต้นทั้งหมด
      </Button>
    </div>
  );
}

function TextsEditor({ value, onChange }: Props) {
  const input = (key: "greeting" | "title" | "playLabel", label: string, max: number) => (
    <Field label={label}>
      <input
        value={value[key] ?? ""}
        onChange={(e) => onChange({ [key]: e.target.value || null })}
        placeholder={defaultTexts[key]}
        maxLength={max}
        className={inputClass}
      />
    </Field>
  );
  return (
    <div className="flex flex-col gap-4">
      <h3 className="text-sm font-semibold">ข้อความหน้าหลัก</h3>
      <div className="grid gap-4 sm:grid-cols-2">
        {input("greeting", "คำทักทาย", 40)}
        {input("title", "หัวข้อหลัก", 40)}
      </div>
      <Field label="คำอธิบาย">
        <textarea
          value={value.tagline ?? ""}
          onChange={(e) => onChange({ tagline: e.target.value || null })}
          placeholder={defaultTexts.tagline}
          maxLength={200}
          rows={2}
          className={`${inputClass} resize-none`}
        />
      </Field>
      <div className="grid gap-4 sm:grid-cols-2">{input("playLabel", "ข้อความบนปุ่มเล่น", 16)}</div>
      <span className="text-xs text-muted">เว้นว่างไว้เพื่อใช้ข้อความเริ่มต้น</span>
    </div>
  );
}

function FontEditor({ value, onChange }: Props) {
  const custom = value.font !== null && !fontPresets.includes(value.font);
  const scale = value.fontScale || 100;
  const chip = (font: string | null, label: string) => {
    const active = value.font === font;
    return (
      <button
        key={label}
        type="button"
        onClick={() => onChange({ font })}
        style={{ fontFamily: fontStack(font) }}
        className={`flex items-center justify-between gap-2 rounded-xl px-3 py-2 text-left text-sm ring-1 transition-colors ${
          active ? "bg-accent/20 ring-accent/60" : "bg-white/5 ring-white/10 hover:bg-white/10"
        }`}
      >
        <span className="truncate">{label}</span>
        {active && <Check size={14} className="shrink-0 text-accent-2" />}
      </button>
    );
  };
  return (
    <div className="flex flex-col gap-4">
      <h3 className="text-sm font-semibold">ฟอนต์</h3>
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
        {chip(null, "ค่าเริ่มต้น")}
        {fontPresets.slice(1).map((f) => chip(f, f))}
      </div>
      <Field label="ฟอนต์อื่นที่ติดตั้งในเครื่อง" hint="พิมพ์ชื่อฟอนต์ให้ตรงกับที่ติดตั้งใน Windows เช่น Kanit, Prompt, Sarabun">
        <input
          value={custom ? (value.font ?? "") : ""}
          onChange={(e) => onChange({ font: e.target.value || null })}
          placeholder="ชื่อฟอนต์"
          maxLength={64}
          className={`${inputClass} ${custom ? "ring-accent/60" : ""}`}
        />
      </Field>
      <label className="flex items-center gap-3 text-sm">
        <span className="shrink-0 text-muted">ขนาดตัวอักษร</span>
        <input
          type="range"
          min={80}
          max={130}
          step={5}
          value={scale}
          onChange={(e) => onChange({ fontScale: Number(e.target.value) })}
          className="ram-slider min-w-0 flex-1"
          style={{ "--pct": `${((scale - 80) / 50) * 100}%` } as React.CSSProperties}
        />
        <span className="w-12 shrink-0 text-right tabular-nums text-muted">{scale}%</span>
      </label>
      <p className="rounded-xl bg-white/5 px-4 py-3 text-sm ring-1 ring-white/10">
        ตัวอย่างข้อความ — The quick brown fox jumps over the lazy dog 0123456789
      </p>
    </div>
  );
}

function ColorEditor({ value, onChange }: Props) {
  const a1 = validColor(value.accent) ? value.accent : DEFAULT_ACCENT;
  const a2 = validColor(value.accent2) ? value.accent2 : DEFAULT_ACCENT_2;
  return (
    <div className="flex flex-col gap-4">
      <h3 className="text-sm font-semibold">สีปุ่มและไฮไลต์</h3>
      <div className="flex flex-wrap gap-2">
        {colorPresets.map(([name, c1, c2], i) => {
          const active = a1.toLowerCase() === c1 && a2.toLowerCase() === c2;
          return (
            <button
              key={name}
              type="button"
              title={name}
              aria-label={name}
              onClick={() => onChange(i === 0 ? { accent: null, accent2: null } : { accent: c1, accent2: c2 })}
              className={`flex items-center gap-2 rounded-xl px-2.5 py-1.5 text-xs ring-1 transition-colors ${
                active ? "bg-white/15 ring-white/40" : "bg-white/5 ring-white/10 hover:bg-white/10"
              }`}
            >
              <span className="size-5 rounded-full ring-1 ring-white/20" style={{ background: `linear-gradient(135deg, ${c1}, ${c2})` }} />
              {name}
            </button>
          );
        })}
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        <ColorField label="สีหลัก" value={a1} onChange={(accent) => onChange({ accent })} />
        <ColorField label="สีรอง (ไล่สี)" value={a2} onChange={(accent2) => onChange({ accent2 })} />
      </div>
      <div className="flex flex-wrap items-center gap-3 rounded-xl bg-white/5 p-3 ring-1 ring-white/10">
        <span className="text-xs text-muted">ตัวอย่าง</span>
        <span className="flex items-center gap-2 rounded-xl bg-gradient-to-r from-accent to-accent-2 px-5 py-2 text-sm font-bold text-white shadow-lg shadow-accent/40 ring-1 ring-white/20">
          <Play size={14} fill="currentColor" /> เล่น
        </span>
        <Button variant="primary" className="pointer-events-none">ปุ่มหลัก</Button>
        <span className="h-5 w-9 rounded-full bg-accent p-0.5">
          <span className="ml-auto block size-4 rounded-full bg-white" />
        </span>
        <span className="text-sm text-accent-2">ข้อความไฮไลต์</span>
      </div>
    </div>
  );
}

function ColorField({ label, value, onChange }: { label: string; value: string; onChange: (c: string) => void }) {
  return (
    <Field label={label}>
      <div className="flex items-center gap-2">
        <input
          type="color"
          value={value}
          onChange={(e) => onChange(e.target.value)}
          className="size-10 shrink-0 cursor-pointer rounded-xl border-0 bg-transparent p-0"
        />
        <input
          key={value}
          defaultValue={value}
          onBlur={(e) => validColor(e.target.value) && onChange(e.target.value.toLowerCase())}
          onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
          maxLength={7}
          spellCheck={false}
          className={`${inputClass} font-mono uppercase`}
        />
      </div>
    </Field>
  );
}
