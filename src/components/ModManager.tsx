// จัดการมอด / resource pack / shader ของ instance หนึ่งชุด — ใช้ทั้งหน้า Mods และหน้ารายละเอียด instance
import { useCallback, useEffect, useMemo, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  ArrowUpCircle,
  Check,
  ClipboardCopy,
  Download,
  FolderOpen,
  Image,
  Loader2,
  PackageOpen,
  Puzzle,
  RefreshCw,
  Search,
  Sparkles,
  Trash2,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  api,
  events,
  Instance,
  InstalledMod,
  matchSide,
  ModHit,
  ModKind,
  ProgressEvent,
  Side,
  SideFilter,
  sideFilters,
} from "../lib/api";
import { progressText, useGame } from "../store/game";
import { Button, IconButton, inputClass } from "./ui";

export const kinds: { id: ModKind; label: string; icon: typeof Puzzle; folder: string }[] = [
  { id: "mod", label: "มอด", icon: Puzzle, folder: "mods" },
  { id: "resourcepack", label: "Resource packs", icon: Image, folder: "resourcepacks" },
  { id: "shader", label: "Shaders", icon: Sparkles, folder: "shaderpacks" },
];

const sorts = [
  { id: "relevance", label: "เกี่ยวข้องที่สุด" },
  { id: "downloads", label: "ยอดดาวน์โหลดสูงสุด" },
  { id: "updated", label: "อัปเดตล่าสุด" },
  { id: "newest", label: "ใหม่ล่าสุด" },
];

function compact(n: number) {
  return Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 }).format(n);
}

/** inputClass แต่ไม่บังคับเต็มความกว้าง — ใช้กับ select ที่ต้องกำหนดขนาดเอง */
export const selectClass = inputClass.replace("w-full ", "") + " cursor-pointer";

const used = (s: Side | null) => s === "required" || s === "optional";

/** ป้าย Client / Server: บอกว่ามอดต้องลงฝั่งไหน (ทึบ = จำเป็น, เส้นประ = ไม่บังคับ) */
function SideTags({ client, server }: { client: Side | null; server: Side | null }) {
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

function ModIcon({ url, size = 40 }: { url: string | null; size?: number }) {
  const [broken, setBroken] = useState(false);
  return url && !broken ? (
    <img
      src={url}
      alt=""
      loading="lazy"
      onError={() => setBroken(true)}
      style={{ width: size, height: size }}
      className="shrink-0 rounded-lg bg-white/5 object-cover"
    />
  ) : (
    <div style={{ width: size, height: size }} className="grid shrink-0 place-items-center rounded-lg bg-white/5 text-muted">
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

export function ModManager({ inst, kind }: { inst: Instance; kind: ModKind }) {
  const phase = useGame((s) => s.phase);
  const [view, setView] = useState<"installed" | "browse">("installed");
  const [installed, setInstalled] = useState<InstalledMod[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string>();
  /** ไฟล์/โปรเจกต์ที่กำลังทำงานอยู่ */
  const [busy, setBusy] = useState<Set<string>>(new Set());
  const [progress, setProgress] = useState<ProgressEvent>();

  const gameRunning = phase === "running";
  const vanillaMods = inst.loader === "vanilla" && kind === "mod";

  const refresh = useCallback(async () => {
    if (vanillaMods) return setInstalled([]);
    setLoading(true);
    try {
      setInstalled(await api.listMods(inst.id, kind));
      setError(undefined);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }, [inst.id, inst.version, inst.loader, kind, vanillaMods]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  useEffect(() => {
    const off = events.onProgress((p) => p.stage === "mods" && setProgress(p));
    return () => void off.then((f) => f());
  }, []);

  async function run(key: string, fn: () => Promise<unknown>) {
    setBusy((b) => new Set(b).add(key));
    setError(undefined);
    try {
      await fn();
      await refresh();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy((b) => {
        const n = new Set(b);
        n.delete(key);
        return n;
      });
      setProgress(undefined);
    }
  }

  if (vanillaMods) {
    return (
      <div className="glass grid place-items-center gap-3 rounded-2xl p-10 text-center">
        <Puzzle size={36} className="text-muted" />
        <p className="max-w-md text-muted">
          <b className="text-white">{inst.name}</b> เป็น Vanilla — กรุณาเปลี่ยน Mod loader เป็น Fabric, Quilt, Forge หรือ
          NeoForge ในการตั้งค่า Instance ก่อนติดตั้งมอด (Resource packs และ Shaders สามารถใช้งานได้ทันที)
        </p>
      </div>
    );
  }

  const installedIds = new Set(installed.map((m) => m.projectId).filter(Boolean) as string[]);
  const updatable = installed.filter((m) => m.update && !m.managed);

  return (
    <div className="flex flex-col gap-4">
      {gameRunning && (
        <p className="rounded-xl bg-amber-500/10 px-4 py-2 text-sm text-amber-200 ring-1 ring-amber-400/20">
          เกมกำลังทำงานอยู่ — กรุณาปิดเกมก่อนติดตั้งหรือลบรายการ
        </p>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <Pills
          value={view}
          onChange={setView}
          items={[
            {
              id: "installed",
              label: (
                <>
                  <PackageOpen size={14} /> ติดตั้งแล้ว ({installed.length})
                </>
              ),
            },
            {
              id: "browse",
              label: (
                <>
                  <Search size={14} /> ค้นหาบน Modrinth
                </>
              ),
            },
          ]}
        />
        {view === "installed" && (
          <>
            {updatable.length > 0 && (
              <Button
                className="py-1.5"
                disabled={gameRunning || busy.size > 0}
                onClick={() =>
                  run("update-all", async () => {
                    for (const m of updatable) await api.updateMod(inst.id, kind, m.file);
                  })
                }
              >
                <ArrowUpCircle size={14} /> อัปเดตทั้งหมด ({updatable.length})
              </Button>
            )}
            <div className="ml-auto flex">
              <IconButton label="รีเฟรช" onClick={refresh}>
                <RefreshCw size={15} className={loading ? "animate-spin" : ""} />
              </IconButton>
              <IconButton
                label="เปิดโฟลเดอร์"
                onClick={() => api.openInstanceFolder(inst.id, kinds.find((k) => k.id === kind)!.folder)}
              >
                <FolderOpen size={15} />
              </IconButton>
            </div>
          </>
        )}
      </div>

      {error && <p className="text-sm text-red-300">{error}</p>}
      {busy.size > 0 && progress && <p className="text-sm text-accent-2">{progressText(progress)}</p>}

      {view === "installed" ? (
        <InstalledList
          items={installed}
          loading={loading}
          busy={busy}
          locked={gameRunning}
          showSides={kind === "mod"}
          onBrowse={() => setView("browse")}
          onToggle={(m) => run(m.file, () => api.setModEnabled(inst.id, kind, m.file, !m.enabled))}
          onUpdate={(m) => run(m.file, () => api.updateMod(inst.id, kind, m.file))}
          onRemove={(m) => run(m.file, () => api.removeMod(inst.id, kind, m.file))}
        />
      ) : (
        <Browse
          key={`${inst.id}-${kind}`}
          instanceId={inst.id}
          kind={kind}
          installedIds={installedIds}
          busy={busy}
          locked={gameRunning}
          onInstall={(h) => run(h.projectId, () => api.installMod(inst.id, kind, h.projectId))}
        />
      )}
    </div>
  );
}

/** ตัวกรองรายการที่ติดตั้ง: ฝั่ง Modrinth + "ไม่ทราบ" (ไฟล์ที่ไม่ได้มาจาก Modrinth) */
type InstalledFilter = SideFilter | "unknown";

function InstalledList({
  items,
  loading,
  busy,
  locked,
  showSides,
  onBrowse,
  onToggle,
  onUpdate,
  onRemove,
}: {
  items: InstalledMod[];
  loading: boolean;
  busy: Set<string>;
  locked: boolean;
  showSides: boolean;
  onBrowse: () => void;
  onToggle: (m: InstalledMod) => void;
  onUpdate: (m: InstalledMod) => void;
  onRemove: (m: InstalledMod) => void;
}) {
  const [confirm, setConfirm] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [side, setSide] = useState<InstalledFilter>("all");
  const [copied, setCopied] = useState(false);

  const known = (m: InstalledMod) => m.clientSide !== null || m.serverSide !== null;
  const matches = (f: InstalledFilter, m: InstalledMod) =>
    f === "unknown" ? !known(m) : f === "all" || (known(m) && matchSide(f, m.clientSide, m.serverSide));

  const filters = useMemo(() => {
    if (!showSides) return [];
    const all: { id: InstalledFilter; label: string }[] = [...sideFilters, { id: "unknown", label: "ไม่ระบุ" }];
    return all
      .map((f) => ({ ...f, count: items.filter((m) => matches(f.id, m)).length }))
      .filter((f) => f.id === "all" || f.count > 0 || f.id === side);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [items, showSides, side]);

  const q = query.trim().toLowerCase();
  const shown = items.filter(
    (m) =>
      (!showSides || matches(side, m)) &&
      (!q || (m.title ?? "").toLowerCase().includes(q) || m.file.toLowerCase().includes(q)),
  );

  /** มอดที่ต้อง/ลงที่เซิร์ฟเวอร์ได้ — คัดลอกชื่อไปเตรียมลงเซิร์ฟเวอร์ */
  const serverMods = items.filter((m) => m.enabled && (m.serverSide === "required" || m.serverSide === "optional"));
  async function copyServerList() {
    const text = serverMods
      .map((m) => `${m.title ?? m.file}${m.serverSide === "optional" ? " (ไม่บังคับ)" : ""} — ${m.file}`)
      .join("\n");
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      /* clipboard ใช้ไม่ได้ */
    }
  }

  if (items.length === 0) {
    return (
      <div className="glass grid place-items-center gap-3 rounded-2xl p-10 text-center">
        {loading ? (
          <Loader2 className="animate-spin text-muted" />
        ) : (
          <>
            <p className="text-muted">ยังไม่มีรายการที่ติดตั้ง</p>
            <Button variant="primary" onClick={onBrowse}>
              <Search size={15} /> ค้นหาบน Modrinth
            </Button>
          </>
        )}
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <label className="flex min-w-48 flex-1 items-center gap-2 rounded-xl bg-white/5 px-3 py-1.5 ring-1 ring-white/10 focus-within:ring-accent/60">
          <Search size={14} className="shrink-0 text-muted" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="ค้นหาในรายการที่ติดตั้ง"
            className="min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted"
          />
        </label>
        {showSides && serverMods.length > 0 && (
          <Button className="py-1.5 text-xs" onClick={copyServerList} title="คัดลอกรายชื่อมอดที่จำเป็นหรือสามารถติดตั้งบนเซิร์ฟเวอร์">
            {copied ? <Check size={14} /> : <ClipboardCopy size={14} />}
            {copied ? "คัดลอกแล้ว" : `รายชื่อมอดฝั่งเซิร์ฟเวอร์ (${serverMods.length})`}
          </Button>
        )}
      </div>
      {filters.length > 1 && (
        <div className="flex flex-wrap gap-1.5">
          {filters.map((f) => (
            <button
              key={f.id}
              onClick={() => setSide(f.id)}
              className={`rounded-full px-3 py-1 text-xs ring-1 transition-colors ${
                side === f.id ? "bg-accent/25 text-white ring-accent/50" : "text-muted ring-white/10 hover:bg-white/5"
              }`}
            >
              {f.label} <span className="opacity-60">{f.count}</span>
            </button>
          ))}
        </div>
      )}

      {shown.length === 0 ? (
        <p className="py-8 text-center text-sm text-muted">ไม่พบรายการที่ตรงกับตัวกรอง</p>
      ) : (
        <div className="glass divide-y divide-white/5 rounded-2xl">
          {shown.map((m) => {
            const working = busy.has(m.file);
            const disabled = locked || working || m.managed;
            return (
              <div key={m.file} className={`flex items-center gap-3 px-4 py-2.5 ${m.enabled ? "" : "opacity-55"}`}>
                <ModIcon url={m.iconUrl} size={36} />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="truncate text-sm font-medium">{m.title ?? m.file.replace(/\.disabled$/, "")}</span>
                    {m.managed && (
                      <span className="shrink-0 rounded-full bg-accent-2/15 px-2 py-0.5 text-[10px] text-accent-2">
                        modpack
                      </span>
                    )}
                    {showSides && <SideTags client={m.clientSide} server={m.serverSide} />}
                  </div>
                  <div className="truncate text-xs text-muted" title={m.file}>
                    {m.version ?? m.file}
                  </div>
                </div>
                {m.update && !m.managed && (
                  <Button
                    className="px-2.5 py-1 text-xs"
                    disabled={disabled}
                    onClick={() => onUpdate(m)}
                    title={`อัปเดตเป็น ${m.update}`}
                  >
                    <ArrowUpCircle size={13} /> {m.update}
                  </Button>
                )}
                {working && <Loader2 size={16} className="animate-spin text-muted" />}
                <button
                  role="switch"
                  aria-checked={m.enabled}
                  aria-label={m.enabled ? "ปิด" : "เปิด"}
                  title={m.managed ? "จัดการโดย Modpack" : m.enabled ? "ปิดใช้งาน" : "เปิดใช้งาน"}
                  disabled={disabled}
                  onClick={() => onToggle(m)}
                  className={`relative h-5 w-9 shrink-0 rounded-full transition-colors disabled:cursor-not-allowed disabled:opacity-50 ${
                    m.enabled ? "bg-accent" : "bg-white/15"
                  }`}
                >
                  <span
                    className={`absolute top-0.5 size-4 rounded-full bg-white transition-all ${m.enabled ? "left-[18px]" : "left-0.5"}`}
                  />
                </button>
                {confirm === m.file ? (
                  <Button
                    variant="danger"
                    className="px-2.5 py-1 text-xs"
                    onClick={() => {
                      setConfirm(null);
                      onRemove(m);
                    }}
                  >
                    ยืนยันการลบ
                  </Button>
                ) : (
                  <button
                    aria-label="ลบ"
                    title={m.managed ? "จัดการโดย Modpack" : "ลบ"}
                    disabled={disabled}
                    onClick={() => setConfirm(m.file)}
                    onBlur={() => setTimeout(() => setConfirm((c) => (c === m.file ? null : c)), 150)}
                    className="grid size-8 place-items-center rounded-lg text-muted hover:bg-red-500/25 hover:text-white disabled:cursor-not-allowed disabled:opacity-40"
                  >
                    <Trash2 size={15} />
                  </button>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

function Browse({
  instanceId,
  kind,
  installedIds,
  busy,
  locked,
  onInstall,
}: {
  instanceId: string;
  kind: ModKind;
  installedIds: Set<string>;
  busy: Set<string>;
  locked: boolean;
  onInstall: (h: ModHit) => void;
}) {
  const [query, setQuery] = useState("");
  const [debounced, setDebounced] = useState("");
  const [sort, setSort] = useState("relevance");
  const [side, setSide] = useState<SideFilter>("all");
  const [hits, setHits] = useState<ModHit[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string>();
  const sideParam: SideFilter = kind === "mod" ? side : "all";

  useEffect(() => {
    const t = setTimeout(() => setDebounced(query), 350);
    return () => clearTimeout(t);
  }, [query]);

  // ค้นหาใหม่เมื่อคำค้น/การเรียง/ฝั่งเปลี่ยน (ทิ้งผลเก่าที่มาช้า)
  useEffect(() => {
    let alive = true;
    setLoading(true);
    api
      .searchMods(instanceId, kind, debounced, sort, sideParam, 0)
      .then((r) => {
        if (!alive) return;
        setHits(r.hits);
        setTotal(r.total);
        setError(undefined);
      })
      .catch((e) => alive && setError(String(e)))
      .finally(() => alive && setLoading(false));
    return () => {
      alive = false;
    };
  }, [instanceId, kind, debounced, sort, sideParam]);

  async function more() {
    setLoading(true);
    try {
      const r = await api.searchMods(instanceId, kind, debounced, sort, sideParam, hits.length);
      setHits((h) => [...h, ...r.hits.filter((x) => !h.some((y) => y.projectId === x.projectId))]);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  const placeholder = useMemo(
    () => ({ mod: "เช่น Sodium, JourneyMap", resourcepack: "เช่น Faithful", shader: "เช่น Complementary" })[kind],
    [kind],
  );

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap gap-2">
        <label className="flex min-w-48 flex-1 items-center gap-2 rounded-xl bg-white/5 px-3 py-2 ring-1 ring-white/10 focus-within:ring-accent/60">
          <Search size={15} className="shrink-0 text-muted" />
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={`ค้นหา ${placeholder}`}
            className="min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted"
          />
          {/* จองที่ไว้ตลอด ช่องค้นหาจะได้ไม่ขยับตอนโหลด */}
          <Loader2 size={15} className={`shrink-0 animate-spin text-muted ${loading ? "" : "invisible"}`} />
        </label>
        {kind === "mod" && (
          <select
            value={side}
            onChange={(e) => setSide(e.target.value as SideFilter)}
            className={`${selectClass} w-36 shrink-0 lg:w-44`}
            aria-label="ฝั่ง Client/Server"
            title="กรองตามฝั่งที่ต้องติดตั้งมอด"
          >
            {sideFilters.map((s) => (
              <option key={s.id} value={s.id} className="bg-[#14172a]">
                {s.label}
              </option>
            ))}
          </select>
        )}
        <select
          value={sort}
          onChange={(e) => setSort(e.target.value)}
          className={`${selectClass} w-36 shrink-0 lg:w-44`}
          aria-label="เรียงตาม"
        >
          {sorts.map((s) => (
            <option key={s.id} value={s.id} className="bg-[#14172a]">
              {s.label}
            </option>
          ))}
        </select>
      </div>
      {kind === "shader" && (
        <p className="text-xs text-muted">การใช้งาน Shaders จำเป็นต้องติดตั้งมอด Iris (Fabric/Quilt) หรือ OptiFine</p>
      )}
      {error && <p className="text-sm text-red-300">{error}</p>}

      {!loading && hits.length === 0 && !error ? (
        <p className="py-10 text-center text-muted">ไม่พบผลลัพธ์ที่รองรับเวอร์ชันนี้</p>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3">
          <AnimatePresence initial={false}>
            {hits.map((h) => {
              const have = installedIds.has(h.projectId);
              const working = busy.has(h.projectId);
              return (
                <motion.div
                  key={h.projectId}
                  layout
                  initial={{ opacity: 0, y: 8 }}
                  animate={{ opacity: 1, y: 0 }}
                  className="glass flex gap-3 rounded-2xl p-3"
                >
                  <ModIcon url={h.iconUrl} size={48} />
                  <div className="flex min-w-0 flex-1 flex-col">
                    <div className="flex items-baseline gap-2">
                      <button
                        onClick={() => openUrl(`https://modrinth.com/project/${h.slug}`)}
                        title="เปิดหน้าโปรเจกต์บน Modrinth"
                        className="truncate text-left font-semibold hover:underline"
                      >
                        {h.title}
                      </button>
                      <span className="shrink-0 text-[11px] text-muted">โดย {h.author}</span>
                    </div>
                    <p className="mt-0.5 line-clamp-2 text-xs text-muted">{h.description}</p>
                    <div className="mt-auto flex items-center justify-between pt-2">
                      <span className="flex items-center gap-2 text-[11px] text-muted">
                        <span className="flex items-center gap-1">
                          <Download size={11} /> {compact(h.downloads)}
                        </span>
                        {kind === "mod" && <SideTags client={h.clientSide} server={h.serverSide} />}
                      </span>
                      {have ? (
                        <span className="flex items-center gap-1 text-xs text-emerald-300">
                          <Check size={13} /> ติดตั้งแล้ว
                        </span>
                      ) : (
                        <Button
                          variant="primary"
                          className="px-3 py-1 text-xs"
                          disabled={locked || working}
                          onClick={() => onInstall(h)}
                        >
                          {working ? <Loader2 size={13} className="animate-spin" /> : <Download size={13} />}
                          {working ? "กำลังติดตั้ง..." : "ติดตั้ง"}
                        </Button>
                      )}
                    </div>
                  </div>
                </motion.div>
              );
            })}
          </AnimatePresence>
        </div>
      )}
      {hits.length > 0 && hits.length < total && (
        <Button className="self-center" onClick={more} disabled={loading}>
          แสดงเพิ่มเติม ({hits.length}/{compact(total)})
        </Button>
      )}
    </div>
  );
}
