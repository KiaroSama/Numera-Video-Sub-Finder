"use client";

import { Download, RefreshCw } from "lucide-react";
import { useMemo, useState } from "react";
import { api, isTauriAvailable } from "@/lib/ipc";
import { LANGUAGES } from "@/lib/languages";
import { formatBytes } from "@/lib/timecode";
import { useStudioStore } from "@/store/studioStore";
import { CustomSelect } from "./CustomSelect";

export function ModelsView() {
  const models = useStudioStore((s) => s.models);
  const setModels = useStudioStore((s) => s.setModels);
  const packs = useStudioStore((s) => s.languagePacks);
  const setPacks = useStudioStore((s) => s.setLanguagePacks);
  const pushNotice = useStudioStore((s) => s.pushNotice);
  const [selectedPack, setSelectedPack] = useState("fra");
  const [working, setWorking] = useState(false);

  const packOptions = useMemo(
    () =>
      LANGUAGES.map((l) => ({
        value: l.code,
        label: l.nativeName ? `${l.name} (${l.nativeName})` : l.name,
        meta: packs.find((p) => p.code === l.code)?.installed ? "Installed" : l.code,
      })),
    [packs],
  );

  const installedCount = useMemo(() => packs.filter((p) => p.installed).length, [packs]);

  const refresh = async () => {
    if (!isTauriAvailable()) {
      return;
    }
    setWorking(true);
    try {
      setModels(await api.modelCatalog().catch(() => models));
      setPacks(await api.languageCatalog().catch(() => packs));
    } finally {
      setWorking(false);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto p-5">
      <div className="flex items-center justify-between">
        <span className="text-xs text-[var(--muted)]">
          Manage local OCR models and optional language packs.
        </span>
        <button
          type="button"
          data-testid="models-verify"
          disabled={working}
          onClick={() => void refresh()}
          style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
          className="flex items-center gap-1.5 rounded border px-3 py-1.5 text-xs disabled:opacity-40"
        >
          <RefreshCw className="h-3.5 w-3.5" />
          <span>Verify models</span>
        </button>
      </div>

      <div className="grid gap-3 md:grid-cols-2">
        {models.map((m) => (
          <div
            key={m.id}
            data-model-id={m.id}
            style={{ background: "var(--surface)", borderColor: "var(--border)" }}
            className="flex flex-col justify-between gap-2 rounded-lg border p-3.5 text-xs"
          >
            <div className="flex items-center justify-between">
              <h3 className="m-0 font-semibold text-[var(--text-bright)]">{m.id}</h3>
              <span className={m.installed ? "text-emerald-400" : "text-[var(--muted)]"}>
                {m.installed ? (m.verified ? "Verified" : "Installed") : "Missing"}
              </span>
            </div>
            <div className="text-[11px] text-[var(--muted)]">{m.message}</div>
            <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
              <span className="num-tabular text-[11px] text-[var(--muted)]">
                {formatBytes(m.bytes)}
              </span>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  data-testid="model-install"
                  disabled={working}
                  onClick={async () => {
                    setWorking(true);
                    try {
                      await api.installModels(m.id);
                      pushNotice(`Installed model ${m.id}.`, "success");
                      await refresh();
                    } catch (error) {
                      pushNotice(String(error), "error");
                    } finally {
                      setWorking(false);
                    }
                  }}
                  style={{ background: "var(--studio)", color: "var(--on-accent)" }}
                  className="flex items-center gap-1 rounded px-2.5 py-1 text-[11px] font-medium disabled:opacity-40"
                >
                  <Download className="h-3 w-3" />
                  <span>Install</span>
                </button>
                <button
                  type="button"
                  data-testid="model-import"
                  disabled={working}
                  onClick={() =>
                    void api
                      .importModel(m.id)
                      .catch((error: unknown) => pushNotice(String(error), "error"))
                  }
                  style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
                  className="rounded border px-2 py-1 text-[11px] disabled:opacity-40"
                >
                  Import
                </button>
                <button
                  type="button"
                  data-testid="model-export"
                  disabled={working}
                  onClick={() =>
                    void api
                      .exportModel(m.id)
                      .catch((error: unknown) => pushNotice(String(error), "error"))
                  }
                  style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
                  className="rounded border px-2 py-1 text-[11px] disabled:opacity-40"
                >
                  Export
                </button>
              </div>
            </div>
          </div>
        ))}
      </div>

      {/* Unified searchable Language Pack menu */}
      <section
        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
        className="language-packs-panel flex max-w-xl flex-col gap-3 rounded-lg border p-4 text-xs"
      >
        <h2 className="m-0 font-semibold text-[var(--text-bright)]">Additional language packs</h2>
        <CustomSelect
          id="language-pack"
          triggerId="language-pack-trigger"
          searchId="language-pack-search"
          resultsId="language-pack-results"
          optionIdPrefix="language-pack-option-"
          value={selectedPack}
          options={packOptions}
          searchable
          dropdownWidth="w-full"
          onChange={setSelectedPack}
        />
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            disabled={working}
            onClick={async () => {
              setWorking(true);
              try {
                await api.installLanguage(selectedPack, true);
                pushNotice(`Language pack ${selectedPack} installed.`, "success");
                await refresh();
              } catch (error) {
                pushNotice(String(error), "error");
              } finally {
                setWorking(false);
              }
            }}
            style={{ background: "var(--studio)", color: "var(--on-accent)" }}
            className="rounded px-3 py-1.5 font-semibold disabled:opacity-40"
          >
            Install pack
          </button>
          <button
            type="button"
            data-testid="languages-verify"
            disabled={working}
            onClick={() => void refresh()}
            style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
            className="rounded border px-3 py-1.5 disabled:opacity-40"
          >
            Verify packs
          </button>
          <button
            type="button"
            disabled={working}
            onClick={async () => {
              await api.removeLanguage(selectedPack).catch(() => {});
              await refresh();
            }}
            style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
            className="rounded border px-3 py-1.5 disabled:opacity-40"
          >
            Remove
          </button>
        </div>

        <div data-testid="language-pack-status" className="text-[11px] text-[var(--muted)]">
          Engine: Tesseract CPU optional packs ({selectedPack})
        </div>

        <div
          data-testid="installed-languages-list"
          style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
          className="rounded border p-3"
        >
          <h3 className="m-0 text-xs font-semibold text-[var(--text-bright)]">
            Installed language packs
          </h3>
          <div role="status" className="num-tabular mt-1 text-[11px] text-[var(--muted)]">
            Installed: {installedCount} of {LANGUAGES.length} packs
          </div>
        </div>
      </section>
    </div>
  );
}
