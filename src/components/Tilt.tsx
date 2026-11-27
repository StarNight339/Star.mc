import { useRef } from "react";
import {
  HTMLMotionProps,
  motion,
  useMotionTemplate,
  useMotionValue,
  useReducedMotion,
  useSpring,
  useTransform,
} from "motion/react";

export interface TiltProps extends Omit<HTMLMotionProps<"div">, "children"> {
  children?: React.ReactNode;
  /** มุมเอียงสูงสุด (องศา) ค่าเริ่มต้น 10 */
  max?: number;
  /** ขยายตอน hover ค่าเริ่มต้น 1 (ไม่ขยาย เพื่อไม่ให้ปุ่มข้างในขยับหนีเมาส์) */
  hoverScale?: number;
  /** แสดงแสงสะท้อนตามเมาส์ (glare) ค่าเริ่มต้น true */
  glare?: boolean;
  /** perspective (px) ค่าเริ่มต้น 900 */
  perspective?: number;
}

// damping สูง = เอียงนุ่ม ไม่สั่นไปมา
const tiltSpring = { stiffness: 180, damping: 30, mass: 0.6 };

/**
 * กล่องที่เอียงแบบ 3D ตามตำแหน่งเมาส์ พร้อม spring ให้ลื่น
 * ไม่ re-render ระหว่างขยับเมาส์ (ใช้ motion values ทั้งหมด)
 */
export function Tilt({
  max = 10,
  hoverScale = 1,
  glare = true,
  perspective = 900,
  children,
  className = "",
  style,
  ...rest
}: TiltProps) {
  const ref = useRef<HTMLDivElement>(null);
  // หมายเหตุ: อย่าใส่ปุ่ม/ช่องกรอกไว้ใน Tilt — ตำแหน่งคลิกจะขยับตามมุมเอียง ใช้กับการ์ดตกแต่งเท่านั้น
  const reduce = useReducedMotion();

  // ตำแหน่งเมาส์ในกล่อง 0..1
  const mx = useMotionValue(0.5);
  const my = useMotionValue(0.5);

  const rotateX = useSpring(useTransform(my, [0, 1], [max, -max]), tiltSpring);
  const rotateY = useSpring(useTransform(mx, [0, 1], [-max, max]), tiltSpring);
  const glareX = useTransform(mx, (v) => `${v * 100}%`);
  const glareY = useTransform(my, (v) => `${v * 100}%`);
  const glareBg = useMotionTemplate`radial-gradient(circle at ${glareX} ${glareY}, rgba(255,255,255,0.18), transparent 55%)`;
  const glareOpacity = useSpring(0, { stiffness: 200, damping: 25 });

  // วัดจากกรอบนอกที่ไม่ได้เอียง: ถ้าวัดจากตัวที่เอียงอยู่ ขนาดจะเปลี่ยนตามมุม → สั่นไปมา
  function handleMove(e: React.PointerEvent<HTMLDivElement>) {
    if (reduce || !ref.current) return;
    const r = ref.current.getBoundingClientRect();
    mx.set((e.clientX - r.left) / r.width);
    my.set((e.clientY - r.top) / r.height);
  }

  function handleLeave() {
    mx.set(0.5);
    my.set(0.5);
    glareOpacity.set(0);
  }

  return (
    <div
      ref={ref}
      style={{ perspective }}
      onPointerMove={handleMove}
      onPointerEnter={() => !reduce && glareOpacity.set(1)}
      onPointerLeave={handleLeave}
    >
      <motion.div
        whileHover={reduce ? undefined : { scale: hoverScale }}
        transition={{ type: "spring", stiffness: 300, damping: 20 }}
        style={{
          rotateX: reduce ? 0 : rotateX,
          rotateY: reduce ? 0 : rotateY,
          ...style,
        }}
        className={`relative ${className}`}
        {...rest}
      >
        {children}
        {glare && !reduce && (
          <motion.div
            aria-hidden
            className="pointer-events-none absolute inset-0 rounded-[inherit]"
            style={{ background: glareBg, opacity: glareOpacity }}
          />
        )}
      </motion.div>
    </div>
  );
}
