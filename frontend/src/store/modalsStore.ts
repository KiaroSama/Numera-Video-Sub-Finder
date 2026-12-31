import { create } from "zustand";

export type ActiveModal =
  | "none"
  | "preferences"
  | "about"
  | "donate"
  | "shortcuts"
  | "toolsGuide"
  | "close";

export interface TooltipState {
  text: string;
  x: number;
  y: number;
}

interface ModalsState {
  activeModal: ActiveModal;
  notificationsOpen: boolean;
  popoverOpenCount: number;
  tooltip: TooltipState | null;
  openModal: (modal: ActiveModal) => void;
  closeModal: () => void;
  setNotificationsOpen: (open: boolean) => void;
  pushPopover: () => void;
  popPopover: () => void;
  showTooltip: (text: string, x: number, y: number) => void;
  hideTooltip: () => void;
}

export const useModalsStore = create<ModalsState>((set, get) => ({
  activeModal: "none",
  notificationsOpen: false,
  popoverOpenCount: 0,
  tooltip: null,

  openModal: (modal) =>
    set({
      activeModal: modal,
      notificationsOpen: false,
      tooltip: null,
    }),

  closeModal: () => set({ activeModal: "none", tooltip: null }),

  setNotificationsOpen: (open) => set({ notificationsOpen: open, tooltip: null }),

  pushPopover: () =>
    set((s) => ({
      popoverOpenCount: s.popoverOpenCount + 1,
      tooltip: null,
    })),

  popPopover: () =>
    set((s) => ({
      popoverOpenCount: Math.max(0, s.popoverOpenCount - 1),
    })),

  showTooltip: (text, x, y) => {
    // Suppress ALL hover tooltips immediately whenever any dropdown/popover/modal is open (#32).
    if (get().popoverOpenCount > 0 || get().activeModal !== "none") {
      return;
    }
    set({ tooltip: { text, x, y } });
  },

  hideTooltip: () => {
    if (get().tooltip !== null) {
      set({ tooltip: null });
    }
  },
}));
