// ค้นหาและติดตั้ง modpack จาก Modrinth หรือ CurseForge (ติดตั้งเป็น instance ใหม่)
import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Download, KeyRound, Loader2, PackagePlus, Search } from "lucide-react";
import { api, events, ModHit, ProgressEvent, ProjectSource } from "../lib/api";
import { progressText, useGame } from "../store/game";
import { useData } from "../store/instances";
import { useUi } from "../store/ui";
import { Button } from "./ui";
import { compact, ModIcon, Pills, selectClass, sorts } from "./modShared";
import { ProjectRef, ProjectView } from "./ProjectView";
import { useModpackResult } from "./ModpackResult";

const sources: { id: ProjectSource; label: string; dot: string }[] = [
  { id: "modrinth", label: "Modrinth", dot: "bg-emerald-400" },
  { id: "curseforge", label: "CurseForge", dot: "bg-orange-400" },
];

export function ModpackBrowser() {
  const phase = useGame((s) => s.phase);
  const installModpack = useData((s) => s.installModpack);
  const showResult = useModpackResult((s) => s.show);
  const openSettings = useUi((s) => s.openSettings);
  const [source, setSource] = useState<ProjectSource>("modrinth");
  const [cfReady, setCfReady] = useState<boolean>();
  const [query, setQuery] = useState("");
  const [debounced, setDebounced] = useState("");
  const [sort, setSort] = useState("relevance");
  const [hits, setHits] = useState<ModHit[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string>();
  const [installing, setInstalling] = useState<string | null>(null);
  const [progress, setProgress] = useState<ProgressEvent>();
  const [open, setOpen] = useState<ProjectRef | null>(null);
  const locked = phase === "running" || phase === "installing";

  useEffect(() => {
    api.curseforgeAvailable().then(setCfReady).catch(() => setCfReady(false));
  }, []);

  useEffect(() => {
    const t = setTimeout(() => setDebounced(query), 350);
    return () => clearTimeout(t);
  }, [query]);

  const blocked = source === "curseforge" && cfReady === false;
  const sortParam = source === "curseforge" && sort === "follows" ? "relevance" : sort;

  useEffect(() => {
    if (blocked || (source === "curseforge" && cfReady === undefined)) return;
    let alive = true;
    setLoading(true);
    setHits([]);
    api
      .searchModpacks(source, debounced, sortParam, 0)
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
  }, [source, debounced, sortParam, blocked, cfReady]);

  useEffect(() => {
    if (!installing) return setProgress(undefined);
    const off = events.onProgress(setProgress);
    return () => void off.then((f) => f());
  }, [installing]);

  async function more() {
    setLoading(true);
    try {
      const r = await api.searchModpacks(source, debounced, sortParam, hits.length);
      setHits((h) => [...h, ...r.hits.filter((x) => !h.some((y) => y.projectId === x.projectId))]);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  async function install(h: ModHit) {
    setInstalling(h.projectId);
    setError(undefined);
    try {
      showResult(await installModpack(source, h.projectId));
    } catch (e) {
      setError(String(e));
    } finally {
      setInstalling(null);
    }
  }

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-2">
        <Pills
          value={source}
          onChange={(s) => {
            setSource(s);
            setError(undefined);
          }}
          items={sources.map((s) => ({
            id: s.id,
            label: (
              <>
                <span className={`size-2 rounded-full ${s.dot}`} /> {s.label}
              </>
            ),
          }))}
        />
        <label className="flex min-w-48 flex-1 items-center gap-2 rounded-xl bg-white/5 px-3 py-2 ring-1 ring-white/10 focus-within:ring-accent/60">
          <Search size={15} className="shrink-0 text-muted" />
          <input
            value={query}
            disabled={blocked}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="ค้นหา Modpack เช่น Fabulously Optimized, All the Mods"
            className="min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted"
          />
          <Loader2 size={15} className={`shrink-0 animate-spin text-muted ${loading ? "" : "invisible"}`} />
        </label>
        <select
          value={sort}
          onChange={(e) => setSort(e.target.value)}
          className={`${selectClass} w-40 shrink-0`}
          aria-label="เรียงตาม"
          disabled={blocked}
        >
          {sorts.map((s) => (
            <option key={s.id} value={s.id} className="bg-[#14172a]">
              {s.label}
            </option>
          ))}
        </select>
      </div>

      <p className="text-xs text-muted">
        Modpack จะถูกติดตั้งเป็น Instance ใหม่พร้อมมอดและการตั้งค่าทั้งหมด — โลกและไฟล์ของ Instance อื่นจะไม่ถูกแตะ
      </p>
      {installing && (
        <div className="flex items-center gap-2 rounded-xl bg-accent/10 px-4 py-2 text-sm ring-1 ring-accent/30">
          <Loader2 size={15} className="animate-spin text-accent-2" />
          <span className="flex-1">
            กำลังติดตั้ง <b>{hits.find((h) => h.projectId === installing)?.title}</b>
          </span>
          <span className="text-xs text-accent-2">{progressText(progress) ?? "กำลังโหลด Modpack..."}</span>
        </div>
      )}
      {error && <p className="text-sm text-red-300">{error}</p>}

      {blocked ? (
        <div className="glass grid place-items-center gap-3 rounded-2xl p-10 text-center">
          <div className="grid size-14 place-items-center rounded-2xl bg-orange-500/15 text-orange-300 ring-1 ring-orange-400/30">
            <KeyRound size={26} />
          </div>
          <p className="font-semibold">ต้องใช้ CurseForge API key</p>
          <p className="max-w-md text-sm text-muted">
            CurseForge กำหนดให้ launcher ใช้ API key ในการค้นหาและดาวน์โหลด — ขอ key ได้ฟรีที่ console.curseforge.com
            แล้วนำมาใส่ในหน้าตั้งค่า
          </p>
          <Button variant="primary" onClick={() => openSettings("account")}>
            <KeyRound size={15} /> ตั้งค่า API key
          </Button>
        </div>
      ) : !loading && hits.length === 0 && !error ? (
        <p className="py-10 text-center text-muted">ไม่พบ Modpack</p>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(320px,1fr))] gap-3">
          <AnimatePresence initial={false}>
            {hits.map((h) => (
              <motion.div
                key={h.projectId}
                layout
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0 }}
                role="button"
                tabIndex={0}
                onClick={() => setOpen({ source, id: h.projectId, preview: h })}
                onKeyDown={(e) => e.key === "Enter" && setOpen({ source, id: h.projectId, preview: h })}
                className="glass group flex cursor-pointer gap-3 rounded-2xl p-3 transition-colors hover:bg-white/[0.08]"
              >
                <ModIcon url={h.iconUrl} size={64} className="rounded-xl" />
                <div className="flex min-w-0 flex-1 flex-col">
                  <span className="truncate font-semibold group-hover:text-accent-2">{h.title}</span>
                  <span className="truncate text-[11px] text-muted">โดย {h.author || "-"}</span>
                  <p className="mt-1 line-clamp-2 text-xs text-muted">{h.description}</p>
                  <div className="mt-auto flex items-center justify-between pt-2">
                    <span className="flex items-center gap-1 text-[11px] text-muted">
                      <Download size={11} /> {compact(h.downloads)}
                    </span>
                    <span onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.stopPropagation()}>
                      <Button
                        variant="primary"
                        className="px-3 py-1 text-xs"
                        disabled={locked || !!installing}
                        onClick={() => install(h)}
                      >
                        {installing === h.projectId ? <Loader2 size={13} className="animate-spin" /> : <PackagePlus size={13} />}
                        {installing === h.projectId ? "กำลังติดตั้ง..." : "ติดตั้ง"}
                      </Button>
                    </span>
                  </div>
                </div>
              </motion.div>
            ))}
          </AnimatePresence>
        </div>
      )}
      {!blocked && hits.length > 0 && hits.length < total && (
        <Button className="self-center" onClick={more} disabled={loading}>
          แสดงเพิ่มเติม ({hits.length}/{compact(total)})
        </Button>
      )}

      <ProjectView project={open} target={{ mode: "modpack" }} onClose={() => setOpen(null)} />
    </div>
  );
}
