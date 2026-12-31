import { create } from "zustand";
import type {
  AppRoute,
  DestinationGrant,
  ExtractConfig,
  HistoryEntry,
  JobStatus,
  LanguagePackStatus,
  ModelStatus,
  NoticeItem,
  Project,
  QueueEntry,
  Rect,
  RulerUnit,
  SavedGuide,
  SelectedTarget,
  SourceGrant,
  StudioTool,
  TimelineSegment,
  UpdateStatus,
  WgpuStatus,
} from "@/lib/types";

export const DEFAULT_REGION: Rect = { x: 0.08, y: 0.78, width: 0.84, height: 0.16 };

export function createDefaultConfig(): ExtractConfig {
  return {
    input: "",
    output: "",
    data_root: null,
    language: "en",
    device: "auto",
    quality: "balanced",
    regions: [{ ...DEFAULT_REGION }],
    exclusions: [],
    start_ms: 0,
    end_ms: null,
    timeline: [],
    rotation_deg: 0,
    threads: 2,
    overwrite: true,
    normalize_persian: false,
    min_confidence: 0.7,
    gpu_required: false,
    accelerator_required: false,
  };
}

interface Snapshot {
  regions: Array<Rect>;
  exclusions: Array<Rect>;
  timeline: Array<TimelineSegment>;
  guides: Array<SavedGuide>;
  rotation_deg: number;
}

interface StudioState {
  route: AppRoute;
  tool: StudioTool;
  lastHandSubtool: "hand" | "rotate";
  source: SourceGrant | null;
  destination: DestinationGrant | null;
  project: Project | null;
  config: ExtractConfig;
  guides: Array<SavedGuide>;
  rulersVisible: boolean;
  rulerUnit: RulerUnit;
  selected: SelectedTarget | null;
  selectedSegment: number | null;
  currentTimeMs: number;
  isPlaying: boolean;
  playbackRate: number;
  muted: boolean;
  previewZoom: number | "fit";
  panX: number;
  panY: number;
  timelineZoom: number;
  focusMode: boolean;
  isMaximized: boolean;
  dirty: boolean;
  draftDirty: boolean;
  rawSource: boolean;
  drawExclusion: boolean;
  markInMs: number | null;
  markOutMs: number | null;
  admitting: boolean;
  busy: boolean;
  extracting: boolean;
  previewBusy: boolean;
  displayedTimeMs: number | null;
  frameDurationMs: number;
  revision: number;
  error: string | null;
  suggesting: boolean;
  job: JobStatus | null;
  queue: Array<QueueEntry>;
  history: Array<HistoryEntry>;
  models: Array<ModelStatus>;
  languagePacks: Array<LanguagePackStatus>;
  updateStatus: UpdateStatus | null;
  wgpu: WgpuStatus;
  notices: Array<NoticeItem>;
  activeToast: NoticeItem | null;
  undoStack: Array<Snapshot>;
  redoStack: Array<Snapshot>;
  frameUrl: string | null;
  frameWidth: number;
  frameHeight: number;
  isDraggingFile: boolean;
  webglRenderer: string;

  setRoute: (route: AppRoute) => void;
  setTool: (tool: StudioTool) => void;
  setSource: (source: SourceGrant | null) => void;
  setDestination: (dest: DestinationGrant | null) => void;
  setProject: (project: Project | null) => void;
  patchConfig: (patch: Partial<ExtractConfig>, recordUndo?: boolean) => void;
  setRegions: (regions: Array<Rect>, recordUndo?: boolean) => void;
  setExclusions: (exclusions: Array<Rect>, recordUndo?: boolean) => void;
  setTimeline: (timeline: Array<TimelineSegment>, recordUndo?: boolean) => void;
  setGuides: (guides: Array<SavedGuide>, recordUndo?: boolean) => void;
  setRulersVisible: (visible: boolean) => void;
  toggleRulerUnit: () => void;
  setSelected: (sel: SelectedTarget | null) => void;
  setSelectedSegment: (idx: number | null) => void;
  setCurrentTimeMs: (ms: number) => void;
  setPlaying: (playing: boolean) => void;
  setPlaybackRate: (rate: number) => void;
  setMuted: (muted: boolean) => void;
  setPreviewZoom: (zoom: number | "fit") => void;
  setPan: (x: number, y: number) => void;
  resetView: () => void;
  setTimelineZoom: (zoom: number) => void;
  setFocusMode: (focus: boolean) => void;
  setMaximized: (max: boolean) => void;
  setDirty: (dirty: boolean) => void;
  setDraftDirty: (draftDirty: boolean) => void;
  setRawSource: (rawSource: boolean) => void;
  setDrawExclusion: (drawExclusion: boolean) => void;
  setMarkInMs: (ms: number | null) => void;
  setMarkOutMs: (ms: number | null) => void;
  commitSnapshot: (before: Partial<Snapshot>) => void;
  resetTimelineClean: () => void;
  setAdmitting: (admitting: boolean) => void;
  setBusy: (busy: boolean) => void;
  setExtracting: (extracting: boolean) => void;
  setPreviewBusy: (busy: boolean) => void;
  setDisplayedTimeMs: (ms: number | null) => void;
  setFrameDurationMs: (ms: number) => void;
  bumpRevision: () => void;
  setError: (error: string | null) => void;
  setSuggesting: (suggesting: boolean) => void;
  admitSourceState: (source: SourceGrant, output: DestinationGrant | null, raw: boolean) => void;
  setJob: (job: JobStatus | null) => void;
  setQueue: (queue: Array<QueueEntry>) => void;
  setHistory: (history: Array<HistoryEntry>) => void;
  setModels: (models: Array<ModelStatus>) => void;
  setLanguagePacks: (packs: Array<LanguagePackStatus>) => void;
  setUpdateStatus: (status: UpdateStatus | null) => void;
  setWgpu: (status: WgpuStatus) => void;
  setWebglRenderer: (renderer: string) => void;
  setFrame: (url: string | null, w: number, h: number) => void;
  setDraggingFile: (dragging: boolean) => void;
  pushNotice: (text: string, tone?: NoticeItem["tone"]) => void;
  dismissToast: () => void;
  undo: () => void;
  redo: () => void;
}

let noticeSeq = 1;
let toastTimer: ReturnType<typeof setTimeout> | null = null;

function capture(state: StudioState): Snapshot {
  return {
    regions: state.config.regions.map((r) => ({ ...r })),
    exclusions: state.config.exclusions.map((r) => ({ ...r })),
    timeline: state.config.timeline.map((s) => ({ ...s })),
    guides: state.guides.map((g) => ({ ...g })),
    rotation_deg: state.config.rotation_deg,
  };
}

export function normalizeConfig(cfg: Partial<ExtractConfig> | null | undefined): ExtractConfig {
  const base = createDefaultConfig();
  return {
    ...base,
    ...(cfg ?? {}),
    regions: Array.isArray(cfg?.regions) && cfg.regions.length > 0 ? cfg.regions : base.regions,
    exclusions: Array.isArray(cfg?.exclusions) ? cfg.exclusions : [],
    timeline: Array.isArray(cfg?.timeline) ? cfg.timeline : [],
    rotation_deg:
      typeof cfg?.rotation_deg === "number" && Number.isFinite(cfg.rotation_deg)
        ? cfg.rotation_deg
        : 0,
  };
}

export function normalizeProject(project: Project): Project {
  const config = normalizeConfig(project.config);
  return {
    ...project,
    config,
    cues: Array.isArray(project.cues) ? project.cues : [],
    active_appearances: Array.isArray(project.active_appearances) ? project.active_appearances : [],
    guides: Array.isArray(project.guides) ? project.guides : [],
    warnings: Array.isArray(project.warnings) ? project.warnings : [],
  };
}

export const useStudioStore = create<StudioState>((set, get) => ({
  route: "Extract",
  tool: "select",
  lastHandSubtool: "hand",
  source: null,
  destination: null,
  project: null,
  config: createDefaultConfig(),
  guides: [],
  rulersVisible: false,
  rulerUnit: "percent",
  selected: { kind: "region", index: 0 },
  selectedSegment: null,
  currentTimeMs: 0,
  isPlaying: false,
  playbackRate: 1,
  muted: false,
  previewZoom: "fit",
  panX: 0,
  panY: 0,
  timelineZoom: 1,
  focusMode: false,
  isMaximized: true,
  dirty: false,
  draftDirty: false,
  rawSource: false,
  drawExclusion: false,
  markInMs: null,
  markOutMs: null,
  admitting: false,
  busy: false,
  extracting: false,
  previewBusy: false,
  displayedTimeMs: null,
  frameDurationMs: 100,
  revision: 0,
  error: null,
  suggesting: false,
  job: null,
  queue: [],
  history: [],
  models: [],
  languagePacks: [],
  updateStatus: null,
  wgpu: {
    active: false,
    backend: "webview",
    adapter: "",
    driver: "",
    has_frame: false,
    frame_width: 0,
    frame_height: 0,
    reason: null,
  },
  notices: [],
  activeToast: null,
  undoStack: [],
  redoStack: [],
  frameUrl: null,
  frameWidth: 0,
  frameHeight: 0,
  isDraggingFile: false,
  webglRenderer: "",

  setRoute: (route) => set({ route }),
  setTool: (tool) =>
    set((s) => ({
      tool,
      lastHandSubtool: tool === "hand" || tool === "rotate" ? tool : s.lastHandSubtool,
    })),
  setSource: (source) =>
    set((s) => ({
      source,
      currentTimeMs: 0,
      isPlaying: false,
      config: source ? { ...s.config, input: source.name } : s.config,
    })),
  setDestination: (destination) =>
    set((s) => ({
      destination,
      config: destination ? { ...s.config, output: destination.name } : s.config,
    })),
  setProject: (project) =>
    set((s) => {
      if (!project) {
        return {
          project: null,
          config: s.config,
          guides: s.guides,
          rawSource: s.rawSource,
          dirty: false,
        };
      }
      const normalized = normalizeProject(project);
      return {
        project: normalized,
        config: normalized.config,
        guides: normalized.guides,
        rawSource: false,
        dirty: false,
      };
    }),
  patchConfig: (patch, recordUndo = false) =>
    set((s) => ({
      undoStack: recordUndo ? [...s.undoStack.slice(-49), capture(s)] : s.undoStack,
      redoStack: recordUndo ? [] : s.redoStack,
      config: { ...s.config, ...patch },
      dirty: true,
    })),
  setRegions: (regions, recordUndo = true) =>
    set((s) => ({
      undoStack: recordUndo ? [...s.undoStack.slice(-49), capture(s)] : s.undoStack,
      redoStack: recordUndo ? [] : s.redoStack,
      config: { ...s.config, regions },
      dirty: true,
    })),
  setExclusions: (exclusions, recordUndo = true) =>
    set((s) => ({
      undoStack: recordUndo ? [...s.undoStack.slice(-49), capture(s)] : s.undoStack,
      redoStack: recordUndo ? [] : s.redoStack,
      config: { ...s.config, exclusions },
      dirty: true,
    })),
  setTimeline: (timeline, recordUndo = true) =>
    set((s) => ({
      undoStack: recordUndo ? [...s.undoStack.slice(-49), capture(s)] : s.undoStack,
      redoStack: recordUndo ? [] : s.redoStack,
      config: { ...s.config, timeline },
      dirty: true,
    })),
  setGuides: (guides, recordUndo = true) =>
    set((s) => ({
      undoStack: recordUndo ? [...s.undoStack.slice(-49), capture(s)] : s.undoStack,
      redoStack: recordUndo ? [] : s.redoStack,
      guides,
      dirty: true,
    })),
  setRulersVisible: (rulersVisible) => set({ rulersVisible }),
  toggleRulerUnit: () => set((s) => ({ rulerUnit: s.rulerUnit === "percent" ? "px" : "percent" })),
  setSelected: (selected) => set({ selected }),
  setSelectedSegment: (selectedSegment) => set({ selectedSegment }),
  setCurrentTimeMs: (currentTimeMs) => set({ currentTimeMs }),
  setPlaying: (isPlaying) => set({ isPlaying }),
  setPlaybackRate: (playbackRate) =>
    set({ playbackRate: Math.min(10, Math.max(0.1, playbackRate)) }),
  setMuted: (muted) => set({ muted }),
  setPreviewZoom: (previewZoom) => set({ previewZoom }),
  setPan: (panX, panY) => set({ panX, panY }),
  resetView: () =>
    set((s) => ({
      previewZoom: "fit",
      panX: 0,
      panY: 0,
      config: { ...s.config, rotation_deg: 0 },
    })),
  setTimelineZoom: (timelineZoom) => set({ timelineZoom: Math.min(16, Math.max(1, timelineZoom)) }),
  setFocusMode: (focusMode) => {
    if (typeof document !== "undefined") {
      if (focusMode) {
        document.documentElement.dataset.focusMode = "true";
      } else {
        delete document.documentElement.dataset.focusMode;
      }
    }
    set({ focusMode });
  },
  setMaximized: (isMaximized) => set({ isMaximized }),
  setDirty: (dirty) => set({ dirty }),
  setDraftDirty: (draftDirty) => set({ draftDirty }),
  setRawSource: (rawSource) => set({ rawSource }),
  setDrawExclusion: (drawExclusion) => set({ drawExclusion }),
  setMarkInMs: (markInMs) => set({ markInMs }),
  setMarkOutMs: (markOutMs) => set({ markOutMs }),
  commitSnapshot: (before) =>
    set((s) => ({
      undoStack: [
        ...s.undoStack.slice(-49),
        {
          regions: before.regions ?? s.config.regions.map((r) => ({ ...r })),
          exclusions: before.exclusions ?? s.config.exclusions.map((r) => ({ ...r })),
          timeline: before.timeline ?? s.config.timeline.map((t) => ({ ...t })),
          guides: before.guides ?? s.guides.map((g) => ({ ...g })),
          rotation_deg: before.rotation_deg ?? s.config.rotation_deg,
        },
      ],
      redoStack: [],
      dirty: true,
    })),
  resetTimelineClean: () =>
    set((s) => ({
      config: { ...s.config, timeline: [] },
      selectedSegment: null,
      markInMs: null,
      markOutMs: null,
      undoStack: [],
      redoStack: [],
      dirty: false,
    })),
  setAdmitting: (admitting) => set({ admitting }),
  setBusy: (busy) => set({ busy }),
  setExtracting: (extracting) => set({ extracting }),
  setPreviewBusy: (previewBusy) => set({ previewBusy }),
  setDisplayedTimeMs: (displayedTimeMs) => set({ displayedTimeMs }),
  setFrameDurationMs: (frameDurationMs) => set({ frameDurationMs }),
  bumpRevision: () => set((s) => ({ revision: s.revision + 1 })),
  setError: (error) => set({ error }),
  setSuggesting: (suggesting) => set({ suggesting }),
  admitSourceState: (source, output, raw) =>
    set((s) => {
      if (s.frameUrl && s.frameUrl.startsWith("blob:")) {
        URL.revokeObjectURL(s.frameUrl);
      }
      const nextConfig: ExtractConfig = raw
        ? {
            ...createDefaultConfig(),
            input: source.name,
            output: output?.name ?? "",
            language: s.config.language,
            device: s.config.device,
            quality: s.config.quality,
            regions: s.config.regions.map((r) => ({ ...r })),
          }
        : {
            ...s.config,
            input: source.name,
            output: output?.name ?? s.config.output,
          };
      const fps = source.media.fps && source.media.fps > 0 ? source.media.fps : 10;
      return {
        source,
        destination: output ?? s.destination,
        config: nextConfig,
        currentTimeMs: 0,
        displayedTimeMs: null,
        markInMs: null,
        markOutMs: null,
        frameDurationMs: Math.max(1, Math.round(1000 / fps)),
        isPlaying: false,
        frameUrl: null,
        previewBusy: true,
        rawSource: true,
        dirty: false,
        error: null,
        selected: { kind: "region", index: 0 },
        selectedSegment: null,
        undoStack: raw ? [] : s.undoStack,
        redoStack: raw ? [] : s.redoStack,
      };
    }),
  setJob: (job) => set({ job }),
  setQueue: (queue) => set({ queue }),
  setHistory: (history) => set({ history }),
  setModels: (models) => set({ models }),
  setLanguagePacks: (languagePacks) => set({ languagePacks }),
  setUpdateStatus: (updateStatus) => set({ updateStatus }),
  setWgpu: (wgpu) => set({ wgpu }),
  setWebglRenderer: (webglRenderer) => set({ webglRenderer }),
  setFrame: (url, w, h) =>
    set((s) => {
      if (s.frameUrl && s.frameUrl.startsWith("blob:") && s.frameUrl !== url) {
        URL.revokeObjectURL(s.frameUrl);
      }
      return { frameUrl: url, frameWidth: w || s.frameWidth, frameHeight: h || s.frameHeight };
    }),
  setDraggingFile: (isDraggingFile) => set({ isDraggingFile }),
  pushNotice: (text, tone = "info") => {
    const item: NoticeItem = {
      id: noticeSeq++,
      text,
      tone,
      ts: new Date().toLocaleTimeString([], { hour12: false }),
    };
    if (toastTimer) {
      clearTimeout(toastTimer);
    }
    set((s) => ({
      notices: [item, ...s.notices.slice(0, 49)],
      activeToast: item,
    }));
    toastTimer = setTimeout(() => {
      if (get().activeToast?.id === item.id) {
        set({ activeToast: null });
      }
    }, 5200);
  },
  dismissToast: () => {
    if (toastTimer) {
      clearTimeout(toastTimer);
    }
    set({ activeToast: null });
  },
  undo: () =>
    set((s) => {
      const prev = s.undoStack.at(-1);
      if (!prev) {
        return s;
      }
      return {
        undoStack: s.undoStack.slice(0, -1),
        redoStack: [...s.redoStack.slice(-49), capture(s)],
        config: {
          ...s.config,
          regions: prev.regions,
          exclusions: prev.exclusions,
          timeline: prev.timeline,
          rotation_deg: prev.rotation_deg,
        },
        guides: prev.guides,
        dirty: true,
      };
    }),
  redo: () =>
    set((s) => {
      const next = s.redoStack.at(-1);
      if (!next) {
        return s;
      }
      return {
        redoStack: s.redoStack.slice(0, -1),
        undoStack: [...s.undoStack.slice(-49), capture(s)],
        config: {
          ...s.config,
          regions: next.regions,
          exclusions: next.exclusions,
          timeline: next.timeline,
          rotation_deg: next.rotation_deg,
        },
        guides: next.guides,
        dirty: true,
      };
    }),
}));
