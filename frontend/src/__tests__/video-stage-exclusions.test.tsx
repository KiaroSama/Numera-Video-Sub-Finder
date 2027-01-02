import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { VideoStage } from "@/components/VideoStage";
import type { Rect } from "@/lib/types";
import { usePreferencesStore } from "@/store/preferencesStore";
import { createDefaultConfig, useStudioStore } from "@/store/studioStore";

const region: Rect = {
  x: 0.125,
  y: 0.75,
  width: 0.25,
  height: 0.125,
  start_ms: 1000,
  end_ms: 2000,
};
const exclusion: Rect = {
  x: 0.25,
  y: 0.25,
  width: 0.25,
  height: 0.25,
  start_ms: 1000,
  end_ms: 2000,
};
const other: Rect = { x: 0.75, y: 0.75, width: 0.125, height: 0.125 };

function setup(tool: "select" | "region" | "hand" = "select") {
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
    config: {
      ...createDefaultConfig(),
      regions: [{ ...region }],
      exclusions: [{ ...exclusion }, { ...other }],
    },
    tool,
    selected: { kind: "exclusion", index: 0 },
    drawExclusion: true,
    currentTimeMs: 1500,
    undoStack: [],
    redoStack: [],
  });
  usePreferencesStore.setState((state) => ({
    saved: { ...state.saved, snap_to_guides: false },
  }));

  const { container } = render(<VideoStage onOpenVideo={() => {}} onSeek={() => {}} />);
  const frame = container.querySelector(".frame.editable");
  const box = container.querySelector(".roi.excluded.selected");
  if (!frame || !box) {
    throw new Error("Expected a video frame with a selected exclusion");
  }
  vi.spyOn(frame, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 100, 100));
  return { box, frame };
}

function drag(target: Element, x: number, y: number, dx: number, dy: number) {
  fireEvent.mouseDown(target, { button: 0, clientX: x, clientY: y });
  fireEvent.mouseMove(window, { clientX: x + dx, clientY: y + dy });
  fireEvent.mouseUp(window, { clientX: x + dx, clientY: y + dy });
}

function expectExclusionAndUndo(changed: Rect) {
  expect(useStudioStore.getState().config.regions).toEqual([region]);
  expect(useStudioStore.getState().config.exclusions).toEqual([changed, other]);
  expect(useStudioStore.getState().undoStack).toHaveLength(1);
  act(() => useStudioStore.getState().undo());
  expect(useStudioStore.getState().config.regions).toEqual([region]);
  expect(useStudioStore.getState().config.exclusions).toEqual([exclusion, other]);
  act(() => useStudioStore.getState().redo());
  expect(useStudioStore.getState().config.exclusions).toEqual([changed, other]);
}

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useStudioStore.setState(useStudioStore.getInitialState());
  usePreferencesStore.setState(usePreferencesStore.getInitialState());
});

describe("VideoStage exclusion editing", () => {
  it("moves a timed exclusion without moving the region at the same index", () => {
    const { box } = setup();
    drag(box, 25, 25, 25, 0);
    expectExclusionAndUndo({ ...exclusion, x: 0.5 });
  });

  it("exposes eight handles and resizes only the selected timed exclusion", () => {
    const { box } = setup();
    expect(box.querySelectorAll("[data-handle]")).toHaveLength(8);
    const handle = box.querySelector("[data-handle='se']");
    if (!handle) {
      throw new Error("Expected southeast resize handle");
    }
    drag(handle, 50, 50, 25, 25);
    expectExclusionAndUndo({ ...exclusion, width: 0.5, height: 0.5 });
  });

  it("selects an exclusion without creating an undo entry on a click", () => {
    const { frame } = setup();
    const second = frame.querySelectorAll(".roi.excluded")[1];
    if (!second) {
      throw new Error("Expected second exclusion");
    }
    fireEvent.mouseDown(second, { button: 0, clientX: 75, clientY: 75 });
    fireEvent.mouseUp(window);
    fireEvent.click(second);
    expect(useStudioStore.getState().selected).toEqual({ kind: "exclusion", index: 1 });
    expect(useStudioStore.getState().undoStack).toHaveLength(0);
  });

  it("allows drawing over an existing exclusion in region mode", () => {
    const { box } = setup("region");
    expect(box.querySelectorAll("[data-handle]")).toHaveLength(0);
    drag(box, 25, 25, 25, 25);
    expect(useStudioStore.getState().config.regions).toEqual([region]);
    expect(useStudioStore.getState().config.exclusions).toEqual([
      exclusion,
      other,
      { x: 0.25, y: 0.25, width: 0.25, height: 0.25 },
    ]);
    expect(useStudioStore.getState().selected).toEqual({ kind: "exclusion", index: 2 });
    expect(useStudioStore.getState().undoStack).toHaveLength(1);
  });

  it("leaves the original region movement wired to its own list", () => {
    setup();
    const regionBox = screen.getByRole("button", { name: "Select region 1" }).closest(".roi");
    if (!regionBox) {
      throw new Error("Expected region");
    }
    drag(regionBox, 25, 75, 25, 0);
    expect(useStudioStore.getState().config.regions).toEqual([{ ...region, x: 0.375 }]);
    expect(useStudioStore.getState().config.exclusions).toEqual([exclusion, other]);
    expect(useStudioStore.getState().undoStack).toHaveLength(1);
  });
});
