"use client";

import { useEffect, useRef, useState } from "react";
import { useModalsStore } from "@/store/modalsStore";
import { useStudioStore } from "@/store/studioStore";

type MenuId = "file" | "edit" | "view" | "tools" | "help";

const MENU_ORDER: ReadonlyArray<{ id: MenuId; text: string }> = [
  { id: "file", text: "File" },
  { id: "edit", text: "Edit" },
  { id: "view", text: "View" },
  { id: "tools", text: "Tools" },
  { id: "help", text: "Help" },
];

interface MenuItem {
  id?: string;
  label: string;
  shortcut?: string;
  action: () => void;
  disabled?: boolean;
  dividerBefore?: boolean;
}

interface MenuBarProps {
  onOpenVideo: () => void;
  onSaveProject: (saveAs: boolean) => void;
  onOpenProject: () => void;
  onSuggestRegions: () => void;
}

export function MenuBar({
  onOpenVideo,
  onSaveProject,
  onOpenProject,
  onSuggestRegions,
}: MenuBarProps) {
  const [openMenu, setOpenMenu] = useState<MenuId | null>(null);
  const [activeIndex, setActiveIndex] = useState(0);
  const [menuLeft, setMenuLeft] = useState(0);
  const barRef = useRef<HTMLDivElement>(null);
  const menuPanelRef = useRef<HTMLDivElement>(null);
  const pendingFocusFirstRef = useRef(false);

  const pushPopover = useModalsStore((s) => s.pushPopover);
  const popPopover = useModalsStore((s) => s.popPopover);
  const openModal = useModalsStore((s) => s.openModal);

  const undo = useStudioStore((s) => s.undo);
  const redo = useStudioStore((s) => s.redo);
  const undoCount = useStudioStore((s) => s.undoStack.length);
  const redoCount = useStudioStore((s) => s.redoStack.length);
  const rulersVisible = useStudioStore((s) => s.rulersVisible);
  const setRulersVisible = useStudioStore((s) => s.setRulersVisible);
  const setGuides = useStudioStore((s) => s.setGuides);
  const resetView = useStudioStore((s) => s.resetView);
  const setRoute = useStudioStore((s) => s.setRoute);
  const setTool = useStudioStore((s) => s.setTool);
  const config = useStudioStore((s) => s.config);
  const setExclusions = useStudioStore((s) => s.setExclusions);
  const setSelected = useStudioStore((s) => s.setSelected);
  const pushNotice = useStudioStore((s) => s.pushNotice);

  useEffect(() => {
    if (!openMenu) {
      return;
    }
    pushPopover();
    if (pendingFocusFirstRef.current) {
      pendingFocusFirstRef.current = false;
      requestAnimationFrame(() => {
        menuPanelRef.current?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
      });
    }
    const onDown = (e: MouseEvent) => {
      if (barRef.current && !barRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        const triggerId = `menu-trigger-${openMenu}`;
        setOpenMenu(null);
        requestAnimationFrame(() => document.getElementById(triggerId)?.focus());
      }
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      popPopover();
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [openMenu, pushPopover, popPopover]);

  const itemsFor = (menu: MenuId): Array<MenuItem> => {
    if (menu === "file") {
      return [
        { label: "Open video...", shortcut: "Ctrl+O", action: onOpenVideo },
        { label: "Open project...", action: onOpenProject },
        {
          label: "Save project",
          shortcut: "Ctrl+S",
          action: () => onSaveProject(false),
          dividerBefore: true,
        },
        {
          label: "Save project as...",
          shortcut: "Ctrl+Shift+S",
          action: () => onSaveProject(true),
        },
        { label: "Extraction queue", action: () => setRoute("Queue"), dividerBefore: true },
        { label: "Project history", action: () => setRoute("History") },
      ];
    }
    if (menu === "edit") {
      return [
        { label: "Undo", shortcut: "Ctrl+Z", disabled: undoCount === 0, action: undo },
        { label: "Redo", shortcut: "Ctrl+Y", disabled: redoCount === 0, action: redo },
        {
          id: "menu-item-edit-3",
          label: "Add exclusion zone",
          action: () => {
            const next = [...config.exclusions, { x: 0.72, y: 0.04, width: 0.22, height: 0.1 }];
            setExclusions(next, true);
            setSelected({ kind: "exclusion", index: next.length - 1 });
          },
          dividerBefore: true,
        },
        {
          id: "menu-edit-preferences",
          label: "Preferences...",
          shortcut: "Ctrl+,",
          action: () => openModal("preferences"),
        },
      ];
    }
    if (menu === "view") {
      return [
        {
          id: "menu-view-rulers",
          label: rulersVisible ? "Hide rulers" : "Show rulers",
          shortcut: "Ctrl+R",
          action: () => setRulersVisible(!rulersVisible),
        },
        {
          id: "menu-view-clear-guides",
          label: "Clear guides",
          action: () => {
            setGuides([]);
            pushNotice("Guides cleared.", "info");
          },
        },
        { label: "Reset view (Fit)", shortcut: "0", action: resetView, dividerBefore: true },
      ];
    }
    if (menu === "tools") {
      return [
        { label: "Selection Tool", shortcut: "V", action: () => setTool("select") },
        { label: "Region Tool", shortcut: "R", action: () => setTool("region") },
        { label: "Hand Tool", shortcut: "H", action: () => setTool("hand") },
        { label: "Rotate View Tool", shortcut: "Shift+R", action: () => setTool("rotate") },
        { label: "Zoom Tool", shortcut: "Z", action: () => setTool("zoom") },
        { label: "Razor Tool", shortcut: "C", action: () => setTool("razor") },
        {
          label: "Suggest subtitle regions",
          action: onSuggestRegions,
          dividerBefore: true,
        },
      ];
    }
    return [
      { label: "Tools guide", action: () => openModal("toolsGuide") },
      { label: "Keyboard shortcuts", shortcut: "F1", action: () => openModal("shortcuts") },
      {
        id: "menu-help-donate",
        label: "Support & Donate",
        action: () => openModal("donate"),
        dividerBefore: true,
      },
      {
        id: "menu-help-about",
        label: "About Numera Video Sub Finder",
        action: () => openModal("about"),
      },
    ];
  };

  const openAt = (menu: MenuId, el: HTMLElement, idx: number) => {
    if (openMenu === menu) {
      setOpenMenu(null);
      return;
    }
    setActiveIndex(idx);
    const barRect = barRef.current?.getBoundingClientRect();
    const btnRect = el.getBoundingClientRect();
    setMenuLeft(Math.max(0, btnRect.left - (barRect?.left ?? 0) + 4));
    setOpenMenu(menu);
  };

  const onBarKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "ArrowRight") {
      e.preventDefault();
      const next = (activeIndex + 1) % MENU_ORDER.length;
      setActiveIndex(next);
      const id = MENU_ORDER[next]?.id;
      if (id) {
        const btn = document.getElementById(`menu-trigger-${id}`);
        if (openMenu && btn) {
          const barRect = barRef.current?.getBoundingClientRect();
          const btnRect = btn.getBoundingClientRect();
          setMenuLeft(Math.max(0, btnRect.left - (barRect?.left ?? 0) + 4));
          pendingFocusFirstRef.current = false;
          setOpenMenu(id);
        }
        btn?.focus();
      }
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      const next = (activeIndex - 1 + MENU_ORDER.length) % MENU_ORDER.length;
      setActiveIndex(next);
      const id = MENU_ORDER[next]?.id;
      if (id) {
        const btn = document.getElementById(`menu-trigger-${id}`);
        if (openMenu && btn) {
          const barRect = barRef.current?.getBoundingClientRect();
          const btnRect = btn.getBoundingClientRect();
          setMenuLeft(Math.max(0, btnRect.left - (barRect?.left ?? 0) + 4));
          pendingFocusFirstRef.current = false;
          setOpenMenu(id);
        }
        btn?.focus();
      }
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (openMenu && menuPanelRef.current) {
        e.preventDefault();
        const items = [
          ...menuPanelRef.current.querySelectorAll<HTMLButtonElement>("button:not(:disabled)"),
        ];
        if (items.length === 0) {
          return;
        }
        const curIdx = items.indexOf(document.activeElement as HTMLButtonElement);
        const nextIdx =
          e.key === "ArrowUp"
            ? curIdx <= 0
              ? items.length - 1
              : curIdx - 1
            : curIdx < 0 || curIdx >= items.length - 1
              ? 0
              : curIdx + 1;
        items[nextIdx]?.focus();
      }
    }
  };

  return (
    <div
      id="app-menubar"
      role="menubar"
      aria-label="Application menu"
      ref={barRef}
      onKeyDown={onBarKeyDown}
      className="relative flex items-center gap-0.5"
    >
      {MENU_ORDER.map(({ id, text }, idx) => {
        const active = openMenu === id;
        return (
          <button
            key={id}
            id={`menu-trigger-${id}`}
            type="button"
            role="menuitem"
            tabIndex={activeIndex === idx ? 0 : -1}
            aria-haspopup="menu"
            aria-expanded={active}
            onClick={(e) => {
              pendingFocusFirstRef.current = false;
              openAt(id, e.currentTarget, idx);
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                pendingFocusFirstRef.current = true;
                openAt(id, e.currentTarget, idx);
              }
            }}
            onMouseEnter={(e) => {
              if (openMenu && openMenu !== id) {
                openAt(id, e.currentTarget, idx);
              }
            }}
            style={{
              background: active ? "var(--surface-2)" : "transparent",
              color: active ? "var(--text-bright)" : "var(--text)",
            }}
            className="rounded px-2 py-1 text-xs font-medium transition-colors hover:bg-[var(--surface-2)]"
          >
            {text}
          </button>
        );
      })}

      {openMenu && (
        <div
          ref={menuPanelRef}
          role="menu"
          aria-labelledby={`menu-trigger-${openMenu}`}
          style={{
            left: `${menuLeft}px`,
            background: "var(--surface)",
            borderColor: "var(--strong-border)",
          }}
          className="absolute top-full z-[70] mt-1 min-w-[220px] overflow-hidden rounded-md border py-1 shadow-2xl"
        >
          {itemsFor(openMenu).map((item) => (
            <div key={item.label}>
              {item.dividerBefore && <div className="my-1 h-px bg-[var(--border)]" />}
              <button
                id={item.id}
                type="button"
                role="menuitem"
                disabled={item.disabled}
                onClick={() => {
                  setOpenMenu(null);
                  item.action();
                }}
                style={{ color: "var(--text)" }}
                className="flex w-full items-center justify-between gap-4 px-3 py-1.5 text-left text-xs transition-colors hover:bg-[var(--studio-soft)] hover:text-[var(--text-bright)] disabled:opacity-40"
              >
                <span>{item.label}</span>
                {item.shortcut && (
                  <span className="text-[10px] text-[var(--muted)]">{item.shortcut}</span>
                )}
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
