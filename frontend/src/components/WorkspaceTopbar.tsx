"use client";

import {
  Bell,
  FolderOpen,
  Keyboard,
  Maximize2,
  Minimize2,
  Moon,
  Redo2,
  Save,
  Sun,
  Undo2,
} from "lucide-react";
import { useModalsStore } from "@/store/modalsStore";
import { usePreferencesStore } from "@/store/preferencesStore";
import { useStudioStore } from "@/store/studioStore";

interface WorkspaceTopbarProps {
  onOpenVideo: () => void;
  onSaveProject: (saveAs: boolean) => void;
}

export function WorkspaceTopbar({ onOpenVideo, onSaveProject }: WorkspaceTopbarProps) {
  const route = useStudioStore((s) => s.route);
  const dirty = useStudioStore((s) => s.dirty);
  const undoCount = useStudioStore((s) => s.undoStack.length);
  const redoCount = useStudioStore((s) => s.redoStack.length);
  const undo = useStudioStore((s) => s.undo);
  const redo = useStudioStore((s) => s.redo);
  const focusMode = useStudioStore((s) => s.focusMode);
  const setFocusMode = useStudioStore((s) => s.setFocusMode);

  const theme = usePreferencesStore((s) => s.saved.theme);
  const toggleTheme = usePreferencesStore((s) => s.toggleTheme);
  const openModal = useModalsStore((s) => s.openModal);
  const notificationsOpen = useModalsStore((s) => s.notificationsOpen);
  const setNotificationsOpen = useModalsStore((s) => s.setNotificationsOpen);

  return (
    <div
      style={{ background: "var(--chrome)", borderColor: "var(--border)" }}
      className="topbar flex h-9 w-full min-w-0 max-w-full shrink-0 items-center justify-between gap-2 overflow-hidden border-b px-3"
    >
      <h1 className="m-0 shrink-0 whitespace-nowrap text-xs font-semibold text-[var(--text-bright)]">
        {route}
      </h1>
      <div className="flex shrink-0 items-center gap-0.5">
        <button
          id="header-open-video"
          type="button"
          aria-label="Open video"
          onClick={onOpenVideo}
          className="flex h-7 w-7 items-center justify-center rounded text-[var(--text)] hover:bg-[var(--surface-2)]"
        >
          <FolderOpen className="h-3.5 w-3.5" />
        </button>
        <button
          id="header-save"
          type="button"
          aria-label={dirty ? "Save unsaved changes" : "Save"}
          onClick={() => onSaveProject(false)}
          className="relative flex h-7 w-7 items-center justify-center rounded text-[var(--text)] hover:bg-[var(--surface-2)]"
        >
          <Save className="h-3.5 w-3.5" />
          {dirty && <span className="unsaved-dot absolute right-1 top-1" />}
        </button>
        <button
          id="header-save-as"
          type="button"
          aria-label="Save as"
          onClick={() => onSaveProject(true)}
          className="flex h-7 items-center rounded px-1.5 text-[10px] font-medium text-[var(--muted)] hover:bg-[var(--surface-2)] hover:text-[var(--text-bright)]"
        >
          Save As
        </button>
        <button
          id="header-undo"
          type="button"
          aria-label="Undo"
          disabled={undoCount === 0}
          onClick={undo}
          className="flex h-7 w-7 items-center justify-center rounded text-[var(--text)] hover:bg-[var(--surface-2)] disabled:opacity-35"
        >
          <Undo2 className="h-3.5 w-3.5" />
        </button>
        <button
          id="header-redo"
          type="button"
          aria-label="Redo"
          disabled={redoCount === 0}
          onClick={redo}
          className="flex h-7 w-7 items-center justify-center rounded text-[var(--text)] hover:bg-[var(--surface-2)] disabled:opacity-35"
        >
          <Redo2 className="h-3.5 w-3.5" />
        </button>
        <button
          id="header-shortcuts"
          type="button"
          aria-label="Keyboard shortcuts"
          onClick={() => openModal("shortcuts")}
          className="flex h-7 w-7 items-center justify-center rounded text-[var(--text)] hover:bg-[var(--surface-2)]"
        >
          <Keyboard className="h-3.5 w-3.5" />
        </button>
        <button
          id="focus-mode-toggle"
          type="button"
          aria-label={focusMode ? "Exit focus mode" : "Focus mode"}
          onClick={() => setFocusMode(!focusMode)}
          className="flex h-7 w-7 items-center justify-center rounded text-[var(--text)] hover:bg-[var(--surface-2)]"
        >
          {focusMode ? (
            <Minimize2 className="h-3.5 w-3.5" />
          ) : (
            <Maximize2 className="h-3.5 w-3.5" />
          )}
        </button>
        <button
          id="header-notifications"
          type="button"
          aria-label="Notifications"
          aria-expanded={notificationsOpen}
          onClick={() => setNotificationsOpen(!notificationsOpen)}
          className="flex h-7 w-7 items-center justify-center rounded text-[var(--text)] hover:bg-[var(--surface-2)]"
        >
          <Bell className="h-3.5 w-3.5" />
        </button>
        <button
          id="header-theme"
          type="button"
          role="switch"
          aria-checked={theme === "light"}
          aria-label={theme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
          aria-pressed={theme === "light"}
          onClick={() => void toggleTheme()}
          style={{
            background: "var(--surface-2)",
            borderColor: "var(--strong-border)",
            color: "var(--text-bright)",
          }}
          className="flex h-7 w-7 items-center justify-center rounded border hover:border-[var(--studio)]"
        >
          {theme === "dark" ? <Sun className="h-3.5 w-3.5" /> : <Moon className="h-3.5 w-3.5" />}
        </button>
      </div>
    </div>
  );
}
