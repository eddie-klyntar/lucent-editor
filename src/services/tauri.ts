import type { Eol } from "../types";

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function core() { return import("@tauri-apps/api/core"); }
async function win() { return import("@tauri-apps/api/window"); }
async function dlg() { return import("@tauri-apps/plugin-dialog"); }
async function clip() { return import("@tauri-apps/plugin-clipboard-manager"); }

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke: inv } = await core();
  return inv<T>(cmd, args);
}

export async function readRangeRaw(path: string, offset: number, len: number): Promise<Uint8Array> {
  const buf = await invoke<ArrayBuffer>("read_range", { path, offset, len });
  return new Uint8Array(buf);
}

export const windowControls = {
  async minimize() { if (isTauri()) (await win()).getCurrentWindow().minimize(); },
  async toggleMaximize() { if (isTauri()) (await win()).getCurrentWindow().toggleMaximize(); },
  async close() { if (isTauri()) (await win()).getCurrentWindow().close(); },
  async destroy() { if (isTauri()) (await win()).getCurrentWindow().destroy(); },
  async onCloseRequested(handler: () => Promise<boolean>): Promise<() => void> {
    if (!isTauri()) return () => {};
    const w = (await win()).getCurrentWindow();
    const un = await w.onCloseRequested(async (event) => {
      const mayClose = await handler();
      if (!mayClose) event.preventDefault();
    });
    return un;
  },
  async onDragDrop(handler: (paths: string[]) => void): Promise<() => void> {
    if (!isTauri()) return () => {};
    const w = (await win()).getCurrentWindow();
    const un = await w.onDragDropEvent((event) => {
      if (event.payload.type === "drop") handler(event.payload.paths);
    });
    return un;
  },
};

export async function openFilesDialog(): Promise<string[]> {
  if (!isTauri()) return [];
  const { open } = await dlg();
  const res = await open({ multiple: true, directory: false, title: "Open files" });
  if (!res) return [];
  return Array.isArray(res) ? res : [res];
}

export async function openFolderDialog(): Promise<string | null> {
  if (!isTauri()) return null;
  const { open } = await dlg();
  const res = await open({ directory: true, multiple: false, title: "Open folder" });
  return typeof res === "string" ? res : null;
}

export async function saveDialog(defaultName: string, ext: string | null): Promise<string | null> {
  if (!isTauri()) return null;
  const { save } = await dlg();
  const filters = ext ? [{ name: `${ext.toUpperCase()} file`, extensions: [ext] }, { name: "All files", extensions: ["*"] }] : undefined;
  return save({ defaultPath: defaultName, title: "Save As", filters });
}

export async function copyText(text: string): Promise<void> {
  if (isTauri()) {
    const { writeText } = await clip();
    await writeText(text);
  } else if (navigator.clipboard) {
    await navigator.clipboard.writeText(text);
  }
}

export async function setGlass(mode: "acrylic" | "none", tint: [number, number, number, number] | null): Promise<boolean> {
  if (!isTauri()) return false;
  try {
    return await invoke<boolean>("set_glass", { mode, tint });
  } catch {
    return false;
  }
}

export type { Eol };
