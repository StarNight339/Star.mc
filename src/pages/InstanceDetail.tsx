// หน้ารายละเอียดของ instance: ภาพรวม / มอด / resource packs / shaders / ตั้งค่า
import { useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  ArrowLeft,
  Camera,
  Copy,
  FileWarning,
  FolderOpen,
  Globe,
  ImageOff,
  LayoutDashboard,
  PackageOpen,
  Play,
  RefreshCw,
  ScrollText,
  Settings2,
  Trash2,
  Upload,
} from "lucide-react";
import { api, Instance, loaderNames, ModKind } from "../lib/api";
import { useData } from "../store/instances";
import { useGame } from "../store/game";
import { useUi } from "../store/ui";
import { Button, IconButton, InstanceIcon, timeAgo } from "../components/ui";
import { kinds, ModManager } from "../components/ModManager";
import { DeleteModal, InstanceSettingsForm } from "./Instances";
import { DuplicateModal, ExportModal, UpdatesCard, WorldsPanel } from "../components/InstanceTools";

type Tab = "overview" | ModKind | "worlds" | "settings";

export function InstanceDetail({ inst, onBack }: { inst: Instance; onBack: () => void }) {
  const [tab, setTab] = useState<Tab>("overview");
  const [deleting, setDeleting] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [duplicating, setDuplicating] = useState(false);
  const { play, phase } = useGame();
  const { select, selectedId } = useData();
  const setPage = useUi((s) => s.setPage);
  const busy = phase === "installing" || phase === "running";

  const tabs: { id: Tab; label: string; icon: typeof Play }[] = [
    { id: "overview", label: "ภาพรวม", icon: LayoutDashboard },
    ...kinds.map((k) => ({ id: k.id as Tab, label: k.label, icon: k.icon })),
    { id: "worlds", label: "โลก", icon: Globe },
    { id: "settings", label: "ตั้งค่า", icon: Settings2 },
  ];

  return (
    <div className="flex flex-col gap-5 p-5 lg:p-8">
      <div className="flex items-center gap-4">
        <IconButton label="กลับ" onClick={onBack}>
          <ArrowLeft size={18} />
        </IconButton>
        <IconPicker inst={inst} />
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-2xl font-bold">{inst.name}</h1>
          <div className="text-sm text-muted">
            {loaderNames[inst.loader] ?? inst.loader} {inst.version}
            {inst.loaderVersion && <span className="opacity-60"> · {inst.loaderVersion}</span>}
            <span className="opacity-60"> · {timeAgo(inst.lastPlayed)}</span>
          </div>
        </div>
        <IconButton label="เปิดโฟลเดอร์" onClick={() => api.openInstanceFolder(inst.id)}>
          <FolderOpen size={17} />
        </IconButton>
        <IconButton label="ส่งออกเป็น Modpack (.mrpack)" onClick={() => setExporting(true)}>
          <Upload size={17} />
        </IconButton>
        <IconButton label="ทำสำเนา Instance" onClick={() => setDuplicating(true)}>
          <Copy size={17} />
        </IconButton>
        <IconButton label="ลบ Instance" danger onClick={() => setDeleting(true)}>
          <Trash2 size={17} />
        </IconButton>
        <Button
          variant="primary"
          disabled={busy}
          onClick={() => {
            select(inst.id);
            play(inst.id);
            setPage("home");
          }}
        >
          <Play size={15} fill="currentColor" /> เล่น
        </Button>
      </div>

      <div className="flex max-w-full gap-1 self-start overflow-x-auto rounded-xl bg-white/5 p-1 ring-1 ring-white/10">
        {tabs.map((t) => (
          <button
            key={t.id}
            onClick={() => setTab(t.id)}
            className={`relative flex shrink-0 items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm transition-colors ${
              tab === t.id ? "font-medium text-white" : "text-muted hover:text-text"
            }`}
          >
            {tab === t.id && (
              <motion.span
                layoutId="instance-tab"
                transition={{ type: "spring", stiffness: 500, damping: 34 }}
                className="absolute inset-0 rounded-lg bg-white/15"
              />
            )}
            <span className="relative flex items-center gap-1.5">
              <t.icon size={14} /> {t.label}
            </span>
          </button>
        ))}
      </div>

      {tab === "overview" && <Overview inst={inst} active={selectedId === inst.id} onTab={setTab} />}
      {(tab === "mod" || tab === "resourcepack" || tab === "shader") && (
        <ModManager key={tab} inst={inst} kind={tab} />
      )}
      {tab === "worlds" && <WorldsPanel inst={inst} />}
      {tab === "settings" && (
        <div className="glass max-w-2xl rounded-2xl p-5">
          <InstanceSettingsForm instance={inst} />
        </div>
      )}

      <ExportModal inst={inst} open={exporting} onClose={() => setExporting(false)} />
      <DuplicateModal inst={inst} open={duplicating} onClose={() => setDuplicating(false)} />
      <DeleteModal
        instance={deleting ? inst : null}
        onClose={() => {
          setDeleting(false);
          // ลบสำเร็จ → instance หายจาก list แล้วกลับหน้ารวมเอง; ล้างค่าไว้ด้วย
          if (!useData.getState().instances.some((i) => i.id === inst.id)) onBack();
        }}
      />
    </div>
  );
}

/** ไอคอนใหญ่: คลิกเพื่อเปลี่ยนรูป มีปุ่มลบรูปเล็ก ๆ */
function IconPicker({ inst }: { inst: Instance }) {
  const { pickInstanceIcon, clearInstanceIcon } = useData();
  const [error, setError] = useState<string>();
  const [hover, setHover] = useState(false);

  async function run(fn: () => Promise<unknown>) {
    try {
      await fn();
      setError(undefined);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="relative" onMouseEnter={() => setHover(true)} onMouseLeave={() => setHover(false)}>
      <button
        onClick={() => run(() => pickInstanceIcon(inst.id))}
        title="เปลี่ยนไอคอน (PNG, APNG, JPG, WEBP, GIF)"
        className="relative block rounded-2xl"
      >
        <InstanceIcon inst={inst} size={64} />
        <AnimatePresence>
          {hover && (
            <motion.span
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              className="absolute inset-0 grid place-items-center rounded-[17px] bg-black/50"
            >
              <Camera size={20} />
            </motion.span>
          )}
        </AnimatePresence>
      </button>
      {inst.icon && hover && (
        <button
          onClick={() => run(() => clearInstanceIcon(inst.id))}
          title="ลบไอคอน"
          aria-label="ลบไอคอน"
          className="absolute -right-1.5 -top-1.5 grid size-6 place-items-center rounded-full bg-surface text-muted ring-1 ring-white/15 hover:bg-red-500/40 hover:text-white"
        >
          <ImageOff size={12} />
        </button>
      )}
      {error && (
        <p className="absolute left-0 top-full z-10 mt-1 w-64 rounded-lg bg-red-500/20 px-2 py-1 text-xs text-red-200">
          {error}
        </p>
      )}
    </div>
  );
}

function Overview({ inst, active, onTab }: { inst: Instance; active: boolean; onTab: (t: Tab) => void }) {
  const folders: { sub: string; label: string; icon: typeof Globe }[] = [
    { sub: "saves", label: "โลกที่บันทึกไว้", icon: Globe },
    { sub: "screenshots", label: "ภาพหน้าจอ", icon: Camera },
    { sub: "logs", label: "Logs", icon: ScrollText },
    { sub: "crash-reports", label: "Crash reports", icon: FileWarning },
  ];
  const fmt = (secs: number) => new Date(secs * 1000).toLocaleString("th-TH", { dateStyle: "medium", timeStyle: "short" });

  return (
    <div className="grid gap-4 md:grid-cols-2">
      <section className="glass flex flex-col gap-3 rounded-2xl p-5">
        <h2 className="text-xs font-semibold uppercase tracking-[0.15em] text-accent-2">ข้อมูล</h2>
        <Row label="Minecraft" value={inst.version} />
        <Row label="Mod loader" value={`${loaderNames[inst.loader] ?? inst.loader}${inst.loaderVersion ? ` ${inst.loaderVersion}` : ""}`} />
        <Row label="สร้างเมื่อ" value={inst.created ? fmt(inst.created) : "-"} />
        <Row label="เล่นล่าสุด" value={inst.lastPlayed ? fmt(inst.lastPlayed) : "ยังไม่เคยเล่น"} />
        <Row label="RAM" value={inst.ramMb ? `${(inst.ramMb / 1024).toFixed(1)} GB` : "ตามการตั้งค่าหลัก"} />
        {active && <span className="text-xs text-accent-2">Instance นี้ถูกเลือกไว้ในหน้าหลัก</span>}
      </section>

      <section className="glass flex flex-col gap-3 rounded-2xl p-5">
        <h2 className="text-xs font-semibold uppercase tracking-[0.15em] text-accent-2">Modpack</h2>
        {inst.pack ? (
          <>
            <div className="flex items-center gap-2 text-sm">
              <PackageOpen size={16} className="text-accent-2" />
              <span className="font-medium">{inst.pack.name}</span>
              <span className="text-muted">{inst.pack.versionId}</span>
            </div>
            <span className="flex items-center gap-1.5 text-xs text-muted">
              {inst.pack.url ? (
                <>
                  <RefreshCw size={12} /> อัปเดตอัตโนมัติก่อนเล่น
                </>
              ) : (
                "ไม่มีการอัปเดตอัตโนมัติ"
              )}
            </span>
            <Button className="self-start py-1.5" onClick={() => onTab("settings")}>
              <Settings2 size={14} /> จัดการ Modpack
            </Button>
          </>
        ) : (
          <p className="text-sm text-muted">Instance นี้ไม่ได้สร้างจาก Modpack — สามารถติดตั้งมอดได้ที่แท็บมอด</p>
        )}
        <div className="mt-auto flex flex-wrap gap-2 pt-2">
          {kinds.map((k) => (
            <Button key={k.id} className="py-1.5 text-xs" onClick={() => onTab(k.id)}>
              <k.icon size={13} /> {k.label}
            </Button>
          ))}
        </div>
      </section>

      <UpdatesCard inst={inst} />

      <section className="glass flex flex-col gap-3 rounded-2xl p-5 md:col-span-2">
        <h2 className="text-xs font-semibold uppercase tracking-[0.15em] text-accent-2">โฟลเดอร์</h2>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
          {folders.map((f) => (
            <Button key={f.sub} className="justify-start" onClick={() => api.openInstanceFolder(inst.id, f.sub)}>
              <f.icon size={15} /> {f.label}
            </Button>
          ))}
        </div>
      </section>
    </div>
  );
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-center justify-between gap-4 text-sm">
      <span className="text-muted">{label}</span>
      <span className="truncate text-right">{value}</span>
    </div>
  );
}
