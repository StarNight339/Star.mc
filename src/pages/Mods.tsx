import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Boxes, Check, ChevronDown, Puzzle } from "lucide-react";
import { Instance, loaderNames, ModKind } from "../lib/api";
import { selectedInstance, useData } from "../store/instances";
import { useUi } from "../store/ui";
import { Button, InstanceIcon } from "../components/ui";
import { ModManager } from "../components/ModManager";
import { kinds } from "../components/modShared";
import { ModpackBrowser } from "../components/ModpackBrowser";

type Tab = ModKind | "modpack";

const tabs: { id: Tab; label: string; hint: string; icon: typeof Puzzle; tint: string }[] = [
  ...kinds.map((k) => ({
    id: k.id as Tab,
    label: k.label,
    icon: k.icon,
    hint: { mod: "เพิ่มความสามารถให้เกม", resourcepack: "เปลี่ยนหน้าตาและเสียง", shader: "แสง เงา และน้ำสวย ๆ" }[k.id],
    tint: {
      mod: "from-violet-500/30 to-fuchsia-500/10 text-violet-200",
      resourcepack: "from-emerald-500/30 to-teal-500/10 text-emerald-200",
      shader: "from-amber-500/30 to-orange-500/10 text-amber-200",
    }[k.id],
  })),
  {
    id: "modpack",
    label: "Modpacks",
    icon: Boxes,
    hint: "ชุดมอดสำเร็จรูป ติดตั้งเป็น Instance ใหม่",
    tint: "from-sky-500/30 to-cyan-500/10 text-sky-200",
  },
];

/** เลือก instance ที่จะจัดการมอด (แสดงไอคอน + เวอร์ชัน) */
function InstancePicker({ inst }: { inst: Instance }) {
  const { instances, select } = useData();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);

  return (
    <div ref={ref} className="relative">
      <button
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="listbox"
        aria-expanded={open}
        className="flex items-center gap-2.5 rounded-xl bg-white/5 py-1.5 pr-3 pl-1.5 ring-1 ring-white/10 transition-colors hover:bg-white/10"
      >
        <InstanceIcon inst={inst} size={30} />
        <span className="flex min-w-0 flex-col text-left leading-tight">
          <span className="max-w-48 truncate text-sm font-medium">{inst.name}</span>
          <span className="text-[11px] text-muted">
            {loaderNames[inst.loader]} {inst.version}
          </span>
        </span>
        <ChevronDown size={15} className={`text-muted transition-transform ${open ? "rotate-180" : ""}`} />
      </button>
      <AnimatePresence>
        {open && (
          <motion.ul
            role="listbox"
            initial={{ opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            className="glass-strong absolute top-full left-0 z-30 mt-1 max-h-80 w-72 overflow-y-auto rounded-xl p-1 shadow-xl"
          >
            {instances.map((i) => (
              <li key={i.id}>
                <button
                  role="option"
                  aria-selected={i.id === inst.id}
                  onClick={() => {
                    select(i.id);
                    setOpen(false);
                  }}
                  className={`flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left hover:bg-white/10 ${
                    i.id === inst.id ? "bg-white/10" : ""
                  }`}
                >
                  <InstanceIcon inst={i} size={28} />
                  <span className="flex min-w-0 flex-1 flex-col leading-tight">
                    <span className="truncate text-sm">{i.name}</span>
                    <span className="text-[11px] text-muted">
                      {loaderNames[i.loader]} {i.version}
                    </span>
                  </span>
                  {i.id === inst.id && <Check size={14} className="text-accent-2" />}
                </button>
              </li>
            ))}
          </motion.ul>
        )}
      </AnimatePresence>
    </div>
  );
}

export function Mods() {
  const inst = useData(selectedInstance);
  const setPage = useUi((s) => s.setPage);
  const [tab, setTab] = useState<Tab>("mod");
  const needsInstance = tab !== "modpack";

  return (
    <div className="flex flex-col gap-5 p-5 lg:p-8">
      <div className="flex flex-wrap items-end gap-3">
        <div className="mr-auto">
          <h1 className="text-2xl font-bold">คลังมอด</h1>
          <p className="text-sm text-muted">ค้นหา ติดตั้ง และจัดการเวอร์ชันของมอด, Resource packs, Shaders และ Modpacks</p>
        </div>
        {needsInstance && inst && <InstancePicker inst={inst} />}
      </div>

      {/* หมวดหมู่ */}
      <div className="grid grid-cols-2 gap-2 lg:grid-cols-4">
        {tabs.map((t) => {
          const active = t.id === tab;
          return (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              aria-pressed={active}
              className={`relative flex items-center gap-3 overflow-hidden rounded-2xl p-3 text-left ring-1 transition-all ${
                active ? "bg-white/10 ring-white/25" : "bg-white/[0.03] ring-white/10 hover:bg-white/[0.06]"
              }`}
            >
              <span className={`grid size-10 shrink-0 place-items-center rounded-xl bg-gradient-to-br ${t.tint}`}>
                <t.icon size={19} />
              </span>
              <span className="min-w-0">
                <span className="block text-sm font-semibold">{t.label}</span>
                <span className="block truncate text-[11px] text-muted">{t.hint}</span>
              </span>
              {active && (
                <motion.span
                  layoutId="mods-tab"
                  className="absolute inset-x-3 bottom-0 h-0.5 rounded-full bg-gradient-to-r from-accent to-accent-2"
                />
              )}
            </button>
          );
        })}
      </div>

      {tab === "modpack" ? (
        <ModpackBrowser />
      ) : inst ? (
        <ModManager key={`${inst.id}-${tab}`} inst={inst} kind={tab} />
      ) : (
        <div className="glass grid place-items-center gap-3 rounded-2xl p-12 text-center">
          <Puzzle size={40} className="text-muted" />
          <p className="text-muted">กรุณาสร้าง Instance ก่อนติดตั้งมอด หรือเลือกติดตั้งจากแท็บ Modpacks</p>
          <div className="flex gap-2">
            <Button onClick={() => setTab("modpack")}>
              <Boxes size={15} /> ดู Modpacks
            </Button>
            <Button variant="primary" onClick={() => setPage("instances")}>
              ไปยังหน้า Instances
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}
