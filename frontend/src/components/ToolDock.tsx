"use client";

import {
  Hand,
  Maximize,
  MousePointer2,
  RotateCw,
  Scissors,
  SquareDashed,
  ZoomIn,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { StudioTool } from "@/lib/types";
import { useModalsStore } from "@/store/modalsStore";
import { useStudioStore } from "@/store/studioStore";
import { useTooltipEvents } from "./TooltipPortal";

/** Solid Photoshop-style bottom-right corner triangle for tools with sub-tools (#34). */
function SubtoolTriangle() {
  return (
    <svg className="subtool-corner-tri" viewBox="0 0 8 8" aria-hidden="true">
      <polygon points="8,1 8,8 1,8" />
    </svg>
  );
}

interface DockButtonProps {
  id: string;
  label: string;
  shortName: string;
  expanded: boolean;
  active?: boolean;
  hasSubtools?: boolean;
  onClick: () => void;
  onDoubleClick?: () => void;
  onContextMenu?: (e: React.MouseEvent) => void;
  onPointerDown?: () => void;
  onPointerUp?: () => void;
  children: React.ReactNode;
}

function DockButton({
  id,
  label,
  shortName,
  expanded,
  active,
  hasSubtools,
  onClick,
  onDoubleClick,
  onContextMenu,
  onPointerDown,
  onPointerUp,
  children,
}: DockButtonProps) {
  const tip = useTooltipEvents(label);
  return (
    <button
      id={id}
      type="button"
      aria-label={label}
      aria-pressed={active}
      onClick={onClick}
      onDoubleClick={onDoubleClick}
      onContextMenu={onContextMenu}
      onPointerDown={onPointerDown}
      onPointerUp={onPointerUp}
      onPointerLeave={() => {
        onPointerUp?.();
        tip.onMouseLeave();
      }}
      {...tip}
      style={{
        background: active ? "var(--studio-soft)" : "transparent",
        borderColor: active ? "var(--studio)" : "transparent",
        color: active ? "var(--text-bright)" : "var(--text)",
      }}
      className={`relative flex h-9 items-center rounded-md border transition-colors hover:bg-[var(--surface-2)] ${
        expanded ? "w-full justify-start gap-2 px-2.5" : "w-9 justify-center"
      }`}
    >
      {children}
      {expanded && <span className="tool-label truncate text-xs font-medium">{shortName}</span>}
      {hasSubtools && <SubtoolTriangle />}
    </button>
  );
}

const COMPACT_WIDTH = 48;
const MAX_WIDTH = 180;

export function ToolDock() {
  const tool = useStudioStore((s) => s.tool);
  const lastHandSubtool = useStudioStore((s) => s.lastHandSubtool);
  const setTool = useStudioStore((s) => s.setTool);
  const resetView = useStudioStore((s) => s.resetView);
  const pushPopover = useModalsStore((s) => s.pushPopover);
  const popPopover = useModalsStore((s) => s.popPopover);

  const [dockWidth, setDockWidth] = useState(COMPACT_WIDTH);
  const [flyoutOpen, setFlyoutOpen] = useState(false);
  const holdTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const handWrapRef = useRef<HTMLDivElement>(null);

  const expanded = dockWidth >= 88;

  useEffect(() => {
    if (!flyoutOpen) {
      return;
    }
    pushPopover();
    const onDown = (e: MouseEvent) => {
      if (handWrapRef.current && !handWrapRef.current.contains(e.target as Node)) {
        setFlyoutOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setFlyoutOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      popPopover();
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [flyoutOpen, pushPopover, popPopover]);

  const cancelHold = () => {
    if (holdTimerRef.current) {
      clearTimeout(holdTimerRef.current);
      holdTimerRef.current = null;
    }
  };

  const beginHold = () => {
    cancelHold();
    holdTimerRef.current = setTimeout(() => {
      setFlyoutOpen(true);
    }, 280);
  };

  const chooseHandSub = (sub: "hand" | "rotate") => {
    setTool(sub);
    setFlyoutOpen(false);
  };

  const onResizePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) {
      return;
    }
    e.preventDefault();
    const startX = e.clientX;
    const startW = dockWidth;
    const onMove = (ev: PointerEvent) => {
      const next = Math.max(
        COMPACT_WIDTH,
        Math.min(MAX_WIDTH, Math.round(startW + (ev.clientX - startX))),
      );
      setDockWidth(next);
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  const handActive = tool === "hand" || tool === "rotate";
  const handLabel =
    lastHandSubtool === "rotate"
      ? "Rotate View Tool (Shift+R) — hold or right-click for Hand Tool"
      : "Hand Tool (H) — double-click to fit, hold for Rotate View Tool";

  const selectTool = (next: StudioTool) => setTool(next);

  return (
    <aside
      id="tools-dock"
      aria-label="Studio tools"
      style={{
        width: `${dockWidth}px`,
        background: "var(--chrome)",
        borderColor: "var(--border)",
      }}
      className="relative flex shrink-0 border-r"
    >
      <div
        id="canvas-tools"
        aria-orientation="vertical"
        style={{ width: `${dockWidth}px` }}
        className="relative flex flex-col items-center gap-1 px-1.5 py-2.5"
      >
        <DockButton
          id="tool-select"
          label="Selection Tool (V)"
          shortName="Select"
          expanded={expanded}
          active={tool === "select"}
          onClick={() => selectTool("select")}
        >
          <MousePointer2 className="h-4 w-4 shrink-0" />
        </DockButton>

        <DockButton
          id="tool-region"
          label="Region Tool (R)"
          shortName="Region"
          expanded={expanded}
          active={tool === "region"}
          onClick={() => selectTool("region")}
        >
          <SquareDashed className="h-4 w-4 shrink-0" />
        </DockButton>

        <div ref={handWrapRef} className={`relative ${expanded ? "w-full" : ""}`}>
          <DockButton
            id="tool-hand"
            label={handLabel}
            shortName={lastHandSubtool === "rotate" ? "Rotate" : "Hand"}
            expanded={expanded}
            active={handActive}
            hasSubtools
            onClick={() => selectTool(lastHandSubtool)}
            onDoubleClick={() => {
              if (lastHandSubtool === "hand") {
                resetView();
              }
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              setFlyoutOpen((v) => !v);
            }}
            onPointerDown={beginHold}
            onPointerUp={cancelHold}
          >
            {lastHandSubtool === "rotate" ? (
              <RotateCw className="h-4 w-4 shrink-0" />
            ) : (
              <Hand className="h-4 w-4 shrink-0" />
            )}
          </DockButton>

          {flyoutOpen && (
            <div
              role="menu"
              style={{
                background: "var(--surface)",
                borderColor: "var(--strong-border)",
              }}
              className="absolute left-full top-0 z-[75] ml-1.5 min-w-[168px] overflow-hidden rounded-md border py-1 shadow-2xl"
            >
              <button
                type="button"
                role="menuitem"
                onClick={() => chooseHandSub("hand")}
                style={{
                  background: lastHandSubtool === "hand" ? "var(--studio-soft)" : "transparent",
                  color: "var(--text-bright)",
                }}
                className="flex w-full items-center gap-2 px-3 py-1.5 text-left text-xs hover:bg-[var(--surface-2)]"
              >
                <Hand className="h-3.5 w-3.5 shrink-0" />
                <span className="flex-1">Hand Tool</span>
                <span className="text-[10px] text-[var(--muted)]">H</span>
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => chooseHandSub("rotate")}
                style={{
                  background: lastHandSubtool === "rotate" ? "var(--studio-soft)" : "transparent",
                  color: "var(--text-bright)",
                }}
                className="flex w-full items-center gap-2 px-3 py-1.5 text-left text-xs hover:bg-[var(--surface-2)]"
              >
                <RotateCw className="h-3.5 w-3.5 shrink-0" />
                <span className="flex-1">Rotate View Tool</span>
                <span className="text-[10px] text-[var(--muted)]">Shift+R</span>
              </button>
            </div>
          )}
        </div>

        <DockButton
          id="zoom-tool-toggle"
          label="Zoom Tool (Z) — hold Alt to zoom out"
          shortName="Zoom"
          expanded={expanded}
          active={tool === "zoom"}
          onClick={() => selectTool("zoom")}
        >
          <ZoomIn className="h-4 w-4 shrink-0" />
        </DockButton>

        <DockButton
          id="tool-razor"
          label="Razor Tool (C) — split OCR segment"
          shortName="Razor"
          expanded={expanded}
          active={tool === "razor"}
          onClick={() => selectTool("razor")}
        >
          <Scissors className="h-4 w-4 shrink-0" />
        </DockButton>

        <div className={`my-1 h-px bg-[var(--border)] ${expanded ? "w-full" : "w-6"}`} />

        <DockButton
          id="tool-reset-view"
          label="Fit to view (0)"
          shortName="Fit"
          expanded={expanded}
          onClick={resetView}
        >
          <Maximize className="h-4 w-4 shrink-0" />
        </DockButton>

        <div
          id="canvas-tools-resize"
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize tools dock"
          onPointerDown={onResizePointerDown}
          onDoubleClick={() => setDockWidth(COMPACT_WIDTH)}
          className="absolute bottom-0 right-0 top-0 w-1.5 cursor-col-resize bg-transparent transition-colors hover:bg-[var(--studio)]/60"
        />
      </div>
    </aside>
  );
}
