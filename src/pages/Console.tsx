import { useEffect, useMemo, useRef, useState } from "react";
import { ArrowDown, Copy, Search, Trash2 } from "lucide-react";
import { useGame } from "../store/game";
import { Button } from "../components/ui";

const levelColor = (line: string, error: boolean) => {
  if (/\b(ERROR|FATAL|Exception|Caused by)\b/.test(line) || /^\s+at /.test(line)) return "text-red-300";
  if (/\bWARN\b/.test(line)) return "text-amber-200";
  if (error) return "text-red-200/80";
  return "text-text/85";
};

export function Console() {
  const { logs, clearLogs, phase } = useGame();
  const [q, setQ] = useState("");
  const [follow, setFollow] = useState(true);
  const [copied, setCopied] = useState(false);
  const box = useRef<HTMLDivElement>(null);

  const shown = useMemo(() => {
    const s = q.trim().toLowerCase();
    const list = s ? logs.filter((l) => l.line.toLowerCase().includes(s)) : logs;
    return list.slice(-1500);
  }, [logs, q]);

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
    <div className="flex h-full flex-col gap-3 p-6">
      <div className="flex items-center gap-3">
        <h1 className="text-2xl font-bold">Console</h1>
        <span
          className={`rounded-full px-2 py-0.5 text-xs ${
            phase === "running" ? "bg-emerald-500/20 text-emerald-300" : "bg-white/10 text-muted"
          }`}
        >
          {phase === "running" ? "เกมกำลังทำงาน" : "ไม่ได้เล่นอยู่"}
        </span>
        <label className="ml-auto flex items-center gap-2 rounded-xl bg-white/5 px-3 py-1.5 ring-1 ring-white/10">
          <Search size={14} className="text-muted" />
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="ค้นหาใน log"
            className="w-44 bg-transparent text-sm outline-none placeholder:text-muted"
          />
        </label>
        <Button onClick={copy} disabled={logs.length === 0}>
          <Copy size={14} /> {copied ? "คัดลอกแล้ว" : "คัดลอก"}
        </Button>
        <Button onClick={clearLogs} disabled={logs.length === 0}>
          <Trash2 size={14} /> ล้าง
        </Button>
      </div>

      <div className="relative min-h-0 flex-1">
        <div
          ref={box}
          onScroll={onScroll}
          className="glass-strong h-full overflow-auto rounded-2xl p-4 font-mono text-[11.5px] leading-relaxed select-text"
        >
          {shown.length === 0 ? (
            <p className="text-muted">ยังไม่มี log กดเล่นเกมแล้ว log จะขึ้นที่นี่</p>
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
            <ArrowDown size={13} /> ไปล่างสุด
          </button>
        )}
      </div>
    </div>
  );
}
