"use client";

import { SlidersHorizontal, Wrench } from "lucide-react";
import { useEffect, useState } from "react";
import { api, isTauriAvailable } from "@/lib/ipc";
import type { DoctorReport } from "@/lib/types";
import { useModalsStore } from "@/store/modalsStore";
import { useStudioStore } from "@/store/studioStore";

export function SettingsView() {
  const openModal = useModalsStore((s) => s.openModal);
  const pushNotice = useStudioStore((s) => s.pushNotice);
  const [autoUpdates, setAutoUpdates] = useState(true);
  const [checking, setChecking] = useState(false);
  const [doctor, setDoctor] = useState<DoctorReport | null>(null);
  const [repairConsent, setRepairConsent] = useState(false);

  useEffect(() => {
    if (!isTauriAvailable()) {
      return;
    }
    api
      .updateStatus()
      .then((s) => setAutoUpdates(s.enabled))
      .catch(() => {});
  }, []);

  const toggleAutoUpdates = async (checked: boolean) => {
    setAutoUpdates(checked);
    if (!isTauriAvailable()) {
      return;
    }
    try {
      const next = await api.setUpdateChecks(checked);
      setAutoUpdates(next.enabled);
    } catch (error) {
      pushNotice(String(error), "error");
    }
  };

  const runDiagnostics = async () => {
    if (!isTauriAvailable()) {
      return;
    }
    setChecking(true);
    try {
      const report = await api.doctor();
      setDoctor(report);
    } catch (error) {
      pushNotice(String(error), "error");
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-5 text-xs">
      <div
        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
        className="flex max-w-2xl flex-col gap-3 rounded-lg border p-4"
      >
        <div className="flex items-center justify-between">
          <div>
            <h2 className="m-0 text-sm font-semibold text-[var(--text-bright)]">
              Appearance & workspace
            </h2>
            <p className="mt-0.5 text-[var(--muted)]">
              Brightness surfaces, palettes, custom hex colors, fonts, and guide snapping.
            </p>
          </div>
          <button
            type="button"
            onClick={() => openModal("preferences")}
            style={{ background: "var(--studio)", color: "var(--on-accent)" }}
            className="flex items-center gap-1.5 rounded px-3 py-1.5 font-semibold"
          >
            <SlidersHorizontal className="h-3.5 w-3.5" />
            <span>Open preferences</span>
          </button>
        </div>

        <label className="mt-1 flex cursor-pointer items-center gap-2 border-t border-[var(--border)] pt-3">
          <input
            type="checkbox"
            data-testid="automatic-update-checks"
            checked={autoUpdates}
            onChange={(e) => void toggleAutoUpdates(e.target.checked)}
            className="accent-[var(--studio)]"
          />
          <span className="text-[var(--text)]">Check for signed updates automatically</span>
        </label>
      </div>

      <div
        style={{ background: "var(--surface)", borderColor: "var(--border)" }}
        className="flex max-w-2xl flex-col gap-3 rounded-lg border p-4"
      >
        <div className="flex items-center justify-between">
          <h2 className="m-0 text-sm font-semibold text-[var(--text-bright)]">
            Runtime diagnostics
          </h2>
          <button
            type="button"
            data-testid="native-diagnostics"
            disabled={checking}
            onClick={() => void runDiagnostics()}
            style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
            className="flex items-center gap-1.5 rounded border px-3 py-1.5 disabled:opacity-40"
          >
            <Wrench className="h-3.5 w-3.5" />
            <span>{checking ? "Checking..." : "Run diagnostics"}</span>
          </button>
        </div>

        {doctor && (
          <div className="diagnostics flex flex-col gap-1.5 rounded border border-[var(--border)] bg-[var(--chrome)] p-3">
            <div role="status" className="font-medium text-[var(--text-bright)]">
              {doctor.message}
            </div>
            {doctor.dependencies.map((dep) => (
              <div
                key={dep.component}
                role="status"
                className="flex items-center justify-between text-[11px]"
              >
                <span>{dep.component}</span>
                <span className={dep.state === "verified" ? "text-emerald-400" : "text-amber-400"}>
                  {dep.state} · {dep.message}
                </span>
              </div>
            ))}
          </div>
        )}

        <label className="flex cursor-pointer items-center gap-2 text-[var(--muted)]">
          <input
            type="checkbox"
            checked={repairConsent}
            onChange={(e) => setRepairConsent(e.target.checked)}
            className="accent-[var(--studio)]"
          />
          <span>Allow repairing bundled native runtime files</span>
        </label>
        <button
          type="button"
          data-testid="runtime-repair"
          disabled={!repairConsent || checking}
          onClick={() => {
            if (isTauriAvailable()) {
              api
                .repairRuntimes(true)
                .then((msg) => pushNotice(msg, "success"))
                .catch((error: unknown) => pushNotice(String(error), "error"));
            }
          }}
          style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
          className="w-fit rounded border px-3 py-1.5 disabled:opacity-40"
        >
          Repair runtimes
        </button>
      </div>
    </div>
  );
}
