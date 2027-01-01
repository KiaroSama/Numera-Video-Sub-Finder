import { act, cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { StudioApp } from "@/components/StudioApp";
import { DEFAULT_PREFERENCES } from "@/lib/constants";
import type { Project } from "@/lib/types";
import { createDefaultConfig, useStudioStore } from "@/store/studioStore";

describe("Review pending-operation guards", () => {
  afterEach(() => {
    cleanup();
    delete (window as unknown as Record<string, unknown>).__TAURI__;
  });

  it("blocks synchronous apply edits during cue recognition and skips job_status polling", async () => {
    const invoked: Array<string> = [];
    let resolveRecognize: ((val: { text: string }) => void) | null = null;
    (window as unknown as Record<string, unknown>).__TAURI__ = {
      core: {
        invoke: vi.fn(async (cmd: string) => {
          invoked.push(cmd);
          if (cmd === "recognize_cue") {
            return new Promise<{ text: string }>((resolve) => {
              resolveRecognize = resolve;
            });
          }
          if (cmd === "get_preferences") {
            return {
              preferences: { ...DEFAULT_PREFERENCES, theme: "dark", surface: "dark" },
              effective_projects_dir: "/tmp/projects",
              effective_temp_dir: "/tmp/temp",
              effective_cache_dir: "/tmp/cache",
              effective_exports_dir: null,
              cache: { cache_dir: "/tmp/cache", temp_dir: "/tmp/temp", files: 0, bytes: 0 },
            };
          }
          if (cmd === "wgpu_status") {
            return {
              active: false,
              backend: "webview",
              adapter: "",
              driver: "",
              has_frame: false,
              frame_width: 0,
              frame_height: 0,
              reason: null,
            };
          }
          if (
            cmd === "queue_list" ||
            cmd === "list_history" ||
            cmd === "model_catalog" ||
            cmd === "language_catalog"
          ) {
            return [];
          }
          return null;
        }),
      },
      event: { listen: vi.fn(async () => () => {}) },
    };

    const config = createDefaultConfig();
    act(() => {
      useStudioStore.setState({
        route: "Review",
        busy: false,
        extracting: false,
        dirty: true,
        draftDirty: false,
        revision: 1,
        source: {
          token: "src-rev",
          name: "en.mp4",
          fingerprint: "b".repeat(64),
          media: {
            width: 640,
            height: 360,
            duration_ms: 6000,
            fps: 10,
            codec: "mpeg4",
            time_base_num: 1,
            time_base_den: 10,
            subtitle_streams: 0,
            rotation: 0,
          },
        },
        project: {
          schema: 1,
          source_hash: "b".repeat(64),
          config_hash: "c".repeat(64),
          model_hash: "d".repeat(64),
          config,
          media: {
            width: 640,
            height: 360,
            duration_ms: 6000,
            fps: 10,
            codec: "mpeg4",
            time_base_num: 1,
            time_base_den: 10,
            subtitle_streams: 0,
            rotation: 0,
          },
          cues: [
            {
              id: 1,
              track: 0,
              start_ms: 0,
              end_ms: 1000,
              text: "سلام Numera ۱۶\n日本語",
              raw_text: "سلام Numera ۱۶\n日本語",
              crop: "",
              confidence: 0.99,
              edited: true,
              reviewed: false,
            },
          ],
          processed_ms: 6000,
          active_appearances: [],
          guides: [],
          completed: true,
          warnings: [],
        },
      });
    });

    render(<StudioApp />);
    const recognizeBtn = document.querySelector<HTMLButtonElement>("[data-testid=cue-recognize]");
    const applyBtn = document.querySelector<HTMLButtonElement>("#cue-apply");
    const field = document.querySelector<HTMLTextAreaElement>("#cue-text");
    expect(recognizeBtn).not.toBeNull();
    expect(applyBtn).not.toBeNull();
    expect(field).not.toBeNull();

    // Execute synchronously in the same tick just like xtask/src/gui.rs:610.
    act(() => {
      recognizeBtn?.click();
      if (field) {
        field.value = "Rejected pending-operation draft";
        field.dispatchEvent(new Event("input", { bubbles: true }));
      }
      applyBtn?.click();
    });

    const mid = useStudioStore.getState();
    expect(mid.busy).toBe(true);
    expect(mid.extracting).toBe(false);
    expect(mid.draftDirty).toBe(false);
    expect(mid.revision).toBe(1);
    expect(mid.dirty).toBe(true);

    // Wait past the 250ms extraction poll interval to prove job_status never runs.
    await new Promise<void>((resolve) => {
      setTimeout(resolve, 320);
    });
    expect(invoked).not.toContain("job_status");
    expect(useStudioStore.getState().project?.cues[0]?.text).toBe("سلام Numera ۱۶\n日本語");

    await act(async () => {
      resolveRecognize?.({ text: "Recognized proposal" });
    });
    expect(useStudioStore.getState().busy).toBe(false);
    expect(useStudioStore.getState().revision).toBe(1);
  });

  it("normalizes serde-omitted project fields so switching Review -> Extract never crashes", () => {
    const baseCfg = createDefaultConfig();
    const sparseProject = {
      schema: 1,
      source_hash: "a".repeat(64),
      config_hash: "b".repeat(64),
      model_hash: "c".repeat(64),
      config: {
        ...baseCfg,
        timeline: undefined,
        rotation_deg: undefined,
      },
      media: {
        width: 640,
        height: 360,
        duration_ms: 6000,
        fps: 10,
        codec: "mpeg4",
        time_base_num: 1,
        time_base_den: 10,
        subtitle_streams: 0,
        rotation: 0,
      },
      cues: [],
      processed_ms: 6000,
      active_appearances: undefined,
      guides: undefined,
      completed: true,
      warnings: undefined,
    } as unknown as Project;

    act(() => {
      useStudioStore.setState({ route: "Review", busy: false, previewBusy: false });
      useStudioStore.getState().setProject(sparseProject);
    });

    const after = useStudioStore.getState();
    expect(after.guides).toEqual([]);
    expect(after.config.timeline).toEqual([]);
    expect(after.config.rotation_deg).toBe(0);
    expect(after.project?.active_appearances).toEqual([]);
    expect(after.project?.warnings).toEqual([]);

    render(<StudioApp />);
    act(() => {
      useStudioStore.getState().setRoute("Extract");
    });
    expect(document.querySelector("h1")?.textContent).toBe("Extract");
  });

  it("disables cue evidence and recognize buttons while previewBusy is true", async () => {
    const config = createDefaultConfig();
    act(() => {
      useStudioStore.setState({
        route: "Review",
        busy: false,
        previewBusy: true,
        source: {
          token: "src-prev",
          name: "en.mp4",
          fingerprint: "e".repeat(64),
          media: {
            width: 640,
            height: 360,
            duration_ms: 6000,
            fps: 10,
            codec: "mpeg4",
            time_base_num: 1,
            time_base_den: 10,
            subtitle_streams: 0,
            rotation: 0,
          },
        },
        project: {
          schema: 1,
          source_hash: "e".repeat(64),
          config_hash: "f".repeat(64),
          model_hash: "0".repeat(64),
          config,
          media: {
            width: 640,
            height: 360,
            duration_ms: 6000,
            fps: 10,
            codec: "mpeg4",
            time_base_num: 1,
            time_base_den: 10,
            subtitle_streams: 0,
            rotation: 0,
          },
          cues: [
            {
              id: 1,
              track: 0,
              start_ms: 0,
              end_ms: 1000,
              text: "Hello",
              raw_text: "Hello",
              crop: "",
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
        },
      });
    });

    render(<StudioApp />);
    const evidenceBtn = document.querySelector<HTMLButtonElement>(
      "[data-testid=load-cue-evidence]",
    );
    const recognizeBtn = document.querySelector<HTMLButtonElement>("[data-testid=cue-recognize]");
    expect(evidenceBtn?.disabled).toBe(true);
    expect(recognizeBtn?.disabled).toBe(true);

    act(() => {
      useStudioStore.getState().setPreviewBusy(false);
    });
    expect(evidenceBtn?.disabled).toBe(false);
    expect(recognizeBtn?.disabled).toBe(false);

    // A delayed crop for cue 1 must never populate cue 2's evidence panel.
    const project = useStudioStore.getState().project;
    const firstCue = project?.cues[0];
    if (!project || !firstCue) {
      throw new Error("missing test project");
    }
    act(() => {
      useStudioStore.getState().setProject({
        ...project,
        cues: [
          firstCue,
          { ...firstCue, id: 2, start_ms: 2000, end_ms: 3000, text: "World" },
        ],
      });
    });
    let finishEvidence: (bytes: ArrayBuffer) => void = () => {};
    const pendingEvidence = new Promise<ArrayBuffer>((resolve) => {
      finishEvidence = resolve;
    });
    (window as unknown as Record<string, unknown>).__TAURI__ = {
      core: { invoke: vi.fn(async () => pendingEvidence) },
    };
    const originalCreate = URL.createObjectURL;
    const originalRevoke = URL.revokeObjectURL;
    URL.createObjectURL = vi.fn(() => "blob:cue-one");
    URL.revokeObjectURL = vi.fn();
    try {
      act(() => {
        evidenceBtn?.click();
      });
      act(() => {
        document.querySelectorAll<HTMLButtonElement>(".cue-row")[1]?.click();
      });
      await act(async () => {
        finishEvidence(new ArrayBuffer(16));
        await pendingEvidence;
      });
      expect(document.querySelector(".original-crop")).toBeNull();
      act(() => {
        document.querySelectorAll<HTMLButtonElement>(".cue-row")[0]?.click();
      });
      expect(document.querySelector(".original-crop")).not.toBeNull();
      act(() => {
        const current = useStudioStore.getState().project;
        if (current) {
          useStudioStore.getState().setProject({ ...current, source_hash: "a".repeat(64) });
        }
      });
      expect(document.querySelector(".original-crop")).toBeNull();
    } finally {
      cleanup();
      URL.createObjectURL = originalCreate;
      URL.revokeObjectURL = originalRevoke;
    }
  });
});
