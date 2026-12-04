import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Loader2, LogIn, Plus, Server, Trash2, Users, Wifi, WifiOff } from "lucide-react";
import { api, SavedServer, ServerStatus } from "../lib/api";
import { selectedInstance, useData } from "../store/instances";
import { useGame } from "../store/game";
import { Button, Field, IconButton, inputClass, Modal } from "./ui";

const REFRESH_MS = 60_000;

type Ping = { status?: ServerStatus; error?: string; loading: boolean };

/** สถานะของเซิร์ฟเวอร์ที่บันทึกไว้ ping ใหม่ทุก 1 นาที */
function usePings(servers: SavedServer[]) {
  const [pings, setPings] = useState<Record<string, Ping>>({});
  const key = servers.map((s) => s.address).join("|");

  useEffect(() => {
    let alive = true;
    const pingAll = () =>
      servers.forEach((s) => {
        setPings((p) => ({ ...p, [s.address]: { ...p[s.address], loading: true } }));
        api
          .pingServer(s.address)
          .then((status) => alive && setPings((p) => ({ ...p, [s.address]: { status, loading: false } })))
          .catch((e) => alive && setPings((p) => ({ ...p, [s.address]: { error: String(e), loading: false } })));
      });
    pingAll();
    const t = setInterval(pingAll, REFRESH_MS);
    return () => {
      alive = false;
      clearInterval(t);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  return pings;
}

export function Servers() {
  const { settings, saveSettings, instances } = useData();
  const current = useData(selectedInstance);
  const { play, phase } = useGame();
  const [adding, setAdding] = useState(false);
  const servers = settings?.servers ?? [];
  const pings = usePings(servers);
  const busy = phase === "installing" || phase === "running";

  async function remove(address: string) {
    if (!settings) return;
    await saveSettings({ ...settings, servers: servers.filter((s) => s.address !== address) });
  }

  function join(s: SavedServer) {
    const inst = instances.find((i) => i.id === s.instanceId) ?? current;
    if (!inst) return;
    play(inst.id, pings[s.address]?.status?.address ?? s.address);
  }

  return (
    <div className="glass flex w-80 max-w-full flex-col gap-2 rounded-3xl p-4 2xl:w-96">
      <div className="flex items-center gap-2 px-1">
        <Server size={15} className="text-accent-2" />
        <span className="text-sm font-semibold">เซิร์ฟเวอร์</span>
        <div className="ml-auto">
          <IconButton label="เพิ่มเซิร์ฟเวอร์" onClick={() => setAdding(true)}>
            <Plus size={15} />
          </IconButton>
        </div>
      </div>

      {servers.length === 0 ? (
        <button
          onClick={() => setAdding(true)}
          className="rounded-xl border border-dashed border-white/15 px-3 py-4 text-sm text-muted hover:bg-white/5"
        >
          เพิ่มเซิร์ฟเวอร์ที่คุณชื่นชอบ เพื่อดูจำนวนผู้เล่นออนไลน์และเข้าร่วมได้ในคลิกเดียว
        </button>
      ) : (
        <div className="flex max-h-72 flex-col gap-1.5 overflow-y-auto">
          <AnimatePresence initial={false}>
            {servers.map((s) => {
              const p = pings[s.address];
              const st = p?.status;
              const inst = instances.find((i) => i.id === s.instanceId);
              return (
                <motion.div
                  key={s.address}
                  layout
                  initial={{ opacity: 0, height: 0 }}
                  animate={{ opacity: 1, height: "auto" }}
                  exit={{ opacity: 0, height: 0 }}
                  className="group flex items-center gap-2.5 rounded-xl bg-white/5 p-2 ring-1 ring-white/5"
                >
                  {st?.favicon ? (
                    <img src={st.favicon} alt="" className="size-10 shrink-0 rounded-lg [image-rendering:pixelated]" />
                  ) : (
                    <div className="grid size-10 shrink-0 place-items-center rounded-lg bg-white/5 text-muted">
                      <Server size={18} />
                    </div>
                  )}
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <span className="truncate text-sm font-medium">{s.name}</span>
                      {p?.loading && !st && !p.error ? (
                        <Loader2 size={11} className="shrink-0 animate-spin text-muted" />
                      ) : st ? (
                        <span className="size-1.5 shrink-0 rounded-full bg-emerald-400" title="ออนไลน์" />
                      ) : (
                        <span className="size-1.5 shrink-0 rounded-full bg-red-400" title={p?.error} />
                      )}
                    </div>
                    {st ? (
                      <>
                        <div className="truncate text-[11px] text-muted" title={st.motd}>
                          {st.motd || st.version}
                        </div>
                        <div
                          className="flex items-center gap-2 text-[11px] text-muted"
                          title={st.sample.length ? st.sample.join(", ") : undefined}
                        >
                          <span className="flex items-center gap-0.5 text-white/80">
                            <Users size={10} /> {st.online}/{st.max}
                          </span>
                          {st.latencyMs > 0 && (
                            <span className="flex items-center gap-0.5">
                              <Wifi size={10} /> {st.latencyMs}ms
                            </span>
                          )}
                          {inst && <span className="truncate">· {inst.name}</span>}
                        </div>
                      </>
                    ) : (
                      <div className="flex items-center gap-1 truncate text-[11px] text-muted">
                        {p?.error && <WifiOff size={10} />} {p?.error ? "ออฟไลน์" : s.address}
                      </div>
                    )}
                  </div>
                  <div className="flex shrink-0 flex-col items-center gap-0.5">
                    <button
                      onClick={() => join(s)}
                      disabled={busy || (!inst && !current)}
                      title={`เข้าร่วมเซิร์ฟเวอร์ด้วย ${(inst ?? current)?.name ?? "instance"}`}
                      className="grid size-8 place-items-center rounded-lg bg-accent/80 text-white hover:bg-accent disabled:cursor-not-allowed disabled:opacity-40"
                    >
                      <LogIn size={15} />
                    </button>
                    <button
                      onClick={() => remove(s.address)}
                      aria-label="ลบเซิร์ฟเวอร์"
                      title="ลบเซิร์ฟเวอร์"
                      className="grid size-6 place-items-center rounded-md text-muted opacity-0 hover:text-red-300 focus:opacity-100 group-hover:opacity-100"
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                </motion.div>
              );
            })}
          </AnimatePresence>
        </div>
      )}
      <AddServerModal open={adding} onClose={() => setAdding(false)} />
    </div>
  );
}

function AddServerModal({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { settings, saveSettings, instances } = useData();
  const [name, setName] = useState("");
  const [address, setAddress] = useState("");
  const [instanceId, setInstanceId] = useState<string>("");
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; text: string }>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    if (open) {
      setName("");
      setAddress("");
      setInstanceId("");
      setResult(undefined);
      setError(undefined);
    }
  }, [open]);

  async function test() {
    setChecking(true);
    setResult(undefined);
    try {
      const s = await api.pingServer(address);
      setResult({ ok: true, text: `ออนไลน์ · ${s.version} · ${s.online}/${s.max} ผู้เล่น` });
    } catch (e) {
      setResult({ ok: false, text: String(e) });
    } finally {
      setChecking(false);
    }
  }

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!settings) return;
    const addr = address.trim();
    if (settings.servers.some((s) => s.address.toLowerCase() === addr.toLowerCase())) {
      return setError("เซิร์ฟเวอร์นี้มีอยู่ในรายการแล้ว");
    }
    try {
      await saveSettings({
        ...settings,
        servers: [...settings.servers, { name: name.trim() || addr, address: addr, instanceId: instanceId || null }],
      });
      onClose();
    } catch (err) {
      setError(String(err));
    }
  }

  return (
    <Modal open={open} onClose={onClose} title="เพิ่มเซิร์ฟเวอร์">
      <form onSubmit={submit} className="flex flex-col gap-4">
        <Field label="ที่อยู่เซิร์ฟเวอร์" hint="ตัวอย่าง: play.example.com หรือ 1.2.3.4:25565">
          <div className="flex gap-2">
            <input
              autoFocus
              value={address}
              onChange={(e) => {
                setAddress(e.target.value);
                setResult(undefined);
              }}
              placeholder="play.example.com"
              className={`${inputClass} font-mono`}
            />
            <Button onClick={test} disabled={!address.trim() || checking}>
              {checking ? <Loader2 size={14} className="animate-spin" /> : <Wifi size={14} />} ทดสอบ
            </Button>
          </div>
        </Field>
        {result && <p className={`text-sm ${result.ok ? "text-emerald-300" : "text-red-300"}`}>{result.text}</p>}
        <Field label="ชื่อ">
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={address.trim() || "เซิร์ฟเวอร์ของฉัน"}
            maxLength={32}
            className={inputClass}
          />
        </Field>
        <Field label="Instance ที่ใช้เข้าร่วม" hint="หากเซิร์ฟเวอร์ต้องใช้มอดเฉพาะ โปรดเลือก Instance ที่ติดตั้งมอดชุดนั้นไว้">
          <select value={instanceId} onChange={(e) => setInstanceId(e.target.value)} className={`${inputClass} cursor-pointer`}>
            <option value="" className="bg-[#14172a]">
              ใช้ Instance ที่เลือกไว้ขณะเข้าร่วม
            </option>
            {instances.map((i) => (
              <option key={i.id} value={i.id} className="bg-[#14172a]">
                {i.name} ({i.version})
              </option>
            ))}
          </select>
        </Field>
        {error && <p className="text-sm text-red-300">{error}</p>}
        <div className="flex justify-end gap-2">
          <Button onClick={onClose}>ยกเลิก</Button>
          <Button type="submit" variant="primary" disabled={!address.trim()}>
            เพิ่ม
          </Button>
        </div>
      </form>
    </Modal>
  );
}
