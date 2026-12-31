import { create } from "zustand";
import { DEFAULT_PREFERENCES, SURFACES } from "@/lib/constants";
import { transitionTheme } from "@/lib/glimm";
import { api, isTauriAvailable } from "@/lib/ipc";
import type { CacheStats, Preferences, PreferencesSnapshot } from "@/lib/types";

export function applyPreferencesToDom(prefs: Preferences): void {
  if (typeof document === "undefined") {
    return;
  }
  const root = document.documentElement;
  root.dataset.theme = prefs.theme;
  root.dataset.surface = prefs.surface;
  root.dataset.palette = prefs.palette;
  root.dataset.accent = prefs.accent;
  root.style.setProperty("--ui-font-size", `${Math.min(18, Math.max(12, prefs.font_size))}px`);
  root.style.setProperty("--guide-color", prefs.guide_color || "#38bdf8");

  if (prefs.palette === "custom" && prefs.custom_palette) {
    const c = prefs.custom_palette;
    root.style.setProperty("--bg", c.bg);
    root.style.setProperty("--surface", c.surface);
    root.style.setProperty("--chrome", c.chrome);
    root.style.setProperty("--border", c.border);
    root.style.setProperty("--text", c.text);
    root.style.setProperty("--studio", c.accent);
  } else {
    root.style.removeProperty("--bg");
    root.style.removeProperty("--surface");
    root.style.removeProperty("--chrome");
    root.style.removeProperty("--border");
    root.style.removeProperty("--text");
    root.style.removeProperty("--studio");
  }
}

export function surfaceBgHex(prefs: Preferences): string {
  if (prefs.palette === "custom" && prefs.custom_palette?.bg) {
    return prefs.custom_palette.bg;
  }
  const found = SURFACES.find((s) => s.id === prefs.surface);
  if (found) {
    return found.bgHex;
  }
  return prefs.theme === "light" ? "#eceef2" : "#15161a";
}

interface PreferencesState {
  saved: Preferences;
  effectiveProjectsDir: string;
  effectiveTempDir: string;
  effectiveCacheDir: string;
  effectiveExportsDir: string | null;
  cache: CacheStats;
  loaded: boolean;
  load: () => Promise<void>;
  applySnapshot: (snap: PreferencesSnapshot) => void;
  save: (next: Preferences) => Promise<void>;
  toggleTheme: () => Promise<void>;
  clearCache: () => Promise<CacheStats | null>;
}

const EMPTY_CACHE: CacheStats = { cache_dir: "", temp_dir: "", files: 0, bytes: 0 };

function detectSystemTheme(): "dark" | "light" {
  if (typeof window !== "undefined" && typeof window.matchMedia === "function") {
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  return "light";
}

function readStoredTheme(): "dark" | "light" | null {
  try {
    const val = window.localStorage.getItem("nvsf-theme");
    return val === "dark" || val === "light" ? val : null;
  } catch {
    return null;
  }
}

export const usePreferencesStore = create<PreferencesState>((set, get) => ({
  saved: DEFAULT_PREFERENCES,
  effectiveProjectsDir: "",
  effectiveTempDir: "",
  effectiveCacheDir: "",
  effectiveExportsDir: null,
  cache: EMPTY_CACHE,
  loaded: false,

  applySnapshot: (snap) => {
    const stored = typeof window !== "undefined" ? readStoredTheme() : null;
    const effectiveTheme = stored ?? detectSystemTheme();
    const effectivePrefs: Preferences = {
      ...snap.preferences,
      theme: stored ? snap.preferences.theme : effectiveTheme,
      surface:
        !stored && effectiveTheme === "light" && snap.preferences.surface !== "silver"
          ? "light"
          : snap.preferences.surface,
    };
    applyPreferencesToDom(effectivePrefs);
    set({
      saved: effectivePrefs,
      effectiveProjectsDir: snap.effective_projects_dir,
      effectiveTempDir: snap.effective_temp_dir,
      effectiveCacheDir: snap.effective_cache_dir,
      effectiveExportsDir: snap.effective_exports_dir,
      cache: snap.cache,
      loaded: true,
    });
  },

  load: async () => {
    const initialTheme = readStoredTheme() ?? detectSystemTheme();
    const bootPrefs: Preferences = {
      ...get().saved,
      theme: initialTheme,
      surface: initialTheme === "light" ? "light" : get().saved.surface,
    };
    if (!isTauriAvailable()) {
      applyPreferencesToDom(bootPrefs);
      set({ saved: bootPrefs, loaded: true });
      return;
    }
    try {
      const snap = await api.getPreferences();
      get().applySnapshot(snap);
      await api.setWindowTheme(get().saved.theme).catch(() => {});
    } catch {
      applyPreferencesToDom(bootPrefs);
      set({ saved: bootPrefs, loaded: true });
    }
  },

  save: async (next) => {
    const prevTheme = get().saved.theme;
    applyPreferencesToDom(next);
    set({ saved: next });
    if (next.theme !== prevTheme) {
      try {
        window.localStorage.setItem("nvsf-theme", next.theme);
      } catch {
        // Ignore storage quota errors.
      }
    }
    if (!isTauriAvailable()) {
      return;
    }
    const snap = await api.savePreferences(next);
    get().applySnapshot(snap);
    if (next.theme !== prevTheme) {
      await api.setWindowTheme(next.theme).catch(() => {});
    }
  },

  toggleTheme: async () => {
    const cur = get().saved;
    const prevTheme = document.documentElement.dataset.theme ?? cur.theme;
    const nextTheme = prevTheme === "dark" ? "light" : "dark";
    const nextSurface =
      nextTheme === "light"
        ? cur.surface === "silver"
          ? "silver"
          : "light"
        : cur.surface === "light" || cur.surface === "silver"
          ? "dark"
          : cur.surface;
    const next: Preferences = { ...cur, theme: nextTheme, surface: nextSurface };
    transitionTheme(prevTheme, nextTheme);
    try {
      window.localStorage.setItem("nvsf-theme", nextTheme);
    } catch {
      // Ignore storage errors.
    }
    set({ saved: next });
    if (isTauriAvailable()) {
      api.setWindowTheme(nextTheme).catch(() => {});
      api
        .savePreferences(next)
        .then((snap) => {
          set({
            effectiveProjectsDir: snap.effective_projects_dir,
            effectiveTempDir: snap.effective_temp_dir,
            effectiveCacheDir: snap.effective_cache_dir,
            effectiveExportsDir: snap.effective_exports_dir,
            cache: snap.cache,
          });
        })
        .catch(() => {});
    }
  },

  clearCache: async () => {
    if (!isTauriAvailable()) {
      return null;
    }
    const cleared = await api.clearCache();
    set((s) => ({ cache: { ...s.cache, files: 0, bytes: 0 } }));
    return cleared;
  },
}));
