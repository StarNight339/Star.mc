import type { Appearance } from "./api";

export const defaultAppearance: Appearance = {
  font: null,
  fontScale: 100,
  accent: null,
  accent2: null,
  greeting: null,
  title: null,
  tagline: null,
  playLabel: null,
};

export const defaultTexts = {
  greeting: "ยินดีต้อนรับ",
  title: "Star.mc",
  tagline:
    "เปิด Minecraft ได้อย่างรวดเร็วและราบรื่น พร้อมรองรับมอดอย่างครบครัน เพียงเลือก Instance แล้วเริ่มการผจญภัยได้ทันที",
  playLabel: "เล่น",
};

export const DEFAULT_ACCENT = "#8b5cf6";
export const DEFAULT_ACCENT_2 = "#22d3ee";

/** คู่สีสำเร็จรูป [ชื่อ, สีหลัก, สีรอง] */
export const colorPresets: [string, string, string][] = [
  ["ม่วงฟ้า", DEFAULT_ACCENT, DEFAULT_ACCENT_2],
  ["มรกต", "#10b981", "#a3e635"],
  ["กุหลาบ", "#f43f5e", "#fb923c"],
  ["ท้องฟ้า", "#3b82f6", "#22d3ee"],
  ["อำพัน", "#f59e0b", "#ef4444"],
  ["ซากุระ", "#ec4899", "#a78bfa"],
  ["หิมะ", "#64748b", "#e2e8f0"],
];

/** ฟอนต์ที่มากับ Windows (ตัวอักษรไทยที่ฟอนต์ไม่รองรับจะใช้ Leelawadee UI แทน) */
export const fontPresets = [
  "Segoe UI Variable",
  "Leelawadee UI",
  "Tahoma",
  "Bahnschrift",
  "Segoe UI",
  "Calibri",
  "Trebuchet MS",
  "Georgia",
  "Cascadia Code",
  "Consolas",
  "Comic Sans MS",
];

const FALLBACK_FONTS = `"Segoe UI Variable", "Segoe UI", "Leelawadee UI", system-ui, sans-serif`;
const HEX = /^#[0-9a-f]{6}$/i;

export const fontStack = (font: string | null) =>
  font ? `"${font.replace(/["\\;{}]/g, "")}", ${FALLBACK_FONTS}` : FALLBACK_FONTS;

export const validColor = (c: string | null | undefined): c is string => !!c && HEX.test(c);

/** ใส่ค่ารูปลักษณ์ลงตัวแปร CSS ของทั้งแอป (Tailwind อ่านสีจาก --color-accent*) */
export function applyAppearance(a: Appearance | undefined) {
  const root = document.documentElement.style;
  const v = a ?? defaultAppearance;
  root.setProperty("--font-sans", fontStack(v.font));
  root.setProperty("--ui-scale", String((v.fontScale || 100) / 100));
  root.setProperty("--color-accent", validColor(v.accent) ? v.accent : DEFAULT_ACCENT);
  root.setProperty("--color-accent-2", validColor(v.accent2) ? v.accent2 : DEFAULT_ACCENT_2);
}

/** ข้อความหน้าหลัก: ค่าที่ผู้ใช้ตั้ง หรือค่าเริ่มต้น */
export function homeTexts(a: Appearance | undefined) {
  return {
    greeting: a?.greeting || defaultTexts.greeting,
    title: a?.title || defaultTexts.title,
    tagline: a?.tagline || defaultTexts.tagline,
    playLabel: a?.playLabel || defaultTexts.playLabel,
  };
}
