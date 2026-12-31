"use client";

import { useEffect, useRef, useState } from "react";
import { usePreferencesStore } from "@/store/preferencesStore";
import { useStudioStore } from "@/store/studioStore";

interface RulersGuidesProps {
  frameBoxRef: React.RefObject<HTMLDivElement | null>;
}

const RULER_TICKS = [0, 0.25, 0.5, 0.75, 1];
const UNITS = ["px", "mm", "cm", "in", "pt", "pc", "%"] as const;

export function RulersGuides({ frameBoxRef }: RulersGuidesProps) {
  const rulersVisible = useStudioStore((s) => s.rulersVisible);
  const guides = useStudioStore((s) => s.guides);
  const setGuides = useStudioStore((s) => s.setGuides);
  const source = useStudioStore((s) => s.source);
  const guideColor = usePreferencesStore((s) => s.saved.guide_color);

  const [unitIdx, setUnitIdx] = useState(0);
  const dragIdxRef = useRef<number | null>(null);
  const unit = UNITS[unitIdx] ?? "px";

  useEffect(() => {
    const onMove = (e: MouseEvent | PointerEvent) => {
      const idx = dragIdxRef.current;
      if (idx === null) {
        return;
      }
      const box = frameBoxRef.current?.getBoundingClientRect();
      if (!box || box.width < 1 || box.height < 1) {
        return;
      }
      const current = useStudioStore.getState().guides;
      const cur = current[idx];
      if (!cur) {
        return;
      }
      const pos = cur.horizontal
        ? Math.max(0, Math.min(1, (e.clientY - box.top) / box.height))
        : Math.max(0, Math.min(1, (e.clientX - box.left) / box.width));
      const next = [...current];
      next[idx] = { ...cur, position: pos };
      setGuides(next, false);
    };
    const onUp = () => {
      dragIdxRef.current = null;
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
  }, [frameBoxRef, setGuides]);

  const spawnGuide = (horizontal: boolean) => {
    const current = useStudioStore.getState().guides;
    const nextIdx = current.length;
    setGuides([...current, { horizontal, position: 0.5 }], true);
    dragIdxRef.current = nextIdx;
  };

  if (!rulersVisible) {
    return null;
  }

  const w = source?.media.width ?? 100;
  const h = source?.media.height ?? 100;

  return (
    <>
      <button
        id="ruler-unit-btn"
        type="button"
        onClick={() => setUnitIdx((i) => (i + 1) % UNITS.length)}
        title="Cycle ruler units"
        style={{
          background: "var(--chrome)",
          borderColor: "var(--border)",
          color: "var(--muted)",
        }}
        className="num-tabular absolute left-0 top-0 z-30 flex h-5 w-5 items-center justify-center border-b border-r text-[9px] font-semibold hover:text-[var(--text-bright)]"
      >
        {unit}
      </button>

      <div
        id="ruler-top"
        onPointerDown={(e) => {
          if (e.button === 0) {
            spawnGuide(true);
          }
        }}
        style={{
          background: "var(--chrome)",
          borderColor: "var(--border)",
          color: "var(--muted)",
        }}
        className="absolute left-5 right-0 top-0 z-20 flex h-5 cursor-row-resize items-end justify-between border-b px-4 text-[9px]"
      >
        {RULER_TICKS.map((t) => (
          <span key={t} className="num-tabular leading-none">
            {unit === "%" ? `${Math.round(t * 100)}` : `${Math.round(t * w)}`}
          </span>
        ))}
      </div>

      <div
        id="ruler-left"
        onPointerDown={(e) => {
          if (e.button === 0) {
            spawnGuide(false);
          }
        }}
        style={{
          background: "var(--chrome)",
          borderColor: "var(--border)",
          color: "var(--muted)",
        }}
        className="absolute bottom-0 left-0 top-5 z-20 flex w-5 cursor-col-resize flex-col items-end justify-between border-r py-4 pr-0.5 text-[9px]"
      >
        {RULER_TICKS.map((t) => (
          <span key={t} className="num-tabular leading-none">
            {unit === "%" ? `${Math.round(t * 100)}` : `${Math.round(t * h)}`}
          </span>
        ))}
      </div>

      {guides.map((g, idx) => {
        const style: React.CSSProperties = {
          background: guideColor || "var(--guide-color)",
          ...(g.horizontal
            ? {
                top: `calc(20px + ${g.position * 100}% * 0.92)`,
                left: "20px",
                right: "0px",
                height: "1px",
              }
            : {
                left: `calc(20px + ${g.position * 100}% * 0.92)`,
                top: "20px",
                bottom: "0px",
                width: "1px",
              }),
        };
        return (
          <div
            key={`${g.horizontal ? "h" : "v"}-${idx}`}
            style={style}
            onPointerDown={(e) => {
              e.stopPropagation();
              dragIdxRef.current = idx;
            }}
            onDoubleClick={(e) => {
              e.stopPropagation();
              setGuides(
                guides.filter((_, i) => i !== idx),
                true,
              );
            }}
            className={`canvas-guide ${g.horizontal ? "horizontal" : "vertical"} opacity-85 hover:opacity-100`}
          />
        );
      })}
    </>
  );
}
