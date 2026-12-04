import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, Square, X } from "lucide-react";

const win = getCurrentWindow();

export function TitleBar() {
  return (
    <div
      data-tauri-drag-region
      className="relative z-30 flex h-9 shrink-0 items-center justify-between border-b border-white/5 bg-white/[0.03] pl-4 backdrop-blur-xl"
    >
      <span data-tauri-drag-region className="flex items-center gap-2 text-xs font-semibold tracking-wide text-muted">
        <img src="/logo.svg" alt="" className="pointer-events-none size-4" draggable={false} />
        Star.mc Launcher
      </span>
      <div className="flex h-full">
        <WinButton onClick={() => win.minimize()} label="ย่อหน้าต่าง">
          <Minus size={14} />
        </WinButton>
        <WinButton onClick={() => win.toggleMaximize()} label="ขยายหน้าต่าง">
          <Square size={12} />
        </WinButton>
        <WinButton onClick={() => win.close()} label="ปิด" danger>
          <X size={15} />
        </WinButton>
      </div>
    </div>
  );
}

function WinButton({
  children,
  onClick,
  label,
  danger,
}: {
  children: React.ReactNode;
  onClick: () => void;
  label: string;
  danger?: boolean;
}) {
  return (
    <button
      aria-label={label}
      onClick={onClick}
      className={`grid w-11 place-items-center text-muted transition-colors hover:text-white ${
        danger ? "hover:bg-red-600" : "hover:bg-white/10"
      }`}
    >
      {children}
    </button>
  );
}
