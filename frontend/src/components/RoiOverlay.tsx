"use client";

import type { Rect } from "@/lib/types";

interface RoiOverlayProps {
  activeRegions: ReadonlyArray<{ rect: Rect; index: number }>;
  exclusions: ReadonlyArray<Rect>;
  selected: { kind: "region" | "exclusion"; index: number } | null;
  draftRect: Rect | null;
  drawExclusion: boolean;
  tool: string;
  onSelect: (sel: { kind: "region" | "exclusion"; index: number }) => void;
  onBeginDrag: (
    e: React.MouseEvent,
    mode: "move" | "resize",
    kind: "region" | "exclusion",
    index: number,
    handle: string,
    rect: Rect,
  ) => void;
}

export function RoiOverlay({
  activeRegions,
  exclusions,
  selected,
  draftRect,
  drawExclusion,
  tool,
  onSelect,
  onBeginDrag,
}: RoiOverlayProps) {
  return (
    <>
      {draftRect && (
        <div
          style={{
            left: `${draftRect.x * 100}%`,
            top: `${draftRect.y * 100}%`,
            width: `${draftRect.width * 100}%`,
            height: `${draftRect.height * 100}%`,
            borderColor: drawExclusion ? "#f59e0b" : "var(--studio)",
          }}
          className="roi-draft pointer-events-none absolute border-2 border-dashed bg-white/10"
        />
      )}

      {activeRegions.map(({ rect, index }) => {
        const isSel = selected?.kind === "region" && selected.index === index;
        return (
          <div
            key={`roi-${index}`}
            onMouseDown={(e) => {
              if (tool !== "select") {
                return;
              }
              e.stopPropagation();
              onSelect({ kind: "region", index });
              onBeginDrag(e, "move", "region", index, "", rect);
            }}
            style={{
              left: `${rect.x * 100}%`,
              top: `${rect.y * 100}%`,
              width: `${rect.width * 100}%`,
              height: `${rect.height * 100}%`,
              borderColor: isSel ? "var(--studio)" : "var(--roi)",
              background: isSel
                ? "color-mix(in srgb, var(--studio) 14%, transparent)"
                : "color-mix(in srgb, var(--roi) 10%, transparent)",
            }}
            className={`roi absolute border-2 ${isSel ? "selected" : ""}`}
          >
            <button
              type="button"
              aria-label={`Select region ${index + 1}`}
              aria-pressed={isSel}
              onClick={(e) => {
                e.stopPropagation();
                onSelect({ kind: "region", index });
              }}
              style={{
                background: isSel ? "var(--studio)" : "var(--roi)",
                color: "#fff",
              }}
              className="roi-pick num-tabular absolute -top-5 left-0 rounded-t px-1.5 py-0.5 text-[10px] font-semibold leading-none"
            >
              R{index + 1}
            </button>

            {isSel && (
              <>
                <span className="roi-guide pointer-events-none absolute -top-96 bottom-full left-0 w-px bg-[var(--guide-color)]/50" />
                <span className="roi-guide pointer-events-none absolute -top-96 bottom-full right-0 w-px bg-[var(--guide-color)]/50" />
                <span className="roi-guide pointer-events-none absolute -left-96 right-full top-0 h-px bg-[var(--guide-color)]/50" />
                <span className="roi-guide pointer-events-none absolute -left-96 right-full bottom-0 h-px bg-[var(--guide-color)]/50" />
                {["nw", "ne", "sw", "se", "n", "s", "e", "w"].map((h) => (
                  <div
                    key={h}
                    data-handle={h}
                    onMouseDown={(e) => {
                      e.stopPropagation();
                      onBeginDrag(e, "resize", "region", index, h, rect);
                    }}
                    style={{
                      borderColor: "var(--studio)",
                      left: h.includes("w")
                        ? -4
                        : h.includes("e")
                          ? "calc(100% - 4px)"
                          : "calc(50% - 4px)",
                      top: h.includes("n")
                        ? -4
                        : h.includes("s")
                          ? "calc(100% - 4px)"
                          : "calc(50% - 4px)",
                    }}
                    className="roi-handle absolute h-2 w-2 rounded-sm border bg-white"
                  />
                ))}
              </>
            )}
          </div>
        );
      })}

      {exclusions.map((rect, index) => {
        const isSel = selected?.kind === "exclusion" && selected.index === index;
        return (
          <div
            key={`ex-${index}`}
            onMouseDown={(e) => {
              if (tool !== "select" || e.button !== 0) {
                return;
              }
              e.stopPropagation();
              onSelect({ kind: "exclusion", index });
              onBeginDrag(e, "move", "exclusion", index, "", rect);
            }}
            onClick={(e) => {
              if (tool !== "select") {
                return;
              }
              e.stopPropagation();
              onSelect({ kind: "exclusion", index });
            }}
            style={{
              left: `${rect.x * 100}%`,
              top: `${rect.y * 100}%`,
              width: `${rect.width * 100}%`,
              height: `${rect.height * 100}%`,
              borderColor: "#f59e0b",
              background: "rgba(245, 158, 11, 0.16)",
            }}
            className={`roi excluded absolute border-2 border-dashed ${isSel ? "selected" : ""}`}
          >
            {isSel &&
              tool === "select" &&
              ["nw", "ne", "sw", "se", "n", "s", "e", "w"].map((h) => (
                <div
                  key={h}
                  data-handle={h}
                  onMouseDown={(e) => {
                    if (e.button !== 0) {
                      return;
                    }
                    e.stopPropagation();
                    onBeginDrag(e, "resize", "exclusion", index, h, rect);
                  }}
                  style={{
                    borderColor: "#f59e0b",
                    left: h.includes("w")
                      ? -4
                      : h.includes("e")
                        ? "calc(100% - 4px)"
                        : "calc(50% - 4px)",
                    top: h.includes("n")
                      ? -4
                      : h.includes("s")
                        ? "calc(100% - 4px)"
                        : "calc(50% - 4px)",
                  }}
                  className="roi-handle absolute h-2 w-2 rounded-sm border bg-white"
                />
              ))}
          </div>
        );
      })}
    </>
  );
}
