"use client";

import { Check, Copy, ExternalLink, X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { APP_VERSION, DONATE_WALLETS, KEYBOARD_SHORTCUTS, REPOSITORY_URL } from "@/lib/constants";
import { api, isTauriAvailable } from "@/lib/ipc";
import { useModalsStore } from "@/store/modalsStore";
import { useStudioStore } from "@/store/studioStore";

function NativeDialog({
  id,
  open,
  title,
  onClose,
  restoreFocusId,
  footer,
  children,
}: {
  id: string;
  open: boolean;
  title: string;
  onClose: () => void;
  restoreFocusId?: string;
  footer?: React.ReactNode;
  children: React.ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) {
      return;
    }
    if (open) {
      if (!dialog.open) {
        if (typeof dialog.showModal === "function") {
          dialog.showModal();
        } else {
          dialog.setAttribute("open", "");
        }
      }
      requestAnimationFrame(() => {
        const focusTarget = dialog.querySelector<HTMLElement>("button, a, [tabindex]");
        focusTarget?.focus();
      });
    } else if (dialog.open) {
      if (typeof dialog.close === "function") {
        dialog.close();
      } else {
        dialog.removeAttribute("open");
      }
    }
  }, [open]);

  const handleCloseRef = useRef<() => void>(() => {});

  const handleClose = useCallback(() => {
    const dialog = ref.current;
    if (dialog?.open) {
      if (typeof dialog.close === "function") {
        dialog.close();
      } else {
        dialog.removeAttribute("open");
      }
    }
    onClose();
    if (restoreFocusId) {
      requestAnimationFrame(() => {
        document.getElementById(restoreFocusId)?.focus();
      });
    }
  }, [onClose, restoreFocusId]);

  useEffect(() => {
    handleCloseRef.current = handleClose;
  }, [handleClose]);

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) {
      return;
    }
    const onNativeCancel = (e: Event) => {
      e.preventDefault();
      handleCloseRef.current();
    };
    dialog.addEventListener("cancel", onNativeCancel);
    return () => dialog.removeEventListener("cancel", onNativeCancel);
  }, []);

  return (
    <dialog
      id={id}
      ref={ref}
      role="dialog"
      aria-modal="true"
      aria-labelledby={`${id}-title`}
      className="w-[min(680px,94vw)]"
    >
      <div className="flex max-h-[85vh] flex-col">
        <div
          style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
          className="flex items-center justify-between border-b px-5 py-3"
        >
          <h2 id={`${id}-title`} className="text-sm font-semibold text-[var(--text-bright)]">
            {title}
          </h2>
          <button
            type="button"
            aria-label="Close dialog"
            onClick={handleClose}
            className="rounded p-1 text-[var(--muted)] hover:bg-[var(--surface-2)] hover:text-[var(--text-bright)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        <div className="overflow-y-auto p-5 text-xs">{children}</div>
        {footer && (
          <div
            style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
            className="dialog-actions flex justify-end gap-2 border-t px-5 py-3"
          >
            {footer}
          </div>
        )}
      </div>
    </dialog>
  );
}

export function DonateAboutModals() {
  const activeModal = useModalsStore((s) => s.activeModal);
  const closeModal = useModalsStore((s) => s.closeModal);
  const notificationsOpen = useModalsStore((s) => s.notificationsOpen);
  const setNotificationsOpen = useModalsStore((s) => s.setNotificationsOpen);

  const wgpu = useStudioStore((s) => s.wgpu);
  const webglRenderer = useStudioStore((s) => s.webglRenderer);
  const notices = useStudioStore((s) => s.notices);
  const project = useStudioStore((s) => s.project);
  const source = useStudioStore((s) => s.source);

  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const notifRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!notificationsOpen) {
      return;
    }
    requestAnimationFrame(() => {
      notifRef.current?.querySelector<HTMLElement>("button")?.focus();
    });
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setNotificationsOpen(false);
        requestAnimationFrame(() => {
          document.getElementById("header-notifications")?.focus();
        });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [notificationsOpen, setNotificationsOpen]);

  const copyText = async (key: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedKey(key);
      setTimeout(() => setCopiedKey((k) => (k === key ? null : k)), 1600);
    } catch {
      setCopiedKey(null);
    }
  };

  return (
    <>
      <div
        id="notifications-panel"
        ref={notifRef}
        hidden={!notificationsOpen}
        style={{ background: "var(--surface)", borderColor: "var(--strong-border)" }}
        className="fixed right-3 top-12 z-[75] max-h-80 w-80 overflow-y-auto rounded-lg border p-3 text-xs shadow-2xl"
      >
        <div className="mb-2 flex items-center justify-between">
          <span className="font-semibold text-[var(--text-bright)]">Notifications</span>
          <button
            type="button"
            aria-label="Close notifications"
            onClick={() => {
              setNotificationsOpen(false);
              document.getElementById("header-notifications")?.focus();
            }}
            className="text-[var(--muted)] hover:text-[var(--text-bright)]"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
        {notices.length === 0 ? (
          <p className="text-[var(--muted)]">No notifications yet.</p>
        ) : (
          <div className="flex flex-col gap-1.5">
            {notices.map((n) => (
              <div
                key={n.id}
                style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
                className="rounded border p-2"
              >
                <div className="text-[var(--text-bright)]">{n.text}</div>
                <div className="num-tabular mt-0.5 text-[10px] text-[var(--muted)]">{n.ts}</div>
              </div>
            ))}
          </div>
        )}
      </div>

      <NativeDialog
        id="donate-dialog"
        open={activeModal === "donate"}
        title="Support & Donate"
        onClose={closeModal}
        restoreFocusId="menu-trigger-help"
        footer={
          <button
            type="button"
            onClick={() => {
              closeModal();
              requestAnimationFrame(() => document.getElementById("menu-trigger-help")?.focus());
            }}
            style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
            className="rounded border px-3 py-1.5 text-xs"
          >
            Close
          </button>
        }
      >
        <p className="leading-relaxed text-[var(--muted)]">
          Thank you for using Numera Video Sub Finder. Optional donations help cover ongoing
          development and signed releases.
        </p>
        <div
          style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
          className="mt-3 flex items-center justify-between gap-2 rounded-md border px-3 py-2"
        >
          <a
            id="donate-repo-link"
            href={REPOSITORY_URL}
            onClick={(e) => {
              e.preventDefault();
              if (isTauriAvailable()) {
                api.openRepository().catch(() => {});
              }
            }}
            className="flex min-w-0 items-center gap-1.5 truncate font-medium text-[var(--studio-text)] hover:underline"
          >
            <span className="truncate">{REPOSITORY_URL}</span>
            <ExternalLink className="h-3 w-3 shrink-0" />
          </a>
          <button
            type="button"
            onClick={() => void copyText("repo", REPOSITORY_URL)}
            className="flex shrink-0 items-center gap-1 rounded border border-[var(--strong-border)] px-2 py-1 text-[11px]"
          >
            {copiedKey === "repo" ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
            <span>{copiedKey === "repo" ? "Copied" : "Copy"}</span>
          </button>
        </div>
        <p className="mt-3 font-semibold text-[var(--text-bright)]">
          Match the network before sending a donation.
        </p>
        <table className="donate-table mt-2">
          <thead>
            <tr>
              <th>Currency</th>
              <th>Network</th>
              <th>Address</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {DONATE_WALLETS.map((w) => (
              <tr key={w.network}>
                <td className="font-medium text-[var(--text-bright)]">{w.currency}</td>
                <td className="text-[var(--muted)]">{w.network}</td>
                <td>
                  <code>{w.address}</code>
                </td>
                <td>
                  <button
                    type="button"
                    onClick={() => void copyText(w.network, w.address)}
                    style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
                    className="flex shrink-0 items-center gap-1 rounded border px-2 py-1 text-[11px]"
                  >
                    {copiedKey === w.network ? (
                      <Check className="h-3 w-3 text-emerald-400" />
                    ) : (
                      <Copy className="h-3 w-3" />
                    )}
                    <span>{copiedKey === w.network ? "Copied" : "Copy"}</span>
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </NativeDialog>

      <NativeDialog
        id="about-modal"
        open={activeModal === "about"}
        title="About Numera Video Sub Finder"
        onClose={closeModal}
        restoreFocusId="menu-trigger-help"
        footer={
          <button
            type="button"
            onClick={() => {
              closeModal();
              requestAnimationFrame(() => document.getElementById("menu-trigger-help")?.focus());
            }}
            style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
            className="rounded border px-3 py-1.5 text-xs"
          >
            Close
          </button>
        }
      >
        <div className="flex flex-col gap-3">
          <div className="flex items-center gap-3">
            <img src="logo.svg" alt="Numera Video Sub Finder" width={48} height={48} />
            <div>
              <div className="text-sm font-semibold text-[var(--text-bright)]">
                Numera Video Sub Finder
              </div>
              <p className="text-[var(--muted)]">Version {APP_VERSION}</p>
            </div>
          </div>
          <div
            style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
            className="rounded-md border p-3 leading-relaxed"
          >
            <div>
              <span className="text-[var(--muted)]">Graphics: </span>
              <span className="font-medium text-[var(--text-bright)]">
                {wgpu.active
                  ? `wgpu ${wgpu.backend} · ${wgpu.adapter}`
                  : webglRenderer || "WebView hardware fallback"}
              </span>
            </div>
            <div className="mt-1">
              <span className="text-[var(--muted)]">Frontend: </span>
              <span className="text-[var(--text-bright)]">Next.js + TypeScript + Tauri v2</span>
            </div>
            <div className="mt-1">
              <span className="text-[var(--muted)]">License: </span>
              <span className="text-[var(--text-bright)]">GPL-3.0-or-later</span>
            </div>
          </div>
          <a
            href={REPOSITORY_URL}
            onClick={(e) => {
              e.preventDefault();
              if (isTauriAvailable()) {
                api.openRepository().catch(() => {});
              }
            }}
            className="text-[var(--studio-text)] hover:underline"
          >
            {REPOSITORY_URL}
          </a>
        </div>
      </NativeDialog>

      <NativeDialog
        id="shortcuts-modal"
        open={activeModal === "shortcuts"}
        title="Keyboard shortcuts"
        onClose={closeModal}
        footer={
          <button
            type="button"
            onClick={closeModal}
            style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
            className="rounded border px-3 py-1.5 text-xs"
          >
            Close
          </button>
        }
      >
        <div className="flex flex-col gap-1.5">
          {KEYBOARD_SHORTCUTS.map((s) => (
            <div
              key={s.keys}
              className="flex items-center justify-between border-b border-[var(--border)] py-1.5 last:border-b-0"
            >
              <span className="text-[var(--text)]">{s.desc}</span>
              <kbd
                style={{ background: "var(--chrome)", borderColor: "var(--strong-border)" }}
                className="num-tabular rounded border px-2 py-0.5 text-[11px] font-medium"
              >
                {s.keys}
              </kbd>
            </div>
          ))}
        </div>
      </NativeDialog>

      <NativeDialog
        id="tools-guide-modal"
        open={activeModal === "toolsGuide"}
        title="Tools guide"
        onClose={closeModal}
        footer={
          <button
            type="button"
            onClick={closeModal}
            style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
            className="rounded border px-3 py-1.5 text-xs"
          >
            Close
          </button>
        }
      >
        <ul className="flex flex-col gap-2 text-[var(--text)]">
          <li>
            <strong>Selection Tool (V):</strong> Move or resize active subtitle regions and drag
            magnetic guides from the top or left rulers.
          </li>
          <li>
            <strong>Region Tool (R):</strong> Draw new timed subtitle regions on the preview frame.
          </li>
          <li>
            <strong>Hand / Rotate View Tool (H / Shift+R):</strong> Hold or right-click to switch
            between panning and rotating vertical subtitles. Double-click Hand Tool to fit.
          </li>
          <li>
            <strong>Zoom Tool (Z):</strong> Click to zoom in, hold Alt to zoom out. Double-click the
            zoom readout to type any percentage directly.
          </li>
          <li>
            <strong>Razor Tool (C):</strong> Split OCR segments at the click point or playhead.
          </li>
        </ul>
      </NativeDialog>

      <NativeDialog
        id="close-modal"
        open={activeModal === "close"}
        title="Unsaved changes"
        onClose={() => {
          if (isTauriAvailable()) {
            api.confirmClose("cancel", null, null).catch(() => {});
          }
          closeModal();
        }}
        footer={
          <>
            <button
              id="close-cancel"
              type="button"
              onClick={() => {
                if (isTauriAvailable()) {
                  api.confirmClose("cancel", null, null).catch(() => {});
                }
                closeModal();
              }}
              style={{ borderColor: "var(--strong-border)" }}
              className="rounded border px-3 py-1.5 text-xs"
            >
              Cancel
            </button>
            <button
              id="close-discard"
              type="button"
              onClick={() => {
                if (isTauriAvailable()) {
                  api.confirmClose("discard", project, source?.token ?? null).catch(() => {});
                }
                closeModal();
              }}
              style={{ background: "var(--surface-2)", borderColor: "var(--strong-border)" }}
              className="rounded border px-3 py-1.5 text-xs"
            >
              Discard and close
            </button>
            <button
              type="button"
              onClick={() => {
                if (isTauriAvailable()) {
                  api.confirmClose("save", project, source?.token ?? null).catch(() => {});
                }
                closeModal();
              }}
              style={{ background: "var(--studio)", color: "var(--on-accent)" }}
              className="rounded px-3 py-1.5 text-xs font-semibold"
            >
              Save and close
            </button>
          </>
        }
      >
        <p className="text-[var(--text)]">
          Save your region and subtitle edits before closing Numera Video Sub Finder?
        </p>
      </NativeDialog>
    </>
  );
}
