import { cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TimelineEditor } from "@/components/TimelineEditor";
import { DEFAULT_PREFERENCES } from "@/lib/constants";
import { usePreferencesStore } from "@/store/preferencesStore";
import { createDefaultConfig, useStudioStore } from "@/store/studioStore";

const first = { start_ms: 1000, end_ms: 2000, enabled: true, invert: false };
const second = { start_ms: 2200, end_ms: 3000, enabled: true, invert: true };

beforeEach(() => {
  usePreferencesStore.setState({ saved: { ...DEFAULT_PREFERENCES } });
  useStudioStore.setState({
    source: null,
    config: { ...createDefaultConfig(), timeline: [{ ...first }, { ...second }] },
    currentTimeMs: 8000,
    selectedSegment: 0,
    tool: "select",
    dirty: false,
    undoStack: [],
    redoStack: [],
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function drag(target: HTMLElement, dx: number) {
  fireEvent.mouseDown(target, { button: 0, clientX: 100 });
  fireEvent.mouseMove(window, { clientX: 100 + dx });
  fireEvent.mouseUp(window);
}

function stage() {
  const view = render(<TimelineEditor onSeek={vi.fn()} />);
  const canvas = view.container.querySelector<HTMLElement>(".ocr-timeline-canvas")!;
  vi.spyOn(canvas, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 6000, 80));
  const clip = (i: number) =>
    view.container.querySelectorAll<HTMLElement>(".ocr-timeline-clip")[i]!;
  const snap = view.container.querySelector<HTMLButtonElement>("#timeline-snap")!;
  return { clip, snap, drag };
}

describe("timeline magnetic snapping", () => {
  it("snaps a moved segment edge to a neighbour while preserving duration", () => {
    const { clip, drag } = stage();
    drag(clip(0), 15);
    expect(useStudioStore.getState().config.timeline).toEqual([
      { ...first, start_ms: 1200, end_ms: 2200 },
      second,
    ]);
    expect(useStudioStore.getState().undoStack).toHaveLength(1);
  });

  it("disabling snap permits precise movement without changing spatial guide settings", () => {
    const save = vi.fn(async () => {});
    usePreferencesStore.setState({ save });
    const { clip, snap, drag } = stage();
    fireEvent.click(snap);
    expect(snap.getAttribute("aria-pressed")).toBe("false");
    expect(save).not.toHaveBeenCalled();
    expect(usePreferencesStore.getState().saved.snap_to_guides).toBe(true);
    drag(clip(0), 15);
    expect(useStudioStore.getState().config.timeline[0]).toEqual({
      ...first,
      start_ms: 1150,
      end_ms: 2150,
    });
    drag(clip(0), 100);
    expect(useStudioStore.getState().config.timeline[0]?.end_ms).toBe(2200);
  });

  it("snaps a trim edge to the playhead without moving the other edge", () => {
    useStudioStore.setState({ currentTimeMs: 2500 });
    const { clip, drag } = stage();
    const handle = clip(1).querySelector<HTMLElement>(".ocr-trim-handle.start")!;
    drag(handle, 25);
    expect(useStudioStore.getState().config.timeline[1]).toEqual({
      ...second,
      start_ms: 2500,
    });
  });
});
