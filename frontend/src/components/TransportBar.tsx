"use client";

import {
  ArrowDown,
  ArrowRight,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  Gauge,
  Pause,
  Play,
  Square,
  Volume2,
  VolumeX,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { PREVIEW_ZOOM_OPTIONS } from "@/lib/constants";
import { useNativeInput } from "@/lib/nativeInput";
import { formatTimecode, parseTimecode } from "@/lib/timecode";
import { useModalsStore } from "@/store/modalsStore";
import { useStudioStore } from "@/store/studioStore";
import { ZoomControl } from "./CustomSelect";
import { useTooltipEvents } from "./TooltipPortal";

const SPEED_PRESETS = [0.25, 0.5, 1, 2, 4, 10] as const;

function formatRate(rate: number): string {
  return `${Number(rate.toFixed(2))}×`;
}

interface TransportBarProps {
  onSeek: (targetMs: number, step?: number) => void;
  onTogglePlay: () => void;
  onStop: () => void;
  onManualSeek: (targetMs: number) => void;
}

export function TransportBar({ onSeek, onTogglePlay, onStop, onManualSeek }: TransportBarProps) {
  const source = useStudioStore((s) => s.source);
  const config = useStudioStore((s) => s.config);
  const currentTimeMs = useStudioStore((s) => s.currentTimeMs);
  const isPlaying = useStudioStore((s) => s.isPlaying);
  const playbackRate = useStudioStore((s) => s.playbackRate);
  const setPlaybackRate = useStudioStore((s) => s.setPlaybackRate);
  const muted = useStudioStore((s) => s.muted);
  const setMuted = useStudioStore((s) => s.setMuted);
  const previewZoom = useStudioStore((s) => s.previewZoom);
  const setPreviewZoom = useStudioStore((s) => s.setPreviewZoom);
  const setPan = useStudioStore((s) => s.setPan);
  const panX = useStudioStore((s) => s.panX);
  const panY = useStudioStore((s) => s.panY);
  const pushPopover = useModalsStore((s) => s.pushPopover);
  const popPopover = useModalsStore((s) => s.popPopover);

  const [speedOpen, setSpeedOpen] = useState(false);
  const [editingTime, setEditingTime] = useState(false);
  const [timeDraft, setTimeDraft] = useState("");
  const [hoverMs, setHoverMs] = useState<number | null>(null);
  const speedRef = useRef<HTMLDivElement>(null);
  const timeInputRef = useRef<HTMLInputElement>(null);

  const durationMs = source?.media.duration_ms ?? 0;
  const maxSeekMs = Math.max(0, durationMs > 0 ? durationMs - 1 : 0);
  const fps = source?.media.fps && source.media.fps > 0 ? source.media.fps : 24;
  const frameMs = 1000 / fps;
  const zoomNumericPct = previewZoom === "fit" ? 100 : Math.round(previewZoom * 100);
  const zoomSelectValue = previewZoom === "fit" ? "fit" : String(zoomNumericPct);
  const zoomLabel = previewZoom === "fit" ? "Fit · 100%" : `${zoomNumericPct}%`;

  const playheadPct = maxSeekMs > 0 ? Math.min(100, (currentTimeMs / maxSeekMs) * 100) : 0;
  const rangeInPct = maxSeekMs > 0 ? Math.min(100, (config.start_ms / maxSeekMs) * 100) : 0;
  const rangeOutPct =
    maxSeekMs > 0 && config.end_ms !== null
      ? Math.min(100, (config.end_ms / maxSeekMs) * 100)
      : 100;

  const scrubRef = useNativeInput<HTMLInputElement>((val) => {
    const parsed = Number(val);
    if (Number.isFinite(parsed)) {
      onManualSeek(Math.max(0, Math.min(maxSeekMs || parsed, parsed)));
    }
  });

  const speedSliderRef = useNativeInput<HTMLInputElement>((val) => {
    const parsed = Number(val);
    if (Number.isFinite(parsed)) {
      setPlaybackRate(Math.max(0.1, Math.min(10, parsed)));
    }
  });

  const back10Tip = useTooltipEvents("Back 10 frames (Shift+Left)");
  const back1Tip = useTooltipEvents("Previous frame (Left)");
  const playTip = useTooltipEvents(isPlaying ? "Pause (Space)" : "Play (Space)");
  const stopTip = useTooltipEvents("Stop and return to start");
  const fwd1Tip = useTooltipEvents("Next frame (Right)");
  const fwd10Tip = useTooltipEvents("Forward 10 frames (Shift+Right)");

  useEffect(() => {
    if (!speedOpen) {
      return;
    }
    pushPopover();
    const onDown = (e: MouseEvent) => {
      if (speedRef.current && !speedRef.current.contains(e.target as Node)) {
        setSpeedOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setSpeedOpen(false);
      }
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      popPopover();
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [speedOpen, pushPopover, popPopover]);

  useEffect(() => {
    if (editingTime) {
      requestAnimationFrame(() => {
        timeInputRef.current?.focus();
        timeInputRef.current?.select();
      });
    }
  }, [editingTime]);

  const commitTime = () => {
    setEditingTime(false);
    const parsed = parseTimecode(timeDraft);
    if (parsed !== null) {
      const clamped = Math.max(0, Math.min(maxSeekMs || parsed, parsed));
      onManualSeek(clamped);
    }
  };

  const disabled = !source;

  return (
    <div
      id="preview-transport"
      style={{
        background: "var(--chrome)",
        borderColor: "var(--border)",
      }}
      className="transport flex shrink-0 flex-col border-t"
    >
      {/* Slim scrub track above buttons */}
      <div className="transport-scrub relative flex h-5 items-center px-3">
        <input
          id="preview-timeline"
          ref={scrubRef}
          type="range"
          min={0}
          max={maxSeekMs || 100}
          value={Math.min(currentTimeMs, maxSeekMs || 100)}
          disabled={disabled}
          aria-label="Preview timeline"
          onChange={(e) => onManualSeek(Number(e.target.value))}
          onPointerMove={(e) => {
            if (!durationMs) {
              return;
            }
            const rect = e.currentTarget.getBoundingClientRect();
            const ratio = Math.max(
              0,
              Math.min(1, (e.clientX - rect.left) / Math.max(1, rect.width)),
            );
            setHoverMs(Math.round(ratio * durationMs));
          }}
          onPointerLeave={() => setHoverMs(null)}
          style={
            {
              "--playhead": `${playheadPct.toFixed(2)}%`,
              "--range-in": `${rangeInPct.toFixed(2)}%`,
              "--range-out": `${rangeOutPct.toFixed(2)}%`,
            } as React.CSSProperties
          }
          className="h-1.5 w-full cursor-pointer accent-[var(--studio)]"
        />
        {hoverMs !== null && (
          <div
            id="scrub-preview"
            style={{
              background: "var(--surface)",
              borderColor: "var(--strong-border)",
              color: "var(--text-bright)",
            }}
            className="pointer-events-none absolute -top-7 left-1/2 z-40 -translate-x-1/2 rounded border px-2 py-0.5 text-[10px] shadow-lg"
          >
            <span className="scrub-preview-time num-tabular">{formatTimecode(hoverMs)}</span>
          </div>
        )}
      </div>

      <div className="flex h-10 items-center justify-between gap-1.5 px-2 pb-1">
        {/* Left: Timecode display with clean unslashed tabular lining numerals (#37) */}
        <div className="flex min-w-0 shrink items-center gap-1.5">
          {editingTime ? (
            <input
              ref={timeInputRef}
              type="text"
              value={timeDraft}
              aria-label="Jump to timecode"
              onChange={(e) => setTimeDraft(e.target.value)}
              onBlur={commitTime}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  commitTime();
                }
                if (e.key === "Escape") {
                  setEditingTime(false);
                }
              }}
              style={{
                background: "var(--input)",
                borderColor: "var(--studio)",
                color: "var(--text-bright)",
              }}
              className="num-tabular h-6 w-[112px] rounded border px-1.5 text-[12px] font-medium outline-none"
            />
          ) : (
            <button
              type="button"
              disabled={disabled}
              onClick={() => {
                setTimeDraft(formatTimecode(currentTimeMs));
                setEditingTime(true);
              }}
              title="Click to jump to a timecode"
              style={{ color: "var(--text-bright)" }}
              className="num-tabular rounded px-1.5 py-0.5 text-[12px] font-semibold transition-colors hover:bg-[var(--surface-2)] disabled:opacity-45"
            >
              {formatTimecode(currentTimeMs)}
            </button>
          )}
          <span className="num-tabular hidden text-[12px] text-[var(--muted)] xl:inline">/</span>
          <span className="num-tabular hidden text-[12px] text-[var(--muted)] xl:inline">
            {formatTimecode(durationMs)}
          </span>
        </div>

        {/* Center: Clean NLE transport cluster */}
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            disabled={disabled}
            aria-label="Back 10 frames"
            onClick={() => onSeek(Math.max(0, currentTimeMs - Math.round(frameMs * 10)), 0)}
            {...back10Tip}
            style={{
              color: "var(--text)",
              background: "var(--surface-2)",
              borderColor: "var(--border)",
            }}
            className="flex h-7 items-center gap-0.5 rounded-md border px-2 text-[11px] font-medium transition-colors hover:border-[var(--strong-border)] hover:text-[var(--text-bright)] disabled:opacity-35"
          >
            <ChevronsLeft className="h-3.5 w-3.5" />
            <span className="num-tabular hidden sm:inline">10</span>
          </button>

          <button
            type="button"
            data-testid="previous-frame"
            disabled={disabled}
            aria-label="Previous frame"
            onClick={() => onSeek(currentTimeMs, -1)}
            {...back1Tip}
            style={{
              color: "var(--text)",
              background: "var(--surface-2)",
              borderColor: "var(--border)",
            }}
            className="flex h-7 w-7 items-center justify-center rounded-md border transition-colors hover:border-[var(--strong-border)] hover:text-[var(--text-bright)] disabled:opacity-35"
          >
            <ChevronLeft className="h-4 w-4" />
          </button>

          <button
            id="preview-play"
            type="button"
            disabled={disabled}
            aria-label={isPlaying ? "Pause" : "Play"}
            aria-pressed={isPlaying}
            onClick={onTogglePlay}
            {...playTip}
            style={{
              background: "var(--studio)",
              color: "var(--on-accent)",
              boxShadow: "0 1px 6px rgba(0, 0, 0, 0.35)",
            }}
            className="flex h-8 w-8 items-center justify-center rounded-full transition-transform hover:scale-105 hover:brightness-110 active:scale-95 disabled:opacity-35"
          >
            {isPlaying ? (
              <Pause className="h-3.5 w-3.5 fill-current" />
            ) : (
              <Play className="ml-0.5 h-3.5 w-3.5 fill-current" />
            )}
          </button>

          <button
            id="preview-stop"
            type="button"
            disabled={disabled}
            aria-label="Stop"
            onClick={onStop}
            {...stopTip}
            style={{
              color: "var(--text)",
              background: "var(--surface-2)",
              borderColor: "var(--border)",
            }}
            className="flex h-7 w-7 items-center justify-center rounded-md border transition-colors hover:border-[var(--strong-border)] hover:text-[var(--text-bright)] disabled:opacity-35"
          >
            <Square className="h-3 w-3 fill-current" />
          </button>

          <button
            type="button"
            data-testid="next-frame"
            disabled={disabled}
            aria-label="Next frame"
            onClick={() => onSeek(currentTimeMs, 1)}
            {...fwd1Tip}
            style={{
              color: "var(--text)",
              background: "var(--surface-2)",
              borderColor: "var(--border)",
            }}
            className="flex h-7 w-7 items-center justify-center rounded-md border transition-colors hover:border-[var(--strong-border)] hover:text-[var(--text-bright)] disabled:opacity-35"
          >
            <ChevronRight className="h-4 w-4" />
          </button>

          <button
            type="button"
            disabled={disabled}
            aria-label="Forward 10 frames"
            onClick={() => onSeek(Math.min(maxSeekMs, currentTimeMs + Math.round(frameMs * 10)), 0)}
            {...fwd10Tip}
            style={{
              color: "var(--text)",
              background: "var(--surface-2)",
              borderColor: "var(--border)",
            }}
            className="flex h-7 items-center gap-0.5 rounded-md border px-2 text-[11px] font-medium transition-colors hover:border-[var(--strong-border)] hover:text-[var(--text-bright)] disabled:opacity-35"
          >
            <span className="num-tabular hidden sm:inline">10</span>
            <ChevronsRight className="h-3.5 w-3.5" />
          </button>
        </div>

        {/* Right: Audio, Speed, and Double-click Editable Preview Zoom (#33) */}
        <div className="flex min-w-0 shrink items-center justify-end gap-1.5">
          {previewZoom !== "fit" && (
            <>
              <button
                type="button"
                aria-label="Pan preview right"
                onClick={() => {
                  const vp = document.querySelector<HTMLElement>(".preview-viewport");
                  if (vp) {
                    vp.scrollLeft += 60;
                  }
                  setPan(panX - 60, panY);
                }}
                style={{
                  background: "var(--surface-2)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
                className="flex h-6 w-5 items-center justify-center rounded border hover:border-[var(--strong-border)] hover:text-[var(--text-bright)]"
              >
                <ArrowRight className="h-3 w-3" />
              </button>
              <button
                type="button"
                aria-label="Pan preview down"
                onClick={() => {
                  const vp = document.querySelector<HTMLElement>(".preview-viewport");
                  if (vp) {
                    vp.scrollTop += 60;
                  }
                  setPan(panX, panY - 60);
                }}
                style={{
                  background: "var(--surface-2)",
                  borderColor: "var(--border)",
                  color: "var(--text)",
                }}
                className="flex h-6 w-5 items-center justify-center rounded border hover:border-[var(--strong-border)] hover:text-[var(--text-bright)]"
              >
                <ArrowDown className="h-3 w-3" />
              </button>
            </>
          )}

          <button
            id="preview-audio"
            type="button"
            aria-label={muted ? "Unmute preview audio" : "Mute preview audio"}
            aria-pressed={muted}
            onClick={() => setMuted(!muted)}
            style={{ color: muted ? "var(--muted)" : "var(--text)" }}
            className="flex h-6 w-6 items-center justify-center rounded hover:bg-[var(--surface-2)]"
          >
            {muted ? <VolumeX className="h-3.5 w-3.5" /> : <Volume2 className="h-3.5 w-3.5" />}
          </button>

          <div ref={speedRef} className="relative">
            <button
              id="playback-rate"
              type="button"
              aria-haspopup="dialog"
              aria-expanded={speedOpen}
              onClick={() => setSpeedOpen((v) => !v)}
              style={{
                background: "var(--input)",
                borderColor: speedOpen ? "var(--studio)" : "var(--strong-border)",
                color: "var(--text)",
              }}
              className="num-tabular flex h-6 items-center gap-1 rounded border px-1.5 text-[11px] font-medium"
            >
              <Gauge className="h-3 w-3 opacity-75" />
              <span>{formatRate(playbackRate)}</span>
            </button>

            {speedOpen && (
              <div
                id="speed-popover"
                role="dialog"
                aria-label="Playback speed"
                style={{ background: "var(--surface)", borderColor: "var(--strong-border)" }}
                className="absolute bottom-full right-0 z-50 mb-1.5 w-52 rounded-md border p-3 shadow-2xl"
              >
                <div className="mb-2 flex items-center justify-between text-xs">
                  <span className="font-medium">Speed</span>
                  <span
                    id="playback-rate-value"
                    className="num-tabular font-semibold text-[var(--studio-text)]"
                  >
                    {formatRate(playbackRate)}
                  </span>
                </div>
                <input
                  id="playback-rate-slider"
                  ref={speedSliderRef}
                  type="range"
                  min={0.1}
                  max={10}
                  step={0.05}
                  value={playbackRate}
                  onChange={(e) => setPlaybackRate(Number(e.target.value))}
                  className="w-full accent-[var(--studio)]"
                />
                <div className="speed-presets mt-2 grid grid-cols-3 gap-1">
                  {SPEED_PRESETS.map((rate) => (
                    <button
                      key={rate}
                      type="button"
                      onClick={() => {
                        setPlaybackRate(rate);
                        setSpeedOpen(false);
                      }}
                      style={{
                        background:
                          Math.abs(playbackRate - rate) < 0.01
                            ? "var(--studio-soft)"
                            : "var(--chrome)",
                        borderColor: "var(--border)",
                        color: "var(--text-bright)",
                      }}
                      className="num-tabular rounded border px-1.5 py-0.5 text-[10px] hover:border-[var(--studio)]"
                    >
                      {formatRate(rate)}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </div>

          <ZoomControl
            id="preview-zoom"
            selectValue={zoomSelectValue}
            label={zoomLabel}
            numericPercent={zoomNumericPct}
            options={PREVIEW_ZOOM_OPTIONS}
            onSelect={(val) => {
              if (val === "fit") {
                setPreviewZoom("fit");
                setPan(0, 0);
                const vp = document.querySelector<HTMLElement>(".preview-viewport");
                if (vp) {
                  vp.scrollLeft = 0;
                  vp.scrollTop = 0;
                }
              } else {
                const n = Number(val);
                if (Number.isFinite(n) && n > 0) {
                  setPreviewZoom(n / 100);
                }
              }
            }}
            onCommitPercent={(pct) => setPreviewZoom(pct / 100)}
          />
        </div>
      </div>
    </div>
  );
}
