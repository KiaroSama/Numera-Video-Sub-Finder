"use client";

import { Maximize2, Minimize2, X } from "lucide-react";
import { api, isTauriAvailable } from "@/lib/ipc";
import { useStudioStore } from "@/store/studioStore";
import { MenuBar } from "./MenuBar";

interface TitleBarProps {
  onOpenVideo: () => void;
  onSaveProject: (saveAs: boolean) => void;
  onOpenProject: () => void;
  onSuggestRegions: () => void;
}

function startDrag(e: React.MouseEvent<HTMLDivElement>) {
  if (e.button !== 0) {
    return;
  }
  if (e.target instanceof Element && e.target.closest("button,a,input,nav")) {
    return;
  }
  if (isTauriAvailable()) {
    void api.winStartDragging().catch(() => {});
  }
}

export function TitleBar({
  onOpenVideo,
  onSaveProject,
  onOpenProject,
  onSuggestRegions,
}: TitleBarProps) {
  const isMaximized = useStudioStore((s) => s.isMaximized);
  const setMaximized = useStudioStore((s) => s.setMaximized);

  const toggleMax = async () => {
    if (!isTauriAvailable()) {
      setMaximized(!isMaximized);
      return;
    }
    const next = await api.winToggleMaximize().catch(() => !isMaximized);
    setMaximized(next);
  };

  return (
    <header
      onMouseDown={startDrag}
      onDoubleClick={(e) => {
        if (!(e.target as HTMLElement).closest("button,a,input,nav")) {
          toggleMax().catch(() => {});
        }
      }}
      style={{
        background: "var(--chrome)",
        borderColor: "var(--border)",
      }}
      className="flex h-9 shrink-0 items-center justify-between gap-2 border-b px-2"
    >
      <div className="flex min-w-0 items-center gap-2">
        <div className="brand flex shrink-0 items-center gap-2">
          <img
            src="logo.svg"
            alt="Numera Video Sub Finder logo"
            width={20}
            height={20}
            className="h-5 w-5 shrink-0"
          />
          <span
            style={{ color: "var(--text-bright)" }}
            className="shrink-0 whitespace-nowrap text-xs font-semibold tracking-tight"
          >
            Numera Video Sub Finder
          </span>
        </div>
        <MenuBar
          onOpenVideo={onOpenVideo}
          onSaveProject={onSaveProject}
          onOpenProject={onOpenProject}
          onSuggestRegions={onSuggestRegions}
        />
      </div>

      <div className="flex shrink-0 items-center gap-0.5">
        <button
          type="button"
          aria-label="Minimize window"
          onClick={() => {
            if (isTauriAvailable()) {
              api.winMinimize().catch(() => {});
            }
          }}
          style={{ color: "var(--muted)" }}
          className="flex h-7 w-8 items-center justify-center rounded transition-colors hover:bg-[var(--surface-2)] hover:text-[var(--text-bright)]"
        >
          <span className="block h-[1.5px] w-2.5 bg-current" />
        </button>
        <button
          type="button"
          aria-label={isMaximized ? "Restore window" : "Maximize window"}
          onClick={() => {
            toggleMax().catch(() => {});
          }}
          style={{ color: "var(--muted)" }}
          className="flex h-7 w-8 items-center justify-center rounded transition-colors hover:bg-[var(--surface-2)] hover:text-[var(--text-bright)]"
        >
          {isMaximized ? <Minimize2 className="h-3 w-3" /> : <Maximize2 className="h-3 w-3" />}
        </button>
        <button
          type="button"
          aria-label="Close window"
          onClick={() => {
            if (isTauriAvailable()) {
              api.winClose().catch(() => {});
            }
          }}
          style={{ color: "var(--muted)" }}
          className="flex h-7 w-8 items-center justify-center rounded transition-colors hover:bg-[#c63d3d] hover:text-white"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    </header>
  );
}
