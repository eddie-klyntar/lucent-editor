import { create } from "zustand";
import type { DialogState, Toast } from "../types";
import { uid } from "../utils/uid";

interface UiState {
  paletteOpen: boolean;
  settingsOpen: boolean;
  settingsSection: string;
  explorerVisible: boolean;
  workspace: string | null;
  dialog: DialogState | null;
  toasts: Toast[];
  nativeGlass: boolean;
  busy: string | null;

  setPalette(open: boolean): void;
  setSettings(open: boolean, section?: string): void;
  setExplorer(visible: boolean): void;
  setWorkspace(path: string | null): void;
  setDialog(d: DialogState | null): void;
  setNativeGlass(on: boolean): void;
  setBusy(label: string | null): void;
  toast(kind: Toast["kind"], message: string, action?: Toast["action"]): void;
  dismissToast(id: string): void;
  confirm(title: string, body: string, actions?: { id: string; label: string; kind?: "danger" | "primary" }[]): Promise<string | null>;
}

export const useUiStore = create<UiState>((set, get) => ({
  paletteOpen: false,
  settingsOpen: false,
  settingsSection: "appearance",
  explorerVisible: true,
  workspace: null,
  dialog: null,
  toasts: [],
  nativeGlass: false,
  busy: null,

  setPalette: (open) => set({ paletteOpen: open }),
  setSettings: (open, section) => set((s) => ({ settingsOpen: open, settingsSection: section ?? s.settingsSection })),
  setExplorer: (visible) => set({ explorerVisible: visible }),
  setWorkspace: (path) => set({ workspace: path }),
  setDialog: (d) => set({ dialog: d }),
  setNativeGlass: (on) => set({ nativeGlass: on }),
  setBusy: (label) => set({ busy: label }),

  toast: (kind, message, action) => {
    const id = uid("toast");
    set((s) => ({ toasts: [...s.toasts.slice(-4), { id, kind, message, action }] }));
    const ttl = kind === "error" ? 8000 : 4500;
    window.setTimeout(() => get().dismissToast(id), ttl);
  },
  dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

  confirm: (title, body, actions) =>
    new Promise<string | null>((resolve) => {
      const acts = actions ?? [
        { id: "cancel", label: "Cancel" },
        { id: "ok", label: "OK", kind: "primary" as const },
      ];
      set({
        dialog: {
          type: "confirm", title, body, actions: acts,
          resolve: (id) => { set({ dialog: null }); resolve(id); },
        },
      });
    }),
}));
