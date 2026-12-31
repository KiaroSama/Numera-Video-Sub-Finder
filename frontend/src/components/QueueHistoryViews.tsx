"use client";

import { FolderOpen, Play, Trash2 } from "lucide-react";
import { api, isTauriAvailable } from "@/lib/ipc";
import type { DestinationGrant, SourceGrant } from "@/lib/types";
import { useStudioStore } from "@/store/studioStore";

interface QueueViewProps {
  onStarted: (source: SourceGrant, output: DestinationGrant) => void;
}

export function QueueView({ onStarted }: QueueViewProps) {
  const queue = useStudioStore((s) => s.queue);
  const setQueue = useStudioStore((s) => s.setQueue);
  const pushNotice = useStudioStore((s) => s.pushNotice);

  const start = async (id: string) => {
    if (!isTauriAvailable()) {
      return;
    }
    try {
      const started = await api.queueStart(id);
      onStarted(started.source, started.output);
      pushNotice("Queue job started.", "info");
      setQueue(await api.queueList());
    } catch (error) {
      pushNotice(String(error), "error");
    }
  };

  const remove = async (id: string) => {
    if (!isTauriAvailable()) {
      return;
    }
    setQueue(await api.queueRemove(id).catch(() => queue));
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-5">
      <div className="flex items-center justify-between">
        <span className="text-xs text-[var(--muted)]">
          Durable extraction queue persisted locally.
        </span>
        <button
          type="button"
          onClick={async () => {
            if (!isTauriAvailable()) {
              return;
            }
            const next = await api.pickCheckpoint().catch(() => null);
            if (next) {
              setQueue(next);
            }
          }}
          style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
          className="flex items-center gap-1.5 rounded border px-3 py-1.5 text-xs hover:brightness-110"
        >
          <FolderOpen className="h-3.5 w-3.5" />
          <span>Resume checkpoint</span>
        </button>
      </div>
      {queue.length === 0 ? (
        <div
          style={{ background: "var(--surface)", borderColor: "var(--border)" }}
          className="rounded-lg border p-8 text-center text-xs text-[var(--muted)]"
        >
          No queued jobs yet. Add a video from the Extract workspace.
        </div>
      ) : (
        <div className="flex flex-col gap-2">
          {queue.map((item) => (
            <div
              key={item.id}
              data-queue-id={item.id}
              style={{ background: "var(--surface)", borderColor: "var(--border)" }}
              className="queue-row flex items-center justify-between gap-3 rounded-lg border px-4 py-3 text-xs"
            >
              <div className="min-w-0 flex-1">
                <div className="truncate font-semibold text-[var(--text-bright)]">
                  <strong>{item.name}</strong>
                </div>
                <div className="mt-0.5 text-[11px] text-[var(--muted)]">
                  {item.output_name} · {item.language} · {item.state}
                </div>
              </div>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  data-testid="queue-start"
                  disabled={item.state === "running" || item.needs_regrant}
                  onClick={() => void start(item.id)}
                  style={{ background: "var(--studio)", color: "var(--on-accent)" }}
                  className="flex items-center gap-1 rounded px-2.5 py-1 text-[11px] font-medium disabled:opacity-40"
                >
                  <Play className="h-3 w-3 fill-current" />
                  <span>Start</span>
                </button>
                <button
                  type="button"
                  aria-label="Remove queue item"
                  onClick={() => void remove(item.id)}
                  className="rounded p-1.5 text-[var(--muted)] hover:bg-[var(--surface-2)] hover:text-red-400"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function HistoryView() {
  const history = useStudioStore((s) => s.history);
  const setProject = useStudioStore((s) => s.setProject);
  const setRoute = useStudioStore((s) => s.setRoute);
  const pushNotice = useStudioStore((s) => s.pushNotice);

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-5">
      {history.length === 0 ? (
        <div
          style={{ background: "var(--surface)", borderColor: "var(--border)" }}
          className="rounded-lg border p-8 text-center text-xs text-[var(--muted)]"
        >
          No recent projects yet.
        </div>
      ) : (
        <div className="flex flex-col gap-2">
          {history.map((item) => (
            <button
              key={item.token}
              type="button"
              onClick={async () => {
                if (!isTauriAvailable()) {
                  return;
                }
                try {
                  const proj = await api.openHistory(item.token);
                  setProject(proj);
                  setRoute("Review");
                } catch (error) {
                  pushNotice(String(error), "error");
                }
              }}
              style={{ background: "var(--surface)", borderColor: "var(--border)" }}
              className="flex items-center justify-between rounded-lg border px-4 py-3 text-left text-xs hover:border-[var(--studio)]"
            >
              <div>
                <div className="font-semibold text-[var(--text-bright)]">{item.name}</div>
                <div className="mt-0.5 text-[11px] text-[var(--muted)]">
                  {item.cues} cues · {item.updated_at}
                </div>
              </div>
              <span className="text-[11px] text-[var(--studio-text)]">Open</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
