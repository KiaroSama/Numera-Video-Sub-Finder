export type ThemeMode = "dark" | "light";
export type SurfacePreset = "obsidian" | "midnight" | "dark" | "slate" | "silver" | "light";
export type PalettePreset =
  | "graphite"
  | "nord"
  | "tokyo-night"
  | "catppuccin"
  | "dracula"
  | "rose-pine"
  | "warm"
  | "high-contrast"
  | "custom";
export type AccentPreset =
  | "crimson"
  | "cobalt"
  | "emerald"
  | "amber"
  | "violet"
  | "cyan"
  | "coral"
  | "gold";

export type StudioTool = "select" | "region" | "hand" | "rotate" | "zoom" | "razor";
export type AppRoute = "Extract" | "Queue" | "Review" | "Models" | "History" | "Settings";
export type RulerUnit = "percent" | "px";
export type ExportFormat = "srt" | "vtt" | "ass";
export type ExportMode = "combined" | "per-region" | "both";
export type QualityPreset = "accurate" | "balanced" | "fast";
export type DevicePreset = "auto" | "cuda" | "directml" | "cpu";

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
  start_ms?: number | null;
  end_ms?: number | null;
}

export interface TimelineSegment {
  start_ms: number;
  end_ms: number;
  enabled: boolean;
  invert: boolean;
}

export interface SavedGuide {
  horizontal: boolean;
  position: number;
}

export interface ExtractConfig {
  input: string;
  output: string;
  data_root: string | null;
  language: string;
  device: DevicePreset;
  quality: QualityPreset;
  regions: Array<Rect>;
  exclusions: Array<Rect>;
  start_ms: number;
  end_ms: number | null;
  timeline: Array<TimelineSegment>;
  rotation_deg: number;
  threads: number;
  overwrite: boolean;
  normalize_persian: boolean;
  min_confidence: number;
  gpu_required: boolean;
  accelerator_required: boolean;
}

export interface MediaInfo {
  width: number;
  height: number;
  duration_ms: number | null;
  codec: string;
  time_base_num: number;
  time_base_den: number;
  subtitle_streams: number;
  rotation: number;
  fps?: number | null;
}

export interface Cue {
  id: number;
  track: number;
  start_ms: number;
  end_ms: number;
  text: string;
  raw_text: string;
  confidence: number | null;
  reviewed: boolean;
  edited: boolean;
  crop: string | null;
}

export interface Project {
  schema: number;
  source_hash: string;
  config_hash: string;
  model_hash: string;
  config: ExtractConfig;
  media: MediaInfo;
  cues: Array<Cue>;
  processed_ms: number;
  active_appearances: Array<Cue>;
  guides: Array<SavedGuide>;
  completed: boolean;
  warnings: Array<string>;
}

export interface SourceGrant {
  token: string;
  name: string;
  fingerprint: string;
  media: MediaInfo;
}

export interface DestinationGrant {
  token: string;
  name: string;
}

export interface Progress {
  stage: string;
  frames: number;
  position_ms: number;
  duration_ms: number | null;
  cues: number;
  provider: string;
  message: string;
}

export interface JobStatus {
  id: string;
  state: string;
  progress: Progress | null;
  error: string | null;
  project_ready: boolean;
}

export interface QueueEntry {
  id: string;
  name: string;
  output_name: string;
  language: string;
  device: string;
  quality: string;
  state: string;
  needs_regrant: boolean;
  resumable: boolean;
  error: string | null;
}

export interface HistoryEntry {
  token: string;
  name: string;
  updated_at: string;
  cues: number;
  completed: boolean;
}

export interface ModelStatus {
  id: string;
  installed: boolean;
  verified: boolean;
  bytes: number;
  languages: Array<string>;
  message: string;
}

export interface LanguagePackStatus {
  code: string;
  installed: boolean;
  verified: boolean;
  bytes: number;
  primary: string;
  message: string;
}

export interface CustomPalette {
  bg: string;
  surface: string;
  chrome: string;
  border: string;
  text: string;
  accent: string;
}

export interface Preferences {
  schema: number;
  enabled: boolean;
  last_attempt: number | null;
  theme: ThemeMode;
  surface: SurfacePreset;
  palette: PalettePreset;
  accent: AccentPreset;
  font_size: number;
  snap_to_guides: boolean;
  guide_color: string;
  timeline_follow_cti: boolean;
  start_maximized: boolean;
  projects_dir: string | null;
  temp_dir: string | null;
  cache_dir: string | null;
  exports_dir: string | null;
  gpu_decode: boolean;
  prefer_high_performance_gpu: boolean;
  custom_palette: CustomPalette | null;
}

export interface CacheStats {
  cache_dir: string;
  temp_dir: string;
  files: number;
  bytes: number;
}

export interface PreferencesSnapshot {
  preferences: Preferences;
  effective_projects_dir: string;
  effective_temp_dir: string;
  effective_cache_dir: string;
  effective_exports_dir: string | null;
  cache: CacheStats;
}

export interface UpdateStatus {
  current_version: string;
  latest_version: string | null;
  available: boolean;
  checking: boolean;
  downloading: boolean;
  ready: boolean;
  enabled: boolean;
  token: string | null;
  notes: string | null;
  error: string | null;
}

export interface DoctorDependency {
  component: string;
  state: string;
  message: string;
}

export interface DoctorReport {
  data_root: string;
  models_root: string;
  runtimes_present: boolean;
  dependencies: Array<DoctorDependency>;
  log_available: boolean;
  platform: string;
  models: Array<ModelStatus>;
  message: string;
}

export interface WgpuStatus {
  active: boolean;
  backend: string;
  adapter: string;
  driver: string;
  has_frame: boolean;
  frame_width: number;
  frame_height: number;
  reason: string | null;
}

export interface WgpuFrameReply {
  time_ms: number;
  duration_ms: number;
  width: number;
  height: number;
  rendered: boolean;
}

export interface Recognition {
  text: string;
  confidence: number | null;
  crop: string | null;
}

export interface NoticeItem {
  id: number;
  text: string;
  tone: "info" | "success" | "warning" | "error";
  ts: string;
}

export interface SelectedTarget {
  kind: "region" | "exclusion";
  index: number;
}

export interface ViewportParams {
  x: number;
  y: number;
  width: number;
  height: number;
  window_width: number;
  window_height: number;
  zoom: number;
  pan_x: number;
  pan_y: number;
  rotation_deg: number;
  bg_r: number;
  bg_g: number;
  bg_b: number;
  visible: boolean;
}
