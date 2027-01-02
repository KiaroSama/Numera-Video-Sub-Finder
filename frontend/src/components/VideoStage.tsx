"use client";

import { Film, Upload } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api, isTauriAvailable } from "@/lib/ipc";
import { hexToRgbNorm, isRectActiveAt } from "@/lib/timecode";
import type { Rect } from "@/lib/types";
import { surfaceBgHex, usePreferencesStore } from "@/store/preferencesStore";
import { useStudioStore } from "@/store/studioStore";
import { RulersGuides } from "./RulersGuides";
import { RoiOverlay } from "./RoiOverlay";

interface DragState {
  mode: "move" | "resize" | "draw" | "pan" | "rotate" | "zoom-scrub";
  index: number;
  handle: string;
  isExclusion: boolean;
  startX: number;
  startY: number;
  origRect?: Rect;
  origPanX?: number;
  origPanY?: number;
  origRot?: number;
  origZoom?: number;
}

const SNAP_THRESHOLD = 0.015;

function snapValue(val: number, guides: Array<number>, enabled: boolean): number {
  if (!enabled) {
    return val;
  }
  for (const g of guides) {
    if (Math.abs(val - g) <= SNAP_THRESHOLD) {
      return g;
    }
  }
  return val;
}

interface VideoStageProps {
  onOpenVideo: () => void;
  onSeek: (targetMs: number, step?: number) => void;
}

export function VideoStage({ onOpenVideo, onSeek }: VideoStageProps) {
  const stageRef = useRef<HTMLDivElement>(null);
  const viewportRef = useRef<HTMLDivElement>(null);
  const frameBoxRef = useRef<HTMLDivElement>(null);
  const dragRef = useRef<DragState | null>(null);
  const rafRef = useRef<number | null>(null);

  const source = useStudioStore((s) => s.source);
  const config = useStudioStore((s) => s.config);
  const guides = useStudioStore((s) => s.guides);
  const rulersVisible = useStudioStore((s) => s.rulersVisible);
  const drawExclusion = useStudioStore((s) => s.drawExclusion);
  const tool = useStudioStore((s) => s.tool);
  const selected = useStudioStore((s) => s.selected);
  const setSelected = useStudioStore((s) => s.setSelected);
  const setRegions = useStudioStore((s) => s.setRegions);
  const setExclusions = useStudioStore((s) => s.setExclusions);
  const commitSnapshot = useStudioStore((s) => s.commitSnapshot);
  const patchConfig = useStudioStore((s) => s.patchConfig);
  const currentTimeMs = useStudioStore((s) => s.currentTimeMs);
  const displayedTimeMs = useStudioStore((s) => s.displayedTimeMs);
  const frameDurationMs = useStudioStore((s) => s.frameDurationMs);
  const previewBusy = useStudioStore((s) => s.previewBusy);
  const previewZoom = useStudioStore((s) => s.previewZoom);
  const setPreviewZoom = useStudioStore((s) => s.setPreviewZoom);
  const panX = useStudioStore((s) => s.panX);
  const panY = useStudioStore((s) => s.panY);
  const setPan = useStudioStore((s) => s.setPan);
  const resetView = useStudioStore((s) => s.resetView);
  const wgpu = useStudioStore((s) => s.wgpu);
  const frameUrl = useStudioStore((s) => s.frameUrl);
  const frameWidth = useStudioStore((s) => s.frameWidth);
  const frameHeight = useStudioStore((s) => s.frameHeight);
  const isDraggingFile = useStudioStore((s) => s.isDraggingFile);

  const prefs = usePreferencesStore((s) => s.saved);
  const [altHeld, setAltHeld] = useState(false);
  const [stagePadTop, setStagePadTop] = useState(0);
  const [draftRect, setDraftRect] = useState<Rect | null>(null);
  const [zoomHud, setZoomHud] = useState<number | null>(null);
  const [vpSize, setVpSize] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const dragBeforeRef = useRef<{ regions: Array<Rect>; exclusions: Array<Rect> } | null>(null);
  const dragMutatedRef = useRef(false);

  useEffect(() => {
    const vp = viewportRef.current;
    if (!vp) {
      return;
    }
    const measure = () => {
      setVpSize({ w: vp.offsetWidth, h: vp.offsetHeight });
    };
    measure();
    window.addEventListener("resize", measure);
    if (typeof ResizeObserver === "function") {
      const ro = new ResizeObserver(measure);
      ro.observe(vp);
      return () => {
        ro.disconnect();
        window.removeEventListener("resize", measure);
      };
    }
    return () => window.removeEventListener("resize", measure);
  }, []);

  useEffect(() => {
    if (previewZoom === "fit" && viewportRef.current) {
      viewportRef.current.scrollLeft = 0;
      viewportRef.current.scrollTop = 0;
    }
  }, [previewZoom]);

  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (e.key === "Alt") {
        setAltHeld(true);
      }
    };
    const up = (e: KeyboardEvent) => {
      if (e.key === "Alt") {
        setAltHeld(false);
      }
    };
    const blur = () => setAltHeld(false);
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("blur", blur);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("blur", blur);
    };
  }, []);

  useEffect(() => {
    if (!wgpu.active || !isTauriAvailable()) {
      return;
    }
    const syncNow = () => {
      const el = stageRef.current;
      if (!el) {
        return;
      }
      const r = el.getBoundingClientRect();
      const [bg_r, bg_g, bg_b] = hexToRgbNorm(surfaceBgHex(prefs));
      api
        .syncWgpuViewport({
          x: r.left * window.devicePixelRatio,
          y: r.top * window.devicePixelRatio,
          width: r.width * window.devicePixelRatio,
          height: r.height * window.devicePixelRatio,
          window_width: window.innerWidth * window.devicePixelRatio,
          window_height: window.innerHeight * window.devicePixelRatio,
          zoom: previewZoom === "fit" ? 1 : previewZoom,
          pan_x: panX * window.devicePixelRatio,
          pan_y: panY * window.devicePixelRatio,
          rotation_deg: config.rotation_deg,
          bg_r,
          bg_g,
          bg_b,
          visible: Boolean(source),
        })
        .catch(() => {});
    };
    syncNow();
    const ro = new ResizeObserver(() => {
      if (rafRef.current) {
        cancelAnimationFrame(rafRef.current);
      }
      rafRef.current = requestAnimationFrame(syncNow);
    });
    if (stageRef.current) {
      ro.observe(stageRef.current);
    }
    window.addEventListener("resize", syncNow);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", syncNow);
      if (rafRef.current) {
        cancelAnimationFrame(rafRef.current);
      }
    };
  }, [wgpu.active, previewZoom, panX, panY, config.rotation_deg, prefs, source]);

  const hGuides = guides.filter((g) => g.horizontal).map((g) => g.position);
  const vGuides = guides.filter((g) => !g.horizontal).map((g) => g.position);

  const cursorClass =
    tool === "hand"
      ? "grab"
      : tool === "rotate"
        ? "ew-resize"
        : tool === "region"
          ? "crosshair"
          : tool === "zoom"
            ? altHeld
              ? "zoom-out"
              : "zoom-in"
            : "default";

  const normalizedPoint = (clientX: number, clientY: number): [number, number] | null => {
    const box = frameBoxRef.current?.getBoundingClientRect();
    if (!box || box.width < 1 || box.height < 1) {
      return null;
    }
    return [
      Math.max(0, Math.min(1, (clientX - box.left) / box.width)),
      Math.max(0, Math.min(1, (clientY - box.top) / box.height)),
    ];
  };

  const onFrameMouseDown = (e: React.MouseEvent<HTMLDivElement>) => {
    if (e.button !== 0 || !source) {
      return;
    }
    if (tool === "zoom") {
      e.preventDefault();
      dragRef.current = {
        mode: "zoom-scrub",
        index: -1,
        handle: "",
        isExclusion: false,
        startX: e.clientX,
        startY: e.clientY,
        origZoom: previewZoom === "fit" ? 1 : previewZoom,
      };
      return;
    }
    if (tool === "hand") {
      const vp = viewportRef.current;
      dragRef.current = {
        mode: "pan",
        index: -1,
        handle: "",
        isExclusion: false,
        startX: e.clientX,
        startY: e.clientY,
        origPanX: vp ? vp.scrollLeft : panX,
        origPanY: vp ? vp.scrollTop : panY,
      };
      return;
    }
    if (tool === "rotate") {
      dragRef.current = {
        mode: "rotate",
        index: -1,
        handle: "",
        isExclusion: false,
        startX: e.clientX,
        startY: e.clientY,
        origRot: config.rotation_deg,
      };
      return;
    }
    if (tool === "region") {
      const pt = normalizedPoint(e.clientX, e.clientY);
      if (!pt) {
        return;
      }
      const startRect: Rect = {
        x: snapValue(pt[0], vGuides, prefs.snap_to_guides),
        y: snapValue(pt[1], hGuides, prefs.snap_to_guides),
        width: 0.01,
        height: 0.01,
      };
      setDraftRect(startRect);
      dragRef.current = {
        mode: "draw",
        index: drawExclusion ? config.exclusions.length : config.regions.length,
        handle: "se",
        isExclusion: drawExclusion,
        startX: e.clientX,
        startY: e.clientY,
        origRect: startRect,
      };
    }
  };

  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      const d = dragRef.current;
      if (!d) {
        return;
      }
      if (d.mode === "zoom-scrub") {
        const dx = e.clientX - d.startX;
        if (Math.abs(dx) <= 2) {
          return;
        }
        const factor = Math.pow(2, dx / 180);
        const next = Math.max(0.01, Math.min(100, (d.origZoom ?? 1) * factor));
        setPreviewZoom(next);
        setZoomHud(Math.round(next * 100));
        return;
      }
      if (d.mode === "pan") {
        const dx = e.clientX - d.startX;
        const dy = e.clientY - d.startY;
        const vp = viewportRef.current;
        if (vp) {
          vp.scrollLeft = Math.max(0, (d.origPanX ?? 0) - dx);
          vp.scrollTop = Math.max(0, (d.origPanY ?? 0) - dy);
        }
        setPan((d.origPanX ?? 0) + dx, (d.origPanY ?? 0) + dy);
        return;
      }
      if (d.mode === "rotate") {
        const delta = (e.clientX - d.startX) * 0.4;
        const rot = Math.max(-180, Math.min(180, Math.round(((d.origRot ?? 0) + delta) * 10) / 10));
        patchConfig({ rotation_deg: rot }, false);
        return;
      }
      const box = frameBoxRef.current?.getBoundingClientRect();
      if (!box || box.width < 1 || box.height < 1 || !d.origRect) {
        return;
      }
      const dx = (e.clientX - d.startX) / box.width;
      const dy = (e.clientY - d.startY) / box.height;
      const orig = d.origRect;

      if (d.mode === "draw") {
        const pt = normalizedPoint(e.clientX, e.clientY);
        if (!pt) {
          return;
        }
        const sx = snapValue(pt[0], vGuides, prefs.snap_to_guides);
        const sy = snapValue(pt[1], hGuides, prefs.snap_to_guides);
        setDraftRect({
          x: Math.min(orig.x, sx),
          y: Math.min(orig.y, sy),
          width: Math.max(0.01, Math.abs(sx - orig.x)),
          height: Math.max(0.01, Math.abs(sy - orig.y)),
        });
        return;
      }

      const r = { ...orig };
      if (d.mode === "move") {
        r.x = snapValue(
          Math.max(0, Math.min(1 - r.width, orig.x + dx)),
          vGuides.filter((guide) => guide >= 0 && guide <= 1 - r.width),
          prefs.snap_to_guides,
        );
        r.y = snapValue(
          Math.max(0, Math.min(1 - r.height, orig.y + dy)),
          hGuides.filter((guide) => guide >= 0 && guide <= 1 - r.height),
          prefs.snap_to_guides,
        );
      } else {
        // Resize with optional Shift (aspect lock) and Alt (symmetric center resize).
        let nx = orig.x;
        let ny = orig.y;
        let nw = orig.width;
        let nh = orig.height;
        if (d.handle.includes("e")) {
          nw = Math.max(0.02, orig.width + dx);
        }
        if (d.handle.includes("s")) {
          nh = Math.max(0.02, orig.height + dy);
        }
        if (d.handle.includes("w")) {
          const right = orig.x + orig.width;
          nx = Math.max(0, Math.min(right - 0.02, orig.x + dx));
          nw = right - nx;
        }
        if (d.handle.includes("n")) {
          const bottom = orig.y + orig.height;
          ny = Math.max(0, Math.min(bottom - 0.02, orig.y + dy));
          nh = bottom - ny;
        }
        if (e.shiftKey && orig.width > 0 && orig.height > 0) {
          const scale = Math.min(nw / orig.width, nh / orig.height);
          nw = Math.max(0.02, orig.width * scale);
          nh = Math.max(0.02, orig.height * scale);
          if (d.handle.includes("w")) {
            nx = orig.x + orig.width - nw;
          }
          if (d.handle.includes("n")) {
            ny = orig.y + orig.height - nh;
          }
        }
        if (e.altKey) {
          const cx = orig.x + orig.width / 2;
          const cy = orig.y + orig.height / 2;
          const halfW = Math.min(cx, 1 - cx, Math.max(0.01, nw / 2));
          const halfH = Math.min(cy, 1 - cy, Math.max(0.01, nh / 2));
          nx = cx - halfW;
          ny = cy - halfH;
          nw = halfW * 2;
          nh = halfH * 2;
        }
        r.x = Math.max(0, Math.min(1 - 0.02, nx));
        r.y = Math.max(0, Math.min(1 - 0.02, ny));
        r.width = Math.max(0.02, Math.min(1 - r.x, nw));
        r.height = Math.max(0.02, Math.min(1 - r.y, nh));
      }

      const st = useStudioStore.getState();
      dragMutatedRef.current = true;
      if (d.isExclusion) {
        const list = [...st.config.exclusions];
        list[d.index] = r;
        setExclusions(list, false);
      } else {
        const list = [...st.config.regions];
        list[d.index] = r;
        setRegions(list, false);
      }
    };

    const onUp = (e: MouseEvent) => {
      const d = dragRef.current;
      dragRef.current = null;
      if (!d) {
        return;
      }
      if (d.mode === "zoom-scrub") {
        setZoomHud(null);
        return;
      }
      if ((d.mode === "move" || d.mode === "resize") && dragBeforeRef.current) {
        const before = dragBeforeRef.current;
        dragBeforeRef.current = null;
        if (dragMutatedRef.current) {
          dragMutatedRef.current = false;
          commitSnapshot(
            d.isExclusion ? { exclusions: before.exclusions } : { regions: before.regions },
          );
        }
        return;
      }
      if (d.mode === "draw" && d.origRect) {
        const pt = normalizedPoint(e.clientX, e.clientY);
        const sx = pt ? snapValue(pt[0], vGuides, prefs.snap_to_guides) : d.origRect.x + 0.1;
        const sy = pt ? snapValue(pt[1], hGuides, prefs.snap_to_guides) : d.origRect.y + 0.1;
        const finalRect: Rect = {
          x: Math.min(d.origRect.x, sx),
          y: Math.min(d.origRect.y, sy),
          width: Math.max(0.02, Math.abs(sx - d.origRect.x)),
          height: Math.max(0.02, Math.abs(sy - d.origRect.y)),
        };
        setDraftRect(null);
        const st = useStudioStore.getState();
        if (d.isExclusion) {
          const next = [...st.config.exclusions, finalRect];
          setExclusions(next, true);
          setSelected({ kind: "exclusion", index: next.length - 1 });
        } else {
          const next = [...st.config.regions, finalRect];
          setRegions(next, true);
          setSelected({ kind: "region", index: next.length - 1 });
        }
      }
    };

    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [
    commitSnapshot,
    hGuides,
    vGuides,
    prefs.snap_to_guides,
    patchConfig,
    setExclusions,
    setPan,
    setPreviewZoom,
    setRegions,
    setSelected,
  ]);

  const activeRegions = config.regions
    .map((rect, index) => ({ rect, index }))
    .filter(({ rect }) => isRectActiveAt(rect, currentTimeMs));

  const isOcrInverted = config.timeline.some(
    (s) => s.enabled && s.invert && currentTimeMs >= s.start_ms && currentTimeMs <= s.end_ms,
  );

  const zoomPct = previewZoom === "fit" ? 100 : previewZoom * 100;
  const mediaAspect =
    source && source.media.width > 0 && source.media.height > 0
      ? source.media.width / source.media.height
      : frameWidth > 0 && frameHeight > 0
        ? frameWidth / frameHeight
        : 16 / 9;
  const fitW =
    vpSize.w > 0 && vpSize.h > 0 ? Math.floor(Math.min(vpSize.w, vpSize.h * mediaAspect)) : 0;
  const fitH = fitW > 0 ? Math.floor(fitW / mediaAspect) : 0;
  const frameWidthCss = fitW > 0 ? `${(fitW * zoomPct) / 100}px` : `${zoomPct}%`;
  const frameHeightCss = fitH > 0 ? `${(fitH * zoomPct) / 100}px` : undefined;

  const onTopResizerKey = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Home") {
      e.preventDefault();
      setStagePadTop(0);
    } else if (e.key === "End") {
      e.preventDefault();
      setStagePadTop(160);
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setStagePadTop((v) => Math.min(160, v + 16));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setStagePadTop((v) => Math.max(0, v - 16));
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
      {/* Slim video metadata bar */}
      <div
        style={{ background: "var(--bg)", borderColor: "var(--border)" }}
        className="source-line flex h-7 shrink-0 items-center justify-between gap-3 border-b px-3 text-[11px]"
      >
        <div className="flex min-w-0 items-center gap-2 truncate">
          <Film className="h-3.5 w-3.5 shrink-0 text-[var(--muted)]" />
          <strong className="truncate font-medium text-[var(--text-bright)]">
            {source ? source.name : "No video loaded"}
          </strong>
        </div>
        {source && (
          <div className="num-tabular flex shrink-0 items-center gap-2 text-[var(--muted)]">
            <span>
              {source.media.width} × {source.media.height}
            </span>
            {source.media.fps ? <span>· {source.media.fps.toFixed(2)} fps</span> : null}
            <span>· {source.media.codec}</span>
            {config.rotation_deg !== 0 && <span>· {config.rotation_deg.toFixed(1)}°</span>}
            {wgpu.active && (
              <span
                style={{ background: "var(--studio-soft)", color: "var(--studio-text)" }}
                className="rounded px-1.5 py-0.5 text-[10px] font-semibold"
              >
                {wgpu.backend.toUpperCase()}
              </span>
            )}
          </div>
        )}
      </div>

      <div
        id="extract-video-stage"
        className={`relative flex min-h-0 flex-1 flex-col overflow-hidden ${wgpu.active && source ? "wgpu-stage-cutout" : ""}`}
        style={{
          paddingTop: `${stagePadTop}px`,
          background: wgpu.active && source ? "transparent" : "var(--pasteboard)",
        }}
      >
        <div
          role="separator"
          tabIndex={0}
          aria-orientation="horizontal"
          aria-label="Adjust top stage padding"
          aria-valuemin={0}
          aria-valuemax={160}
          aria-valuenow={stagePadTop}
          onKeyDown={onTopResizerKey}
          className="stage-resizer-top h-1 shrink-0 cursor-row-resize bg-transparent hover:bg-[var(--studio)]/50"
        />

        <div
          ref={stageRef}
          aria-busy={previewBusy ? "true" : "false"}
          data-displayed-time-ms={displayedTimeMs ?? ""}
          data-frame-duration-ms={frameDurationMs}
          data-native-video="false"
          className={`preview-shell relative flex min-h-[160px] flex-1 overflow-hidden ${rulersVisible ? "has-rulers" : ""}`}
        >
          <RulersGuides frameBoxRef={frameBoxRef} />

          <div
            ref={viewportRef}
            tabIndex={0}
            onDoubleClick={() => {
              if (tool === "hand") {
                resetView();
              }
            }}
            style={{ cursor: cursorClass }}
            className={`preview-viewport relative flex min-h-0 flex-1 overflow-auto ${
              rulersVisible ? "ml-5 mt-5" : ""
            }`}
          >
            {!source ? (
              <button
                type="button"
                onClick={onOpenVideo}
                style={{
                  background: "var(--surface)",
                  borderColor: "var(--strong-border)",
                  color: "var(--text)",
                }}
                className="m-auto flex flex-col items-center justify-center gap-2 rounded-xl border border-dashed px-10 py-8 text-xs transition-colors hover:border-[var(--studio)]"
              >
                <Upload className="h-6 w-6 text-[var(--studio-text)]" />
                <span className="font-semibold text-[var(--text-bright)]">
                  Open or drop a video file
                </span>
                <span className="text-[11px] text-[var(--muted)]">
                  MP4, MKV, MOV, AVI, WebM · GPU accelerated
                </span>
              </button>
            ) : (
              <div
                ref={frameBoxRef}
                onMouseDown={onFrameMouseDown}
                data-ocr-inverted={isOcrInverted ? "true" : "false"}
                style={
                  {
                    "--zoom-width": `${zoomPct}%`,
                    "--frame-ratio": String(mediaAspect),
                    width: frameWidthCss,
                    height: frameHeightCss,
                    maxWidth: previewZoom === "fit" ? "100%" : undefined,
                    maxHeight: previewZoom === "fit" ? "100%" : undefined,
                    margin: "auto",
                    aspectRatio: String(mediaAspect),
                    transform:
                      config.rotation_deg !== 0 ? `rotate(${config.rotation_deg}deg)` : undefined,
                  } as React.CSSProperties
                }
                className="frame editable relative shrink-0 select-none"
              >
                {!wgpu.active && frameUrl && (
                  <img
                    src={frameUrl}
                    alt="Video preview frame"
                    draggable={false}
                    style={{ filter: "none", opacity: 1 }}
                    className="source-frame block h-full w-full object-contain"
                  />
                )}

                <RoiOverlay
                  activeRegions={activeRegions}
                  exclusions={config.exclusions}
                  selected={selected}
                  draftRect={draftRect}
                  drawExclusion={drawExclusion}
                  tool={tool}
                  onSelect={setSelected}
                  onBeginDrag={(e, mode, index, handle, rect) => {
                    const st = useStudioStore.getState();
                    dragBeforeRef.current = {
                      regions: st.config.regions.map((item) => ({ ...item })),
                      exclusions: st.config.exclusions.map((item) => ({ ...item })),
                    };
                    dragMutatedRef.current = false;
                    dragRef.current = {
                      mode,
                      index,
                      handle,
                      isExclusion: false,
                      startX: e.clientX,
                      startY: e.clientY,
                      origRect: rect,
                    };
                  }}
                />
              </div>
            )}

            {zoomHud !== null && (
              <div
                style={{ background: "var(--chrome)", borderColor: "var(--strong-border)" }}
                className="zoom-hud num-tabular pointer-events-none absolute right-4 top-4 z-40 rounded border px-2 py-1 text-xs font-semibold text-[var(--text-bright)] shadow-lg"
              >
                {zoomHud}%
              </div>
            )}
          </div>

          {isDraggingFile && (
            <div className="pointer-events-none absolute inset-3 z-40 flex items-center justify-center rounded-xl border-2 border-dashed border-[var(--studio)] bg-black/55 backdrop-blur-sm">
              <span className="text-sm font-semibold text-white">Drop video to open</span>
            </div>
          )}
        </div>

        <div
          role="separator"
          aria-orientation="horizontal"
          className="stage-resizer-bottom h-1 shrink-0 bg-transparent"
        />
      </div>

      <div className="sr-only">
        <button type="button" onClick={() => onSeek(currentTimeMs, 1)}>
          Step forward
        </button>
      </div>
    </div>
  );
}
