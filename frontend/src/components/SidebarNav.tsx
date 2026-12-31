"use client";

import { Clock, Cpu, FileText, Film, Layers, Settings } from "lucide-react";
import { useState } from "react";
import type { AppRoute } from "@/lib/types";
import { useStudioStore } from "@/store/studioStore";

const NAV_ITEMS: ReadonlyArray<{ route: AppRoute; label: string; icon: React.ReactNode }> = [
  { route: "Extract", label: "Extract", icon: <Film className="h-4 w-4 shrink-0" /> },
  { route: "Queue", label: "Queue", icon: <Layers className="h-4 w-4 shrink-0" /> },
  { route: "Review", label: "Review", icon: <FileText className="h-4 w-4 shrink-0" /> },
  { route: "Models", label: "Models", icon: <Cpu className="h-4 w-4 shrink-0" /> },
  { route: "History", label: "History", icon: <Clock className="h-4 w-4 shrink-0" /> },
  { route: "Settings", label: "Settings", icon: <Settings className="h-4 w-4 shrink-0" /> },
];

const DEFAULT_WIDTH = 168;
const MIN_WIDTH = 128;
const MAX_WIDTH = 260;

export function SidebarNav() {
  const route = useStudioStore((s) => s.route);
  const setRoute = useStudioStore((s) => s.setRoute);
  const queueCount = useStudioStore((s) => s.queue.length);
  const [width, setWidth] = useState(DEFAULT_WIDTH);

  const onResizerKey = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      setWidth((w) => Math.max(MIN_WIDTH, w - 16));
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      setWidth((w) => Math.min(MAX_WIDTH, w + 16));
    } else if (e.key === "Home") {
      e.preventDefault();
      setWidth(MIN_WIDTH);
    } else if (e.key === "End") {
      e.preventDefault();
      setWidth(MAX_WIDTH);
    } else if (e.key === "Enter") {
      e.preventDefault();
      setWidth(DEFAULT_WIDTH);
    }
  };

  const onResizerMouseDown = (e: React.MouseEvent<HTMLDivElement>) => {
    if (e.button !== 0) {
      return;
    }
    e.preventDefault();
    const startX = e.clientX;
    const startW = width;
    const onMove = (ev: MouseEvent) => {
      setWidth(
        Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, Math.round(startW + (ev.clientX - startX)))),
      );
    };
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  return (
    <>
      <aside
        className="sidebar flex shrink-0 flex-col border-r py-2"
        style={{
          width: `${width}px`,
          background: "var(--sidebar)",
          borderColor: "var(--border)",
        }}
      >
        <nav aria-label="Workspace navigation" className="flex flex-col gap-0.5 px-2">
          {NAV_ITEMS.map((item) => {
            const active = route === item.route;
            return (
              <button
                key={item.route}
                type="button"
                aria-label={item.label}
                aria-current={active ? "page" : undefined}
                onClick={() => setRoute(item.route)}
                style={{
                  background: active ? "var(--studio-soft)" : "transparent",
                  color: active ? "var(--text-bright)" : "var(--text)",
                  borderColor: active ? "var(--studio)" : "transparent",
                }}
                className="nav-item flex h-8 w-full items-center gap-2 rounded-md border px-2.5 text-left text-xs font-medium transition-colors hover:bg-[var(--surface-2)]"
              >
                {item.icon}
                <span className="truncate flex-1">{item.label}</span>
                {item.route === "Queue" && queueCount > 0 && (
                  <span
                    style={{ background: "var(--surface-2)", color: "var(--text-bright)" }}
                    className="num-tabular rounded px-1.5 py-0.5 text-[10px]"
                  >
                    {queueCount}
                  </span>
                )}
              </button>
            );
          })}
        </nav>
      </aside>
      <div
        role="separator"
        tabIndex={0}
        aria-orientation="vertical"
        aria-label="Resize navigation sidebar"
        aria-valuemin={MIN_WIDTH}
        aria-valuemax={MAX_WIDTH}
        aria-valuenow={width}
        onKeyDown={onResizerKey}
        onMouseDown={onResizerMouseDown}
        onDoubleClick={() => setWidth(DEFAULT_WIDTH)}
        className="stage-resizer-left w-1 shrink-0 cursor-col-resize bg-transparent transition-colors hover:bg-[var(--studio)]/60"
      />
    </>
  );
}
