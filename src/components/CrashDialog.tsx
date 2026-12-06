// หน้าต่างแจ้งเตือนเมื่อเกมแครช: บอกสาเหตุ วิธีแก้ และเปิดเกมใหม่ให้อัตโนมัติถ้าเปิดใหม่แล้วเล่นต่อได้
import { useEffect, useState } from "react";
import { AlertTriangle, Check, ClipboardCopy, FileWarning, Lightbulb, Play, RotateCcw, Settings2, Terminal } from "lucide-react";
import { api } from "../lib/api";
import { AUTO_RESTART_DELAY_MS, MAX_AUTO_RESTARTS, useGame } from "../store/game";
import { useUi } from "../store/ui";
import { Button, Modal } from "./ui";

/** สาเหตุที่แก้ได้ในหน้าตั้งค่าหรือแท็บมอดของ instance */
const INSTANCE_FIX = new Set(["out_of_memory", "ram_too_high", "java_version", "jvm_args", "duplicate_mods", "mod_dependency", "mixin"]);

function duration(secs: number) {
  if (secs < 60) return `${secs} วินาที`;
  if (secs < 3600) return `${Math.floor(secs / 60)} นาที`;
  return `${Math.floor(secs / 3600)} ชั่วโมง ${Math.floor((secs % 3600) / 60)} นาที`;
}

export function CrashDialog() {
  const { crash, logs, phase, restartAfterCrash, cancelAutoRestart, dismissCrash } = useGame();
  const { setPage, setOpenInstance } = useUi();
  const [now, setNow] = useState(Date.now());
  const [copied, setCopied] = useState(false);

  const restartAt = crash?.restartAt;
  useEffect(() => {
    if (!restartAt) return;
    const t = window.setInterval(() => setNow(Date.now()), 200);
    return () => window.clearInterval(t);
  }, [restartAt]);

  // เปิดเกมใหม่แล้ว (หรือกดเล่นเอง) → ปิดหน้าต่างนี้
  const open = !!crash && phase === "error";
  if (!crash) return null;
  const { info } = crash;
  const left = restartAt ? Math.max(0, Math.ceil((restartAt - now) / 1000)) : 0;
  const progress = restartAt ? Math.min(1, 1 - (restartAt - now) / AUTO_RESTART_DELAY_MS) : 0;

  async function copyReport() {
    const text =
      info.reportText ??
      [`Star.mc: ${info.title}`, `exit code: ${info.exitCode ?? "-"}`, "", ...logs.slice(-300).map((l) => l.line)].join("\n");
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      /* clipboard ใช้ไม่ได้ */
    }
  }

  return (
    <Modal open={open} onClose={dismissCrash} title="เกมปิดตัวลงอย่างผิดปกติ" width="max-w-xl">
      <div className="flex flex-col gap-4">
        <div className="flex items-start gap-3">
          <div className="grid size-10 shrink-0 place-items-center rounded-xl bg-red-500/15 text-red-300 ring-1 ring-red-400/30">
            <AlertTriangle size={20} />
          </div>
          <div className="min-w-0">
            <p className="font-semibold">{info.title}</p>
            <p className="text-sm text-muted">{info.detail}</p>
            <p className="mt-1 text-xs text-muted">
              เล่นไปแล้ว {duration(info.uptimeSecs)}
              {info.exitCode !== null && ` · รหัส ${info.exitCode}`}
            </p>
          </div>
        </div>

        {restartAt ? (
          <div className="flex flex-col gap-2 rounded-xl bg-accent/10 p-3 ring-1 ring-accent/30">
            <div className="flex items-center gap-2 text-sm">
              <RotateCcw size={15} className="animate-spin text-accent-2 [animation-duration:2s]" />
              <span className="flex-1">
                เปิดใหม่แล้วน่าจะเล่นต่อได้ — จะเปิดเกมใหม่อัตโนมัติใน <b>{left}</b> วินาที
              </span>
            </div>
            <div className="h-1 overflow-hidden rounded-full bg-white/10">
              <div className="h-full bg-gradient-to-r from-accent to-accent-2" style={{ width: `${progress * 100}%` }} />
            </div>
            <div className="flex justify-end gap-2">
              <Button className="py-1.5" onClick={cancelAutoRestart}>
                ยกเลิก
              </Button>
              <Button variant="primary" className="py-1.5" onClick={() => restartAfterCrash(true)}>
                <Play size={14} fill="currentColor" /> เปิดเลย
              </Button>
            </div>
          </div>
        ) : (
          <div className="flex gap-2 rounded-xl bg-amber-500/10 p-3 text-sm ring-1 ring-amber-400/20">
            <Lightbulb size={16} className="mt-0.5 shrink-0 text-amber-300" />
            <div className="flex flex-col gap-1">
              <span>{info.fix}</span>
              {!info.retryable && (
                <span className="text-xs text-muted">ปัญหานี้จะเกิดซ้ำจนกว่าจะแก้ไข จึงไม่ได้เปิดเกมใหม่ให้อัตโนมัติ</span>
              )}
              {crash.noAutoReason === "limit" && (
                <span className="text-xs text-muted">
                  เปิดเกมใหม่อัตโนมัติครบ {MAX_AUTO_RESTARTS} ครั้งติดกันแล้ว หากยังแครชซ้ำ ควรแก้ไขสาเหตุก่อน
                </span>
              )}
              {crash.noAutoReason === "disabled" && (
                <span className="text-xs text-muted">การเปิดเกมใหม่อัตโนมัติปิดอยู่ (เปิดได้ที่หน้าตั้งค่า)</span>
              )}
            </div>
          </div>
        )}

        {info.excerpt.length > 0 && (
          <pre className="glass-strong max-h-44 overflow-auto rounded-xl p-3 text-[11px] leading-relaxed whitespace-pre-wrap break-all text-red-200 select-text">
            {info.excerpt.join("\n")}
          </pre>
        )}

        <div className="flex flex-wrap items-center gap-2">
          <Button className="py-1.5 text-xs" onClick={copyReport} title="คัดลอกรายงานไว้ส่งให้ผู้อื่นช่วยตรวจสอบ">
            {copied ? <Check size={14} /> : <ClipboardCopy size={14} />} {copied ? "คัดลอกแล้ว" : "คัดลอกรายงาน"}
          </Button>
          <Button
            className="py-1.5 text-xs"
            onClick={() => {
              dismissCrash();
              setPage("console");
            }}
          >
            <Terminal size={14} /> Console
          </Button>
          {info.reportFile && (
            <Button className="py-1.5 text-xs" onClick={() => api.openInstanceFolder(crash.instanceId, "crash-reports")}>
              <FileWarning size={14} /> Crash reports
            </Button>
          )}
          {INSTANCE_FIX.has(info.kind) && (
            <Button
              className="py-1.5 text-xs"
              onClick={() => {
                dismissCrash();
                setOpenInstance(crash.instanceId);
              }}
            >
              <Settings2 size={14} /> จัดการ Instance
            </Button>
          )}
          <div className="ml-auto flex gap-2">
            {!restartAt && (
              <Button className="py-1.5" onClick={dismissCrash}>
                ปิด
              </Button>
            )}
            {!restartAt && (
              <Button variant={info.retryable ? "primary" : "ghost"} className="py-1.5" onClick={() => restartAfterCrash(false)}>
                <Play size={14} fill="currentColor" /> เปิดเกมใหม่
              </Button>
            )}
          </div>
        </div>
      </div>
    </Modal>
  );
}
