import { useEffect, useMemo, useRef, useState } from "react";
import { ArrowDown, Copy, FileWarning, FolderOpen, Search, Square, Trash2 } from "lucide-react";
import { api } from "../lib/api";
import { useGame } from "../store/game";
import { useData } from "../store/instances";
import { Button, Modal } from "../components/ui";

const levelColor = (line: string, error: boolean) => {
  if (/\b(ERROR|FATAL|Exception|Caused by)\b/.test(line) || /^\s+at /.test(line)) return "text-red-300";
  if (/\bWARN\b/.test(line)) return "text-amber-200";
  if (error) return "text-red-200/80";
  return "text-text/85";
};

export function Console() {
  const { logs, clearLogs, phase, stop, activeId } = useGame();
  const selectedId = useData((s) => s.selectedId);
  const instanceId = activeId ?? selectedId;
  const [stopping, setStopping] = useState(false);
  const [level, setLevel] = useState<"all" | "warn" | "error">("all");
  const [q, setQ] = useState("");
  const [follow, setFollow] = useState(true);
  const [copied, setCopied] = useState(false);
  const box = useRef<HTMLDivElement>(null);

  const shown = useMemo(() => {
    const s = q.trim().toLowerCase();
    const list = logs.filter((l) => {
      if (s && !l.line.toLowerCase().includes(s)) return false;
      if (level === "all") return true;
      const color = levelColor(l.line, l.error);
      return level === "error" ? color.startsWith("text-red") : color !== "text-text/85";
    });
    return list.slice(-1500);
  }, [logs, q, level]);

  useEffect(() => {
    if (follow && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [shown, follow]);

  function onScroll() {
    const el = box.current;
    if (!el) return;
    setFollow(el.scrollHeight - el.scrollTop - el.clientHeight < 40);
  }

  async function copy() {
    await navigator.clipboard.writeText(logs.map((l) => l.line).join("\n"));
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1200);
  }

  return (
    <div className="flex h-full flex-col gap-3 p-4 lg:p-6">
      <div className="flex flex-wrap items-center gap-3">
        <h1 className="text-2xl font-bold">Console</h1>
        <span
          className={`rounded-full px-2 py-0.5 text-xs ${
            phase === "running" ? "bg-emerald-500/20 text-emerald-300" : "bg-white/10 text-muted"
          }`}
        >
          {phase === "running" ? "เกมกำลังทำงาน" : "ไม่มีเกมที่กำลังทำงาน"}
        </span>
        <div className="ml-auto flex gap-1 rounded-xl bg-white/5 p-1 ring-1 ring-white/10">
          {(
            [
              ["all", "ทั้งหมด"],
              ["warn", "WARN+"],
              ["error", "ERROR"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              onClick={() => setLevel(id)}
              className={`rounded-lg px-2.5 py-1 text-xs transition-colors ${
                level === id ? "bg-white/15 font-medium" : "text-muted hover:bg-white/5"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
        <label className="flex items-center gap-2 rounded-xl bg-white/5 px-3 py-1.5 ring-1 ring-white/10">
          <Search size={14} className="text-muted" />
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="ค้นหาในบันทึก"
            className="w-32 bg-transparent text-sm lg:w-44 outline-none placeholder:text-muted"
          />
        </label>
        {phase === "running" && (
          <Button variant="danger" onClick={() => setStopping(true)}>
            <Square size={13} fill="currentColor" /> ปิดเกม
          </Button>
        )}
        {instanceId && (
          <>
            <Button onClick={() => api.openInstanceFolder(instanceId, "logs")} title="เปิดโฟลเดอร์บันทึก (logs)">
              <FolderOpen size={14} /> logs
            </Button>
            <Button onClick={() => api.openInstanceFolder(instanceId, "crash-reports")} title="เปิดโฟลเดอร์รายงานข้อผิดพลาด (crash-reports)">
              <FileWarning size={14} /> crash
            </Button>
          </>
        )}
        <Button onClick={copy} disabled={logs.length === 0}>
          <Copy size={14} /> {copied ? "คัดลอกแล้ว" : "คัดลอก"}
        </Button>
        <Button onClick={clearLogs} disabled={logs.length === 0}>
          <Trash2 size={14} /> ล้างบันทึก
        </Button>
      </div>

      <div className="relative min-h-0 flex-1">
        <div
          ref={box}
          onScroll={onScroll}
          className="glass-strong h-full overflow-auto rounded-2xl p-4 font-mono text-[11.5px] leading-relaxed select-text"
        >
          {shown.length === 0 ? (
            <p className="text-muted">ยังไม่มีบันทึก เมื่อเริ่มเล่นเกม บันทึกการทำงานจะแสดงที่นี่</p>
          ) : (
            shown.map((l, i) => (
              <div key={i} className={`whitespace-pre-wrap break-all ${levelColor(l.line, l.error)}`}>
                {l.line}
              </div>
            ))
          )}
        </div>
        {!follow && (
          <button
            onClick={() => setFollow(true)}
            className="glass-strong absolute bottom-4 right-4 flex items-center gap-1 rounded-full px-3 py-1.5 text-xs"
          >
            <ArrowDown size={13} /> เลื่อนไปล่างสุด
          </button>
        )}
      </div>

      <Modal open={stopping} onClose={() => setStopping(false)} title="ปิดเกม">
        <div className="flex flex-col gap-4">
          <p className="text-sm">
            เกมจะถูกบังคับปิดทันที <b className="text-amber-200">ความคืบหน้าที่ยังไม่ได้บันทึกอาจสูญหาย</b> — โปรดใช้เฉพาะเมื่อเกมไม่ตอบสนองเท่านั้น
          </p>
          <div className="flex justify-end gap-2">
            <Button onClick={() => setStopping(false)}>ยกเลิก</Button>
            <Button
              variant="danger"
              onClick={() => {
                setStopping(false);
                stop();
              }}
            >
              <Square size={13} fill="currentColor" /> บังคับปิดเกม
            </Button>
          </div>
        </div>
      </Modal>
    </div>
  );
}
