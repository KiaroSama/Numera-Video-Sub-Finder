import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ReviewView } from "@/components/ReviewView";
import type { MediaInfo, Project, Rect } from "@/lib/types";
import { createDefaultConfig, useStudioStore } from "@/store/studioStore";

const media: MediaInfo = {
  width: 640,
  height: 360,
  duration_ms: 6000,
  fps: 10,
  codec: "mpeg4",
  time_base_num: 1,
  time_base_den: 10,
  subtitle_streams: 0,
  rotation: 0,
};

const regions: Array<Rect> = [
  { x: 0.08, y: 0.78, width: 0.84, height: 0.16 },
  { x: 0.1, y: 0.1, width: 0.3, height: 0.12 },
  { x: 0.6, y: 0.25, width: 0.3, height: 0.15, start_ms: 500, end_ms: 4000 },
];

function reviewFixture(track: number, configured: Array<Rect>) {
  const config = { ...createDefaultConfig(), regions: configured };
  const project: Project = {
    schema: 1,
    source_hash: "b".repeat(64),
    config_hash: "c".repeat(64),
    model_hash: "d".repeat(64),
    config,
    media,
    cues: [
      {
        id: 8,
        track,
        start_ms: 1500,
        end_ms: 2500,
        text: "Original cue",
        raw_text: "Original cue",
        crop: null,
        confidence: 0.99,
        edited: false,
        reviewed: false,
      },
    ],
    processed_ms: 6000,
    active_appearances: [],
    guides: [],
    completed: true,
    warnings: [],
  };
  const invoke = vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    // Mirror the native cue_region boundary: the selected cue's region is its
    // zero-based configured track, not whichever region happens to be first.
    if (cmd !== "recognize_cue") {
      throw new Error("Unexpected command");
    }
    expect(args?.region).toEqual(configured[track]);
    return { text: "Recognized proposal" };
  });
  (window as unknown as Record<string, unknown>).__TAURI__ = { core: { invoke } };
  act(() => {
    useStudioStore.setState({
      route: "Review",
      busy: false,
      previewBusy: false,
      source: { token: "src-review", name: "fixture.mp4", fingerprint: "b".repeat(64), media },
      project,
      notices: [],
      activeToast: null,
    });
  });
  render(<ReviewView />);
  return { invoke, project };
}

describe("Review recognition track selection", () => {
  afterEach(() => {
    cleanup();
    delete (window as unknown as Record<string, unknown>).__TAURI__;
    useStudioStore.setState(useStudioStore.getInitialState());
  });

  it.each([0, 1, 2])("submits the exact configured region for track %i", async (track) => {
    const { invoke, project } = reviewFixture(track, regions);
    await act(async () => {
      screen.getByTestId("cue-recognize").click();
    });
    expect(invoke).toHaveBeenCalledOnce();
    expect(invoke).toHaveBeenCalledWith("recognize_cue", {
      token: "src-review",
      cueId: 8,
      language: "en",
      region: regions[track],
      atMs: 1500,
      project,
    });
    expect(screen.getByText("Recognized proposal")).toBeTruthy();
    expect(useStudioStore.getState().project?.cues[0]?.text).toBe("Original cue");
    expect(useStudioStore.getState().busy).toBe(false);
  });

  it.each([
    { track: 3, configured: regions },
    { track: -1, configured: regions },
    { track: 0, configured: [] as Array<Rect> },
  ])(
    "rejects an unconfigured track $track without starting native recognition",
    async ({ track, configured }) => {
      const { invoke } = reviewFixture(track, configured);
      const becameBusy = vi.fn();
      const unsubscribe = useStudioStore.subscribe((state) => {
        if (state.busy) {
          becameBusy();
        }
      });
      try {
        await act(async () => {
          screen.getByTestId("cue-recognize").click();
        });
        expect(invoke).not.toHaveBeenCalled();
        expect(becameBusy).not.toHaveBeenCalled();
        expect(useStudioStore.getState().notices[0]).toMatchObject({
          text: "Cue track has no configured region.",
          tone: "error",
        });
        expect(screen.queryByText("Recognized proposal")).toBeNull();
      } finally {
        unsubscribe();
      }
    },
  );
});
