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

const OPEN_FILE_EXTENSIONS = [
  "txt", "text", "log", "md", "markdown", "mdx", "json", "jsonc", "jsonl", "yaml", "yml",
  "toml", "ini", "cfg", "conf", "env", "html", "htm", "xml", "css", "scss", "sass",
  "js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx", "py", "pyi", "rs", "go",
  "java", "c", "h", "cpp", "cc", "cxx", "hpp", "cs", "sql", "sh", "bash", "zsh",
  "ps1", "psm1", "psd1", "php", "rb", "kt", "kts", "swift", "lua", "diff", "patch",
  "coffee", "dart", "hs", "lhs", "jl", "pl", "pm", "scala", "proto", "groovy", "gradle",
  "clj", "cljc", "edn", "pas", "cbl", "cob", "f", "f90", "f95", "for", "cmake",
];

export async function openFilesDialog(defaultPath?: string): Promise<string[]> {
  if (!isTauri()) return [];
  const { open } = await dlg();
  const res = await open({
    multiple: true,
    directory: false,
    title: "Open files",
    defaultPath,
    filters: [
      { name: "Text, Markdown & source files", extensions: OPEN_FILE_EXTENSIONS },
      { name: "All files", extensions: ["*"] },
    ],
  });
  if (!res) return [];
  return Array.isArray(res) ? res : [res];
}

export async function openFolderDialog(): Promise<string | null> {
  if (!isTauri()) return null;
  const { open } = await dlg();
  const res = await open({ directory: true, multiple: false, title: "Open folder" });
  return typeof res === "string" ? res : null;
}

export async function saveDialog(defaultPath: string, ext: string | null): Promise<string | null> {
  if (!isTauri()) return null;
  const { save } = await dlg();
  const filters = ext
    ? [
        { name: `${ext.toUpperCase()} file`, extensions: [ext] },
        { name: "Text & source files", extensions: OPEN_FILE_EXTENSIONS },
        { name: "All files", extensions: ["*"] },
      ]
    : [{ name: "All files", extensions: ["*"] }];
  return save({ defaultPath, title: "Save document as…", filters });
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
