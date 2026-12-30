/**
 * In-memory fallback used ONLY when running outside Tauri (plain `npm run dev`
 * in a browser, or tests). It is clearly labelled in the UI as a preview; the
 * real application always uses the Rust engine. Sample files below are demo
 * content for the preview, never presented as real user documents.
 */
import type {
  AppInfo, DirListing, Inspection, LoadedSettings, OpenOutcome, RecoveryEntry,
  RecoverySnapshot, SaveArgs, SaveReceipt, Session, Settings, TextDocPayload,
} from "../types";
import { DEFAULT_SETTINGS } from "../constants";
import { fileName } from "../utils/format";
import { uid } from "../utils/uid";

interface VFile { path: string; bytes: Uint8Array; mtime: number }

const enc = new TextEncoder();
const files = new Map<string, VFile>();
let settings: Settings = { ...DEFAULT_SETTINGS };
let session: Session = { paths: [], active: null, workspace: null };
const recovery = new Map<string, RecoverySnapshot>();

function seed(path: string, text: string) {
  files.set(path, { path, bytes: enc.encode(text), mtime: Date.now() });
}
seed("C:\\Demo\\welcome.md",
  "# LUCENT browser preview\\n\\nThis is a **sample** document for the browser preview.\\nConnect the Tauri shell to edit real files.\\n\\n- Open, edit, save, and close tabs\\n- Try the command palette (Ctrl+Shift+P)\\n- Switch themes and styles in Settings\\n");
seed("C:\\Demo\\config.json", '{\\n  "name": "lucent",\\n  "preview": true,\\n  "thresholds": { "fullEditMb": 8, "largeEditMb": 64 }\\n}\\n');
seed("C:\\Demo\\sample.bin", "");
files.get("C:\\Demo\\sample.bin")!.bytes = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52]);

const meta = (f: VFile) => ({ size: f.bytes.length, mtimeMs: f.mtime, readonly: false });

function textPayload(f: VFile, large = false): TextDocPayload {
  const text = new TextDecoder("utf-8").decode(f.bytes);
  return {
    content: text, encoding: "utf-8", bom: false, confidence: "validated", exact: true,
    lineEnding: text.includes("\\r\\n") ? "crlf" : "lf", mixedEol: false, meta: meta(f), large,
  };
}

export const browserBackend = {
  async getSettings(): Promise<LoadedSettings> {
    return { settings: { ...settings }, wasMalformed: false, wasMissing: false };
  },
  async saveSettings(s: Settings) { settings = { ...s }; },
  async getAppInfo(): Promise<AppInfo> { return { version: "0.1.0-preview", os: "browser", arch: "wasm" }; },
  async inspectFile(path: string): Promise<Inspection> {
    const f = files.get(path);
    if (!f) throw { kind: "notFound", message: `File not found: ${path}` };
    const isBin = f.bytes.some((b) => b === 0);
    return isBin
      ? { meta: meta(f), kind: "binary", hint: "PNG image" }
      : { kind: "text", ...textPayload(f) };
  },
  async openFile(path: string, _allowLarge: boolean): Promise<OpenOutcome> {
    const f = files.get(path);
    if (!f) throw { kind: "notFound", message: `File not found: ${path}` };
    if (f.bytes.some((b) => b === 0)) return { kind: "binary", meta: meta(f), hint: "PNG image" };
    return { kind: "text", ...textPayload(f) };
  },
  async openWithEncoding(path: string, _encoding: string): Promise<TextDocPayload> {
    const f = files.get(path);
    if (!f) throw { kind: "notFound", message: `File not found: ${path}` };
    return textPayload(f);
  },
  async readRange(path: string, offset: number, len: number): Promise<Uint8Array> {
    const f = files.get(path);
    if (!f) throw { kind: "notFound", message: `File not found: ${path}` };
    return f.bytes.slice(offset, offset + len);
  },
  async saveText(a: SaveArgs): Promise<SaveReceipt> {
    const bytes = enc.encode(a.content);
    files.set(a.path, { path: a.path, bytes, mtime: Date.now() });
    return { mtimeMs: Date.now(), size: bytes.length, bytesWritten: bytes.length };
  },
  async listDir(path: string, excluded: string[]): Promise<DirListing> {
    const prefix = path.endsWith("\\") ? path : path + "\\";
    const seen = new Map<string, { name: string; path: string; isDir: boolean; isSymlink: boolean }>();
    for (const p of files.keys()) {
      if (!p.startsWith(prefix)) continue;
      const rest = p.slice(prefix.length);
      const seg = rest.split("\\")[0];
      const isDir = rest.includes("\\");
      if (isDir && excluded.includes(seg)) continue;
      seen.set(seg, { name: seg, path: prefix + seg, isDir, isSymlink: false });
    }
    return { entries: [...seen.values()], truncated: false };
  },
  async canonicalPath(path: string) { return path; },
  async searchBytes(path: string, needle: number[], from: number, forward: boolean, wrap: boolean): Promise<number | null> {
    const f = files.get(path);
    if (!f || needle.length === 0) return null;
    const hay = f.bytes;
    const match = (i: number) => needle.every((b, j) => hay[i + j] === b);
    if (forward) {
      for (let i = from; i <= hay.length - needle.length; i += 1) if (match(i)) return i;
      if (wrap) for (let i = 0; i < from && i <= hay.length - needle.length; i += 1) if (match(i)) return i;
    } else {
      for (let i = Math.min(from - 1, hay.length - needle.length); i >= 0; i -= 1) if (match(i)) return i;
      if (wrap) for (let i = hay.length - needle.length; i > from; i -= 1) if (match(i)) return i;
    }
    return null;
  },
  async cancelSearch(_id: number) {},
  async listRecovery(): Promise<RecoveryEntry[]> {
    return [...recovery.values()].map((r) => ({ meta: r.meta, size: r.content.length }));
  },
  async writeRecovery(meta: RecoverySnapshot["meta"], content: string) {
    recovery.set(meta.id, { meta: { ...meta, savedAtMs: Date.now() }, content });
  },
  async readRecovery(id: string): Promise<RecoverySnapshot> {
    const r = recovery.get(id);
    if (!r) throw { kind: "notFound", message: "recovery missing" };
    return r;
  },
  async discardRecovery(id: string) { recovery.delete(id); },
  async discardAllRecovery() { recovery.clear(); },
  async loadSession(): Promise<Session> { return { ...session }; },
  async saveSession(s: Session) { session = { ...s }; },
  demoPaths(): string[] { return [...files.keys()]; },
  newDemoPath(name: string): string { return `C:\\Demo\\${name || fileName(uid("untitled") + ".txt")}`; },
};
