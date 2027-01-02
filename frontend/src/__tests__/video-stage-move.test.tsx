import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { VideoStage } from "@/components/VideoStage";
import type { Rect, SavedGuide } from "@/lib/types";
import { usePreferencesStore } from "@/store/preferencesStore";
import { createDefaultConfig, useStudioStore } from "@/store/studioStore";

const original: Rect = {
  x: 0.5,
  y: 0.5,
  width: 0.25,
  height: 0.2,
  start_ms: 1000,
  end_ms: 2000,
};

function guides(xs: Array<number>, ys: Array<number>): Array<SavedGuide> {
  return [
    ...xs.map((position) => ({ horizontal: false, position })),
    ...ys.map((position) => ({ horizontal: true, position })),
  ];
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useStudioStore.setState(useStudioStore.getInitialState());
  usePreferencesStore.setState(usePreferencesStore.getInitialState());
});

describe("VideoStage region movement", () => {
  it.each([
    {
      name: "out-of-frame guides",
      guides: guides([0.76], [0.81]),
      snap: true,
      delta: 50,
      x: 0.75,
      y: 0.8,
    },
    {
      name: "legal guides following invalid ones",
      guides: guides([0.76, 0.74], [0.81, 0.79]),
      snap: true,
      delta: 50,
      x: 0.74,
      y: 0.79,
    },
    {
      name: "legal interior guides",
      guides: guides([0.71], [0.69]),
      snap: true,
      delta: 20,
      x: 0.71,
      y: 0.69,
    },
    {
      name: "disabled snapping",
      guides: guides([0.74], [0.79]),
      snap: false,
      delta: 50,
      x: 0.75,
      y: 0.8,
    },
    { name: "no guides", guides: [], snap: true, delta: 50, x: 0.75, y: 0.8 },
  ])("keeps timed regions inside the frame with $name", ({ guides, snap, delta, x, y }) => {
    useStudioStore.setState({
      source: {
        token: "synthetic-source",
        name: "synthetic.mp4",
        fingerprint: "a".repeat(64),
        media: {
          width: 100,
          height: 100,
          duration_ms: 3000,
          codec: "mpeg4",
          time_base_num: 1,
          time_base_den: 10,
          subtitle_streams: 0,
          rotation: 0,
          fps: 10,
        },
      },
      config: { ...createDefaultConfig(), regions: [{ ...original }] },
      tool: "select",
      guides,
      currentTimeMs: 1500,
      undoStack: [],
      redoStack: [],
    });
    usePreferencesStore.setState((state) => ({
      saved: { ...state.saved, snap_to_guides: snap },
    }));

    const { container } = render(<VideoStage onOpenVideo={() => {}} onSeek={() => {}} />);
    const frame = container.querySelector(".frame.editable");
    const region = screen.getByRole("button", { name: "Select region 1" }).closest(".roi");
    if (!frame || !region) {
      throw new Error("Expected a video frame with an editable region");
    }
    vi.spyOn(frame, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 100, 100));

    fireEvent.mouseDown(region, { button: 0, clientX: 50, clientY: 50 });
    fireEvent.mouseMove(window, { clientX: 50 + delta, clientY: 50 + delta });
    fireEvent.mouseUp(window);

    const moved = useStudioStore.getState().config.regions[0];
    if (!moved) {
      throw new Error("Expected the moved region to remain in the store");
    }
    expect(moved).toEqual({ ...original, x, y });
    expect(moved.x + moved.width).toBeLessThanOrEqual(1.00000001);
    expect(moved.y + moved.height).toBeLessThanOrEqual(1.00000001);
    expect(useStudioStore.getState().undoStack).toHaveLength(1);

    act(() => useStudioStore.getState().undo());
    expect(useStudioStore.getState().config.regions).toEqual([original]);
    act(() => useStudioStore.getState().redo());
    expect(useStudioStore.getState().config.regions).toEqual([moved]);
  });
});
