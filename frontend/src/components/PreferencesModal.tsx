"use client";

import { Check, Cpu, Folder, Palette, Sliders, X } from "lucide-react";
import { useState } from "react";
import { ACCENTS, DEFAULT_PREFERENCES, FONT_PRESETS, PALETTES, SURFACES } from "@/lib/constants";
import { api, isTauriAvailable } from "@/lib/ipc";
import { formatBytes } from "@/lib/timecode";
import type { CustomPalette, Preferences } from "@/lib/types";
import { useModalsStore } from "@/store/modalsStore";
import { applyPreferencesToDom, usePreferencesStore } from "@/store/preferencesStore";
import { useStudioStore } from "@/store/studioStore";

type PrefTab = "appearance" | "workspace" | "folders" | "gpu";

const DEFAULT_CUSTOM: CustomPalette = {
  bg: "#15161a",
  surface: "#202228",
  chrome: "#1b1d22",
  border: "#363a45",
  text: "#e6e8ee",
  accent: "#c63d3d",
};

export function PreferencesModal() {
  const activeModal = useModalsStore((s) => s.activeModal);
  const saved = usePreferencesStore((s) => s.saved);
  if (activeModal !== "preferences") {
    return null;
  }
  return <PreferencesDialogInner initial={saved} />;
}

function PreferencesDialogInner({ initial }: { initial: Preferences }) {
  const closeModal = useModalsStore((s) => s.closeModal);
  const saved = usePreferencesStore((s) => s.saved);
  const save = usePreferencesStore((s) => s.save);
  const cache = usePreferencesStore((s) => s.cache);
  const clearCache = usePreferencesStore((s) => s.clearCache);
  const effectiveProjectsDir = usePreferencesStore((s) => s.effectiveProjectsDir);
  const effectiveTempDir = usePreferencesStore((s) => s.effectiveTempDir);
  const effectiveCacheDir = usePreferencesStore((s) => s.effectiveCacheDir);
  const pushNotice = useStudioStore((s) => s.pushNotice);

  const [tab, setTab] = useState<PrefTab>("appearance");
  const [draft, setDraft] = useState<Preferences>(initial);

  const isDirty = JSON.stringify(draft) !== JSON.stringify(saved);

  const updateDraft = (patch: Partial<Preferences>) => {
    const next = { ...draft, ...patch };
    setDraft(next);
    applyPreferencesToDom(next);
  };

  const discardChanges = () => {
    setDraft(saved);
    applyPreferencesToDom(saved);
  };

  const handleClose = () => {
    applyPreferencesToDom(saved);
    closeModal();
  };

  const handleSave = async () => {
    try {
      await save(draft);
      pushNotice("Preferences saved.", "success");
      closeModal();
    } catch (error) {
      pushNotice(String(error), "error");
    }
  };

  const navItems: Array<{ id: PrefTab; label: string; icon: React.ReactNode }> = [
    { id: "appearance", label: "Appearance", icon: <Palette className="h-3.5 w-3.5" /> },
    { id: "workspace", label: "Workspace", icon: <Sliders className="h-3.5 w-3.5" /> },
    { id: "folders", label: "Folders & Cache", icon: <Folder className="h-3.5 w-3.5" /> },
    { id: "gpu", label: "GPU & Performance", icon: <Cpu className="h-3.5 w-3.5" /> },
  ];

  const customHex: CustomPalette = draft.custom_palette ?? DEFAULT_CUSTOM;

  return (
    <div
      className="fixed inset-0 z-[80] flex items-center justify-center bg-black/60 p-4 backdrop-blur-xs"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) {
          handleClose();
        }
      }}
    >
      <div
        id="preferences-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="prefs-title"
        style={{ background: "var(--surface)", borderColor: "var(--border-strong)" }}
        className="flex h-[min(640px,90vh)] w-[min(860px,96vw)] overflow-hidden rounded-xl border shadow-2xl"
      >
        <div
          style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
          className="flex w-[200px] shrink-0 flex-col gap-3 border-r p-3"
        >
          <div className="flex items-center justify-between px-1">
            <h2 id="prefs-title" className="text-sm font-semibold text-[var(--text-bright)]">
              Preferences
            </h2>
            <button
              type="button"
              aria-label="Close preferences"
              onClick={handleClose}
              className="rounded p-1 text-[var(--muted)] hover:bg-[var(--surface-2)] hover:text-[var(--text-bright)]"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
          <nav className="flex flex-col gap-1">
            {navItems.map((item) => (
              <button
                key={item.id}
                type="button"
                aria-selected={tab === item.id}
                onClick={() => setTab(item.id)}
                style={{
                  background: tab === item.id ? "var(--studio-soft)" : "transparent",
                  color: tab === item.id ? "var(--text-bright)" : "var(--muted)",
                }}
                className="flex items-center gap-2 rounded-md px-2.5 py-2 text-left text-xs font-medium hover:bg-[var(--surface-2)]"
              >
                {item.icon}
                <span>{item.label}</span>
              </button>
            ))}
          </nav>
        </div>

        <div className="flex min-w-0 flex-1 flex-col">
          <div className="flex-1 overflow-y-auto p-5 text-xs">
            {tab === "appearance" && (
              <div className="flex flex-col gap-5">
                <div>
                  <h3 className="mb-2 text-xs font-semibold text-[var(--text-bright)]">
                    Workspace brightness
                  </h3>
                  <div className="grid grid-cols-3 gap-2">
                    {SURFACES.map((s) => {
                      const active = draft.surface === s.id;
                      return (
                        <button
                          key={s.id}
                          type="button"
                          aria-pressed={active}
                          onClick={() => updateDraft({ surface: s.id, theme: s.theme })}
                          style={{
                            background: active ? "var(--studio-soft)" : "var(--chrome)",
                            borderColor: active ? "var(--studio)" : "var(--border-strong)",
                          }}
                          className="flex items-center gap-2 rounded-md border px-2.5 py-2 text-left"
                        >
                          <span
                            style={{ background: s.swatch }}
                            className="h-4 w-4 shrink-0 rounded border border-white/20"
                          />
                          <span className="flex-1 truncate font-medium">{s.label}</span>
                          {active && <Check className="h-3.5 w-3.5 text-[var(--studio-text)]" />}
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div>
                  <h3 className="mb-2 text-xs font-semibold text-[var(--text-bright)]">
                    Color palette
                  </h3>
                  <div className="grid grid-cols-3 gap-2">
                    {PALETTES.map((p) => {
                      const active = draft.palette === p.id;
                      return (
                        <button
                          key={p.id}
                          type="button"
                          aria-pressed={active}
                          onClick={() => updateDraft({ palette: p.id })}
                          style={{
                            background: active ? "var(--studio-soft)" : "var(--chrome)",
                            borderColor: active ? "var(--studio)" : "var(--border-strong)",
                          }}
                          className="flex items-center gap-2 rounded-md border px-2.5 py-2 text-left"
                        >
                          <span
                            style={{ background: p.swatch }}
                            className="h-4 w-4 shrink-0 rounded border border-white/20"
                          />
                          <span className="flex-1 truncate font-medium">{p.label}</span>
                          {active && <Check className="h-3.5 w-3.5 text-[var(--studio-text)]" />}
                        </button>
                      );
                    })}
                  </div>

                  {/* Custom Hex inputs stay strictly hidden until "Custom Hex" palette is selected */}
                  {draft.palette === "custom" && (
                    <div
                      id="custom-hex-section"
                      style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
                      className="mt-3 grid grid-cols-3 gap-2.5 rounded-lg border p-3"
                    >
                      {(["bg", "surface", "chrome", "border", "text", "accent"] as const).map(
                        (key) => (
                          <label key={key} className="flex flex-col gap-1 text-[11px]">
                            <span className="capitalize text-[var(--muted)]">{key}</span>
                            <div className="flex items-center gap-1.5">
                              <input
                                type="color"
                                value={customHex[key]}
                                onChange={(e) =>
                                  updateDraft({
                                    custom_palette: { ...customHex, [key]: e.target.value },
                                  })
                                }
                                className="h-6 w-7 cursor-pointer rounded border border-[var(--border)] bg-transparent p-0"
                              />
                              <input
                                type="text"
                                value={customHex[key]}
                                onChange={(e) =>
                                  updateDraft({
                                    custom_palette: { ...customHex, [key]: e.target.value },
                                  })
                                }
                                style={{
                                  background: "var(--input)",
                                  borderColor: "var(--border-strong)",
                                }}
                                className="num-tabular h-6 w-full rounded border px-1.5 text-[11px]"
                              />
                            </div>
                          </label>
                        ),
                      )}
                    </div>
                  )}
                </div>

                <div>
                  <h3 className="mb-2 text-xs font-semibold text-[var(--text-bright)]">
                    Accent color
                  </h3>
                  <div className="grid grid-cols-4 gap-2">
                    {ACCENTS.map((a) => {
                      const active = draft.accent === a.id;
                      return (
                        <button
                          key={a.id}
                          type="button"
                          aria-pressed={active}
                          onClick={() => updateDraft({ accent: a.id })}
                          style={{
                            background: active ? "var(--studio-soft)" : "var(--chrome)",
                            borderColor: active ? "var(--studio)" : "var(--border-strong)",
                          }}
                          className="flex items-center gap-2 rounded-md border px-2 py-1.5 text-left"
                        >
                          <span
                            style={{ background: a.swatch }}
                            className="h-3.5 w-3.5 shrink-0 rounded-full"
                          />
                          <span className="truncate text-[11px] font-medium">{a.label}</span>
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div>
                  <div className="mb-2 flex items-center justify-between">
                    <h3 className="text-xs font-semibold text-[var(--text-bright)]">Font size</h3>
                    <span className="num-tabular text-[11px] font-semibold text-[var(--studio-text)]">
                      {draft.font_size} px
                    </span>
                  </div>
                  <input
                    type="range"
                    min={12}
                    max={18}
                    step={1}
                    value={draft.font_size}
                    onChange={(e) => updateDraft({ font_size: Number(e.target.value) })}
                    className="w-full accent-[var(--studio)]"
                  />
                  <div className="mt-2 flex gap-1.5">
                    {FONT_PRESETS.map((sz) => (
                      <button
                        key={sz}
                        type="button"
                        onClick={() => updateDraft({ font_size: sz })}
                        style={{
                          background:
                            draft.font_size === sz ? "var(--studio-soft)" : "var(--chrome)",
                          borderColor:
                            draft.font_size === sz ? "var(--studio)" : "var(--border-strong)",
                        }}
                        className="num-tabular rounded border px-2.5 py-1 text-[11px]"
                      >
                        {sz}px
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            )}

            {tab === "workspace" && (
              <div className="flex flex-col gap-3">
                <label className="flex items-center justify-between rounded border border-[var(--border)] bg-[var(--chrome)] px-3 py-2.5">
                  <span>Snap regions to guides</span>
                  <input
                    type="checkbox"
                    checked={draft.snap_to_guides}
                    onChange={(e) => updateDraft({ snap_to_guides: e.target.checked })}
                    className="accent-[var(--studio)]"
                  />
                </label>
                <label className="flex items-center justify-between rounded border border-[var(--border)] bg-[var(--chrome)] px-3 py-2.5">
                  <span>Guide color</span>
                  <input
                    type="color"
                    value={draft.guide_color}
                    onChange={(e) => updateDraft({ guide_color: e.target.value })}
                    className="h-6 w-10 cursor-pointer rounded border-0 bg-transparent"
                  />
                </label>
                <label className="flex items-center justify-between rounded border border-[var(--border)] bg-[var(--chrome)] px-3 py-2.5">
                  <span>Timeline follows playhead</span>
                  <input
                    type="checkbox"
                    checked={draft.timeline_follow_cti}
                    onChange={(e) => updateDraft({ timeline_follow_cti: e.target.checked })}
                    className="accent-[var(--studio)]"
                  />
                </label>
                <label className="flex items-center justify-between rounded border border-[var(--border)] bg-[var(--chrome)] px-3 py-2.5">
                  <span>Start maximized</span>
                  <input
                    type="checkbox"
                    checked={draft.start_maximized}
                    onChange={(e) => updateDraft({ start_maximized: e.target.checked })}
                    className="accent-[var(--studio)]"
                  />
                </label>
              </div>
            )}

            {tab === "folders" && (
              <div className="flex flex-col gap-3">
                {[
                  {
                    label: "Projects folder",
                    val: draft.projects_dir ?? effectiveProjectsDir,
                    key: "projects_dir" as const,
                  },
                  {
                    label: "Temp folder",
                    val: draft.temp_dir ?? effectiveTempDir,
                    key: "temp_dir" as const,
                  },
                  {
                    label: "Cache folder",
                    val: draft.cache_dir ?? effectiveCacheDir,
                    key: "cache_dir" as const,
                  },
                ].map((row) => (
                  <div key={row.key} className="flex flex-col gap-1">
                    <span className="text-[11px] font-medium text-[var(--muted)]">{row.label}</span>
                    <div className="flex gap-2">
                      <input
                        type="text"
                        readOnly
                        value={row.val}
                        style={{ background: "var(--input)", borderColor: "var(--border-strong)" }}
                        className="h-8 flex-1 rounded border px-2 text-[11px]"
                      />
                      <button
                        type="button"
                        onClick={async () => {
                          if (!isTauriAvailable()) {
                            return;
                          }
                          const dir = await api.pickFolder(row.label).catch(() => null);
                          if (dir) {
                            updateDraft({ [row.key]: dir });
                          }
                        }}
                        style={{
                          background: "var(--surface-2)",
                          borderColor: "var(--border-strong)",
                        }}
                        className="rounded border px-3 text-[11px]"
                      >
                        Browse
                      </button>
                    </div>
                  </div>
                ))}
                <div className="mt-2 flex items-center justify-between rounded border border-[var(--border)] bg-[var(--chrome)] p-3">
                  <div>
                    <div className="font-semibold text-[var(--text-bright)]">Temporary cache</div>
                    <div className="num-tabular text-[11px] text-[var(--muted)]">
                      {cache.files} files · {formatBytes(cache.bytes)}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={async () => {
                      const res = await clearCache().catch(() => null);
                      if (res) {
                        pushNotice(`Cleared ${res.files} cache files.`, "success");
                      }
                    }}
                    style={{ background: "var(--surface-2)", borderColor: "var(--border-strong)" }}
                    className="rounded border px-3 py-1.5 text-[11px] font-medium hover:brightness-110"
                  >
                    Clear cache
                  </button>
                </div>
              </div>
            )}

            {tab === "gpu" && (
              <div className="flex flex-col gap-3">
                <label className="flex items-center justify-between rounded border border-[var(--border)] bg-[var(--chrome)] px-3 py-2.5">
                  <span>Hardware video decoding (D3D11VA / CUDA / VAAPI)</span>
                  <input
                    type="checkbox"
                    checked={draft.gpu_decode}
                    onChange={(e) => updateDraft({ gpu_decode: e.target.checked })}
                    className="accent-[var(--studio)]"
                  />
                </label>
                <label className="flex items-center justify-between rounded border border-[var(--border)] bg-[var(--chrome)] px-3 py-2.5">
                  <span>Prefer high-performance discrete GPU</span>
                  <input
                    type="checkbox"
                    checked={draft.prefer_high_performance_gpu}
                    onChange={(e) => updateDraft({ prefer_high_performance_gpu: e.target.checked })}
                    className="accent-[var(--studio)]"
                  />
                </label>
              </div>
            )}
          </div>

          {/* Generous footer padding around Save changes (#33 prior) */}
          <div
            style={{ background: "var(--surface)", borderColor: "var(--border)" }}
            className="flex items-center justify-end gap-2.5 border-t px-6 py-4"
          >
            <button
              type="button"
              onClick={() => updateDraft(DEFAULT_PREFERENCES)}
              style={{ borderColor: "var(--border-strong)", color: "var(--muted)" }}
              className="mr-auto rounded border px-3 py-1.5 text-xs hover:text-[var(--text-bright)]"
            >
              Restore defaults
            </button>
            {isDirty && (
              <button
                id="prefs-discard"
                type="button"
                onClick={discardChanges}
                style={{ background: "var(--surface-2)", borderColor: "var(--border-strong)" }}
                className="rounded border px-3 py-1.5 text-xs font-medium hover:brightness-110"
              >
                Discard changes
              </button>
            )}
            <button
              type="button"
              onClick={handleClose}
              style={{ borderColor: "var(--border-strong)" }}
              className="rounded border px-3 py-1.5 text-xs hover:bg-[var(--surface-2)]"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={handleSave}
              style={{ background: "var(--studio)", color: "var(--on-accent)" }}
              className="rounded px-4 py-1.5 text-xs font-semibold hover:brightness-110"
            >
              Save changes
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
