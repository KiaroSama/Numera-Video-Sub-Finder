"use client";

import { X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, isTauriAvailable, listenEvent } from "@/lib/ipc";
import { usePreviewController } from "@/lib/usePreviewController";
import { useModalsStore } from "@/store/modalsStore";
import { usePreferencesStore } from "@/store/preferencesStore";
import { useStudioStore } from "@/store/studioStore";
import { DonateAboutModals } from "./DonateAboutModals";
import { E2eFixtureControls } from "./E2eFixtureControls";
import { InspectorPanel } from "./InspectorPanel";
import { ModelsView } from "./ModelsView";
import { PreferencesModal } from "./PreferencesModal";
import { HistoryView, QueueView } from "./QueueHistoryViews";
import { ReviewView } from "./ReviewView";
import { SettingsView } from "./SettingsView";
import { SidebarNav } from "./SidebarNav";
import { TimelineEditor } from "./TimelineEditor";
import { TitleBar } from "./TitleBar";
import { ToolDock } from "./ToolDock";
import { TooltipPortal } from "./TooltipPortal";
import { TransportBar } from "./TransportBar";
import { VideoStage } from "./VideoStage";
import { WorkspaceTopbar } from "./WorkspaceTopbar";

declare global {
  interface Window {
    __NVSF_CLOSE_READY__?: boolean;
    __NVSF_REVIEW_STATE__?: (lock?: boolean) => {
      dirty: boolean;
      draft: boolean;
      busy: boolean;
      revision: number;
    };
  }
}

export function StudioApp() {
  const route = useStudioStore((s) => s.route);
  const wgpu = useStudioStore((s) => s.wgpu);
  const source = useStudioStore((s) => s.source);
  const destination = useStudioStore((s) => s.destination);
  const config = useStudioStore((s) => s.config);
  const focusMode = useStudioStore((s) => s.focusMode);
  const setFocusMode = useStudioStore((s) => s.setFocusMode);
  const extracting = useStudioStore((s) => s.extracting);
  const activeToast = useStudioStore((s) => s.activeToast);
  const dismissToast = useStudioStore((s) => s.dismissToast);
  const appError = useStudioStore((s) => s.error);
  const pushNotice = useStudioStore((s) => s.pushNotice);

  const loadPrefs = usePreferencesStore((s) => s.load);
  const openModal = useModalsStore((s) => s.openModal);

  const [dropReady, setDropReady] = useState(false);
  const suggestRequest = useRef(0);

  const { performSeek, admitSource, togglePlay, stop, manualSeek } = usePreviewController();

  const handleOpenVideo = useCallback(async () => {
    if (!isTauriAvailable()) {
      return;
    }
    try {
      const grant = await api.pickSource(null);
      if (!grant) {
        return;
      }
      admitSource(grant, null, false);
      pushNotice(`Loaded ${grant.name}.`, "info");
    } catch (error) {
      pushNotice(String(error), "error");
    }
  }, [admitSource, pushNotice]);

  const handleChooseOutput = useCallback(async () => {
    if (!isTauriAvailable()) {
      return;
    }
    try {
      const dest = await api.chooseOutput();
      if (dest) {
        useStudioStore.getState().setDestination(dest);
      }
    } catch (error) {
      pushNotice(String(error), "error");
    }
  }, [pushNotice]);

  const handleSaveProject = useCallback(
    async (saveAs: boolean) => {
      if (!isTauriAvailable()) {
        return;
      }
      try {
        const st = useStudioStore.getState();
        const proj = st.project ? { ...st.project, config: st.config, guides: st.guides } : null;
        const savedPath = saveAs
          ? await api.saveProjectAs(proj, st.source?.token ?? null)
          : await api.saveProject(proj, st.source?.token ?? null);
        if (savedPath) {
          st.setDirty(false);
          st.pushNotice("Project saved.", "success");
        }
      } catch (error) {
        pushNotice(String(error), "error");
      }
    },
    [pushNotice],
  );

  const handleOpenProject = useCallback(async () => {
    if (!isTauriAvailable()) {
      return;
    }
    try {
      const proj = await api.pickProject();
      if (proj) {
        useStudioStore.getState().setProject(proj);
        useStudioStore.getState().setRoute("Review");
      }
    } catch (error) {
      pushNotice(String(error), "error");
    }
  }, [pushNotice]);

  const handleSuggestRegions = useCallback(async () => {
    const st = useStudioStore.getState();
    if (!st.source || !isTauriAvailable()) {
      return;
    }
    const request = ++suggestRequest.current;
    const token = st.source.token;
    const { language, rotation_deg, regions: originalRegions } = st.config;
    const isCurrent = () => {
      const current = useStudioStore.getState();
      return (
        request === suggestRequest.current &&
        current.source === st.source &&
        current.source?.token === token &&
        current.project === st.project &&
        current.config.language === language &&
        current.config.rotation_deg === rotation_deg &&
        current.config.regions === originalRegions
      );
    };
    st.setSuggesting(true);
    try {
      const regions = await api.suggestRegions(token, language, rotation_deg);
      if (!isCurrent()) {
        return;
      }
      if (regions.length > 0) {
        st.setRegions(regions, true);
        st.setSelected({ kind: "region", index: 0 });
        const devLabel = st.config.device === "cpu" ? "CPU" : "GPU";
        st.pushNotice(
          `Found ${regions.length} timed subtitle region${regions.length === 1 ? "" : "s"} (${devLabel}). Review before extracting.`,
          "success",
        );
      } else {
        st.pushNotice("No subtitle regions detected. Draw a region manually.", "warning");
      }
    } catch (error) {
      if (isCurrent()) {
        st.pushNotice(String(error), "error");
      }
    } finally {
      if (request === suggestRequest.current) {
        st.setSuggesting(false);
      }
    }
  }, []);

  const handleStartExtract = useCallback(async () => {
    const st = useStudioStore.getState();
    if (!st.source || !isTauriAvailable()) {
      return;
    }
    try {
      let out = st.destination;
      if (!out) {
        out = await api.chooseOutput();
        if (!out) {
          return;
        }
        st.setDestination(out);
      }
      st.setBusy(true);
      st.setExtracting(true);
      await api.startJob(st.source.token, out.token, st.config);
      st.pushNotice("Extraction started.", "info");
    } catch (error) {
      st.setExtracting(false);
      st.setBusy(false);
      st.pushNotice(String(error), "error");
    }
  }, []);

  // Sync focusMode to document root for CSS/E2E visibility.
  useEffect(() => {
    if (focusMode) {
      document.documentElement.dataset.focusMode = "true";
    } else {
      delete document.documentElement.dataset.focusMode;
    }
  }, [focusMode]);

  // Expose close-guard bridge used by native Rust close handler & WebDriver tests.
  useEffect(() => {
    window.__NVSF_CLOSE_READY__ = true;
    window.__NVSF_REVIEW_STATE__ = (_lock?: boolean) => {
      const s = useStudioStore.getState();
      return {
        dirty: s.dirty || s.rawSource,
        draft: s.draftDirty,
        busy: s.busy,
        revision: s.revision,
      };
    };
  }, []);

  // Boot sequence: preferences, wgpu status, WebGL renderer probe, ui_ready, events.
  useEffect(() => {
    loadPrefs()
      .then(() => {
        if (isTauriAvailable()) {
          const resolved = document.documentElement.dataset.theme ?? "dark";
          api.uiReady(resolved).catch(() => {});
        }
      })
      .catch(() => {
        if (isTauriAvailable()) {
          api.uiReady("dark").catch(() => {});
        }
      });
    if (!isTauriAvailable()) {
      return;
    }

    api
      .wgpuStatus()
      .then((status) => useStudioStore.getState().setWgpu(status))
      .catch(() => {});

    try {
      const canvas = document.createElement("canvas");
      const gl = canvas.getContext("webgl2") ?? canvas.getContext("webgl");
      if (gl) {
        const dbg = gl.getExtension("WEBGL_debug_renderer_info");
        if (dbg) {
          const r = String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL));
          useStudioStore.getState().setWebglRenderer(r);
          api.logGraphicsRenderer(r).catch(() => {});
        }
      }
    } catch {
      // Ignore WebGL probe failure.
    }

    api
      .takeStartupProject()
      .then((proj) => {
        if (proj) {
          useStudioStore.getState().setProject(proj);
          useStudioStore.getState().setRoute("Review");
        }
      })
      .catch(() => {});

    api
      .queueList()
      .then((q) => useStudioStore.getState().setQueue(q))
      .catch(() => {});
    api
      .listHistory()
      .then((h) => useStudioStore.getState().setHistory(h))
      .catch(() => {});
    api
      .modelCatalog()
      .then((m) => useStudioStore.getState().setModels(m))
      .catch(() => {});
    api
      .languageCatalog()
      .then((l) => useStudioStore.getState().setLanguagePacks(l))
      .catch(() => {});

    let unlistenDrag: (() => void) | null = null;
    let unlistenClose: (() => void) | null = null;
    let unlistenDrop: (() => void) | null = null;
    void listenEvent<boolean>("nvsf://drag-state", (dragging) => {
      useStudioStore.getState().setDraggingFile(Boolean(dragging));
    }).then((fn) => {
      unlistenDrag = fn;
    });
    void listenEvent<void>("nvsf://close-requested", () => {
      openModal("close");
    }).then((fn) => {
      unlistenClose = fn;
    });
    void listenEvent<string>("nvsf://files-dropped", (token) => {
      const cfg = useStudioStore.getState().config;
      api
        .acceptDroppedPaths(token, cfg)
        .then((outcome) => {
          if (outcome.source) {
            admitSource(outcome.source, null, false);
            pushNotice(`Loaded dropped video: ${outcome.source.name}`, "info");
          } else if (outcome.added_count > 0) {
            useStudioStore.getState().setQueue(outcome.queued);
            pushNotice(`Queued ${outcome.added_count} dropped video(s).`, "info");
          }
        })
        .catch((error: unknown) => {
          useStudioStore.getState().setError(String(error));
        });
    }).then((fn) => {
      unlistenDrop = fn;
      setDropReady(true);
    });

    return () => {
      unlistenDrag?.();
      unlistenClose?.();
      unlistenDrop?.();
    };
  }, [admitSource, loadPrefs, openModal, pushNotice]);

  // Poll extraction worker status while extracting and transition to Review on completion.
  useEffect(() => {
    if (!extracting || !isTauriAvailable()) {
      return;
    }
    let cancelled = false;
    const poll = async () => {
      try {
        const status = await api.jobStatus();
        if (cancelled) {
          return;
        }
        const st = useStudioStore.getState();
        st.setJob(status);
        if (status.state === "completed" && status.project_ready) {
          const proj = await api.currentProject().catch(() => null);
          if (cancelled) {
            return;
          }
          if (proj) {
            st.setProject(proj);
          }
          st.setRawSource(false);
          st.setDirty(false);
          st.setExtracting(false);
          st.setBusy(false);
          api
            .queueList()
            .then((q) => useStudioStore.getState().setQueue(q))
            .catch(() => {});
          st.setRoute("Review");
          if (st.source) {
            void performSeek(0, 0);
          }
          return;
        }
        if (status.state === "failed" || status.state === "cancelled") {
          st.setExtracting(false);
          st.setBusy(false);
          st.setError(status.error ?? "Extraction stopped.");
          return;
        }
      } catch {
        // Retry on next interval tick.
      }
      if (!cancelled) {
        timer = setTimeout(() => {
          void poll();
        }, 250);
      }
    };
    let timer = setTimeout(() => {
      void poll();
    }, 250);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [extracting, performSeek]);

  // Global keyboard shortcuts honoring modal isolation and physical key codes.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const modal = useModalsStore.getState().activeModal;
      const st = useStudioStore.getState();

      if (modal !== "none") {
        if (modal === "shortcuts" && (e.key === "Escape" || e.key === "F1")) {
          e.preventDefault();
          useModalsStore.getState().closeModal();
          return;
        }
        if (
          modal === "about" ||
          modal === "donate" ||
          modal === "close" ||
          modal === "preferences"
        ) {
          if (e.key === "Escape") {
            return;
          }
          e.preventDefault();
          e.stopPropagation();
          return;
        }
      }

      if (e.key === "Escape" && st.focusMode) {
        e.preventDefault();
        st.setFocusMode(false);
        return;
      }

      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
        return;
      }

      if (e.key === "F1") {
        e.preventDefault();
        openModal("shortcuts");
      } else if (e.key === "`") {
        e.preventDefault();
        st.setFocusMode(!st.focusMode);
      } else if (e.ctrlKey && e.code === "KeyR") {
        e.preventDefault();
        st.setRulersVisible(!st.rulersVisible);
      } else if (e.ctrlKey && e.code === "KeyO") {
        e.preventDefault();
        handleOpenVideo().catch(() => {});
      } else if (e.ctrlKey && e.code === "KeyS") {
        e.preventDefault();
        handleSaveProject(e.shiftKey).catch(() => {});
      } else if (e.ctrlKey && e.code === "KeyZ") {
        e.preventDefault();
        if (st.busy) {
          return;
        }
        if (e.shiftKey) {
          st.redo();
        } else {
          st.undo();
        }
      } else if (e.ctrlKey && e.code === "KeyY") {
        e.preventDefault();
        if (st.busy) {
          return;
        }
        st.redo();
      } else if (e.ctrlKey && e.key === ",") {
        e.preventDefault();
        openModal("preferences");
      } else if (e.key === "Delete" && st.selected) {
        e.preventDefault();
        if (st.selected.kind === "exclusion") {
          st.setExclusions(
            st.config.exclusions.filter((_, i) => i !== st.selected?.index),
            true,
          );
          st.setSelected(null);
        } else if (st.config.regions.length > 1) {
          st.setRegions(
            st.config.regions.filter((_, i) => i !== st.selected?.index),
            true,
          );
          st.setSelected({ kind: "region", index: 0 });
        }
      } else if (e.key === " ") {
        e.preventDefault();
        if (st.source) {
          st.setPlaying(!st.isPlaying);
        }
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        if (st.source) {
          const step = e.shiftKey ? 0 : 1;
          const target = e.shiftKey ? st.currentTimeMs + 400 : st.currentTimeMs;
          performSeek(target, step).catch(() => {});
        }
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        if (st.source) {
          const step = e.shiftKey ? 0 : -1;
          const target = e.shiftKey ? Math.max(0, st.currentTimeMs - 400) : st.currentTimeMs;
          performSeek(target, step).catch(() => {});
        }
      } else if (e.code === "KeyM") {
        e.preventDefault();
        st.setMuted(!st.muted);
      } else if (e.code === "KeyV") {
        e.preventDefault();
        st.setTool("select");
      } else if (e.code === "KeyR" && e.shiftKey) {
        e.preventDefault();
        st.setTool("rotate");
      } else if (e.code === "KeyR") {
        e.preventDefault();
        st.setTool("region");
      } else if (e.code === "KeyH") {
        e.preventDefault();
        st.setTool("hand");
      } else if (e.code === "KeyZ") {
        e.preventDefault();
        st.setTool("zoom");
      } else if (e.code === "KeyC") {
        e.preventDefault();
        st.setTool("razor");
      } else if (e.key === "0") {
        e.preventDefault();
        st.resetView();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [handleOpenVideo, handleSaveProject, openModal, performSeek]);

  const showE2e = process.env.NEXT_PUBLIC_NVSF_E2E === "1";

  return (
    <div
      data-native-drop-ready={dropReady ? "true" : "false"}
      style={{
        background: wgpu.active && source && route === "Extract" ? "transparent" : "var(--bg)",
        color: "var(--text)",
      }}
      className="app-shell flex h-full w-full max-w-full flex-col overflow-hidden"
    >
      <a
        className="skip-link"
        href="#main-content"
        onClick={() => document.getElementById("main-content")?.focus()}
      >
        Skip to workspace
      </a>

      <TitleBar
        onOpenVideo={() => void handleOpenVideo()}
        onSaveProject={(sa) => void handleSaveProject(sa)}
        onOpenProject={() => void handleOpenProject()}
        onSuggestRegions={() => void handleSuggestRegions()}
      />

      <div
        className={`shell flex min-h-0 w-full min-w-0 max-w-full flex-1 overflow-hidden ${focusMode ? "focus-mode" : ""}`}
      >
        <SidebarNav />

        <main
          id="main-content"
          tabIndex={-1}
          className={`flex min-w-0 max-w-full flex-1 flex-col overflow-hidden outline-none ${
            wgpu.active && source && route === "Extract" ? "bg-transparent" : ""
          }`}
        >
          <WorkspaceTopbar
            onOpenVideo={() => void handleOpenVideo()}
            onSaveProject={(sa) => void handleSaveProject(sa)}
          />

          {appError && (
            <div
              role="alert"
              className="flex items-center justify-between bg-red-900/75 px-3 py-1.5 text-xs text-red-50"
            >
              <span>{appError}</span>
              <button
                type="button"
                aria-label="Dismiss error"
                onClick={() => useStudioStore.getState().setError(null)}
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          )}

          {route === "Extract" && (
            <div className="extract-grid flex min-h-0 w-full min-w-0 flex-1 overflow-hidden">
              <ToolDock />
              <div className="source-panel flex min-w-0 flex-1 flex-col overflow-hidden">
                <VideoStage onOpenVideo={() => void handleOpenVideo()} onSeek={performSeek} />
                <TransportBar
                  onSeek={performSeek}
                  onManualSeek={manualSeek}
                  onTogglePlay={togglePlay}
                  onStop={stop}
                />
                <TimelineEditor onSeek={performSeek} />
              </div>
              <InspectorPanel
                onSuggestRegions={() => void handleSuggestRegions()}
                onStartExtract={() => void handleStartExtract()}
                onChooseOutput={() => void handleChooseOutput()}
              />
            </div>
          )}
          {route === "Queue" && (
            <QueueView
              onStarted={(src, out) => {
                admitSource(src, out, false, true);
                useStudioStore.getState().setBusy(true);
                useStudioStore.getState().setExtracting(true);
              }}
            />
          )}
          {route === "Review" && <ReviewView />}
          {route === "Models" && <ModelsView />}
          {route === "History" && <HistoryView />}
          {route === "Settings" && <SettingsView />}
          {showE2e && <E2eFixtureControls onAdmitSource={admitSource} />}
        </main>

        {focusMode && (
          <div className="focus-hud">
            <span>Focus mode</span>
            <button
              type="button"
              onClick={() => setFocusMode(false)}
              className="rounded border border-[var(--strong-border)] px-2 py-0.5 text-[11px]"
            >
              Exit (Esc)
            </button>
          </div>
        )}
      </div>

      {activeToast && (
        <div className="toast-stack">
          <div className="toast-item notice flex items-center gap-2">
            <span role="status" aria-live="polite">
              {activeToast.text}
            </span>
            <button
              type="button"
              aria-label="Dismiss message"
              onClick={dismissToast}
              className="opacity-70 hover:opacity-100"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      )}

      <PreferencesModal />
      <DonateAboutModals />
      <TooltipPortal />

      <span className="sr-only">{destination?.name ?? config.output}</span>
    </div>
  );
}
