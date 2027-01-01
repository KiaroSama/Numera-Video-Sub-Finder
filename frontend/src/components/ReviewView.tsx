"use client";

import { Check, Sparkles } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api, isTauriAvailable } from "@/lib/ipc";
import { useNativeInput } from "@/lib/nativeInput";
import { formatTimecode } from "@/lib/timecode";
import type { ExportMode } from "@/lib/types";
import { useStudioStore } from "@/store/studioStore";

function safeBlobUrl(url: string | undefined): string | undefined {
  return url && url.startsWith("blob:") ? url : undefined;
}

function decodeEvidenceBytes(
  buf: ArrayBuffer,
): { originalUrl: string; candidateUrl: string } | null {
  const bytes = new Uint8Array(buf);
  if (bytes.byteLength < 16) {
    return null;
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const magic = String.fromCharCode(...bytes.slice(0, 8));
  if (magic === "NVSFEVD1") {
    const aLen = view.getUint32(8, true);
    const bLen = view.getUint32(12, true);
    if (16 + aLen + bLen > bytes.byteLength) {
      return null;
    }
    const orig = new Blob([bytes.slice(16, 16 + aLen)], { type: "image/png" });
    const cand = new Blob([bytes.slice(16 + aLen, 16 + aLen + bLen)], { type: "image/png" });
    return {
      originalUrl: URL.createObjectURL(orig),
      candidateUrl: URL.createObjectURL(cand),
    };
  }
  const single = new Blob([bytes], { type: "image/png" });
  const url = URL.createObjectURL(single);
  return { originalUrl: url, candidateUrl: url };
}

export function ReviewView() {
  const project = useStudioStore((s) => s.project);
  const setProject = useStudioStore((s) => s.setProject);
  const source = useStudioStore((s) => s.source);
  const frameUrl = useStudioStore((s) => s.frameUrl);
  const busy = useStudioStore((s) => s.busy);
  const draftDirty = useStudioStore((s) => s.draftDirty);
  const previewBusy = useStudioStore((s) => s.previewBusy);
  const setBusy = useStudioStore((s) => s.setBusy);
  const setDirty = useStudioStore((s) => s.setDirty);
  const setDraftDirty = useStudioStore((s) => s.setDraftDirty);
  const bumpRevision = useStudioStore((s) => s.bumpRevision);
  const pushNotice = useStudioStore((s) => s.pushNotice);

  const [selectedCueId, setSelectedCueId] = useState<number | null>(null);
  const [draft, setDraft] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [statusFilter, setStatusFilter] = useState<"all" | "edited" | "unreviewed">("all");
  const [exportMode, setExportMode] = useState<ExportMode>("combined");
  const [proposal, setProposal] = useState<{ cueId: number; text: string } | null>(null);
  const [evidence, setEvidence] = useState<{ originalUrl: string; candidateUrl: string } | null>(
    null,
  );
  const [loadingEvidence, setLoadingEvidence] = useState(false);

  const cues = useMemo(() => project?.cues ?? [], [project]);
  const filteredCues = useMemo(() => {
    const q = search.trim().toLowerCase();
    return cues.filter((c) => {
      if (statusFilter === "edited" && !c.edited) {
        return false;
      }
      if (statusFilter === "unreviewed" && c.reviewed) {
        return false;
      }
      if (!q) {
        return true;
      }
      return c.text.toLowerCase().includes(q) || String(c.id).includes(q);
    });
  }, [cues, search, statusFilter]);

  const activeCue = useMemo(
    () => filteredCues.find((c) => c.id === selectedCueId) ?? filteredCues[0] ?? null,
    [filteredCues, selectedCueId],
  );

  const changeSearch = (val: string, input: HTMLInputElement) => {
    if (useStudioStore.getState().draftDirty) {
      input.value = search;
      return;
    }
    setSearch(val);
  };
  const changeFilter = (val: string, input: HTMLSelectElement) => {
    if (useStudioStore.getState().draftDirty) {
      input.value = statusFilter;
      return;
    }
    if (val === "all" || val === "edited" || val === "unreviewed") {
      setStatusFilter(val);
    }
  };
  const searchRef = useNativeInput<HTMLInputElement>(changeSearch);
  const filterRef = useNativeInput<HTMLSelectElement>(changeFilter);
  const textRef = useNativeInput<HTMLTextAreaElement>((val) => {
    if (useStudioStore.getState().busy) {
      return;
    }
    const changed = activeCue ? val !== activeCue.text : false;
    setDraft(changed ? val : null);
    setDraftDirty(changed);
  });

  useEffect(() => {
    return () => {
      if (evidence?.originalUrl?.startsWith("blob:")) {
        URL.revokeObjectURL(evidence.originalUrl);
      }
      if (
        evidence?.candidateUrl?.startsWith("blob:") &&
        evidence.candidateUrl !== evidence.originalUrl
      ) {
        URL.revokeObjectURL(evidence.candidateUrl);
      }
    };
  }, [evidence]);

  const applyEdit = () => {
    if (!project || !activeCue || useStudioStore.getState().busy) {
      return;
    }
    const text = draft ?? activeCue.text;
    if (!text.trim()) {
      return;
    }
    const nextCues = project.cues.map((c) =>
      c.id === activeCue.id ? { ...c, text, edited: true, reviewed: true } : c,
    );
    setProject({ ...project, cues: nextCues });
    setDraft(null);
    setDirty(true);
    setDraftDirty(false);
    bumpRevision();
    setProposal((p) => (p?.cueId === activeCue.id ? null : p));
    pushNotice("Subtitle cue updated.", "success");
  };

  const markReviewed = () => {
    if (
      !project ||
      !activeCue ||
      useStudioStore.getState().busy ||
      useStudioStore.getState().draftDirty
    ) {
      return;
    }
    const nextCues = project.cues.map((c) =>
      c.id === activeCue.id ? { ...c, reviewed: true } : c,
    );
    setProject({ ...project, cues: nextCues });
    setDirty(true);
    bumpRevision();
    setProposal((p) => (p?.cueId === activeCue.id ? null : p));
  };

  const loadEvidence = async () => {
    const st = useStudioStore.getState();
    if (!activeCue || !isTauriAvailable() || st.busy || st.previewBusy) {
      return;
    }
    setLoadingEvidence(true);
    try {
      const buf = await api.cueEvidence(activeCue.id);
      const decoded = decodeEvidenceBytes(buf);
      if (decoded) {
        setEvidence(decoded);
      }
    } catch (error) {
      pushNotice(String(error), "error");
    } finally {
      setLoadingEvidence(false);
    }
  };

  const runRecognize = async () => {
    if (
      !activeCue ||
      !source ||
      !project ||
      !isTauriAvailable() ||
      useStudioStore.getState().busy
    ) {
      return;
    }
    const region = project.config.regions[0] ?? { x: 0.08, y: 0.78, width: 0.84, height: 0.16 };
    setBusy(true);
    try {
      const rec = await api.recognizeCue(
        source.token,
        activeCue.id,
        project.config.language,
        region,
        activeCue.start_ms,
        project,
      );
      setProposal({ cueId: activeCue.id, text: rec.text });
    } catch (error) {
      pushNotice(String(error), "error");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 overflow-hidden">
      <div
        style={{ background: "var(--sidebar)", borderColor: "var(--border)" }}
        className="flex w-[340px] shrink-0 flex-col border-r p-3"
      >
        <div className="review-toolbar mb-2 flex items-center gap-1.5">
          <input
            ref={searchRef}
            type="search"
            value={search}
            disabled={draftDirty}
            onChange={(e) => changeSearch(e.target.value, e.currentTarget)}
            placeholder="Filter cues..."
            style={{
              background: "var(--input)",
              borderColor: "var(--strong-border)",
              color: "var(--text)",
            }}
            className="h-7 min-w-0 flex-1 rounded border px-2 text-xs outline-none"
          />
          <select
            ref={filterRef}
            aria-label="Filter cues"
            value={statusFilter}
            disabled={draftDirty}
            onChange={(e) => changeFilter(e.target.value, e.currentTarget)}
            style={{
              background: "var(--input)",
              borderColor: "var(--strong-border)",
              color: "var(--text)",
            }}
            className="h-7 rounded border px-1 text-[11px]"
          >
            <option value="all">All</option>
            <option value="edited">Edited</option>
            <option value="unreviewed">Unreviewed</option>
          </select>
          <span className="muted num-tabular shrink-0 text-[11px] text-[var(--muted)]">
            {filteredCues.length} matches
          </span>
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto">
          {filteredCues.length === 0 ? (
            <p className="text-xs text-[var(--muted)]">
              {cues.length === 0
                ? "Open a project or run extraction to review cues."
                : "No cues match this filter."}
            </p>
          ) : (
            <div className="flex flex-col gap-1.5">
              {filteredCues.map((cue, idx) => {
                const sel = activeCue?.id === cue.id;
                return (
                  <button
                    key={cue.id}
                    type="button"
                    aria-pressed={sel}
                    disabled={draftDirty}
                    onClick={() => {
                      if (useStudioStore.getState().draftDirty) {
                        return;
                      }
                      setSelectedCueId(cue.id);
                      setDraft(null);
                      setDraftDirty(false);
                    }}
                    style={{
                      background: sel ? "var(--studio-soft)" : "var(--surface)",
                      borderColor: sel ? "var(--studio)" : "var(--border)",
                    }}
                    className={`cue-row rounded border p-2 text-left text-xs ${sel ? "selected" : ""}`}
                  >
                    <div className="num-tabular flex items-center justify-between text-[10px] text-[var(--muted)]">
                      <span>
                        <strong className="cue-number mr-1.5 text-[var(--text-bright)]">
                          {idx + 1}
                        </strong>
                        {formatTimecode(cue.start_ms)} → {formatTimecode(cue.end_ms)}
                      </span>
                      {cue.reviewed && <Check className="h-3 w-3 text-emerald-400" />}
                    </div>
                    <div
                      dir="auto"
                      className="cue-text mt-1 whitespace-pre-wrap text-[var(--text-bright)]"
                    >
                      {cue.text}
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>
      </div>

      <div className="flex min-w-0 flex-1 flex-col gap-3 overflow-y-auto p-5">
        <div
          aria-busy={previewBusy ? "true" : "false"}
          style={{ background: "var(--pasteboard)", borderColor: "var(--border)" }}
          className="preview-shell flex max-h-44 min-h-[84px] items-center justify-center overflow-hidden rounded-md border"
        >
          {frameUrl ? (
            <img
              src={frameUrl}
              alt="Video preview frame"
              style={{ filter: "none", opacity: 1 }}
              className="source-frame max-h-44 max-w-full object-contain"
            />
          ) : (
            <span className="text-[11px] text-[var(--muted)]">No preview frame loaded</span>
          )}
        </div>
        <label htmlFor="cue-text" className="text-xs font-semibold text-[var(--text-bright)]">
          Edit selected subtitle
        </label>
        <textarea
          id="cue-text"
          ref={textRef}
          dir="auto"
          rows={5}
          value={draft ?? activeCue?.text ?? ""}
          onChange={(e) => {
            if (useStudioStore.getState().busy) {
              return;
            }
            const changed = activeCue ? e.target.value !== activeCue.text : false;
            setDraft(changed ? e.target.value : null);
            setDraftDirty(changed);
          }}
          disabled={!activeCue || busy}
          style={{
            background: "var(--input)",
            borderColor: "var(--strong-border)",
            color: "var(--text-bright)",
          }}
          className="rounded-md border p-3 text-sm outline-none focus:border-[var(--studio)]"
        />

        <div className="flex flex-wrap items-center gap-2">
          <button
            id="cue-apply"
            type="button"
            disabled={!activeCue || busy}
            onClick={applyEdit}
            style={{ background: "var(--studio)", color: "var(--on-accent)" }}
            className="rounded px-4 py-1.5 text-xs font-semibold disabled:opacity-40"
          >
            Apply change
          </button>
          <button
            type="button"
            data-testid="cue-mark-reviewed"
            disabled={!activeCue || busy || draftDirty}
            onClick={markReviewed}
            style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
            className="rounded border px-3 py-1.5 text-xs disabled:opacity-40"
          >
            Mark reviewed
          </button>
          <button
            type="button"
            data-testid="cue-recognize"
            disabled={!activeCue || !source || busy || previewBusy}
            onClick={() => void runRecognize()}
            style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
            className="flex items-center gap-1 rounded border px-3 py-1.5 text-xs disabled:opacity-40"
          >
            <Sparkles className="h-3.5 w-3.5" />
            <span>Re-recognize</span>
          </button>
          <select
            aria-label="Export mode"
            value={exportMode}
            onChange={(e) => setExportMode(e.target.value as ExportMode)}
            style={{
              background: "var(--input)",
              borderColor: "var(--strong-border)",
              color: "var(--text)",
            }}
            className="h-8 rounded border px-2 text-xs"
          >
            <option value="combined">Combined file</option>
            <option value="per-region">Per region</option>
            <option value="both">Both</option>
          </select>
          <button
            type="button"
            disabled={!project}
            onClick={async () => {
              if (!isTauriAvailable()) {
                return;
              }
              const out = await api
                .exportProject("srt", false, false, exportMode)
                .catch(() => null);
              if (out) {
                pushNotice(`Exported: ${out}`, "success");
              }
            }}
            style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
            className="rounded border px-3 py-1.5 text-xs"
          >
            Export SRT
          </button>
        </div>
        {draftDirty && (
          <div className="flex items-center gap-2 text-xs text-[var(--muted)]">
            <span>Apply or discard the draft before selecting another cue.</span>
            <button
              type="button"
              disabled={busy}
              onClick={() => {
                if (useStudioStore.getState().busy) {
                  return;
                }
                setDraft(null);
                setDraftDirty(false);
              }}
              className="rounded border border-[var(--border)] px-2 py-1"
            >
              Discard draft
            </button>
          </div>
        )}

        {proposal && activeCue && proposal.cueId === activeCue.id && (
          <div
            style={{ background: "var(--surface)", borderColor: "var(--studio)" }}
            className="flex items-center justify-between gap-3 rounded-md border p-3 text-xs"
          >
            <div dir="auto" className="min-w-0 flex-1">
              <div className="text-[10px] font-semibold uppercase text-[var(--studio-text)]">
                Proposed OCR text
              </div>
              <div className="mt-0.5 text-[var(--text-bright)]">{proposal.text}</div>
            </div>
            <button
              type="button"
              data-testid="ocr-proposal-accept"
              disabled={draftDirty}
              onClick={() => {
                if (useStudioStore.getState().busy || useStudioStore.getState().draftDirty) {
                  return;
                }
                setDraft(proposal.text);
                setDraftDirty(true);
                setProposal(null);
              }}
              style={{ background: "var(--studio)", color: "var(--on-accent)" }}
              className="rounded px-3 py-1.5 text-xs font-semibold"
            >
              Accept proposal
            </button>
          </div>
        )}

        <details className="crop-evidence rounded-md border border-[var(--border)] bg-[var(--surface)] p-3 text-xs">
          <summary className="cursor-pointer font-semibold text-[var(--text-bright)]">
            Frame crop evidence
          </summary>
          <div className="mt-3 flex flex-col gap-3">
            <button
              type="button"
              data-testid="load-cue-evidence"
              disabled={!activeCue || loadingEvidence || busy || previewBusy}
              onClick={() => void loadEvidence()}
              style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
              className="w-fit rounded border px-3 py-1.5 text-xs disabled:opacity-40"
            >
              {loadingEvidence ? "Loading..." : "Load evidence crops"}
            </button>
            {evidence && (
              <div className="grid gap-3 md:grid-cols-2">
                <div>
                  <div className="mb-1 text-[11px] text-[var(--muted)]">Original crop</div>
                  <img
                    src={safeBlobUrl(evidence.originalUrl)}
                    alt="Original subtitle crop"
                    style={{ filter: "none" }}
                    className="original-crop max-w-full rounded border border-[var(--border)]"
                  />
                </div>
                <div className="candidate-crop">
                  <div className="mb-1 text-[11px] text-[var(--muted)]">Selected frame crop</div>
                  <img
                    src={safeBlobUrl(evidence.candidateUrl)}
                    alt="Candidate subtitle crop"
                    style={{ filter: "none" }}
                    className="max-w-full rounded border border-[var(--border)]"
                  />
                </div>
              </div>
            )}
          </div>
        </details>
      </div>
    </div>
  );
}
