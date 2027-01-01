import { act, cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { StudioApp } from "@/components/StudioApp";
import { useModalsStore } from "@/store/modalsStore";
import { usePreferencesStore } from "@/store/preferencesStore";
import { createDefaultConfig, useStudioStore } from "@/store/studioStore";
import { DEFAULT_PREFERENCES, PREVIEW_ZOOM_OPTIONS } from "@/lib/constants";
import type { Rect } from "@/lib/types";

function makePngPacket(timeMs: number, durationMs = 100): ArrayBuffer {
  const magic = new TextEncoder().encode("NVSFPRV1");
  const pngBytes = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0]);
  const buf = new ArrayBuffer(24 + pngBytes.byteLength);
  const bytes = new Uint8Array(buf);
  const view = new DataView(buf);
  bytes.set(magic, 0);
  view.setBigUint64(8, BigInt(Math.max(0, Math.round(timeMs))), true);
  view.setBigUint64(16, BigInt(durationMs), true);
  bytes.set(pngBytes, 24);
  return buf;
}

interface MockTauriOptions {
  holdAtMs?: number;
}

function installMockTauri(opts: MockTauriOptions = {}) {
  let blobSeq = 1;
  const createdUrls = new Map<string, number>();
  const invoked: Array<{ cmd: string; args?: Record<string, unknown> }> = [];
  const suggestions: Array<{
    resolve: (regions: Array<Rect>) => void;
    reject: (error: Error) => void;
  }> = [];
  let activePreview = 0;
  let maxActivePreview = 0;
  let releaseHeld: (() => void) | null = null;
  let heldReady = false;
  let heldArmed = opts.holdAtMs !== undefined;

  const origCreate = URL.createObjectURL;
  const origRevoke = URL.revokeObjectURL;

  URL.createObjectURL = vi.fn(() => {
    const url = `blob:mock-${blobSeq++}`;
    createdUrls.set(url, 0);
    return url;
  });
  URL.revokeObjectURL = vi.fn((url: string) => {
    if (createdUrls.has(url)) {
      createdUrls.set(url, (createdUrls.get(url) ?? 0) + 1);
    }
  });

  const invoke = vi.fn(async (cmd: string, args: Record<string, unknown> = {}) => {
    invoked.push({ cmd, args });
    switch (cmd) {
      case "get_preferences":
        return {
          preferences: { ...DEFAULT_PREFERENCES, theme: "dark", surface: "dark" },
          effective_projects_dir: "/tmp/projects",
          effective_temp_dir: "/tmp/temp",
          effective_cache_dir: "/tmp/cache",
          effective_exports_dir: null,
          cache: { cache_dir: "/tmp/cache", temp_dir: "/tmp/temp", files: 0, bytes: 0 },
        };
      case "save_preferences":
        return {
          preferences: args.preferences,
          effective_projects_dir: "/tmp/projects",
          effective_temp_dir: "/tmp/temp",
          effective_cache_dir: "/tmp/cache",
          effective_exports_dir: null,
          cache: { cache_dir: "/tmp/cache", temp_dir: "/tmp/temp", files: 0, bytes: 0 },
        };
      case "wgpu_status":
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
      case "take_startup_project":
      case "save_project":
      case "save_project_as":
        return null;
      case "queue_list":
      case "list_history":
      case "model_catalog":
      case "language_catalog":
        return [];
      case "ui_ready":
      case "set_window_theme":
      case "confirm_close":
      case "replace_project":
        return undefined;
      case "e2e_fixture": {
        const name = String(args.fixture ?? "en.mp4");
        const output = String(args.output ?? "ui-en.srt");
        const isContrast = name === "source-a.mp4";
        return {
          source: {
            token: `src-${name}-${invoked.length}`,
            name,
            fingerprint: "a".repeat(64),
            media: {
              width: isContrast ? 320 : 640,
              height: isContrast ? 240 : 360,
              duration_ms: isContrast ? 1000 : 6000,
              codec: "mpeg4",
              time_base_num: 1,
              time_base_den: 10,
              subtitle_streams: 0,
              rotation: 0,
              fps: 10,
            },
          },
          output: { token: `out-${output}`, name: output },
        };
      }
      case "preview_initial_frame":
        return 0;
      case "preview_transport": {
        activePreview += 1;
        maxActivePreview = Math.max(maxActivePreview, activePreview);
        const timeMs = Number(args.timeMs ?? 0);
        const pkt = makePngPacket(timeMs, 100);
        if (heldArmed && timeMs === opts.holdAtMs) {
          heldArmed = false;
          await new Promise<void>((resolve) => {
            heldReady = true;
            releaseHeld = resolve;
          });
        }
        activePreview -= 1;
        return pkt;
      }
      case "suggest_regions":
        return new Promise<Array<Rect>>((resolve, reject) => {
          suggestions.push({ resolve, reject });
        });
      case "start_job":
        return "job-1";
      case "job_status":
        return { id: "job-1", state: "running", progress: null, error: null, project_ready: false };
      default:
        return null;
    }
  });

  (window as unknown as Record<string, unknown>).__TAURI__ = {
    core: { invoke },
    event: { listen: vi.fn(async () => () => {}) },
  };

  return {
    invoked,
    suggestions,
    createdUrls,
    getActive: () => activePreview,
    getMaxActive: () => maxActivePreview,
    isHeldReady: () => heldReady,
    release: () => {
      releaseHeld?.();
      releaseHeld = null;
    },
    restore: () => {
      URL.createObjectURL = origCreate;
      URL.revokeObjectURL = origRevoke;
      delete (window as unknown as Record<string, unknown>).__TAURI__;
    },
  };
}

let mock: ReturnType<typeof installMockTauri> | null = null;

let memoryStorage = new Map<string, string>();

beforeEach(() => {
  process.env.NEXT_PUBLIC_NVSF_E2E = "1";
  memoryStorage = new Map<string, string>();
  Object.defineProperty(window, "localStorage", {
    configurable: true,
    value: {
      getItem: (k: string) => memoryStorage.get(k) ?? null,
      setItem: (k: string, v: string) => {
        memoryStorage.set(k, v);
      },
      removeItem: (k: string) => {
        memoryStorage.delete(k);
      },
      clear: () => {
        memoryStorage.clear();
      },
      key: (i: number) => [...memoryStorage.keys()][i] ?? null,
      get length() {
        return memoryStorage.size;
      },
    },
  });
  document.documentElement.dataset.theme = "dark";
  useModalsStore.setState({ activeModal: "none", popoverOpenCount: 0, tooltip: null });
  usePreferencesStore.setState({ saved: { ...DEFAULT_PREFERENCES }, loaded: false });
  useStudioStore.setState({
    route: "Extract",
    tool: "select",
    lastHandSubtool: "hand",
    source: null,
    destination: null,
    project: null,
    config: createDefaultConfig(),
    guides: [],
    rulersVisible: false,
    selected: { kind: "region", index: 0 },
    selectedSegment: null,
    currentTimeMs: 0,
    displayedTimeMs: null,
    frameDurationMs: 100,
    isPlaying: false,
    playbackRate: 1,
    muted: false,
    previewZoom: "fit",
    panX: 0,
    panY: 0,
    timelineZoom: 1,
    markInMs: null,
    markOutMs: null,
    admitting: false,
    suggesting: false,
    busy: false,
    previewBusy: false,
    dirty: false,
    draftDirty: false,
    rawSource: false,
    frameUrl: null,
    error: null,
    undoStack: [],
    redoStack: [],
    queue: [],
    history: [],
    notices: [],
    activeToast: null,
  });
  mock = installMockTauri();
});

afterEach(() => {
  cleanup();
  mock?.restore();
  mock = null;
  delete process.env.NEXT_PUBLIC_NVSF_E2E;
});

async function loadFixture(testId = "e2e-load-fixture") {
  const btn = document.querySelector<HTMLButtonElement>(`[data-testid=${testId}]`);
  expect(btn).not.toBeNull();
  act(() => {
    btn?.click();
  });
  await waitFor(() => {
    expect(document.querySelector(".source-frame")).not.toBeNull();
    expect(document.querySelector<HTMLElement>(".preview-shell")?.dataset.displayedTimeMs).toBe(
      "0",
    );
    expect(document.querySelector(".preview-shell")?.getAttribute("aria-busy")).toBe("false");
  });
}

async function suggest() {
  const button = document.querySelector<HTMLButtonElement>("#suggest-regions");
  expect(button?.disabled).toBe(false);
  fireEvent.click(button!);
  await waitFor(() => expect(mock?.suggestions).toHaveLength(1));
  return mock!.suggestions[0]!;
}

describe("subtitle region suggestion ownership", () => {
  const detected = [{ x: 0.1, y: 0.8, width: 0.8, height: 0.1 }];

  const changes = ["source", "regions", "language", "rotation"] as const;
  it.each(changes.flatMap((change) => [false, true].map((rejected) => ({ change, rejected }))))(
    "ignores stale response after changing $change (error=$rejected)",
    async ({ change, rejected }) => {
      render(<StudioApp />);
      await loadFixture();
      const pending = await suggest();
      if (change === "source") {
        const token = useStudioStore.getState().source?.token;
        await loadFixture("e2e-load-contrast");
        expect(useStudioStore.getState().source?.token).not.toBe(token);
      } else {
        act(() => {
          const st = useStudioStore.getState();
          if (change === "regions") {
            st.setRegions([{ x: 0.2, y: 0.2, width: 0.4, height: 0.1 }], true);
            st.setSelected(null);
          } else if (change === "language") {
            st.patchConfig({ language: "fa" });
          } else {
            st.patchConfig({ rotation_deg: 90 }, true);
          }
        });
      }
      const before = useStudioStore.getState();
      await act(async () => {
        if (rejected) {
          pending.reject(new Error("obsolete detector failure"));
        } else {
          pending.resolve(detected);
        }
      });
      await waitFor(() => expect(useStudioStore.getState().suggesting).toBe(false));
      const after = useStudioStore.getState();
      expect(after.config.regions).toBe(before.config.regions);
      expect(after.selected).toBe(before.selected);
      expect(after.undoStack).toBe(before.undoStack);
      expect(after.redoStack).toBe(before.redoStack);
      expect(after.dirty).toBe(before.dirty);
      expect(after.notices).toBe(before.notices);
      expect(after.activeToast).toBe(before.activeToast);
      expect(after.error).toBe(before.error);
    },
  );

  it("only the current request may publish a result or clear scanning", async () => {
    render(<StudioApp />);
    await loadFixture();
    const first = await suggest();
    fireEvent.click(document.querySelector<HTMLButtonElement>("#menu-trigger-tools")!);
    const item = [...document.querySelectorAll<HTMLButtonElement>("[role=menuitem]")].find(
      (button) => button.textContent?.trim() === "Suggest subtitle regions",
    );
    expect(item).toBeDefined();
    fireEvent.click(item!);
    await waitFor(() => expect(mock?.suggestions).toHaveLength(2));
    const second = mock!.suggestions[1]!;
    const before = useStudioStore.getState();
    await act(async () => first.resolve(detected));
    expect(useStudioStore.getState().suggesting).toBe(true);
    expect(useStudioStore.getState().config.regions).toBe(before.config.regions);
    expect(useStudioStore.getState().notices).toBe(before.notices);
    await act(async () => second.resolve(detected));
    await waitFor(() => expect(useStudioStore.getState().suggesting).toBe(false));
    expect(useStudioStore.getState().config.regions).toEqual(detected);
    expect(useStudioStore.getState().selected).toEqual({ kind: "region", index: 0 });
    expect(useStudioStore.getState().activeToast?.tone).toBe("success");
  });

  it.each([false, true])("preserves current empty/error notice (error=%s)", async (rejected) => {
    render(<StudioApp />);
    await loadFixture();
    const pending = await suggest();
    const before = useStudioStore.getState();
    await act(async () => {
      if (rejected) {
        pending.reject(new Error("current detector failure"));
      } else {
        pending.resolve([]);
      }
    });
    await waitFor(() => expect(useStudioStore.getState().suggesting).toBe(false));
    expect(useStudioStore.getState().config.regions).toBe(before.config.regions);
    expect(useStudioStore.getState().activeToast?.tone).toBe(rejected ? "error" : "warning");
  });
});

describe("WebDriver GUI E2E contracts", () => {
  it("admits fixture cleanly, toggles setup dirty flags, and clears timeline cleanly", async () => {
    render(<StudioApp />);
    await loadFixture();

    const save = document.querySelector<HTMLButtonElement>("#header-save");
    expect(save?.getAttribute("aria-label")).toBe("Save");

    // Verify all 3 setup checkboxes dirty and restore cleanly (gui_studio::verify_setup_dirty).
    for (const labelText of [
      "Require proven GPU execution",
      "Explicit Persian normalization",
      "Allow replacing the selected output",
    ]) {
      const label = [...document.querySelectorAll("label.check")].find(
        (n) => n.textContent?.trim() === labelText,
      );
      const input = label?.querySelector<HTMLInputElement>("input[type=checkbox]");
      expect(input).not.toBeNull();
      act(() => {
        input?.click();
      });
      await waitFor(() => {
        expect(save?.getAttribute("aria-label")).toBe("Save unsaved changes");
        expect(save?.querySelector(".unsaved-dot")).not.toBeNull();
      });
      act(() => {
        input?.click();
      });
      await waitFor(() => {
        expect(save?.getAttribute("aria-label")).toBe("Save");
      });
    }

    // Timeline add, invert, snap (must NOT touch localStorage('nvsf-theme')), and reset.
    expect(window.localStorage.getItem("nvsf-theme")).toBeNull();
    act(() => {
      document.querySelector<HTMLButtonElement>("#timeline-add")?.click();
    });
    await waitFor(() => {
      expect(document.querySelectorAll(".ocr-timeline-segment").length).toBe(1);
      expect(document.querySelector("#header-save")?.getAttribute("aria-label")).toBe(
        "Save unsaved changes",
      );
    });
    act(() => {
      document.querySelector<HTMLInputElement>("#timeline-invert")?.click();
    });
    await waitFor(() => {
      expect(document.querySelector(".frame.editable")?.getAttribute("data-ocr-inverted")).toBe(
        "true",
      );
    });
    act(() => {
      document.querySelector<HTMLButtonElement>("#timeline-snap")?.click();
    });
    await waitFor(() => {
      expect(document.querySelector("#timeline-snap")?.getAttribute("aria-pressed")).toBe("false");
    });
    expect(window.localStorage.getItem("nvsf-theme")).toBeNull();

    // Disjoint Mark In / Mark Out segments preserve global #range-start / #range-end.
    act(() => {
      document.querySelector<HTMLButtonElement>("#timeline-reset")?.click();
    });
    await waitFor(() => {
      expect(document.querySelectorAll(".ocr-timeline-segment").length).toBe(0);
      expect(document.querySelector("#header-save")?.getAttribute("aria-label")).toBe("Save");
    });
    act(() => {
      useStudioStore.getState().setCurrentTimeMs(500);
    });
    act(() => {
      document.querySelector<HTMLButtonElement>("#set-start")?.click();
      useStudioStore.getState().setCurrentTimeMs(1500);
    });
    act(() => {
      document.querySelector<HTMLButtonElement>("#set-end")?.click();
      document.querySelector<HTMLButtonElement>("#timeline-add")?.click();
    });
    await waitFor(() => {
      expect(document.querySelector<HTMLInputElement>("#timeline-start")?.value).toBe(
        "00:00:00.500",
      );
      expect(document.querySelector<HTMLInputElement>("#timeline-end")?.value).toBe("00:00:01.500");
      expect(document.querySelector<HTMLInputElement>("#range-start")?.value).toBe("00:00:00.000");
      expect(document.querySelector<HTMLInputElement>("#range-end")?.value).toBe("");
    });

    // Synthetic change on #timeline-start rejects overlap and restores input value.
    const tlStart = document.querySelector<HTMLInputElement>("#timeline-start");
    expect(tlStart).not.toBeNull();
    if (tlStart) {
      act(() => {
        useStudioStore.getState().setCurrentTimeMs(3000);
      });
      act(() => {
        document.querySelector<HTMLButtonElement>("#set-start")?.click();
        useStudioStore.getState().setCurrentTimeMs(4000);
      });
      act(() => {
        document.querySelector<HTMLButtonElement>("#set-end")?.click();
        document.querySelector<HTMLButtonElement>("#timeline-add")?.click();
      });
      await waitFor(() => {
        expect(document.querySelectorAll(".ocr-timeline-segment").length).toBe(2);
      });
      act(() => {
        tlStart.value = "1000";
        tlStart.dispatchEvent(new Event("change", { bubbles: true }));
      });
      await waitFor(() => {
        expect(tlStart.value).toBe("00:00:03.000");
        expect(document.querySelector("[role=alert]")?.textContent).toContain("overlap");
      });
    }
  });

  it("supports synthetic playback-rate 0.1..10x, zoom 1%/10000%, and native ruler guides", async () => {
    render(<StudioApp />);
    await loadFixture();

    // Playback rate 10x preset (gui_studio.rs).
    act(() => {
      document.querySelector<HTMLButtonElement>("#playback-rate")?.click();
    });
    const preset10 = [
      ...document.querySelectorAll<HTMLButtonElement>("#speed-popover .speed-presets button"),
    ].find((b) => b.textContent?.trim() === "10×");
    expect(preset10).not.toBeNull();
    act(() => {
      preset10?.click();
    });
    expect(document.querySelector("#playback-rate")?.textContent?.trim()).toBe("10×");

    // Zoom select 1% and 10000% (gui_studio_v4.rs).
    const zoomSel = document.querySelector<HTMLSelectElement>("#preview-zoom");
    expect(zoomSel).not.toBeNull();
    if (zoomSel) {
      act(() => {
        zoomSel.value = "1";
        zoomSel.dispatchEvent(new Event("change", { bubbles: true }));
      });
      expect(
        Number.parseFloat(
          document.querySelector<HTMLElement>(".frame")?.style.getPropertyValue("--zoom-width") ??
            "",
        ),
      ).toBe(1);
      act(() => {
        zoomSel.value = "10000";
        zoomSel.dispatchEvent(new Event("change", { bubbles: true }));
      });
      expect(
        Number.parseFloat(
          document.querySelector<HTMLElement>(".frame")?.style.getPropertyValue("--zoom-width") ??
            "",
        ),
      ).toBe(10_000);
    }

    // Consecutive synchronous ruler drags create BOTH horizontal & vertical guides (gui_studio_v4.rs).
    act(() => {
      document.querySelector<HTMLButtonElement>("#menu-trigger-view")?.click();
    });
    act(() => {
      document.querySelector<HTMLButtonElement>("#menu-view-rulers")?.click();
    });
    await waitFor(() => {
      expect(document.querySelector("#ruler-top")).not.toBeNull();
      expect(document.querySelector("#ruler-left")).not.toBeNull();
    });
    act(() => {
      const top = document.querySelector<HTMLElement>("#ruler-top");
      const left = document.querySelector<HTMLElement>("#ruler-left");
      top?.dispatchEvent(new Event("pointerdown", { bubbles: true }));
      Object.defineProperty(new Event("pointerdown"), "button", { value: 0 });
      top?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, button: 0, clientX: 50, clientY: 10 }),
      );
      window.dispatchEvent(
        new MouseEvent("pointerup", { bubbles: true, button: 0, clientX: 50, clientY: 80 }),
      );
      left?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, button: 0, clientX: 10, clientY: 50 }),
      );
      window.dispatchEvent(
        new MouseEvent("pointerup", { bubbles: true, button: 0, clientX: 80, clientY: 50 }),
      );
    });
    await waitFor(() => {
      expect(document.querySelectorAll(".canvas-guide.horizontal").length).toBe(1);
      expect(document.querySelectorAll(".canvas-guide.vertical").length).toBe(1);
    });
  });

  it("serializes pending preview decodes and filters languages via synthetic input", async () => {
    mock?.restore();
    mock = installMockTauri({ holdAtMs: 100 });
    render(<StudioApp />);
    await loadFixture();

    // Language combobox Persian search via synthetic input (gui_language.rs).
    act(() => {
      document.querySelector<HTMLButtonElement>("#language-trigger")?.click();
    });
    const search = document.querySelector<HTMLInputElement>("#language-search");
    expect(search).not.toBeNull();
    expect(document.querySelectorAll("#language-results [role=option]").length).toBe(160);
    if (search) {
      act(() => {
        search.value = "فارسی";
        search.dispatchEvent(new Event("input", { bubbles: true }));
      });
      await waitFor(() => {
        expect(document.querySelector("#language-option-fa")).not.toBeNull();
      });
      act(() => {
        document.querySelector<HTMLButtonElement>("#language-option-fa")?.click();
      });
      expect(document.querySelector<HTMLElement>("#language")?.dataset.value).toBe("fa");
    }

    // Hold seek at 100ms, admit source B while held, assert maxActive === 1.
    const timeline = document.querySelector<HTMLInputElement>("#preview-timeline");
    expect(timeline).not.toBeNull();
    if (timeline) {
      act(() => {
        timeline.value = "100";
        timeline.dispatchEvent(new Event("change", { bubbles: true }));
      });
      await waitFor(() => {
        expect(mock?.isHeldReady()).toBe(true);
      });
      act(() => {
        document.querySelector<HTMLButtonElement>("[data-testid=e2e-load-queue-fixture]")?.click();
      });
      expect(mock.getMaxActive()).toBe(1);
      act(() => {
        mock?.release();
      });
      await waitFor(() => {
        expect(mock?.getActive()).toBe(0);
        expect(document.querySelector(".preview-shell")?.getAttribute("aria-busy")).toBe("false");
      });
    }
  });

  it("handles native dialog cancel events and close-modal unlock IPC", async () => {
    render(<StudioApp />);
    await loadFixture();

    act(() => {
      useModalsStore.getState().openModal("about");
    });
    await waitFor(() => {
      expect(document.querySelector("#about-modal")?.hasAttribute("open")).toBe(true);
    });
    const cancelEv = new Event("cancel", { cancelable: true });
    act(() => {
      document.querySelector("#about-modal")?.dispatchEvent(cancelEv);
    });
    expect(cancelEv.defaultPrevented).toBe(true);
    expect(document.querySelector("#about-modal")?.hasAttribute("open")).toBe(false);

    act(() => {
      useModalsStore.getState().openModal("close");
    });
    await waitFor(() => {
      expect(document.querySelector("#close-cancel")).not.toBeNull();
    });
    act(() => {
      fireEvent.click(document.querySelector("#close-cancel")!);
    });
    expect(
      mock?.invoked.some((i) => i.cmd === "confirm_close" && i.args?.action === "cancel"),
    ).toBe(true);
  });

  it("renders ReviewView source frame, status filter select, and clean draft editing", async () => {
    useStudioStore.setState({
      route: "Review",
      frameUrl: "blob:review-frame",
      project: {
        schema: 1,
        source_hash: "a".repeat(64),
        config_hash: "b".repeat(64),
        model_hash: "c".repeat(64),
        config: createDefaultConfig(),
        media: {
          width: 640,
          height: 360,
          duration_ms: 6000,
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
            confidence: 0.95,
            reviewed: false,
            edited: false,
            crop: null,
          },
          {
            id: 2,
            track: 0,
            start_ms: 1500,
            end_ms: 2500,
            text: "World",
            raw_text: "World",
            confidence: 0.92,
            reviewed: true,
            edited: true,
            crop: null,
          },
        ],
        processed_ms: 6000,
        active_appearances: [],
        guides: [],
        completed: true,
        warnings: [],
      },
    });
    render(<StudioApp />);
    expect(document.querySelector(".preview-shell .source-frame")).not.toBeNull();
    const filter = document.querySelector<HTMLSelectElement>(".review-toolbar select");
    expect(filter).not.toBeNull();
    if (filter) {
      act(() => {
        filter.value = "edited";
        filter.dispatchEvent(new Event("change", { bubbles: true }));
      });
      await waitFor(() => {
        expect(document.querySelectorAll(".cue-row").length).toBe(1);
      });
      act(() => {
        filter.value = "all";
        filter.dispatchEvent(new Event("change", { bubbles: true }));
      });
      await waitFor(() => {
        expect(document.querySelectorAll(".cue-row").length).toBe(2);
      });
    }
    const ta = document.querySelector<HTMLTextAreaElement>("#cue-text");
    expect(ta?.value).toBe("Hello");
    if (ta) {
      act(() => {
        ta.value = "";
        ta.dispatchEvent(new Event("input", { bubbles: true }));
      });
      expect(ta.value).toBe("");
      act(() => {
        ta.value = "سلام Numera ۱۶";
        ta.dispatchEvent(new Event("input", { bubbles: true }));
      });
      expect(useStudioStore.getState().draftDirty).toBe(true);
    }
  });

  it("exposes percentage zoom options, syncs focusMode dataset, and toggles visible pan buttons", () => {
    const values = PREVIEW_ZOOM_OPTIONS.map((opt) => opt.value);
    expect(values).toContain("fit");
    expect(values).toContain("100");
    expect(values).toContain("200");
    expect(values).toContain("400");

    act(() => {
      useStudioStore.getState().setFocusMode(true);
    });
    expect(document.documentElement.dataset.focusMode).toBe("true");
    act(() => {
      useStudioStore.getState().setFocusMode(false);
    });
    expect(document.documentElement.dataset.focusMode).toBeUndefined();

    act(() => {
      useStudioStore.setState({
        route: "Extract",
        previewZoom: "fit",
        source: {
          token: "src-1",
          name: "en.mp4",
          fingerprint: "fp-1",
          media: {
            width: 640,
            height: 360,
            duration_ms: 6000,
            fps: 10,
            codec: "h264",
            time_base_num: 1,
            time_base_den: 1000,
            subtitle_streams: 0,
            rotation: 0,
          },
        },
      });
    });
    render(<StudioApp />);
    expect(document.querySelector("button[aria-label='Pan preview right']")).toBeNull();
    expect(document.querySelector("button[aria-label='Pan preview down']")).toBeNull();

    act(() => {
      useStudioStore.getState().setPreviewZoom(4);
    });
    const panRight = document.querySelector("button[aria-label='Pan preview right']");
    const panDown = document.querySelector("button[aria-label='Pan preview down']");
    expect(panRight).not.toBeNull();
    expect(panDown).not.toBeNull();
    expect(panRight?.className).not.toContain("sr-only");
    expect(panDown?.className).not.toContain("sr-only");
  });
});
