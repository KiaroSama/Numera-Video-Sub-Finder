"use client";

import { api, isTauriAvailable } from "@/lib/ipc";
import type { DestinationGrant, SourceGrant } from "@/lib/types";
import { useStudioStore } from "@/store/studioStore";

interface E2eFixtureControlsProps {
  onAdmitSource: (source: SourceGrant, output: DestinationGrant, raw: boolean) => void;
}

/**
 * Only rendered when NEXT_PUBLIC_NVSF_E2E=1 during CI WebDriver verification.
 */
export function E2eFixtureControls({ onAdmitSource }: E2eFixtureControlsProps) {
  const busy = useStudioStore((s) => s.busy);
  const admitting = useStudioStore((s) => s.admitting);
  const previewBusy = useStudioStore((s) => s.previewBusy);
  const project = useStudioStore((s) => s.project);
  const destination = useStudioStore((s) => s.destination);
  const draftDirty = useStudioStore((s) => s.draftDirty);
  const pushNotice = useStudioStore((s) => s.pushNotice);
  const setDirty = useStudioStore((s) => s.setDirty);
  const setBusy = useStudioStore((s) => s.setBusy);

  const admitFixture = async (fixture: string, output: string, raw: boolean) => {
    const st = useStudioStore.getState();
    if (!isTauriAvailable() || st.busy || st.admitting) {
      return;
    }
    // Synchronously invalidate the previous frame so E2E readiness waits wait for the new source.
    st.setAdmitting(true);
    st.setPreviewBusy(true);
    st.setFrame(null, 0, 0);
    try {
      const grant = await api.e2eFixture(fixture, output);
      onAdmitSource(grant.source, grant.output, raw);
    } catch (error) {
      const cur = useStudioStore.getState();
      cur.setAdmitting(false);
      cur.setPreviewBusy(false);
      cur.setError(String(error));
    }
  };

  const saveEdits = async () => {
    if (!isTauriAvailable() || busy || previewBusy || !project || !destination || draftDirty) {
      return;
    }
    setBusy(true);
    try {
      await api.replaceProject(project, useStudioStore.getState().source?.token ?? null);
      const savedName = await api.e2eSaveEdits(destination.token);
      pushNotice(`Saved ${savedName}`, "success");
      setDirty(false);
      useStudioStore.getState().setRawSource(false);
    } catch (error) {
      useStudioStore.getState().setError(String(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="panel e2e-controls min-w-0 max-w-full overflow-hidden py-0.5">
      <h2>CI fixture admission (test artifact only)</h2>
      <button
        id="e2e-load"
        type="button"
        data-testid="e2e-load-fixture"
        disabled={busy || admitting}
        onClick={() => void admitFixture("en.mp4", "ui-en.srt", false)}
      >
        Admit English CI fixture
      </button>
      <button
        type="button"
        data-testid="e2e-load-contrast"
        disabled={busy || admitting}
        onClick={() => void admitFixture("source-a.mp4", "ui-source-a.srt", false)}
      >
        Admit contrast fixture
      </button>
      <button
        hidden
        type="button"
        data-testid="e2e-load-raw-contrast"
        disabled={busy || admitting}
        onClick={() => void admitFixture("source-a.mp4", "ui-source-a.srt", true)}
      >
        Admit raw contrast fixture
      </button>
      <button
        type="button"
        data-testid="e2e-load-queue-fixture"
        disabled={busy || admitting}
        onClick={() => void admitFixture("en.mp4", "ui-queue-b.srt", false)}
      >
        Admit queue source B
      </button>
      <button
        type="button"
        data-testid="e2e-save-edits"
        disabled={busy || admitting || previewBusy || !project || draftDirty}
        onClick={() => void saveEdits()}
      >
        Save edited SRT to CI fixture destination
      </button>
    </section>
  );
}
