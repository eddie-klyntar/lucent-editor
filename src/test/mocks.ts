import { vi } from "vitest";
import type { OpenOutcome, TextDocPayload } from "../types";

// Vitest hoists vi.mock factories before ordinary module code executes.
// Keep every value used by those factories inside vi.hoisted().
const mocks = vi.hoisted(() => {
  const samplePayload: TextDocPayload = {
    content: "hello\nworld",
    encoding: "utf-8",
    bom: false,
    confidence: "validated",
    exact: true,
    lineEnding: "lf",
    mixedEol: false,
    meta: { size: 11, mtimeMs: 1000, readonly: false },
    large: false,
  };

  const backend = {
    isNative: () => false,
    getSettings: vi.fn(),
    saveSettings: vi.fn(async () => {}),
    getAppInfo: vi.fn(async () => ({ version: "test", os: "test", arch: "x64" })),
    inspectFile: vi.fn(),
    openFile: vi.fn(async (): Promise<OpenOutcome> => ({ kind: "text", ...samplePayload })),
    openWithEncoding: vi.fn(async (): Promise<TextDocPayload> => ({ ...samplePayload })),
    readRange: vi.fn(async () => new Uint8Array([1, 2, 3])),
    saveText: vi.fn(async () => ({ mtimeMs: 2000, size: 5, bytesWritten: 5 })),
    listDir: vi.fn(async () => ({ entries: [], truncated: false })),
    canonicalPath: vi.fn(async (p: string) => p),
    searchBytes: vi.fn(async () => null),
    cancelSearch: vi.fn(async () => {}),
    listRecovery: vi.fn(async () => []),
    writeRecovery: vi.fn(async () => {}),
    readRecovery: vi.fn(),
    discardRecovery: vi.fn(async () => {}),
    discardAllRecovery: vi.fn(async () => {}),
    loadSession: vi.fn(async () => ({ paths: [], active: null, workspace: null })),
    saveSession: vi.fn(async () => {}),
  };

  const tauri = {
    isTauri: () => false,
    openFilesDialog: vi.fn(async () => []),
    openFolderDialog: vi.fn(async () => null),
    saveDialog: vi.fn(async () => "C:\\out\\saved.txt"),
    copyText: vi.fn(async () => {}),
    setGlass: vi.fn(async () => false),
    windowControls: {
      minimize: vi.fn(),
      toggleMaximize: vi.fn(),
      close: vi.fn(),
      destroy: vi.fn(),
      onCloseRequested: vi.fn(async () => () => {}),
      onDragDrop: vi.fn(async () => () => {}),
    },
    invoke: vi.fn(),
    readRangeRaw: vi.fn(),
  };

  return { backend, tauri };
});

vi.mock("../services/backend", () => ({ backend: mocks.backend }));
vi.mock("../services/tauri", () => mocks.tauri);

export const textPayload = (over: Partial<TextDocPayload> = {}): TextDocPayload => ({
  content: "hello\nworld", encoding: "utf-8", bom: false, confidence: "validated",
  exact: true, lineEnding: "lf", mixedEol: false,
  meta: { size: 11, mtimeMs: 1000, readonly: false }, large: false, ...over,
});

export const outcomeText = (over: Partial<TextDocPayload> = {}): OpenOutcome => ({ kind: "text", ...textPayload(over) });

export function mockBackend() {
  return mocks.backend;
}
