// ชิ้นส่วนที่ใช้ร่วมกันระหว่างหน้ามอด, รายละเอียดโปรเจกต์ และ modpack
import { useState } from "react";
import { Image, Puzzle, Sparkles } from "lucide-react";
import { ModKind, Side } from "../lib/api";
import { inputClass } from "./ui";

export const kinds: { id: ModKind; label: string; icon: typeof Puzzle; folder: string }[] = [
  { id: "mod", label: "มอด", icon: Puzzle, folder: "mods" },
  { id: "resourcepack", label: "Resource packs", icon: Image, folder: "resourcepacks" },
  { id: "shader", label: "Shaders", icon: Sparkles, folder: "shaderpacks" },
];

export const sorts = [
  { id: "relevance", label: "เกี่ยวข้องที่สุด" },
  { id: "downloads", label: "ยอดดาวน์โหลดสูงสุด" },
  { id: "updated", label: "อัปเดตล่าสุด" },
  { id: "newest", label: "ใหม่ล่าสุด" },
];

export function compact(n: number) {
  return Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 }).format(n);
}

/** inputClass แต่ไม่บังคับเต็มความกว้าง — ใช้กับ select ที่ต้องกำหนดขนาดเอง */
export const selectClass = inputClass.replace("w-full ", "") + " cursor-pointer";

const used = (s: Side | null) => s === "required" || s === "optional";

/** ป้าย Client / Server: บอกว่ามอดต้องลงฝั่งไหน (ทึบ = จำเป็น, เส้นประ = ไม่บังคับ) */
export function SideTags({ client, server }: { client: Side | null; server: Side | null }) {
  const c = used(client);
  const s = used(server);
  if (!c && !s) return null;
  const hint =
    c && !s
      ? "ติดตั้งเฉพาะฝั่งผู้เล่น — ไม่จำเป็นต้องติดตั้งบนเซิร์ฟเวอร์"
      : s && !c
        ? "ติดตั้งเฉพาะบนเซิร์ฟเวอร์ — ผู้เล่นไม่จำเป็นต้องติดตั้ง"
        : client === "required" && server === "required"
          ? "จำเป็นต้องติดตั้งทั้งฝั่งผู้เล่นและเซิร์ฟเวอร์"
          : client === "required"
            ? "จำเป็นต้องติดตั้งฝั่งผู้เล่น — ติดตั้งบนเซิร์ฟเวอร์ได้ตามต้องการ"
            : server === "required"
              ? "จำเป็นต้องติดตั้งบนเซิร์ฟเวอร์ — ติดตั้งฝั่งผู้เล่นได้ตามต้องการ"
              : "ติดตั้งฝั่งใดก็ได้ (ไม่บังคับทั้งสองฝั่ง)";
  const tag = (label: string, side: Side | null, color: string) => (
    <span
      className={`rounded-md px-1.5 py-px text-[10px] font-medium ${color} ${
        side === "required" ? "ring-1 ring-current/30" : "border border-dashed border-current/40 opacity-75"
      }`}
    >
      {label}
    </span>
  );
  return (
    <span className="flex shrink-0 items-center gap-1" title={hint}>
      {c && tag("Client", client, "bg-sky-400/10 text-sky-300")}
      {s && tag("Server", server, "bg-amber-400/10 text-amber-300")}
    </span>
  );
}

export function ModIcon({ url, size = 40, className = "" }: { url: string | null; size?: number; className?: string }) {
  const [broken, setBroken] = useState(false);
  return url && !broken ? (
    <img
      src={url}
      alt=""
      loading="lazy"
      onError={() => setBroken(true)}
      style={{ width: size, height: size }}
      className={`shrink-0 rounded-lg bg-white/5 object-cover ${className}`}
    />
  ) : (
    <div style={{ width: size, height: size }} className={`grid shrink-0 place-items-center rounded-lg bg-white/5 text-muted ${className}`}>
      <Puzzle size={size * 0.45} />
    </div>
  );
}

/** แท็บแบบเม็ดยา ใช้ซ้ำหลายที่ */
export function Pills<T extends string>({
  value,
  onChange,
  items,
}: {
  value: T;
  onChange: (v: T) => void;
  items: { id: T; label: React.ReactNode }[];
}) {
  return (
    <div className="flex gap-1 rounded-xl bg-white/5 p-1 ring-1 ring-white/10">
      {items.map((it) => (
        <button
          key={it.id}
          onClick={() => onChange(it.id)}
          className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm transition-colors ${
            value === it.id ? "bg-white/15 font-medium" : "text-muted hover:bg-white/5"
          }`}
        >
          {it.label}
        </button>
      ))}
    </div>
  );
}

