import { useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Boxes, Home, Puzzle, Settings, Sparkles, Terminal, UserRound } from "lucide-react";
import { Page, useUi } from "../store/ui";
import { activeAccount, useAccounts } from "../store/accounts";
import { SkinHead } from "./Accounts";

const items: { id: Page; label: string; icon: typeof Home }[] = [
  { id: "home", label: "หน้าหลัก", icon: Home },
  { id: "instances", label: "Instances", icon: Boxes },
  { id: "mods", label: "มอด", icon: Puzzle },
  { id: "console", label: "Console", icon: Terminal },
];

const spring = { type: "spring", stiffness: 500, damping: 30 } as const;

export function Sidebar() {
  const { page, setPage: go, setOpenInstance } = useUi();
  // กด Instances ซ้ำตอนอยู่หน้ารายละเอียด → กลับหน้ารวม
  const setPage = (p: typeof page) => {
    if (p === "instances" && page === "instances") setOpenInstance(null);
    go(p);
  };
  return (
    <nav className="glass relative z-20 m-2 mr-0 flex w-16 shrink-0 flex-col items-center gap-2 rounded-2xl py-3">
      <motion.div
        whileHover={{ rotate: 18, scale: 1.08 }}
        transition={spring}
        className="mb-3 grid size-10 place-items-center rounded-xl bg-gradient-to-br from-accent to-accent-2 shadow-lg shadow-accent/40"
      >
        <Sparkles size={18} />
      </motion.div>

      {items.map((it) => (
        <NavIcon key={it.id} {...it} active={page === it.id} onClick={() => setPage(it.id)} />
      ))}

      <div className="mt-auto flex flex-col items-center gap-2">
        <NavIcon
          id="settings"
          label="ตั้งค่า"
          icon={Settings}
          active={page === "settings"}
          onClick={() => setPage("settings")}
        />
        <AccountButton />
      </div>
    </nav>
  );
}

function AccountButton() {
  const account = useAccounts(activeAccount);
  const openModal = useAccounts((s) => s.openModal);
  const [hover, setHover] = useState(false);
  const label = account ? account.name : "เข้าสู่ระบบด้วย Microsoft";
  return (
    <div className="relative" onPointerEnter={() => setHover(true)} onPointerLeave={() => setHover(false)}>
      <motion.button
        aria-label={label}
        onClick={() => openModal(true)}
        whileHover={{ scale: 1.08 }}
        whileTap={{ scale: 0.92 }}
        transition={spring}
        className="grid size-11 place-items-center rounded-xl text-muted hover:text-text"
      >
        {account ? <SkinHead url={account.skinUrl} size={28} /> : <UserRound size={20} />}
      </motion.button>
      <AnimatePresence>
        {hover && (
          <motion.div
            initial={{ opacity: 0, x: -6, scale: 0.9 }}
            animate={{ opacity: 1, x: 0, scale: 1 }}
            exit={{ opacity: 0, x: -6, scale: 0.9 }}
            transition={{ type: "spring", stiffness: 600, damping: 32 }}
            className="glass-strong pointer-events-none absolute left-full top-1/2 z-50 ml-3 -translate-y-1/2 whitespace-nowrap rounded-lg px-2.5 py-1 text-xs font-medium"
          >
            {label}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

function NavIcon({
  label,
  icon: Icon,
  active,
  onClick,
}: {
  id: string;
  label: string;
  icon: typeof Home;
  active: boolean;
  onClick: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <div className="relative" onPointerEnter={() => setHover(true)} onPointerLeave={() => setHover(false)}>
      <motion.button
        aria-label={label}
        onClick={onClick}
        whileHover={{ scale: 1.12 }}
        whileTap={{ scale: 0.9 }}
        transition={spring}
        className={`relative grid size-11 place-items-center rounded-xl transition-colors ${
          active ? "text-white" : "text-muted hover:text-text"
        }`}
      >
        {active && (
          <>
            <motion.span
              layoutId="nav-active-bg"
              transition={spring}
              className="absolute inset-0 rounded-xl bg-accent/25 ring-1 ring-accent/50 shadow-[0_0_20px_-4px] shadow-accent/70"
            />
            <motion.span
              layoutId="nav-active-bar"
              transition={spring}
              className="absolute -left-[13px] top-2 bottom-2 w-1 rounded-r-full bg-gradient-to-b from-accent to-accent-2"
            />
          </>
        )}
        <Icon size={20} className="relative" />
      </motion.button>

      <AnimatePresence>
        {hover && (
          <motion.div
            initial={{ opacity: 0, x: -6, scale: 0.9 }}
            animate={{ opacity: 1, x: 0, scale: 1 }}
            exit={{ opacity: 0, x: -6, scale: 0.9 }}
            transition={{ type: "spring", stiffness: 600, damping: 32 }}
            className="glass-strong pointer-events-none absolute left-full top-1/2 z-50 ml-3 -translate-y-1/2 whitespace-nowrap rounded-lg px-2.5 py-1 text-xs font-medium"
          >
            {label}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
