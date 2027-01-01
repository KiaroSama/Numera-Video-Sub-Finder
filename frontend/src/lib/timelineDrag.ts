import type { TimelineSegment } from "@/lib/types";

type DragMode = "move" | "trim-start" | "trim-end";

/** Keep OCR spans disjoint: the extractor accepts touching intervals, but not overlap. */
export function dragTimelineSegment(
  original: TimelineSegment,
  others: Array<TimelineSegment>,
  mode: DragMode,
  deltaMs: number,
  durationMs: number,
  trackWidthPx: number,
  playheadMs: number,
  snapEnabled: boolean,
): TimelineSegment {
  const length = original.end_ms - original.start_ms;
  if (length <= 0) {
    return original;
  }
  let left = 0;
  let right = durationMs;
  for (const segment of others) {
    if (segment.end_ms <= original.start_ms) {
      left = Math.max(left, segment.end_ms);
    } else if (segment.start_ms >= original.end_ms) {
      right = Math.min(right, segment.start_ms);
    } else {
      // Invalid legacy ranges need an explicit bound correction rather than a guessed drag.
      return original;
    }
  }
  const minLength = Math.min(100, length);
  const minDelta =
    mode === "trim-end"
      ? original.start_ms + minLength - original.end_ms
      : left - original.start_ms;
  const maxDelta =
    mode === "trim-start"
      ? original.end_ms - minLength - original.start_ms
      : right - original.end_ms;
  if (minDelta > maxDelta || deltaMs === 0) {
    return original;
  }
  let delta = Math.max(minDelta, Math.min(maxDelta, deltaMs));
  if (snapEnabled) {
    // Eight pixels at the current timeline zoom, capped to avoid large jumps on long videos.
    const tolerance = Math.min(250, (8 * durationMs) / Math.max(1, trackWidthPx));
    const edges =
      mode === "trim-start"
        ? [original.start_ms]
        : mode === "trim-end"
          ? [original.end_ms]
          : [original.start_ms, original.end_ms];
    let best = tolerance;
    let snapped = delta;
    for (const edge of edges) {
      for (const marker of [playheadMs, left, right]) {
        const candidate = marker - edge;
        const distance = Math.abs(candidate - delta);
        if (candidate >= minDelta && candidate <= maxDelta && distance <= best) {
          best = distance;
          snapped = candidate;
        }
      }
    }
    delta = snapped;
  }
  return {
    ...original,
    start_ms: original.start_ms + (mode === "trim-end" ? 0 : delta),
    end_ms: original.end_ms + (mode === "trim-start" ? 0 : delta),
  };
}
