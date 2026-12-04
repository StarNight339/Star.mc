import { AnimatePresence, motion } from "motion/react";
import { Check, Loader2, LogIn, Trash2, UserRound } from "lucide-react";
import { useAccounts } from "../store/accounts";
import { useUi } from "../store/ui";
import { Button, IconButton, Modal } from "./ui";

/** หน้าของสกิน (ชั้นหน้า + ชั้นหมวก) วาดด้วย CSS จากไฟล์สกินของ Mojang */
export function SkinHead({ url, size = 32 }: { url: string | null | undefined; size?: number }) {
  if (!url) {
    return (
      <div
        style={{ width: size, height: size }}
        className="grid place-items-center rounded-md bg-white/10 text-muted"
      >
        <UserRound size={size * 0.6} />
      </div>
    );
  }
  // สกิน 64×64: หน้าอยู่ที่ (8,8) หมวกอยู่ที่ (40,8) ขนาด 8×8
  const scale = size / 8;
  const layer = (x: number) => ({
    backgroundImage: `url("${url}")`,
    backgroundSize: `${64 * scale}px auto`,
    backgroundPosition: `${-x * scale}px ${-8 * scale}px`,
    imageRendering: "pixelated" as const,
  });
  return (
    <div style={{ width: size, height: size }} className="relative overflow-hidden rounded-md shadow-md">
      <div className="absolute inset-0" style={layer(8)} />
      <div className="absolute inset-0" style={layer(40)} />
    </div>
  );
}

export function AccountsModal() {
  const { accounts, modalOpen, openModal, login, cancel, loggingIn, status, error, remove, setActive } =
    useAccounts();
  const setPage = useUi((s) => s.setPage);
  const needsClientId = error?.includes("Client ID") && !error.includes("Mojang");

  return (
    <Modal open={modalOpen} onClose={() => openModal(false)} title="บัญชี Microsoft">
      <div className="flex flex-col gap-3">
        <AnimatePresence initial={false}>
          {accounts.map((a) => (
            <motion.div
              key={a.uuid}
              layout
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, x: -20 }}
              transition={{ type: "spring", stiffness: 420, damping: 32 }}
              onClick={() => !a.active && setActive(a.uuid)}
              className={`flex cursor-pointer items-center gap-3 rounded-xl p-3 ring-1 ${
                a.active ? "bg-accent/15 ring-accent/50" : "bg-white/5 ring-white/10 hover:bg-white/10"
              }`}
            >
              <SkinHead url={a.skinUrl} size={36} />
              <div className="min-w-0 flex-1">
                <div className="truncate font-semibold">{a.name}</div>
                <div className="text-xs text-muted">{a.active ? "กำลังใช้งาน" : "คลิกเพื่อสลับบัญชี"}</div>
              </div>
              {a.active && <Check size={16} className="text-accent-2" />}
              <IconButton label="ออกจากระบบ" danger onClick={() => remove(a.uuid)}>
                <Trash2 size={15} />
              </IconButton>
            </motion.div>
          ))}
        </AnimatePresence>

        {accounts.length === 0 && !loggingIn && (
          <p className="text-sm text-muted">ยังไม่มีบัญชีในระบบ กรุณาเข้าสู่ระบบด้วยบัญชี Microsoft ที่เป็นเจ้าของ Minecraft: Java Edition</p>
        )}

        {loggingIn ? (
          <div className="flex items-center gap-3 rounded-xl bg-white/5 p-3 ring-1 ring-white/10">
            <Loader2 size={18} className="animate-spin text-accent-2" />
            <span className="flex-1 text-sm">{status}</span>
            <Button onClick={cancel}>ยกเลิก</Button>
          </div>
        ) : (
          <Button variant="primary" onClick={login} className="py-2.5">
            <LogIn size={16} /> {accounts.length ? "เพิ่มบัญชี" : "เข้าสู่ระบบด้วย Microsoft"}
          </Button>
        )}

        {error && (
          <div className="rounded-xl bg-red-500/10 p-3 text-sm text-red-200 ring-1 ring-red-400/30">
            {error}
            {needsClientId && (
              <button
                onClick={() => {
                  openModal(false);
                  setPage("settings");
                }}
                className="mt-2 block text-accent-2 hover:underline"
              >
                ไปยังหน้าตั้งค่า
              </button>
            )}
          </div>
        )}
      </div>
    </Modal>
  );
}
