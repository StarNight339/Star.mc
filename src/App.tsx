import { useEffect } from "react";
import { AnimatePresence, motion, MotionConfig } from "motion/react";
import { TitleBar } from "./components/TitleBar";
import { Sidebar } from "./components/Sidebar";
import { Home } from "./pages/Home";
import { Instances } from "./pages/Instances";
import { Settings } from "./pages/Settings";
import { Console } from "./pages/Console";
import { Mods } from "./pages/Mods";
import { useUi } from "./store/ui";
import { useData } from "./store/instances";
import { useAccounts } from "./store/accounts";
import { AccountsModal } from "./components/Accounts";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { UpdateBanner } from "./components/UpdateBanner";
import { CrashDialog } from "./components/CrashDialog";
import { ModpackResultDialog } from "./components/ModpackResult";
import { applyAppearance } from "./lib/appearance";

export default function App() {
  const page = useUi((s) => s.page);
  const loadAll = useData((s) => s.loadAll);
  const refreshAccounts = useAccounts((s) => s.refresh);
  const appearance = useData((s) => s.settings?.appearance);
  useEffect(() => applyAppearance(appearance), [appearance]);
  useEffect(() => {
    loadAll().catch(console.error);
    refreshAccounts().catch(console.error);
  }, [loadAll, refreshAccounts]);

  return (
    // reducedMotion="user": ปิดแอนิเมชัน transform ให้อัตโนมัติถ้าผู้ใช้ตั้ง reduced motion
    <MotionConfig reducedMotion="user">
      <div className="app-ambient flex h-full flex-col">
        <TitleBar />
        <div className="flex min-h-0 flex-1">
          <Sidebar />
          <main className="relative m-2 min-w-0 flex-1 overflow-hidden rounded-2xl border border-white/5">
            <AnimatePresence mode="popLayout" initial={false}>
              <motion.div
                key={page}
                className="absolute inset-0 overflow-y-auto"
                initial={{ opacity: 0, y: 24, scale: 0.98, filter: "blur(6px)" }}
                animate={{ opacity: 1, y: 0, scale: 1, filter: "blur(0px)" }}
                exit={{ opacity: 0, y: -16, scale: 0.98, filter: "blur(6px)" }}
                transition={{ type: "spring", stiffness: 260, damping: 26 }}
              >
                <ErrorBoundary resetKey={page}>
                  {page === "home" && <Home />}
                  {page === "instances" && <Instances />}
                  {page === "mods" && <Mods />}
                  {page === "console" && <Console />}
                  {page === "settings" && <Settings />}
                </ErrorBoundary>
              </motion.div>
            </AnimatePresence>
          </main>
        </div>
        <AccountsModal />
        <UpdateBanner />
        <CrashDialog />
        <ModpackResultDialog />
      </div>
    </MotionConfig>
  );
}
