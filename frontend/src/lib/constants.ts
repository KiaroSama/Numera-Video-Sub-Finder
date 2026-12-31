import type { AccentPreset, PalettePreset, Preferences, SurfacePreset } from "./types";

export const APP_VERSION = "1.0.0";
export const REPOSITORY_URL = "https://github.com/KiaroSama/Numera-Video-Sub-Finder";

export const SURFACES: ReadonlyArray<{
  id: SurfacePreset;
  label: string;
  swatch: string;
  theme: "dark" | "light";
  bgHex: string;
}> = [
  { id: "obsidian", label: "Obsidian", swatch: "#070708", theme: "dark", bgHex: "#070708" },
  { id: "midnight", label: "Midnight", swatch: "#0e1116", theme: "dark", bgHex: "#0e1116" },
  { id: "dark", label: "Dark", swatch: "#1a1a1d", theme: "dark", bgHex: "#1a1a1d" },
  { id: "slate", label: "Slate Gray", swatch: "#454548", theme: "dark", bgHex: "#363638" },
  { id: "silver", label: "Silver", swatch: "#d4d7dc", theme: "light", bgHex: "#d4d7dc" },
  { id: "light", label: "Light", swatch: "#ececec", theme: "light", bgHex: "#ececec" },
];

export const PALETTES: ReadonlyArray<{
  id: PalettePreset;
  label: string;
  swatch: string;
}> = [
  { id: "graphite", label: "Graphite", swatch: "linear-gradient(135deg,#252525 50%,#454548 50%)" },
  { id: "nord", label: "Nord", swatch: "linear-gradient(135deg,#2e3440 50%,#5e81ac 50%)" },
  {
    id: "tokyo-night",
    label: "Tokyo Night",
    swatch: "linear-gradient(135deg,#1a1b26 50%,#7aa2f7 50%)",
  },
  {
    id: "catppuccin",
    label: "Catppuccin",
    swatch: "linear-gradient(135deg,#1e1e2e 50%,#cba6f7 50%)",
  },
  { id: "dracula", label: "Dracula", swatch: "linear-gradient(135deg,#282a36 50%,#bd93f9 50%)" },
  {
    id: "rose-pine",
    label: "Rosé Pine",
    swatch: "linear-gradient(135deg,#191724 50%,#ebbcba 50%)",
  },
  { id: "warm", label: "Warm Studio", swatch: "linear-gradient(135deg,#292522 50%,#a89f94 50%)" },
  {
    id: "high-contrast",
    label: "High Contrast",
    swatch: "linear-gradient(135deg,#000000 50%,#ffffff 50%)",
  },
  {
    id: "custom",
    label: "Custom Hex",
    swatch: "conic-gradient(#c63d3d, #2d7ff9, #047857, #f59e0b, #c63d3d)",
  },
];

export const ACCENTS: ReadonlyArray<{
  id: AccentPreset;
  label: string;
  swatch: string;
}> = [
  { id: "crimson", label: "Numera Crimson", swatch: "#C63D3D" },
  { id: "cobalt", label: "Cobalt Blue", swatch: "#1D6EC2" },
  { id: "emerald", label: "Emerald", swatch: "#047857" },
  { id: "amber", label: "Amber", swatch: "#B45309" },
  { id: "violet", label: "Violet", swatch: "#6D28D9" },
  { id: "cyan", label: "Cyan", swatch: "#0E7490" },
  { id: "coral", label: "Coral", swatch: "#C2410C" },
  { id: "gold", label: "Gold", swatch: "#A16207" },
];

export const FONT_PRESETS = [12, 13, 14, 16, 18] as const;

export const DEFAULT_PREFERENCES: Preferences = {
  schema: 1,
  enabled: true,
  last_attempt: null,
  theme: "dark",
  surface: "dark",
  palette: "graphite",
  accent: "crimson",
  font_size: 14,
  snap_to_guides: true,
  guide_color: "#38bdf8",
  timeline_follow_cti: true,
  start_maximized: true,
  projects_dir: null,
  temp_dir: null,
  cache_dir: null,
  exports_dir: null,
  gpu_decode: true,
  prefer_high_performance_gpu: true,
  custom_palette: null,
};

const EVM = "0x0Bd0BA443a8B9cf15922bf7f0Bb0a4b495fD06Ef";
export const DONATE_WALLETS: ReadonlyArray<{
  currency: string;
  network: string;
  address: string;
}> = [
  {
    currency: "Bitcoin (BTC)",
    network: "Bitcoin",
    address: "bc1qmth5m03pu5hujw5xw5jmywam3jj3sqwqupesdt",
  },
  { currency: "USDT, BNB, USDC, etc.", network: "BEP20", address: EVM },
  {
    currency: "USDT, TRX, USDC, etc.",
    network: "TRC20",
    address: "TWBA3xFTqgZAeAYMxqo85xWnzvty3DcAhw",
  },
  { currency: "Ethereum (ETH)", network: "ERC20", address: EVM },
  {
    currency: "TON",
    network: "TON",
    address: "UQCN8Umo_OfOWqImZetQsrNStPcmLkMAKajFyiCOhso23NDb",
  },
  {
    currency: "Litecoin (LTC)",
    network: "LTC",
    address: "ltc1qntqnnrunadurnw4cshv3qgspywrueyyeyngwuy",
  },
  {
    currency: "Solana (SOL)",
    network: "Solana",
    address: "7B2wkczUjmkDhETwQuknBL8sUsbuV7nErxc317TmQuwR",
  },
  { currency: "Polygon (POL)", network: "Polygon", address: EVM },
];

export const KEYBOARD_SHORTCUTS: ReadonlyArray<{ keys: string; desc: string }> = [
  { keys: "Space", desc: "Play or pause preview" },
  { keys: "Left / Right", desc: "Step 1 frame back or forward (hold to scrub)" },
  { keys: "Shift + Left / Right", desc: "Step 10 frames back or forward" },
  { keys: "V", desc: "Selection Tool" },
  { keys: "R", desc: "Region Tool" },
  { keys: "H", desc: "Hand Tool (double-click to fit)" },
  { keys: "Shift + R", desc: "Rotate View Tool" },
  { keys: "Z", desc: "Zoom Tool (hold Alt to zoom out)" },
  { keys: "C", desc: "Razor Tool (split OCR track at click or playhead)" },
  { keys: "Ctrl + O", desc: "Open video" },
  { keys: "Ctrl + S", desc: "Save project" },
  { keys: "Ctrl + Z / Ctrl + Y", desc: "Undo / Redo" },
  { keys: "F11", desc: "Toggle fullscreen" },
];

export const PREVIEW_ZOOM_OPTIONS = [
  { value: "fit", label: "Fit" },
  { value: "25", label: "25%" },
  { value: "50", label: "50%" },
  { value: "75", label: "75%" },
  { value: "100", label: "100%" },
  { value: "150", label: "150%" },
  { value: "200", label: "200%" },
  { value: "300", label: "300%" },
  { value: "400", label: "400%" },
] as const;

export const TIMELINE_ZOOM_OPTIONS = [
  { value: "1", label: "100%" },
  { value: "1.5", label: "150%" },
  { value: "2", label: "200%" },
  { value: "4", label: "400%" },
  { value: "8", label: "800%" },
] as const;
