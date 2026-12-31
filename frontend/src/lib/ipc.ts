import type {
  CacheStats,
  DestinationGrant,
  DoctorReport,
  ExtractConfig,
  HistoryEntry,
  JobStatus,
  LanguagePackStatus,
  ModelStatus,
  Preferences,
  PreferencesSnapshot,
  Project,
  QueueEntry,
  Recognition,
  Rect,
  SourceGrant,
  UpdateStatus,
  ViewportParams,
  WgpuFrameReply,
  WgpuStatus,
} from "./types";

interface TauriCore {
  invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
  convertFileSrc?: (path: string, protocol?: string) => string;
}

interface TauriEvent {
  listen: (event: string, handler: (ev: { payload: unknown }) => void) => Promise<() => void>;
}

interface TauriGlobal {
  core?: TauriCore;
  event?: TauriEvent;
}

function tauriGlobal(): TauriGlobal | undefined {
  if (typeof window === "undefined") {
    return undefined;
  }
  return (window as unknown as { __TAURI__?: TauriGlobal }).__TAURI__;
}

export function isTauriAvailable(): boolean {
  return typeof tauriGlobal()?.core?.invoke === "function";
}

export async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const core = tauriGlobal()?.core;
  if (!core?.invoke) {
    throw new Error(`Desktop bridge unavailable for "${command}".`);
  }
  const res = await core.invoke(command, args);
  return res as T;
}

export async function listenEvent<T>(
  eventName: string,
  handler: (payload: T) => void,
): Promise<(() => void) | null> {
  const ev = tauriGlobal()?.event;
  if (!ev?.listen) {
    return null;
  }
  return ev.listen(eventName, (e) => handler(e.payload as T));
}

export function mediaStreamUrl(token: string): string | null {
  const convert = tauriGlobal()?.core?.convertFileSrc;
  if (!convert) {
    return null;
  }
  return convert(token, "nvsf-media");
}

export interface DecodedPacket {
  url: string;
  timeMs: number;
  durationMs: number;
  isJpeg: boolean;
}

export function decodeBinaryFrame(buf: ArrayBuffer | Uint8Array): DecodedPacket {
  const bytes = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
  if (bytes.byteLength < 24) {
    throw new Error("Invalid preview packet header.");
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const magic = String.fromCharCode(...bytes.slice(0, 8));
  const isJpeg = magic === "NVSFPRV2";
  if (!isJpeg && magic !== "NVSFPRV1") {
    throw new Error("Unexpected preview frame format.");
  }
  const timeMs = Number(view.getBigUint64(8, true));
  const durationMs = Number(view.getBigUint64(16, true));
  const payload = bytes.slice(24);
  const blob = new Blob([payload], { type: isJpeg ? "image/jpeg" : "image/png" });
  return {
    url: URL.createObjectURL(blob),
    timeMs,
    durationMs,
    isJpeg,
  };
}

export const api = {
  uiReady: (theme: string) => invoke<void>("ui_ready", { theme }),
  winMinimize: () => invoke<void>("window_minimize"),
  winToggleMaximize: () => invoke<boolean>("window_toggle_maximize"),
  winIsMaximized: () => invoke<boolean>("window_is_maximized"),
  winStartDragging: () => invoke<void>("window_start_dragging"),
  winClose: () => invoke<void>("window_close"),
  setWindowTheme: (theme: string) => invoke<void>("set_window_theme", { theme }),
  setWindowFullscreen: (fullscreen: boolean) =>
    invoke<boolean>("set_window_fullscreen", { fullscreen }),
  setUnsaved: (dirty: boolean, reviewDirty?: boolean) =>
    invoke<void>("set_unsaved", { dirty, reviewDirty }),
  restartApp: () => invoke<void>("restart_app"),
  confirmClose: (action: string, project?: Project | null, sourceToken?: string | null) =>
    invoke<void>("confirm_close", { action, project, sourceToken }),
  logGraphicsRenderer: (renderer: string) => invoke<void>("log_graphics_renderer", { renderer }),
  wgpuStatus: () => invoke<WgpuStatus>("wgpu_status"),
  syncWgpuViewport: (params: ViewportParams) => invoke<void>("sync_wgpu_viewport", { params }),
  clearWgpuFrame: () => invoke<void>("clear_wgpu_frame"),
  openRepository: () => invoke<void>("open_repository"),
  acceptDroppedPaths: (token: string, config: ExtractConfig) =>
    invoke<{
      kind: string;
      source: SourceGrant | null;
      queued: Array<QueueEntry>;
      added_count: number;
      skipped_unsupported: number;
      truncated: boolean;
      errors: Array<string>;
    }>("accept_dropped_paths", { token, config }),
  e2eFixture: (fixture: string, output: string) =>
    invoke<{ source: SourceGrant; output: DestinationGrant }>("e2e_fixture", { fixture, output }),
  e2eSaveEdits: (outputToken: string) => invoke<string>("e2e_save_edits", { outputToken }),
  installVisualRetry: (enabled: boolean) => invoke<void>("install_visual_retry", { enabled }),
  cancelVisualRetry: () => invoke<void>("cancel_visual_retry"),
  proposeVisualRetry: (
    token: string,
    cueId: number,
    atMs: number,
    region: Rect,
    enabled: boolean,
    project?: Project | null,
  ) =>
    invoke<{ text?: string; confidence?: number; note?: string }>("propose_visual_retry", {
      token,
      cueId,
      atMs,
      region,
      enabled,
      project,
    }),

  pickSource: (expectedHash?: string | null) =>
    invoke<SourceGrant | null>("pick_source", { expectedHash }),
  chooseOutput: () => invoke<DestinationGrant | null>("choose_output"),
  bindProjectSource: () => invoke<SourceGrant | null>("bind_project_source"),
  previewInitialFrame: (token: string) => invoke<number>("preview_initial_frame", { token }),
  previewTransportRaw: (token: string, timeMs: number, step: number, fast: boolean) =>
    invoke<ArrayBuffer>("preview_transport", { token, timeMs, step, fast }),
  previewTransportWgpu: (token: string, timeMs: number, step: number) =>
    invoke<WgpuFrameReply>("preview_transport_wgpu", { token, timeMs, step }),
  previewThumbnailRaw: (token: string, atMs: number) =>
    invoke<ArrayBuffer>("preview_thumbnail", { token, atMs }),

  suggestRegions: (token: string, language: string, rotationDeg: number) =>
    invoke<Array<Rect>>("suggest_regions", { token, language, rotationDeg }),
  recognizeCue: (
    token: string,
    cueId: number,
    language: string,
    region: Rect,
    atMs: number,
    project?: Project | null,
  ) => invoke<Recognition>("recognize_cue", { token, cueId, language, region, atMs, project }),
  cueEvidence: (cueId: number) => invoke<ArrayBuffer>("cue_evidence", { cueId }),

  currentProject: () => invoke<Project | null>("current_project"),
  replaceProject: (project: Project, sourceToken?: string | null) =>
    invoke<void>("replace_project", { project, sourceToken }),
  saveProject: (project?: Project | null, sourceToken?: string | null) =>
    invoke<string | null>("save_project", { project, sourceToken }),
  saveProjectAs: (project?: Project | null, sourceToken?: string | null) =>
    invoke<string | null>("save_project_as", { project, sourceToken }),
  exportProject: (format: string, bom: boolean, crlf: boolean, regionExport?: string) =>
    invoke<string | null>("export_project", { format, bom, crlf, regionExport }),
  pickProject: () => invoke<Project | null>("pick_project"),
  takeStartupProject: () => invoke<Project | null>("take_startup_project"),
  listHistory: () => invoke<Array<HistoryEntry>>("list_history"),
  openHistory: (token: string) => invoke<Project>("open_history", { token }),

  startJob: (sourceToken: string, outputToken: string, config: ExtractConfig) =>
    invoke<string>("start_job", { sourceToken, outputToken, config }),
  jobStatus: () => invoke<JobStatus>("job_status"),
  controlJob: (id: string, action: string) => invoke<void>("control_job", { id, action }),

  queueList: () => invoke<Array<QueueEntry>>("queue_list"),
  queueAdd: (sourceToken: string, outputToken: string, config: ExtractConfig) =>
    invoke<Array<QueueEntry>>("queue_add", { sourceToken, outputToken, config }),
  queueRemove: (id: string) => invoke<Array<QueueEntry>>("queue_remove", { id }),
  queueRegrant: (id: string) => invoke<Array<QueueEntry> | null>("queue_regrant", { id }),
  queueStart: (id: string) =>
    invoke<{ id: string; source: SourceGrant; output: DestinationGrant }>("queue_start", { id }),
  pickCheckpoint: () => invoke<Array<QueueEntry> | null>("pick_checkpoint"),

  modelCatalog: () => invoke<Array<ModelStatus>>("model_catalog"),
  installModels: (selected?: string | null) => invoke<void>("install_models", { selected }),
  cancelModelInstall: () => invoke<void>("cancel_model_install"),
  importModel: (id: string) => invoke<string | null>("import_model", { id }),
  exportModel: (id: string) => invoke<string | null>("export_model", { id }),

  languageCatalog: () => invoke<Array<LanguagePackStatus>>("language_catalog"),
  installLanguage: (language: string, consent: boolean) =>
    invoke<void>("install_language", { language, consent }),
  importLanguage: (language: string) => invoke<string | null>("import_language", { language }),
  exportLanguage: (language: string) => invoke<string | null>("export_language", { language }),
  removeLanguage: (language: string) => invoke<boolean>("remove_language", { language }),

  getPreferences: () => invoke<PreferencesSnapshot>("get_preferences"),
  savePreferences: (preferences: Preferences) =>
    invoke<PreferencesSnapshot>("save_preferences", { preferences }),
  pickFolder: (title?: string) => invoke<string | null>("pick_folder", { title }),
  clearCache: () => invoke<CacheStats>("clear_cache"),
  doctor: () => invoke<DoctorReport>("doctor"),
  repairRuntimes: (consent: boolean) => invoke<string>("repair_runtimes", { consent }),

  updateStatus: () => invoke<UpdateStatus>("update_status"),
  checkUpdates: () => invoke<UpdateStatus>("check_updates"),
  setUpdateChecks: (enabled: boolean) => invoke<UpdateStatus>("set_update_checks", { enabled }),
  downloadUpdate: (token: string, consent: boolean) =>
    invoke<UpdateStatus>("download_update", { token, consent }),
  installUpdate: (token: string, consent: boolean) =>
    invoke<void>("install_update", { token, consent }),
  saveUpdate: (token: string) => invoke<string | null>("save_update", { token }),
  cancelUpdate: () => invoke<void>("cancel_update"),
};
