"use client";

import { useEffect, useRef } from "react";
import { useModalsStore } from "@/store/modalsStore";

const TOOLTIP_DELAY_MS = 420;

export function useTooltipEvents(label: string) {
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const showTooltip = useModalsStore((s) => s.showTooltip);
  const hideTooltip = useModalsStore((s) => s.hideTooltip);
  const popoverOpenCount = useModalsStore((s) => s.popoverOpenCount);

  useEffect(() => {
    if (popoverOpenCount > 0 && timerRef.current) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  }, [popoverOpenCount]);

  useEffect(() => {
    return () => {
      if (timerRef.current) {
        clearTimeout(timerRef.current);
      }
    };
  }, []);

  const onMouseEnter = (e: React.MouseEvent<HTMLElement>) => {
    if (useModalsStore.getState().popoverOpenCount > 0) {
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    if (timerRef.current) {
      clearTimeout(timerRef.current);
    }
    timerRef.current = setTimeout(() => {
      showTooltip(label, rect.left + rect.width / 2, rect.bottom + 6);
    }, TOOLTIP_DELAY_MS);
  };

  const onMouseLeave = () => {
    if (timerRef.current) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    hideTooltip();
  };

  return { onMouseEnter, onMouseLeave, onMouseDown: onMouseLeave, onBlur: onMouseLeave };
}

export function TooltipPortal() {
  const tooltip = useModalsStore((s) => s.tooltip);
  const popoverOpenCount = useModalsStore((s) => s.popoverOpenCount);

  if (!tooltip || popoverOpenCount > 0) {
    return null;
  }

  const left = Math.min(
    Math.max(80, tooltip.x),
    typeof window !== "undefined" ? window.innerWidth - 80 : tooltip.x,
  );
  const top =
    typeof window !== "undefined" && tooltip.y > window.innerHeight - 36
      ? tooltip.y - 46
      : tooltip.y;

  return (
    <div
      id="studio-tooltip"
      role="tooltip"
      style={{
        left: `${left}px`,
        top: `${top}px`,
        background: "var(--chrome)",
        borderColor: "var(--border-strong)",
        color: "var(--text-bright)",
        transform: "translateX(-50%)",
      }}
      className="pointer-events-none fixed z-[90] max-w-[260px] rounded border px-2 py-1 text-[11px] font-medium shadow-lg"
    >
      {tooltip.text}
    </div>
  );
}
