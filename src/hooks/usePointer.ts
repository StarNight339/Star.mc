import { useEffect } from "react";
import { motionValue, useReducedMotion, useSpring, useTransform, MotionValue } from "motion/react";

/**
 * ตำแหน่งเมาส์ทั้งหน้าต่างแบบ normalized (-1..1) ใช้ร่วมกันทั้งแอป
 * เป็น motion value จึงไม่ทำให้ React re-render ทุกครั้งที่เมาส์ขยับ
 */
const px = motionValue(0);
const py = motionValue(0);
let listeners = 0;

function onMove(e: PointerEvent) {
  px.set((e.clientX / window.innerWidth) * 2 - 1);
  py.set((e.clientY / window.innerHeight) * 2 - 1);
}

function onLeave() {
  px.set(0);
  py.set(0);
}

export function useGlobalPointer() {
  useEffect(() => {
    if (listeners++ === 0) {
      window.addEventListener("pointermove", onMove, { passive: true });
      document.addEventListener("pointerleave", onLeave);
    }
    return () => {
      if (--listeners === 0) {
        window.removeEventListener("pointermove", onMove);
        document.removeEventListener("pointerleave", onLeave);
      }
    };
  }, []);
  return { x: px, y: py };
}

const parallaxSpring = { stiffness: 60, damping: 20, mass: 0.6 };

/**
 * คืนค่า x/y (px) สำหรับเลเยอร์ parallax ตามความลึก
 * depth มาก = ขยับมาก (เลเยอร์ใกล้) ; ปิดเองเมื่อผู้ใช้ตั้ง reduced motion
 */
export function useParallax(depth: number): { x: MotionValue<number>; y: MotionValue<number> } {
  const { x, y } = useGlobalPointer();
  const reduce = useReducedMotion();
  const k = reduce ? 0 : depth;
  const tx = useTransform(x, (v) => -v * k);
  const ty = useTransform(y, (v) => -v * k);
  return { x: useSpring(tx, parallaxSpring), y: useSpring(ty, parallaxSpring) };
}
