// ทำให้ launcher รู้สึกเป็นแอปจริง ไม่ใช่หน้าเว็บ (เฉพาะ build จริง — ตอน dev ยังใช้ devtools/รีโหลดได้)

/** คลิกขวาได้เฉพาะในช่องพิมพ์ หรือตอนที่มีข้อความถูกเลือกอยู่ (เพื่อคัดลอก) */
function onContextMenu(e: MouseEvent) {
  const t = e.target as HTMLElement | null;
  const editable = t?.closest("input, textarea, [contenteditable=true]");
  const hasSelection = (window.getSelection()?.toString() ?? "").length > 0;
  if (!editable && !hasSelection) e.preventDefault();
}

/** ปิดคีย์ลัดของเบราว์เซอร์: รีโหลด, พิมพ์, ค้นหาในหน้า, caret browsing, devtools */
function onKeyDown(e: KeyboardEvent) {
  const k = e.key.toLowerCase();
  const ctrl = e.ctrlKey || e.metaKey;
  const blocked =
    k === "f5" ||
    k === "f7" ||
    k === "f12" ||
    (ctrl && ["r", "p", "f", "g", "j", "u"].includes(k)) ||
    (ctrl && e.shiftKey && ["i", "c"].includes(k));
  if (blocked) e.preventDefault();
}

export function installNativeFeel() {
  if (import.meta.env.DEV) return;
  window.addEventListener("contextmenu", onContextMenu);
  window.addEventListener("keydown", onKeyDown, { capture: true });
}
