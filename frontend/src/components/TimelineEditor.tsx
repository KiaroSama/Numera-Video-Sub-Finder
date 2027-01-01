"use client";

import { Magnet, MousePointer2, Plus, RotateCcw, Scissors, Trash2 } from "lucide-react";
import { useMemo, useRef, useState } from "react";
import { useNativeInput } from "@/lib/nativeInput";
import { formatTick, formatTimecode, parseTimecode } from "@/lib/timecode";
import type { Rect, TimelineSegment } from "@/lib/types";
import { usePreferencesStore } from "@/store/preferencesStore";
import { useStudioStore } from "@/store/studioStore";

interface SpatialLane {
  id: string;
  label: string;
  items: Array<{ rect: Rect; index: number }>;
}

function groupIntoLanes(regions: Array<Rect>): Array<SpatialLane> {
  const lanes: Array<SpatialLane> = [];
  regions.forEach((rect, index) => {
    const cy = rect.y + rect.height * 0.5;
    const lane = lanes.find((l) => {
      const sample = l.items[0]?.rect;
      if (!sample) {
        return false;
      }
      return Math.abs(sample.y + sample.height * 0.5 - cy) < 0.14;
    });
    if (lane) {
      lane.items.push({ rect, index });
    } else {
      const posLabel =
        cy >= 0.65
          ? "Bottom"
          : cy <= 0.32
            ? "Top"
            : rect.x < 0.3
              ? "Left"
              : rect.x > 0.65
                ? "Right"
                : "Mid";
      lanes.push({
        id: `lane-${lanes.length}`,
        label: `R${lanes.length + 1} · ${posLabel}`,
        items: [{ rect, index }],
      });
    }
  });
  return lanes;
}

interface TimelineEditorProps {
  onSeek: (targetMs: number, step?: number) => void;
}

export function TimelineEditor({ onSeek }: TimelineEditorProps) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const trackAreaRef = useRef<HTMLDivElement>(null);

  const source = useStudioStore((s) => s.source);
  const config = useStudioStore((s) => s.config);
  const currentTimeMs = useStudioStore((s) => s.currentTimeMs);
  const timelineZoom = useStudioStore((s) => s.timelineZoom);
  const setTimelineZoom = useStudioStore((s) => s.setTimelineZoom);
  const tool = useStudioStore((s) => s.tool);
  const setTool = useStudioStore((s) => s.setTool);
  const setTimeline = useStudioStore((s) => s.setTimeline);
  const commitSnapshot = useStudioStore((s) => s.commitSnapshot);
  const resetTimelineClean = useStudioStore((s) => s.resetTimelineClean);
  const setMarkInMs = useStudioStore((s) => s.setMarkInMs);
  const setMarkOutMs = useStudioStore((s) => s.setMarkOutMs);
  const selectedSegment = useStudioStore((s) => s.selectedSegment);
  const setSelectedSegment = useStudioStore((s) => s.setSelectedSegment);
  const selected = useStudioStore((s) => s.selected);
  const setSelected = useStudioStore((s) => s.setSelected);
  const pushNotice = useStudioStore((s) => s.pushNotice);
  const setError = useStudioStore((s) => s.setError);
  const prefs = usePreferencesStore((s) => s.saved);
  const savePrefs = usePreferencesStore((s) => s.save);

  const [dragging, setDragging] = useState(false);
  const [snapEnabled, setSnapEnabled] = useState(true);
  const [zoomSlider, setZoomSlider] = useState(0);
  const [rangeError, setRangeError] = useState<string | null>(null);
  const dragBackupRef = useRef<Array<TimelineSegment> | null>(null);
  const dragMutatedRef = useRef(false);

  const durationMs = Math.max(1, source?.media.duration_ms ?? 60_000);
  const activeZoom = 1 + (zoomSlider / 1000) * 15;
  const trackWidthPct = Math.max(100, activeZoom * 100);
  const lanes = useMemo(() => groupIntoLanes(config.regions), [config.regions]);
  const activeSegIdx =
    selectedSegment !== null && selectedSegment < config.timeline.length
      ? selectedSegment
      : config.timeline.length > 0
        ? 0
        : null;
  const activeSeg = activeSegIdx !== null ? config.timeline[activeSegIdx] : null;

  const tickCount = Math.min(48, Math.max(8, Math.round(12 * activeZoom)));
  const ticks = useMemo(() => {
    const step = durationMs / tickCount;
    return Array.from({ length: tickCount + 1 }, (_, i) => Math.round(i * step));
  }, [durationMs, tickCount]);

  const zoomRef = useNativeInput<HTMLInputElement>((val) => {
    const n = Math.max(0, Math.min(1000, Number(val) || 0));
    setZoomSlider(n);
    setTimelineZoom(1 + (n / 1000) * 15);
  });

  const validateAndApplyBound = (
    field: "start_ms" | "end_ms",
    raw: string,
    el?: HTMLInputElement | null,
  ) => {
    const st = useStudioStore.getState();
    const timeline = st.config.timeline;
    const idx =
      selectedSegment !== null && selectedSegment < timeline.length
        ? selectedSegment
        : timeline.length > 0
          ? 0
          : null;
    const seg = idx !== null ? timeline[idx] : null;
    if (idx === null || !seg) {
      return;
    }
    const ms = parseTimecode(raw) ?? (/^\d+$/.test(raw.trim()) ? Number(raw.trim()) : null);
    if (ms === null || !Number.isFinite(ms)) {
      if (el) {
        el.value = formatTimecode(seg[field]);
      }
      return;
    }
    const candidate: TimelineSegment = { ...seg, [field]: ms };
    const overlaps = timeline.some(
      (s, i) => i !== idx && candidate.start_ms < s.end_ms && candidate.end_ms > s.start_ms,
    );
    if (candidate.start_ms >= candidate.end_ms || overlaps) {
      const msg = "Timeline segment bounds cannot overlap another segment.";
      if (el) {
        el.value = formatTimecode(seg[field]);
      }
      setRangeError(msg);
      setError(msg);
      return;
    }
    setRangeError(null);
    setError(null);
    const next = [...timeline];
    next[idx] = candidate;
    setTimeline(next, true);
  };

  const startRef = useNativeInput<HTMLInputElement>((val, el) =>
    validateAndApplyBound("start_ms", val, el),
  );
  const endRef = useNativeInput<HTMLInputElement>((val, el) =>
    validateAndApplyBound("end_ms", val, el),
  );
  const selectionRef = useNativeInput<HTMLSelectElement>((val) => {
    const idx = Number(val);
    const timeline = useStudioStore.getState().config.timeline;
    if (Number.isInteger(idx) && idx >= 0 && idx < timeline.length) {
      setSelectedSegment(idx);
      const seg = timeline[idx];
      if (seg) {
        onSeek(seg.start_ms, 0);
      }
    }
  });

  const ratioToMs = (clientX: number): number => {
    const el = trackAreaRef.current;
    if (!el) {
      return currentTimeMs;
    }
    const rect = el.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / Math.max(1, rect.width)));
    return Math.round(ratio * durationMs);
  };

  const reportRangeError = (message: string) => {
    setRangeError(message);
    setError(message);
  };

  const clearRangeError = () => {
    setRangeError(null);
    setError(null);
  };

  const addSegment = () => {
    const st = useStudioStore.getState();
    const start = st.markInMs ?? st.config.start_ms;
    const end = st.markOutMs ?? st.config.end_ms ?? durationMs;
    const timeline = st.config.timeline;
    if (start < 0 || start >= end || end > durationMs) {
      reportRangeError("Choose a nonempty segment within the video.");
      return;
    }
    if (timeline.length >= 256) {
      reportRangeError("At most 256 timeline segments are allowed.");
      return;
    }
    if (timeline.some((seg) => start < seg.end_ms && end > seg.start_ms)) {
      reportRangeError("Timeline segment bounds cannot overlap another segment.");
      return;
    }
    const next = [...timeline];
    const nextIndex = next.findIndex((seg) => seg.start_ms > start);
    const index = nextIndex === -1 ? next.length : nextIndex;
    next.splice(index, 0, { start_ms: start, end_ms: end, enabled: true, invert: false });
    clearRangeError();
    setTimeline(next, true);
    setSelectedSegment(index);
    setMarkInMs(null);
    setMarkOutMs(null);
  };

  const splitAt = (ms: number) => {
    const segs = [...useStudioStore.getState().config.timeline];
    if (ms <= 0 || ms >= durationMs) {
      reportRangeError("Split must be inside the video, not at an endpoint.");
      return;
    }
    if (segs.length >= 256) {
      reportRangeError("At most 256 timeline segments are allowed.");
      return;
    }
    const idx = segs.findIndex((s) => ms > s.start_ms && ms < s.end_ms);
    if (idx >= 0) {
      const target = segs[idx];
      if (!target) {
        return;
      }
      segs.splice(idx, 1, { ...target, end_ms: ms }, { ...target, start_ms: ms });
      clearRangeError();
      setTimeline(segs, true);
      setSelectedSegment(idx + 1);
      pushNotice(`Split OCR segment at ${formatTimecode(ms)}.`, "info");
    } else if (segs.length === 0) {
      clearRangeError();
      setTimeline(
        [
          { start_ms: 0, end_ms: ms, enabled: true, invert: false },
          { start_ms: ms, end_ms: durationMs, enabled: true, invert: false },
        ],
        true,
      );
      setSelectedSegment(1);
    }
  };

  const startTrimOrMove = (
    e: React.MouseEvent,
    idx: number,
    mode: "move" | "trim-start" | "trim-end",
  ) => {
    e.stopPropagation();
    const origSeg = config.timeline[idx];
    if (!origSeg) {
      return;
    }
    dragBackupRef.current = config.timeline.map((s) => ({ ...s }));
    dragMutatedRef.current = false;
    setDragging(true);
    setSelectedSegment(idx);
    const startX = e.clientX;
    const trackW = Math.max(1, trackAreaRef.current?.getBoundingClientRect().width ?? 1);
    let cancelled = false;

    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        cancelled = true;
        if (dragBackupRef.current) {
          setTimeline(dragBackupRef.current, false);
        }
        cleanup();
      }
    };
    const onMove = (ev: MouseEvent) => {
      if (cancelled) {
        return;
      }
      const deltaMs = Math.round(((ev.clientX - startX) / trackW) * durationMs);
      const next = [...(dragBackupRef.current ?? config.timeline)];
      let seg = { ...origSeg };
      if (mode === "trim-start") {
        seg.start_ms = Math.max(0, Math.min(origSeg.end_ms - 100, origSeg.start_ms + deltaMs));
      } else if (mode === "trim-end") {
        seg.end_ms = Math.max(
          origSeg.start_ms + 100,
          Math.min(durationMs, origSeg.end_ms + deltaMs),
        );
      } else {
        const len = origSeg.end_ms - origSeg.start_ms;
        const shifted = Math.max(0, Math.min(durationMs - len, origSeg.start_ms + deltaMs));
        seg = { ...origSeg, start_ms: shifted, end_ms: shifted + len };
      }
      if (seg.start_ms !== origSeg.start_ms || seg.end_ms !== origSeg.end_ms) {
        dragMutatedRef.current = true;
      }
      next[idx] = seg;
      setTimeline(next, false);
    };
    const cleanup = () => {
      setDragging(false);
      dragBackupRef.current = null;
      dragMutatedRef.current = false;
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      window.removeEventListener("keydown", onKey);
    };
    const onUp = () => {
      const backup = dragBackupRef.current;
      const mutated = dragMutatedRef.current;
      cleanup();
      if (!cancelled && mutated && backup) {
        commitSnapshot({ timeline: backup });
      }
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    window.addEventListener("keydown", onKey);
  };

  const ctiPct = Math.max(0, Math.min(100, (currentTimeMs / durationMs) * 100));

  return (
    <section
      id="ocr-timeline-editor"
      aria-label="Subtitle timeline"
      style={{
        background: "var(--tl-bg)",
        borderColor: "var(--border)",
      }}
      className={`flex h-44 min-w-0 shrink-0 flex-col overflow-hidden border-t text-xs ${dragging ? "dragging" : ""}`}
    >
      {/* Compact toolbar */}
      <div
        style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
        className="flex h-7 min-w-0 shrink-0 items-center justify-between gap-2 overflow-hidden border-b px-2"
      >
        <div className="flex items-center gap-1">
          <button
            id="timeline-select-tool"
            type="button"
            aria-label="Timeline select tool"
            aria-pressed={tool !== "razor"}
            onClick={() => setTool("select")}
            style={{
              background: tool !== "razor" ? "var(--studio-soft)" : "transparent",
              color: "var(--text)",
            }}
            className="rounded px-1.5 py-1 text-[11px]"
          >
            <MousePointer2 className="h-3.5 w-3.5" />
          </button>
          <button
            id="timeline-razor-tool"
            type="button"
            aria-label="Timeline razor tool"
            aria-pressed={tool === "razor"}
            onClick={() => setTool("razor")}
            style={{
              background: tool === "razor" ? "var(--studio-soft)" : "transparent",
              color: "var(--text)",
            }}
            className="rounded px-1.5 py-1 text-[11px]"
          >
            <Scissors className="h-3.5 w-3.5" />
          </button>
          <button
            id="timeline-add"
            type="button"
            onClick={addSegment}
            style={{ background: "var(--surface-2)", borderColor: "var(--border)" }}
            className="flex items-center gap-1 rounded border px-1.5 py-0.5 text-[10px]"
          >
            <Plus className="h-3 w-3" />
            <span>Add</span>
          </button>
          <button
            id="timeline-split"
            type="button"
            onClick={() => splitAt(currentTimeMs)}
            style={{ background: "var(--surface-2)", borderColor: "var(--border)" }}
            className="rounded border px-1.5 py-0.5 text-[10px]"
          >
            Split
          </button>
          <button
            id="timeline-snap"
            type="button"
            aria-pressed={snapEnabled}
            onClick={() => {
              const next = !snapEnabled;
              setSnapEnabled(next);
              savePrefs({ ...prefs, snap_to_guides: next }).catch(() => {});
            }}
            className="flex items-center gap-1 rounded border border-[var(--border)] px-1.5 py-0.5 text-[10px]"
          >
            <Magnet className="h-3 w-3" />
            <span>Snap</span>
          </button>
          <button
            id="timeline-reset"
            type="button"
            aria-label="Reset timeline"
            onClick={() => {
              resetTimelineClean();
              setRangeError(null);
              setError(null);
            }}
            className="rounded p-1 text-[var(--muted)] hover:bg-[var(--surface-2)] hover:text-[var(--text-bright)]"
          >
            <RotateCcw className="h-3.5 w-3.5" />
          </button>
        </div>

        <div className="flex shrink-0 items-center gap-2">
          <span className="tl-timecode num-tabular text-[11px] font-medium text-[var(--text-bright)]">
            {formatTimecode(currentTimeMs)}
          </span>
          <input
            id="timeline-zoom"
            ref={zoomRef}
            type="range"
            min={0}
            max={1000}
            value={zoomSlider}
            aria-label="Timeline zoom"
            onChange={(e) => {
              const n = Number(e.target.value);
              setZoomSlider(n);
              setTimelineZoom(1 + (n / 1000) * 15);
            }}
            className="w-20 accent-[var(--studio)]"
          />
          <button
            id="timeline-fit"
            type="button"
            onClick={() => {
              setZoomSlider(0);
              setTimelineZoom(1);
              if (scrollRef.current) {
                scrollRef.current.scrollLeft = 0;
              }
            }}
            style={{ background: "var(--surface-2)", borderColor: "var(--border)" }}
            className="num-tabular rounded border px-1.5 py-0.5 text-[10px]"
          >
            {activeZoom.toFixed(2)}×
          </button>
        </div>
      </div>

      {/* Always-mounted segment inspector row so selectors stay bound even when empty */}
      <div
        style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
        className="flex h-7 min-w-0 shrink-0 items-center gap-1.5 overflow-hidden border-b px-2"
      >
        <select
          id="timeline-selection"
          ref={selectionRef}
          aria-label="Selected timeline segment"
          disabled={!activeSeg}
          value={activeSegIdx !== null ? String(activeSegIdx) : ""}
          onChange={(e) => {
            const idx = Number(e.target.value);
            if (Number.isInteger(idx)) {
              setSelectedSegment(idx);
            }
          }}
          style={{
            background: "var(--input)",
            borderColor: "var(--border)",
            color: "var(--text)",
          }}
          className="h-5 rounded border px-1 text-[10px] disabled:opacity-45"
        >
          {config.timeline.length === 0 ? (
            <option value="">No seg</option>
          ) : (
            config.timeline.map((_, i) => (
              <option key={i} value={String(i)}>
                Seg {i + 1}
              </option>
            ))
          )}
        </select>
        <input
          id="timeline-start"
          ref={startRef}
          type="text"
          aria-label="Segment start"
          disabled={!activeSeg}
          value={activeSeg ? formatTimecode(activeSeg.start_ms) : ""}
          onChange={(e) => validateAndApplyBound("start_ms", e.target.value, e.currentTarget)}
          style={{
            background: "var(--input)",
            borderColor: "var(--border)",
            color: "var(--text)",
          }}
          className="num-tabular h-5 w-[84px] rounded border px-1 text-[10px] disabled:opacity-45"
        />
        <input
          id="timeline-end"
          ref={endRef}
          type="text"
          aria-label="Segment end"
          disabled={!activeSeg}
          value={activeSeg ? formatTimecode(activeSeg.end_ms) : ""}
          onChange={(e) => validateAndApplyBound("end_ms", e.target.value, e.currentTarget)}
          style={{
            background: "var(--input)",
            borderColor: "var(--border)",
            color: "var(--text)",
          }}
          className="num-tabular h-5 w-[84px] rounded border px-1 text-[10px] disabled:opacity-45"
        />
        <label className="flex shrink-0 items-center gap-1 text-[10px]">
          <input
            id="timeline-enabled"
            type="checkbox"
            disabled={!activeSeg}
            checked={activeSeg?.enabled ?? false}
            onChange={(e) => {
              if (activeSegIdx === null || !activeSeg) {
                return;
              }
              const next = [...config.timeline];
              next[activeSegIdx] = { ...activeSeg, enabled: e.target.checked };
              setTimeline(next, true);
            }}
          />
          <span>On</span>
        </label>
        <label className="flex shrink-0 items-center gap-1 text-[10px]">
          <input
            id="timeline-invert"
            type="checkbox"
            disabled={!activeSeg}
            checked={activeSeg?.invert ?? false}
            onChange={(e) => {
              if (activeSegIdx === null || !activeSeg) {
                return;
              }
              const next = [...config.timeline];
              next[activeSegIdx] = { ...activeSeg, invert: e.target.checked };
              setTimeline(next, true);
            }}
          />
          <span>Invert</span>
        </label>
        <button
          type="button"
          aria-label="Delete selected segment"
          disabled={!activeSeg}
          onClick={() => {
            if (activeSegIdx === null) {
              return;
            }
            setTimeline(
              config.timeline.filter((_, i) => i !== activeSegIdx),
              true,
            );
            setSelectedSegment(null);
          }}
          className="rounded p-0.5 text-[var(--muted)] hover:text-red-400 disabled:opacity-35"
        >
          <Trash2 className="h-3 w-3" />
        </button>
      </div>

      {rangeError && (
        <div role="alert" className="bg-red-900/60 px-3 py-0.5 text-[10px] text-red-100">
          {rangeError}
        </div>
      )}

      {/* Track headers + scrollable track canvas */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        <div
          style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
          className="flex w-28 shrink-0 flex-col border-r text-[10px] text-[var(--muted)]"
        >
          <div className="h-6 border-b border-[var(--border)] px-2 pt-1 font-medium">Time</div>
          <div className="flex h-9 items-center border-b border-[var(--border)] px-2 font-medium text-[var(--text)]">
            OCR
          </div>
          <div className="ocr-source-clip flex h-6 items-center truncate border-b border-[var(--border)] px-2 text-[9px] text-[var(--muted)]">
            <span className="truncate">{source ? source.name : "No video"}</span>
          </div>
          {lanes.map((l) => (
            <div
              key={l.id}
              className="flex h-8 items-center truncate border-b border-[var(--border)] px-2"
            >
              {l.label}
            </div>
          ))}
        </div>

        <div
          id="timeline-scroll"
          ref={scrollRef}
          tabIndex={0}
          onKeyDown={(e) => {
            if (e.key.toLowerCase() === "v") {
              e.preventDefault();
              e.stopPropagation();
              setTool("select");
            }
          }}
          className="relative flex-1 overflow-x-auto overflow-y-auto"
        >
          <div
            ref={trackAreaRef}
            style={{ width: `${trackWidthPct}%`, minWidth: "100%" }}
            className="ocr-timeline-canvas relative min-h-full"
            onMouseDown={(e) => {
              if (e.button !== 0) {
                return;
              }
              const ms = ratioToMs(e.clientX);
              if (tool === "razor") {
                splitAt(ms);
              } else {
                onSeek(ms, 0);
              }
            }}
          >
            <div
              id="timeline-ruler"
              tabIndex={0}
              onKeyDown={(e) => {
                if (e.key === "Home") {
                  e.preventDefault();
                  e.stopPropagation();
                  onSeek(0, 0);
                }
              }}
              style={{ borderColor: "var(--border)" }}
              className="flex h-6 items-end justify-between border-b px-1"
            >
              {ticks.map((ms, i) => (
                <div key={i} className="flex flex-col items-center">
                  <span className="num-tabular text-[10px] leading-tight text-[var(--muted)]">
                    {formatTick(ms, timelineZoom >= 4)}
                  </span>
                  <span className="h-1.5 w-px bg-[var(--strong-border)]" />
                </div>
              ))}
            </div>

            <div className="relative h-9 border-b border-[var(--border)]">
              {config.timeline.map((seg, idx) => {
                const left = (seg.start_ms / durationMs) * 100;
                const width = Math.max(0.5, ((seg.end_ms - seg.start_ms) / durationMs) * 100);
                const active = activeSegIdx === idx;
                return (
                  <div
                    key={idx}
                    onMouseDown={(e) => {
                      if (tool === "razor") {
                        e.stopPropagation();
                        splitAt(ratioToMs(e.clientX));
                        return;
                      }
                      startTrimOrMove(e, idx, "move");
                    }}
                    style={{
                      left: `${left}%`,
                      width: `${width}%`,
                      background: !seg.enabled
                        ? "var(--surface-2)"
                        : seg.invert
                          ? "#7c3aed"
                          : "color-mix(in srgb, var(--studio) 48%, var(--surface))",
                      borderColor: active ? "#fff" : "var(--studio)",
                    }}
                    className={`ocr-timeline-segment ocr-timeline-clip absolute inset-y-1.5 flex items-center rounded border px-1.5 text-[10px] font-medium text-white ${seg.invert ? "inverted" : ""} ${!seg.enabled ? "skipped" : ""}`}
                  >
                    <span
                      onMouseDown={(e) => startTrimOrMove(e, idx, "trim-start")}
                      className="ocr-trim-handle start absolute bottom-0 left-0 top-0 w-1.5 cursor-ew-resize"
                    />
                    <span className="truncate px-1">
                      {!seg.enabled ? "Skip" : seg.invert ? "Invert" : "OCR"}
                    </span>
                    <span
                      onMouseDown={(e) => startTrimOrMove(e, idx, "trim-end")}
                      className="ocr-trim-handle end absolute bottom-0 right-0 top-0 w-1.5 cursor-ew-resize"
                    />
                  </div>
                );
              })}
            </div>

            {lanes.map((lane) => (
              <div key={lane.id} className="relative h-8 border-b border-[var(--border)]">
                {lane.items.map(({ rect, index }) => {
                  const start = rect.start_ms ?? 0;
                  const end = rect.end_ms ?? durationMs;
                  const left = (start / durationMs) * 100;
                  const width = Math.max(0.5, ((end - start) / durationMs) * 100);
                  const active = selected?.kind === "region" && selected.index === index;
                  return (
                    <button
                      key={index}
                      type="button"
                      onMouseDown={(e) => {
                        e.stopPropagation();
                        setSelected({ kind: "region", index });
                        if (rect.start_ms !== undefined && rect.start_ms !== null) {
                          onSeek(rect.start_ms, 0);
                        }
                      }}
                      style={{
                        left: `${left}%`,
                        width: `${width}%`,
                        background: active
                          ? "var(--roi)"
                          : "color-mix(in srgb, var(--roi) 35%, var(--surface))",
                        borderColor: active ? "#fff" : "var(--roi)",
                      }}
                      className="num-tabular absolute inset-y-1 truncate rounded border px-1.5 text-left text-[10px] font-semibold text-white"
                    >
                      R{index + 1}
                    </button>
                  );
                })}
              </div>
            ))}

            <div className="tl-playhead" style={{ left: `${ctiPct}%` }}>
              <div className="tl-cti-cap" />
              <div className="tl-cti-line" />
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
