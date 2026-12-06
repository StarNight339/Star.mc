// หน้ารายละเอียดของมอด / resource pack / shader / modpack
// แสดงคำอธิบาย, README จาก GitHub, รายการเวอร์ชัน (บอกเวอร์ชันที่ติดตั้งอยู่) และแกลเลอรี
import { useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import {
  ArrowLeft,
  ArrowUpCircle,
  BookOpen,
  Calendar,
  Check,
  CheckCircle2,
  Download,
  ExternalLink,
  FileText,
  Heart,
  History,
  Images,
  Loader2,
  Lock,
  PackagePlus,
  Scale,
  Tag,
  X,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  api,
  events,
  formatBytes,
  Instance,
  InstalledMod,
  ModHit,
  ModKind,
  ProgressEvent,
  ProjectDetail,
  ProjectSource,
  Readme,
  VersionInfo,
} from "../lib/api";
import { progressText, useGame } from "../store/game";
import { useData } from "../store/instances";
import { Button, IconButton } from "./ui";
import { Markdown } from "./Markdown";
import { compact, ModIcon, Pills, selectClass, SideTags } from "./modShared";
import { useModpackResult } from "./ModpackResult";

/** ติดตั้งลง instance (มอด/pack) หรือสร้าง instance ใหม่ (modpack) */
export type ProjectTarget =
  | { mode: "content"; inst: Instance; kind: ModKind; installed?: InstalledMod; onChanged: () => Promise<void> | void }
  | { mode: "modpack" };

export interface ProjectRef {
  source: ProjectSource;
  id: string;
  /** ข้อมูลจากผลค้นหา แสดงก่อนระหว่างรอโหลด */
  preview?: ModHit;
}

type Tab = "description" | "readme" | "versions" | "gallery";

const isGithub = (url: string | null) => !!url && /^https?:\/\/github\.com\/[^/]+\/[^/]+/i.test(url);

function loadersFor(inst: Instance) {
  return { fabric: ["fabric"], quilt: ["quilt", "fabric"], forge: ["forge"], neoforge: ["neoforge"] }[
    inst.loader as "fabric"
  ] ?? [];
}

export function compatible(v: VersionInfo, inst: Instance, kind: ModKind) {
  if (!v.gameVersions.includes(inst.version)) return false;
  if (kind === "mod") return v.loaders.some((l) => loadersFor(inst).includes(l));
  return true;
}

function date(iso: string | null) {
  if (!iso) return "-";
  const d = new Date(iso);
  return isNaN(d.getTime()) ? iso : d.toLocaleDateString("th-TH", { year: "numeric", month: "short", day: "numeric" });
}

const typeStyle = {
  release: "bg-emerald-400/15 text-emerald-300",
  beta: "bg-amber-400/15 text-amber-300",
  alpha: "bg-rose-400/15 text-rose-300",
};

export function ProjectView({
  project,
  target,
  onClose,
}: {
  project: ProjectRef | null;
  target: ProjectTarget;
  onClose: () => void;
}) {
  useEffect(() => {
    if (!project) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [project, onClose]);

  return createPortal(
    <AnimatePresence>
      {project && (
        <motion.div
          className="fixed inset-0 z-[90] flex justify-center bg-black/55 p-3 backdrop-blur-sm sm:p-6"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          onMouseDown={onClose}
        >
          <motion.div
            role="dialog"
            aria-label={project.preview?.title ?? "รายละเอียด"}
            onMouseDown={(e) => e.stopPropagation()}
            initial={{ opacity: 0, y: 24, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 16, scale: 0.98 }}
            transition={{ type: "spring", stiffness: 380, damping: 34 }}
            className="glass-strong flex h-full w-full max-w-5xl flex-col overflow-hidden rounded-2xl"
          >
            <Body key={`${project.source}:${project.id}`} project={project} target={target} onClose={onClose} />
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}

function Body({ project, target, onClose }: { project: ProjectRef; target: ProjectTarget; onClose: () => void }) {
  const phase = useGame((s) => s.phase);
  const installModpack = useData((s) => s.installModpack);
  const showResult = useModpackResult((s) => s.show);
  const [detail, setDetail] = useState<ProjectDetail>();
  const [versions, setVersions] = useState<VersionInfo[]>();
  const [error, setError] = useState<string>();
  const [versionsError, setVersionsError] = useState<string>();
  const [tab, setTab] = useState<Tab>("description");
  const [busy, setBusy] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string>();
  const [progress, setProgress] = useState<ProgressEvent>();

  useEffect(() => {
    let alive = true;
    api
      .projectDetail(project.source, project.id)
      .then((d) => alive && setDetail(d))
      .catch((e) => alive && setError(String(e)));
    api
      .projectVersions(project.source, project.id)
      .then((v) => alive && setVersions(v))
      .catch((e) => alive && setVersionsError(String(e)));
    return () => {
      alive = false;
    };
  }, [project.source, project.id]);

  useEffect(() => {
    if (!busy) return setProgress(undefined);
    const off = events.onProgress(setProgress);
    return () => void off.then((f) => f());
  }, [busy]);

  const content = target.mode === "content" ? target : null;
  const installed = content?.installed;
  const locked = phase === "running" || phase === "installing";

  const compatibleVersions = useMemo(
    () => (content && versions ? versions.filter((v) => compatible(v, content.inst, content.kind)) : versions),
    [versions, content],
  );
  const latest = compatibleVersions?.find((v) => v.versionType === "release") ?? compatibleVersions?.[0];
  const installedVersion = installed?.versionId ? versions?.find((v) => v.id === installed.versionId) : undefined;

  /** versionId = null → ล่าสุดที่รองรับ */
  async function install(versionId: string | null) {
    setBusy(versionId ?? "latest");
    setActionError(undefined);
    try {
      if (content) {
        await api.installMod(content.inst.id, content.kind, project.id, versionId);
        await content.onChanged();
      } else {
        const r = await installModpack(project.source, project.id, versionId);
        onClose();
        showResult(r);
      }
    } catch (e) {
      setActionError(String(e));
    } finally {
      setBusy(null);
    }
  }

  const title = detail?.title ?? project.preview?.title ?? "";
  const icon = detail?.iconUrl ?? project.preview?.iconUrl ?? null;
  const author = detail?.author ?? project.preview?.author;
  const summary = detail?.summary ?? project.preview?.description;
  const downloads = detail?.downloads ?? project.preview?.downloads;
  const webUrl =
    detail?.webUrl ??
    (project.source === "modrinth" ? `https://modrinth.com/project/${project.preview?.slug ?? project.id}` : undefined);
  const hasReadme = isGithub(detail?.sourceUrl ?? null);

  const tabs: { id: Tab; label: React.ReactNode }[] = [
    { id: "description", label: (<><FileText size={14} /> รายละเอียด</>) },
    ...(hasReadme ? [{ id: "readme" as Tab, label: (<><BookOpen size={14} /> README</>) }] : []),
    {
      id: "versions",
      label: (
        <>
          <History size={14} /> เวอร์ชัน{versions ? ` (${versions.length})` : ""}
        </>
      ),
    },
    ...(detail?.gallery.length
      ? [{ id: "gallery" as Tab, label: (<><Images size={14} /> แกลเลอรี ({detail.gallery.length})</>) }]
      : []),
  ];

  // ปุ่มหลัก
  let primary: React.ReactNode;
  if (content && installed?.managed) {
    primary = (
      <span className="flex items-center gap-1.5 rounded-xl bg-accent-2/10 px-3 py-2 text-sm text-accent-2 ring-1 ring-accent-2/30">
        <Lock size={14} /> จัดการโดย Modpack
      </span>
    );
  } else if (content && installed) {
    primary = installed.update ? (
      <Button variant="primary" disabled={locked || !!busy} onClick={() => install(null)}>
        {busy === "latest" ? <Loader2 size={15} className="animate-spin" /> : <ArrowUpCircle size={15} />}
        อัปเดตเป็น {installed.update}
      </Button>
    ) : (
      <span className="flex items-center gap-1.5 rounded-xl bg-emerald-400/10 px-3 py-2 text-sm text-emerald-300 ring-1 ring-emerald-400/30">
        <CheckCircle2 size={15} /> ติดตั้งแล้ว
      </span>
    );
  } else {
    const noVersion = content && compatibleVersions && compatibleVersions.length === 0;
    const blocked = !content && latest && !latest.downloadable;
    primary = (
      <Button
        variant="primary"
        disabled={locked || !!busy || !!noVersion || !!blocked}
        onClick={() => install(null)}
        title={noVersion ? `ไม่มีเวอร์ชันที่รองรับ ${content!.inst.version}` : undefined}
      >
        {busy === "latest" ? <Loader2 size={15} className="animate-spin" /> : content ? <Download size={15} /> : <PackagePlus size={15} />}
        {busy === "latest" ? "กำลังติดตั้ง..." : content ? "ติดตั้ง" : "สร้าง Instance"}
      </Button>
    );
  }

  return (
    <>
      {/* ส่วนหัว */}
      <div className="relative shrink-0 border-b border-white/10 bg-gradient-to-br from-accent/15 via-transparent to-accent-2/10 px-5 pt-4 pb-0">
        <div className="mb-3 flex items-center gap-2">
          <IconButton label="กลับ" onClick={onClose}>
            <ArrowLeft size={16} />
          </IconButton>
          <span className="text-xs text-muted">
            {project.source === "curseforge" ? "CurseForge" : "Modrinth"}
            {content ? ` · ${content.inst.name}` : " · Modpack"}
          </span>
          <div className="ml-auto flex gap-1">
            {webUrl && (
              <IconButton label="เปิดในเบราว์เซอร์" onClick={() => openUrl(webUrl)}>
                <ExternalLink size={15} />
              </IconButton>
            )}
            <IconButton label="ปิด" onClick={onClose}>
              <X size={16} />
            </IconButton>
          </div>
        </div>
        <div className="flex flex-wrap items-start gap-4">
          <ModIcon url={icon} size={72} className="rounded-2xl shadow-lg ring-1 ring-white/10" />
          <div className="min-w-0 flex-1">
            <h2 className="text-xl font-bold">{title || <span className="text-muted">กำลังโหลด...</span>}</h2>
            {author && <p className="text-sm text-muted">โดย {author}</p>}
            {summary && <p className="mt-1 line-clamp-2 text-sm text-white/80">{summary}</p>}
            <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted">
              {downloads !== undefined && (
                <span className="flex items-center gap-1">
                  <Download size={12} /> {compact(downloads)} ดาวน์โหลด
                </span>
              )}
              {detail?.followers != null && (
                <span className="flex items-center gap-1">
                  <Heart size={12} /> {compact(detail.followers)}
                </span>
              )}
              {detail?.updated && (
                <span className="flex items-center gap-1">
                  <Calendar size={12} /> อัปเดต {date(detail.updated)}
                </span>
              )}
              {content?.kind === "mod" && detail && <SideTags client={detail.clientSide} server={detail.serverSide} />}
            </div>
          </div>
          <div className="flex flex-col items-end gap-1.5">
            {primary}
            {busy && progress && <span className="text-[11px] text-accent-2">{progressText(progress)}</span>}
          </div>
        </div>
        {actionError && <p className="mt-2 text-sm text-red-300">{actionError}</p>}
        {locked && <p className="mt-2 text-xs text-amber-200">ปิดเกมก่อนติดตั้งหรือเปลี่ยนเวอร์ชัน</p>}
        <div className="mt-3 -mb-px flex gap-1 overflow-x-auto">
          {tabs.map((t) => (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              className={`flex shrink-0 items-center gap-1.5 border-b-2 px-3 py-2 text-sm transition-colors ${
                tab === t.id ? "border-accent-2 font-medium text-white" : "border-transparent text-muted hover:text-white"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>
      </div>

      {/* เนื้อหา */}
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="flex flex-col gap-5 p-5 lg:flex-row">
          <div className="min-w-0 flex-1">
            {error && !detail ? (
              <p className="text-sm text-red-300">{error}</p>
            ) : tab === "description" ? (
              detail ? (
                detail.body.trim() ? (
                  <Markdown source={detail.body} format={detail.bodyFormat} />
                ) : (
                  <p className="text-sm text-muted">ไม่มีคำอธิบาย</p>
                )
              ) : (
                <Spinner />
              )
            ) : tab === "readme" && detail?.sourceUrl ? (
              <ReadmeTab sourceUrl={detail.sourceUrl} />
            ) : tab === "versions" ? (
              <VersionsTab
                versions={versions}
                error={versionsError}
                target={target}
                installedId={installed?.versionId ?? null}
                busy={busy}
                locked={locked || !!installed?.managed}
                onInstall={install}
              />
            ) : tab === "gallery" && detail ? (
              <Gallery images={detail.gallery} />
            ) : null}
          </div>

          {/* แถบข้อมูลด้านข้าง */}
          <aside className="flex w-full shrink-0 flex-col gap-3 lg:w-64">
            {content && (
              <InfoCard title="ใน Instance นี้">
                {installed ? (
                  <div className="flex flex-col gap-1 text-sm">
                    <span className="flex items-center gap-1.5 text-emerald-300">
                      <Check size={14} /> ติดตั้งอยู่{installed.enabled ? "" : " (ปิดใช้งาน)"}
                    </span>
                    <span className="font-medium">{installedVersion?.name ?? installed.version ?? installed.file}</span>
                    <span className="truncate text-xs text-muted" title={installed.file}>
                      {installed.file}
                    </span>
                    {installed.update && !installed.managed && (
                      <span className="text-xs text-amber-200">มีเวอร์ชันใหม่: {installed.update}</span>
                    )}
                    <button className="mt-1 self-start text-xs text-accent-2 hover:underline" onClick={() => setTab("versions")}>
                      เปลี่ยนเวอร์ชัน →
                    </button>
                  </div>
                ) : (
                  <p className="text-sm text-muted">
                    ยังไม่ได้ติดตั้ง
                    {latest && (
                      <>
                        {" "}— เวอร์ชันล่าสุดที่รองรับ {content.inst.version}: <b className="text-white">{latest.versionNumber}</b>
                      </>
                    )}
                  </p>
                )}
              </InfoCard>
            )}
            {detail && detail.links.length > 0 && (
              <InfoCard title="ลิงก์">
                <div className="flex flex-col gap-1">
                  {detail.links.map((l) => (
                    <button
                      key={l.url}
                      onClick={() => openUrl(l.url)}
                      className="flex items-center gap-2 rounded-lg px-2 py-1 text-left text-sm text-white/85 hover:bg-white/5"
                    >
                      <ExternalLink size={13} className="shrink-0 text-muted" /> {l.label}
                    </button>
                  ))}
                </div>
              </InfoCard>
            )}
            {detail && (detail.categories.length > 0 || detail.license) && (
              <InfoCard title="ข้อมูล">
                <div className="flex flex-col gap-2 text-sm">
                  {detail.license && (
                    <span className="flex items-center gap-1.5 text-white/85">
                      <Scale size={13} className="text-muted" /> {detail.license}
                    </span>
                  )}
                  {detail.categories.length > 0 && (
                    <div className="flex flex-wrap gap-1">
                      {detail.categories.map((c) => (
                        <span key={c} className="flex items-center gap-1 rounded-full bg-white/5 px-2 py-0.5 text-[11px] text-muted ring-1 ring-white/10">
                          <Tag size={10} /> {c}
                        </span>
                      ))}
                    </div>
                  )}
                </div>
              </InfoCard>
            )}
          </aside>
        </div>
      </div>
    </>
  );
}

function Spinner() {
  return (
    <div className="grid place-items-center py-16">
      <Loader2 className="animate-spin text-muted" />
    </div>
  );
}

function InfoCard({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <div className="rounded-xl bg-white/[0.04] p-3 ring-1 ring-white/10">
      <h3 className="mb-2 text-xs font-semibold tracking-wide text-muted uppercase">{title}</h3>
      {children}
    </div>
  );
}

function ReadmeTab({ sourceUrl }: { sourceUrl: string }) {
  const [readme, setReadme] = useState<Readme | null>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    let alive = true;
    api
      .projectReadme(sourceUrl)
      .then((r) => alive && setReadme(r))
      .catch((e) => alive && setError(String(e)));
    return () => {
      alive = false;
    };
  }, [sourceUrl]);

  if (error) return <p className="text-sm text-red-300">โหลด README ไม่สำเร็จ: {error}</p>;
  if (readme === undefined) return <Spinner />;
  if (readme === null) return <p className="text-sm text-muted">repo นี้ไม่มีไฟล์ README</p>;
  return (
    <div className="flex flex-col gap-3">
      <button
        onClick={() => openUrl(readme.url)}
        className="flex items-center gap-1.5 self-start text-xs text-muted hover:text-white"
      >
        <BookOpen size={13} /> {readme.url.replace(/^https:\/\//, "")} <ExternalLink size={11} />
      </button>
      <Markdown source={readme.markdown} rawBase={readme.rawBase} htmlBase={readme.htmlBase} />
    </div>
  );
}

const PAGE = 30;

function VersionsTab({
  versions,
  error,
  target,
  installedId,
  busy,
  locked,
  onInstall,
}: {
  versions?: VersionInfo[];
  error?: string;
  target: ProjectTarget;
  installedId: string | null;
  busy: string | null;
  locked: boolean;
  onInstall: (versionId: string) => void;
}) {
  const content = target.mode === "content" ? target : null;
  const [only, setOnly] = useState<"compatible" | "all">(content ? "compatible" : "all");
  const [type, setType] = useState<"all" | "release">("all");
  const [shown, setShown] = useState(PAGE);

  if (error) return <p className="text-sm text-red-300">{error}</p>;
  if (!versions) return <Spinner />;

  const list = versions.filter(
    (v) =>
      (only === "all" || !content || compatible(v, content.inst, content.kind)) &&
      (type === "all" || v.versionType === "release"),
  );

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-2">
        {content && (
          <Pills
            value={only}
            onChange={(v) => {
              setOnly(v);
              setShown(PAGE);
            }}
            items={[
              { id: "compatible", label: `รองรับ ${content.inst.version}` },
              { id: "all", label: "ทั้งหมด" },
            ]}
          />
        )}
        <select
          value={type}
          onChange={(e) => setType(e.target.value as "all" | "release")}
          className={`${selectClass} w-40`}
          aria-label="ประเภทเวอร์ชัน"
        >
          <option value="all" className="bg-[#14172a]">ทุกประเภท</option>
          <option value="release" className="bg-[#14172a]">Release เท่านั้น</option>
        </select>
        <span className="ml-auto text-xs text-muted">{list.length} เวอร์ชัน</span>
      </div>

      {list.length === 0 ? (
        <p className="py-10 text-center text-sm text-muted">
          {content ? `ไม่มีเวอร์ชันที่รองรับ Minecraft ${content.inst.version}` : "ไม่มีเวอร์ชัน"}
        </p>
      ) : (
        <div className="divide-y divide-white/5 overflow-hidden rounded-xl ring-1 ring-white/10">
          {list.slice(0, shown).map((v) => {
            const current = v.id === installedId;
            const ok = !content || compatible(v, content.inst, content.kind);
            const gv = v.gameVersions;
            return (
              <div key={v.id} className={`flex items-center gap-3 px-3 py-2.5 ${current ? "bg-emerald-400/[0.07]" : "bg-white/[0.02]"}`}>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="truncate text-sm font-medium" title={v.name}>
                      {v.versionNumber || v.name}
                    </span>
                    <span className={`rounded-md px-1.5 py-px text-[10px] font-medium uppercase ${typeStyle[v.versionType]}`}>
                      {v.versionType}
                    </span>
                    {current && (
                      <span className="flex items-center gap-1 rounded-full bg-emerald-400/15 px-2 py-0.5 text-[10px] font-medium text-emerald-300 ring-1 ring-emerald-400/30">
                        <Check size={10} /> ติดตั้งอยู่
                      </span>
                    )}
                  </div>
                  <div className="mt-0.5 flex flex-wrap gap-x-3 text-[11px] text-muted">
                    <span title={gv.join(", ")}>
                      MC {gv.slice(0, 3).join(", ")}
                      {gv.length > 3 && ` +${gv.length - 3}`}
                    </span>
                    {v.loaders.length > 0 && <span className="capitalize">{v.loaders.join(", ")}</span>}
                    <span>{date(v.date)}</span>
                    <span>{compact(v.downloads)} ดาวน์โหลด</span>
                    {v.size != null && <span>{formatBytes(v.size)}</span>}
                  </div>
                </div>
                {current ? null : !v.downloadable ? (
                  <span className="text-[11px] text-muted" title="ผู้สร้างไม่อนุญาตให้ดาวน์โหลดผ่าน launcher อื่น">
                    ดาวน์โหลดผ่านเว็บเท่านั้น
                  </span>
                ) : (
                  <Button
                    className="shrink-0 px-3 py-1 text-xs"
                    variant={installedId ? "ghost" : "primary"}
                    disabled={locked || !!busy || !ok}
                    title={!ok ? "ไม่รองรับเวอร์ชันเกม/loader ของ instance นี้" : undefined}
                    onClick={() => onInstall(v.id)}
                  >
                    {busy === v.id ? <Loader2 size={12} className="animate-spin" /> : <Download size={12} />}
                    {content ? (installedId ? "เปลี่ยนเป็นเวอร์ชันนี้" : "ติดตั้ง") : "สร้าง Instance"}
                  </Button>
                )}
              </div>
            );
          })}
        </div>
      )}
      {list.length > shown && (
        <Button className="self-center" onClick={() => setShown((n) => n + PAGE)}>
          แสดงเพิ่มเติม ({shown}/{list.length})
        </Button>
      )}
    </div>
  );
}

function Gallery({ images }: { images: { url: string; title: string | null }[] }) {
  const [open, setOpen] = useState<number | null>(null);
  return (
    <>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-3">
        {images.map((img, i) => (
          <button
            key={img.url}
            onClick={() => setOpen(i)}
            className="group overflow-hidden rounded-xl bg-white/5 ring-1 ring-white/10 hover:ring-accent/50"
          >
            <img src={img.url} alt={img.title ?? ""} loading="lazy" className="aspect-video w-full object-cover transition-transform group-hover:scale-105" />
            {img.title && <span className="block truncate px-2 py-1 text-left text-xs text-muted">{img.title}</span>}
          </button>
        ))}
      </div>
      <AnimatePresence>
        {open !== null && (
          <motion.div
            className="fixed inset-0 z-[95] grid place-items-center bg-black/80 p-6"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onMouseDown={(e) => {
              e.stopPropagation();
              setOpen(null);
            }}
          >
            <img src={images[open].url} alt="" className="max-h-full max-w-full rounded-xl shadow-2xl" />
          </motion.div>
        )}
      </AnimatePresence>
    </>
  );
}
