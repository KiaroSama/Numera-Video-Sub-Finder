"use client";

import { ListPlus, Play, Plus, Sparkles, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api, isTauriAvailable } from "@/lib/ipc";
import { LANGUAGES } from "@/lib/languages";
import { useNativeInput } from "@/lib/nativeInput";
import { formatTimecode, maskDigitsToTimecode, parseTimecode } from "@/lib/timecode";
import type { DevicePreset, ExportMode, QualityPreset } from "@/lib/types";
import { useStudioStore } from "@/store/studioStore";
import { CustomSelect } from "./CustomSelect";

interface InspectorPanelProps {
  onSuggestRegions: () => void;
  onStartExtract: () => void;
  onChooseOutput: () => void;
}

const QUALITY_OPTIONS = [
  { value: "accurate", label: "Accurate" },
  { value: "balanced", label: "Balanced" },
  { value: "fast", label: "Fast" },
];

const DEVICE_OPTIONS = [
  { value: "auto", label: "Auto (GPU preferred)" },
  { value: "directml", label: "DirectML GPU" },
  { value: "cuda", label: "CUDA GPU" },
  { value: "cpu", label: "CPU only" },
];

const EXPORT_MODES: ReadonlyArray<{ value: ExportMode; label: string }> = [
  { value: "combined", label: "Combined file" },
  { value: "per-region", label: "Per region" },
  { value: "both", label: "Both" },
];

export function InspectorPanel({
  onSuggestRegions,
  onStartExtract,
  onChooseOutput,
}: InspectorPanelProps) {
  const source = useStudioStore((s) => s.source);
  const destination = useStudioStore((s) => s.destination);
  const config = useStudioStore((s) => s.config);
  const patchConfig = useStudioStore((s) => s.patchConfig);
  const setRegions = useStudioStore((s) => s.setRegions);
  const setExclusions = useStudioStore((s) => s.setExclusions);
  const setMarkInMs = useStudioStore((s) => s.setMarkInMs);
  const setMarkOutMs = useStudioStore((s) => s.setMarkOutMs);
  const selected = useStudioStore((s) => s.selected);
  const setSelected = useStudioStore((s) => s.setSelected);
  const suggesting = useStudioStore((s) => s.suggesting);
  const admitting = useStudioStore((s) => s.admitting);
  const busy = useStudioStore((s) => s.busy);
  const job = useStudioStore((s) => s.job);
  const drawExclusion = useStudioStore((s) => s.drawExclusion);
  const setDrawExclusion = useStudioStore((s) => s.setDrawExclusion);
  const setDirty = useStudioStore((s) => s.setDirty);
  const setQueue = useStudioStore((s) => s.setQueue);
  const pushNotice = useStudioStore((s) => s.pushNotice);

  const [exportMode, setExportMode] = useState<ExportMode>("combined");
  const [rangeStartDraft, setRangeStartDraft] = useState("");
  const [rangeEndDraft, setRangeEndDraft] = useState("");
  const [width, setWidth] = useState(284);
  const [maxWidth, setMaxWidth] = useState(444);
  const [baselineToken, setBaselineToken] = useState<string | null>(null);
  const [baselineFlags, setBaselineFlags] = useState({
    gpu_required: false,
    normalize_persian: false,
    overwrite: true,
  });

  if (source && source.token !== baselineToken) {
    setBaselineToken(source.token);
    setBaselineFlags({
      gpu_required: config.gpu_required,
      normalize_persian: config.normalize_persian,
      overwrite: config.overwrite,
    });
  }

  useEffect(() => {
    const syncBounds = () => {
      const rawMax = Math.max(252, Math.min(520, Math.floor(window.innerWidth * 0.42)));
      const snappedMax = 220 + Math.max(32, Math.floor((rawMax - 220) / 16) * 16);
      setMaxWidth(snappedMax);
      setWidth((w) => {
        const clamped = Math.max(220, Math.min(snappedMax, w));
        return 220 + Math.round((clamped - 220) / 16) * 16;
      });
    };
    syncBounds();
    window.addEventListener("resize", syncBounds);
    return () => window.removeEventListener("resize", syncBounds);
  }, []);

  const rangeStartNativeRef = useNativeInput<HTMLInputElement>(
    (val) => {
      const parsed = parseTimecode(val);
      if (parsed !== null) {
        patchConfig({ start_ms: parsed }, false);
        setRangeStartDraft("");
      }
    },
    { events: ["change"] },
  );

  const rangeEndNativeRef = useNativeInput<HTMLInputElement>(
    (val) => {
      if (!val.trim()) {
        patchConfig({ end_ms: null }, false);
        setRangeEndDraft("");
        return;
      }
      const parsed = parseTimecode(val);
      if (parsed !== null) {
        patchConfig({ end_ms: parsed }, false);
        setRangeEndDraft("");
      }
    },
    { events: ["change"] },
  );

  const langOptions = useMemo(
    () =>
      LANGUAGES.map((l) => ({
        value: l.iso,
        label: l.nativeName ? `${l.name} (${l.nativeName})` : l.name,
        meta: l.iso,
      })),
    [],
  );

  const toggleSetupFlag = (
    key: "gpu_required" | "normalize_persian" | "overwrite",
    checked: boolean,
  ) => {
    const nextFlags = {
      gpu_required: key === "gpu_required" ? checked : config.gpu_required,
      normalize_persian: key === "normalize_persian" ? checked : config.normalize_persian,
      overwrite: key === "overwrite" ? checked : config.overwrite,
    };
    patchConfig({ [key]: checked }, false);
    const sameAsBaseline =
      nextFlags.gpu_required === baselineFlags.gpu_required &&
      nextFlags.normalize_persian === baselineFlags.normalize_persian &&
      nextFlags.overwrite === baselineFlags.overwrite;
    setDirty(!sameAsBaseline || useStudioStore.getState().undoStack.length > 0);
  };

  const handleQueueAdd = async () => {
    if (!source || !isTauriAvailable()) {
      return;
    }
    try {
      let out = destination;
      if (!out) {
        out = await api.chooseOutput();
        if (!out) {
          return;
        }
        useStudioStore.getState().setDestination(out);
      }
      const next = await api.queueAdd(source.token, out.token, config);
      setQueue(next);
      pushNotice("Saved to the durable queue.", "success");
    } catch (error) {
      pushNotice(String(error), "error");
    }
  };

  const onSplitterKey = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Home") {
      e.preventDefault();
      setWidth(220);
    } else if (e.key === "End") {
      e.preventDefault();
      setWidth(maxWidth);
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      setWidth((w) => Math.min(maxWidth, w + 16));
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      setWidth((w) => Math.max(220, w - 16));
    }
  };

  const selectedRegion =
    selected?.kind === "region" ? (config.regions[selected.index] ?? null) : null;

  return (
    <>
      <div
        id="inspector-splitter"
        role="separator"
        tabIndex={0}
        aria-orientation="vertical"
        aria-label="Resize inspector panel"
        aria-valuemin={220}
        aria-valuemax={maxWidth}
        aria-valuenow={width}
        onKeyDown={onSplitterKey}
        onMouseDown={(e) => {
          if (e.button !== 0) {
            return;
          }
          e.preventDefault();
          const startX = e.clientX;
          const startW = width;
          const onMove = (ev: MouseEvent) => {
            setWidth(Math.max(220, Math.min(maxWidth, Math.round(startW - (ev.clientX - startX)))));
          };
          const onUp = () => {
            window.removeEventListener("mousemove", onMove);
            window.removeEventListener("mouseup", onUp);
          };
          window.addEventListener("mousemove", onMove);
          window.addEventListener("mouseup", onUp);
        }}
        className="w-1 shrink-0 cursor-col-resize bg-transparent transition-colors hover:bg-[var(--studio)]/60"
      />
      <aside
        id="extract-inspector"
        aria-label="Extraction settings"
        style={{
          width: `${width}px`,
          background: "var(--surface)",
          borderColor: "var(--border)",
        }}
        className="panel flex shrink-0 flex-col gap-3 overflow-y-auto border-l p-3 text-xs"
      >
        <div className="flex flex-col gap-1.5">
          <label
            htmlFor="language-trigger"
            className="text-[11px] font-semibold uppercase tracking-wide text-[var(--muted)]"
          >
            Subtitle language
          </label>
          <CustomSelect
            id="language"
            triggerId="language-trigger"
            searchId="language-search"
            resultsId="language-results"
            optionIdPrefix="language-option-"
            value={config.language}
            options={langOptions}
            searchable
            ariaLabel="Subtitle language"
            dropdownWidth="w-[266px]"
            onChange={(val) => patchConfig({ language: val }, false)}
          />
        </div>

        <button
          id="suggest-regions"
          type="button"
          disabled={!source || suggesting || busy}
          onClick={onSuggestRegions}
          style={{
            background: "var(--studio-soft)",
            borderColor: "var(--studio)",
            color: "var(--text-bright)",
          }}
          className="flex h-8 w-full items-center justify-center gap-1.5 rounded-md border text-xs font-semibold transition-colors hover:brightness-110 disabled:opacity-40"
        >
          <Sparkles className={`h-3.5 w-3.5 ${suggesting ? "animate-pulse" : ""}`} />
          <span>{suggesting ? "Scanning video on GPU..." : "Suggest subtitle regions"}</span>
        </button>

        <label className="draw-mode flex cursor-pointer items-center gap-2 text-[11px] text-[var(--muted)]">
          <input
            type="checkbox"
            checked={drawExclusion}
            onChange={(e) => setDrawExclusion(e.target.checked)}
            className="accent-[var(--studio)]"
          />
          <span>Draw exclusion zones</span>
        </label>

        <div className="flex flex-col gap-1.5">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-wide text-[var(--muted)]">
              Regions ({config.regions.length})
            </span>
            <button
              type="button"
              onClick={() => {
                const next = [...config.regions, { x: 0.1, y: 0.78, width: 0.8, height: 0.15 }];
                setRegions(next, true);
                setSelected({ kind: "region", index: next.length - 1 });
              }}
              className="flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] text-[var(--studio-text)] hover:bg-[var(--surface-2)]"
            >
              <Plus className="h-3 w-3" />
              <span>Add</span>
            </button>
          </div>
          <div className="region-list flex max-h-36 flex-col gap-1 overflow-y-auto pr-0.5">
            {config.regions.map((r, i) => {
              const active = selected?.kind === "region" && selected.index === i;
              const timedLabel =
                r.start_ms !== undefined && r.start_ms !== null
                  ? `${formatTimecode(r.start_ms).slice(0, 8)}–${r.end_ms !== undefined && r.end_ms !== null ? formatTimecode(r.end_ms).slice(0, 8) : "end"}`
                  : r.end_ms !== undefined && r.end_ms !== null
                    ? `00:00:00–${formatTimecode(r.end_ms).slice(0, 8)}`
                    : "Full clip";
              return (
                <div
                  key={i}
                  style={{
                    background: active ? "var(--studio-soft)" : "var(--surface)",
                    borderColor: active ? "var(--studio)" : "var(--border)",
                  }}
                  className={`region-row flex items-center justify-between rounded border px-2 py-1 ${active ? "selected" : ""}`}
                >
                  <button
                    type="button"
                    aria-pressed={active}
                    onClick={() => setSelected({ kind: "region", index: i })}
                    className="region-select num-tabular flex min-w-0 flex-1 items-center gap-1.5 text-left"
                  >
                    <span className="font-semibold text-[var(--text-bright)]">R{i + 1}</span>
                    <span className="truncate text-[10px] text-[var(--muted)]">{timedLabel}</span>
                  </button>
                  <input
                    type="text"
                    readOnly
                    tabIndex={-1}
                    aria-label={`Region ${i + 1} coordinates`}
                    value={`${r.x.toFixed(4)}, ${r.y.toFixed(4)}, ${r.width.toFixed(4)}, ${r.height.toFixed(4)}`}
                    className="region-coords sr-only"
                  />
                  <button
                    type="button"
                    aria-label={`Remove region ${i + 1}`}
                    disabled={config.regions.length <= 1}
                    onClick={() => {
                      const next = config.regions.filter((_, idx) => idx !== i);
                      setRegions(next, true);
                      setSelected({ kind: "region", index: Math.max(0, i - 1) });
                    }}
                    className="text-[var(--muted)] hover:text-red-400 disabled:opacity-25"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
              );
            })}
          </div>

          {config.exclusions.length > 0 && (
            <div className="flex flex-col gap-1 pt-1">
              <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--muted)]">
                Exclusions ({config.exclusions.length})
              </span>
              {config.exclusions.map((_, i) => (
                <div
                  key={`ex-row-${i}`}
                  style={{ background: "var(--surface)", borderColor: "var(--border)" }}
                  className="flex items-center justify-between rounded border px-2 py-1 text-[10px]"
                >
                  <button
                    type="button"
                    onClick={() => setSelected({ kind: "exclusion", index: i })}
                    className="flex-1 text-left text-[var(--text)]"
                  >
                    Exclusion {i + 1}
                  </button>
                  <button
                    type="button"
                    aria-label={`Remove exclusion ${i + 1}`}
                    onClick={() => {
                      setExclusions(
                        config.exclusions.filter((__, idx) => idx !== i),
                        true,
                      );
                      setSelected(null);
                    }}
                    className="text-[var(--muted)] hover:text-red-400"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
              ))}
            </div>
          )}

          {selectedRegion && (
            <div
              style={{ background: "var(--surface)", borderColor: "var(--border)" }}
              className="num-tabular grid grid-cols-2 gap-1.5 rounded border p-2 text-[10px] text-[var(--muted)]"
            >
              <div>X: {(selectedRegion.x * 100).toFixed(1)}%</div>
              <div>Y: {(selectedRegion.y * 100).toFixed(1)}%</div>
              <div>W: {(selectedRegion.width * 100).toFixed(1)}%</div>
              <div>H: {(selectedRegion.height * 100).toFixed(1)}%</div>
            </div>
          )}
        </div>

        <div className="grid grid-cols-2 gap-2">
          <div className="flex flex-col gap-1">
            <span className="text-[11px] text-[var(--muted)]">Quality</span>
            <CustomSelect
              id="quality"
              value={config.quality}
              options={QUALITY_OPTIONS}
              dropdownWidth="w-[130px]"
              onChange={(val) => patchConfig({ quality: val as QualityPreset }, false)}
            />
          </div>
          <div className="flex flex-col gap-1">
            <span className="text-[11px] text-[var(--muted)]">Device</span>
            <CustomSelect
              id="device"
              value={config.device}
              options={DEVICE_OPTIONS}
              dropdownWidth="w-[170px]"
              align="right"
              onChange={(val) => patchConfig({ device: val as DevicePreset }, false)}
            />
          </div>
        </div>

        <div className="flex flex-col gap-1.5">
          <span className="text-[11px] font-semibold uppercase tracking-wide text-[var(--muted)]">
            Time range
          </span>
          <div className="grid grid-cols-2 gap-2">
            <div className="flex flex-col gap-1">
              <div className="flex items-center justify-between">
                <label htmlFor="range-start" className="text-[10px] text-[var(--muted)]">
                  Start
                </label>
                <button
                  id="set-start"
                  type="button"
                  onClick={() => setMarkInMs(useStudioStore.getState().currentTimeMs)}
                  className="text-[10px] font-medium text-[var(--studio-text)] hover:underline"
                >
                  Mark In
                </button>
              </div>
              <input
                id="range-start"
                ref={rangeStartNativeRef}
                type="text"
                value={rangeStartDraft || formatTimecode(config.start_ms)}
                onFocus={() => setRangeStartDraft(formatTimecode(config.start_ms))}
                onChange={(e) => setRangeStartDraft(maskDigitsToTimecode(e.target.value))}
                onBlur={() => {
                  const parsed = parseTimecode(rangeStartDraft);
                  if (parsed !== null) {
                    patchConfig({ start_ms: parsed }, false);
                  }
                  setRangeStartDraft("");
                }}
                style={{
                  background: "var(--input)",
                  borderColor: "var(--strong-border)",
                  color: "var(--text)",
                }}
                className="num-tabular h-7 rounded border px-2 text-[11px]"
              />
            </div>
            <div className="flex flex-col gap-1">
              <div className="flex items-center justify-between">
                <label htmlFor="range-end" className="text-[10px] text-[var(--muted)]">
                  End
                </label>
                <button
                  id="set-end"
                  type="button"
                  onClick={() => setMarkOutMs(useStudioStore.getState().currentTimeMs)}
                  className="text-[10px] font-medium text-[var(--studio-text)] hover:underline"
                >
                  Mark Out
                </button>
              </div>
              <input
                id="range-end"
                ref={rangeEndNativeRef}
                type="text"
                placeholder="End of video"
                value={
                  rangeEndDraft || (config.end_ms !== null ? formatTimecode(config.end_ms) : "")
                }
                onFocus={() =>
                  setRangeEndDraft(config.end_ms !== null ? formatTimecode(config.end_ms) : "")
                }
                onChange={(e) => setRangeEndDraft(maskDigitsToTimecode(e.target.value))}
                onBlur={() => {
                  if (!rangeEndDraft.trim()) {
                    patchConfig({ end_ms: null }, false);
                  } else {
                    const parsed = parseTimecode(rangeEndDraft);
                    if (parsed !== null) {
                      patchConfig({ end_ms: parsed }, false);
                    }
                  }
                  setRangeEndDraft("");
                }}
                style={{
                  background: "var(--input)",
                  borderColor: "var(--strong-border)",
                  color: "var(--text)",
                }}
                className="num-tabular h-7 rounded border px-2 text-[11px]"
              />
            </div>
          </div>
        </div>

        <div className="flex flex-col gap-1.5 border-t border-[var(--border)] pt-2">
          <label className="check flex cursor-pointer items-center gap-2 text-[11px]">
            <input
              type="checkbox"
              checked={config.gpu_required}
              onChange={(e) => toggleSetupFlag("gpu_required", e.target.checked)}
              className="accent-[var(--studio)]"
            />
            <span>Require proven GPU execution</span>
          </label>
          <label className="check flex cursor-pointer items-center gap-2 text-[11px]">
            <input
              type="checkbox"
              checked={config.normalize_persian}
              onChange={(e) => toggleSetupFlag("normalize_persian", e.target.checked)}
              className="accent-[var(--studio)]"
            />
            <span>Explicit Persian normalization</span>
          </label>
          <label className="check flex cursor-pointer items-center gap-2 text-[11px]">
            <input
              type="checkbox"
              checked={config.overwrite}
              onChange={(e) => toggleSetupFlag("overwrite", e.target.checked)}
              className="accent-[var(--studio)]"
            />
            <span>Allow replacing the selected output</span>
          </label>
        </div>

        <div className="flex flex-col gap-1.5">
          <span className="text-[11px] font-semibold uppercase tracking-wide text-[var(--muted)]">
            Output
          </span>
          <CustomSelect
            value={exportMode}
            options={EXPORT_MODES}
            onChange={(v) => setExportMode(v as ExportMode)}
          />
          <button
            type="button"
            onClick={onChooseOutput}
            style={{
              background: "var(--input)",
              borderColor: "var(--strong-border)",
              color: "var(--text)",
            }}
            className="h-7 w-full truncate rounded border px-2 text-left text-[11px] hover:border-[var(--muted)]"
          >
            {destination ? destination.name : "Choose output file..."}
          </button>
        </div>

        <div className="mt-auto flex flex-col gap-2 pt-2">
          {job?.progress && job.state === "running" && (
            <div className="rounded border border-[var(--border)] bg-[var(--surface)] p-2 text-[11px]">
              <div className="flex justify-between">
                <span>{job.progress.stage}</span>
                <span className="num-tabular text-[var(--studio-text)]">
                  {job.progress.cues} cues
                </span>
              </div>
              <div className="mt-1 text-[10px] text-[var(--muted)]">{job.progress.provider}</div>
            </div>
          )}
          <div className="flex gap-1.5">
            <button
              id="extract-queue"
              type="button"
              disabled={!source || busy}
              onClick={() => void handleQueueAdd()}
              style={{
                background: "var(--surface-2)",
                borderColor: "var(--strong-border)",
                color: "var(--text-bright)",
              }}
              className="flex h-9 items-center justify-center gap-1 rounded-md border px-2.5 text-xs font-medium hover:brightness-110 disabled:opacity-40"
            >
              <ListPlus className="h-3.5 w-3.5" />
              <span>Queue</span>
            </button>
            <button
              id="extract-start"
              type="button"
              disabled={!source || busy || admitting}
              onClick={onStartExtract}
              style={{ background: "var(--studio)", color: "var(--on-accent)" }}
              className="flex h-9 flex-1 items-center justify-center gap-1.5 rounded-md text-xs font-semibold shadow transition-transform hover:brightness-110 active:scale-[0.98] disabled:opacity-40"
            >
              <Play className="h-3.5 w-3.5 fill-current" />
              <span>{busy ? "Extracting..." : "Start extraction"}</span>
            </button>
          </div>
        </div>
      </aside>
    </>
  );
}
