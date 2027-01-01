import { create } from "zustand";
import type {
  BinaryDocState, DocState, Eol, FileMeta, OpenOutcome, PagedDocState,
  SaveReceipt, TextDocPayload, TextDocState, TextInfo,
} from "../types";
import { backend } from "../services/backend";
import { openFilesDialog, saveDialog } from "../services/tauri";
import { useUiStore } from "./uiStore";
import { useSettingsStore } from "./settingsStore";
import { fileName, extOf } from "../utils/format";
import { errKind, errMessage } from "../utils/errors";
import { uid } from "../utils/uid";
import { clearCachedEditorState } from "../editor/stateCache";
import { editorBridge } from "../editor/bridge";

interface DocsState {
  docs: DocState[];
  activeId: string | null;
  untitledCounter: number;

  active(): DocState | null;
  textDoc(id: string): TextDocState | null;
  newDoc(): string;
  openDialog(): Promise<void>;
  openPath(path: string, opts?: { allowLarge?: boolean; focus?: boolean }): Promise<void>;
  adoptOutcome(path: string, canonical: string, outcome: OpenOutcome): Promise<void>;
  setActive(id: string): void;
  cycle(dir: 1 | -1): void;
  requestClose(id: string): Promise<void>;
  close(id: string): void;
  closeAll(): Promise<void>;
  markDirty(id: string): void;
  updateContent(id: string, content: string): void;
  setEol(id: string, eol: Eol): void;
  setBom(id: string, bom: boolean): void;
  setLanguage(id: string, lang: string | null): void;
  convertLossy(id: string): void;
  markExternal(id: string, changed: boolean): void;
  reload(id: string): Promise<void>;
  save(id: string): Promise<boolean>;
  saveAs(id: string): Promise<boolean>;
  applySaved(id: string, path: string, receipt: SaveReceipt, encoding?: string): void;
  restoreRecovered(meta: { id: string; name: string; originalPath: string | null; encoding: string; bom: boolean; lineEnding: Eol }, content: string): void;
}

const ui = () => useUiStore.getState();

function textFromPayload(id: string, path: string | null, canonical: string | null, p: TextDocPayload): TextDocState {
  return {
    id, kind: "text", path, canonical,
    name: path ? fileName(path) : "untitled.txt",
    content: p.content, encoding: p.encoding, bom: p.bom,
    eol: p.lineEnding ?? useSettingsStore.getState().settings.defaultLineEnding,
    mixedEol: p.mixedEol, exact: p.exact, confidence: p.confidence,
    lossyAck: false, large: p.large, meta: p.meta, dirty: false,
    externalChanged: false, languageOverride: null,
  };
}

export const useDocsStore = create<DocsState>((set, get) => ({
  docs: [],
  activeId: null,
  untitledCounter: 0,

  active: () => get().docs.find((d) => d.id === get().activeId) ?? null,
  textDoc: (id) => {
    const d = get().docs.find((x) => x.id === id);
    return d && d.kind === "text" ? d : null;
  },

  newDoc: () => {
    const n = get().untitledCounter + 1;
    const s = useSettingsStore.getState().settings;
    const id = uid();
    const doc: TextDocState = {
      id, kind: "text", path: null, canonical: null, name: `untitled-${n}.txt`,
      content: "", encoding: s.defaultEncoding, bom: false, eol: s.defaultLineEnding,
      mixedEol: false, exact: true, confidence: "default", lossyAck: false, large: false,
      meta: null, dirty: false, externalChanged: false, languageOverride: null,
    };
    set((st) => ({ docs: [...st.docs, doc], activeId: id, untitledCounter: n }));
    return id;
  },

  openDialog: async () => {
    const paths = await openFilesDialog();
    for (const p of paths) await get().openPath(p);
  },

  openPath: async (path, opts) => {
    try {
      const canonical = await backend.canonicalPath(path);
      const existing = get().docs.find((d) => d.canonical === canonical);
      if (existing) { set({ activeId: existing.id }); return; }
      ui().setBusy(`Opening ${fileName(path)}…`);
      const outcome = await backend.openFile(path, opts?.allowLarge ?? false);
      await get().adoptOutcome(path, canonical, outcome);
    } catch (e) {
      ui().toast("error", `Open failed: ${errMessage(e)}`);
    } finally {
      ui().setBusy(null);
    }
  },

  adoptOutcome: async (path, canonical, outcome) => {
    const id = uid();
    if (outcome.kind === "text") {
      const doc = textFromPayload(id, path, canonical, outcome);
      set((st) => ({ docs: [...st.docs, doc], activeId: id }));
      if (doc.confidence === "heuristic") ui().toast("info", `Detected ${doc.encoding} (heuristic guess). Verify before saving.`);
      if (!doc.exact) ui().toast("warning", "This file could not be decoded exactly. It is read-only until you convert or Save As.");
      if (doc.large) ui().toast("info", "Large-file mode: syntax highlighting is reduced for responsiveness.");
    } else if (outcome.kind === "binary") {
      const doc: BinaryDocState = { id, kind: "binary", path, canonical, name: fileName(path), meta: outcome.meta, hint: outcome.hint };
      set((st) => ({ docs: [...st.docs, doc], activeId: id }));
    } else if (outcome.kind === "pagedText") {
      const doc: PagedDocState = { id, kind: "paged", path, canonical, name: fileName(path), meta: outcome.meta, info: outcome.info };
      set((st) => ({ docs: [...st.docs, doc], activeId: id }));
    } else {
      ui().setDialog({ type: "large", path, meta: outcome.meta, info: outcome.info });
    }
  },

  setActive: (id) => set({ activeId: id }),

  cycle: (dir) => {
    const { docs, activeId } = get();
    if (docs.length < 2) return;
    const idx = docs.findIndex((d) => d.id === activeId);
    const next = docs[(idx + dir + docs.length) % docs.length];
    set({ activeId: next.id });
  },

  requestClose: async (id) => {
    const d = get().docs.find((x) => x.id === id);
    if (!d) return;
    if (d.kind === "text" && d.dirty) {
      const choice = await ui().confirm(
        `Close “${d.name}”?`,
        "This document has unsaved changes.",
        [
          { id: "save", label: "Save", kind: "primary" },
          { id: "discard", label: "Discard", kind: "danger" },
          { id: "cancel", label: "Cancel" },
        ],
      );
      if (choice === "cancel" || choice === null) return;
      if (choice === "save") {
        const ok = await get().save(id);
        if (!ok) return;
      }
    }
    get().close(id);
  },

  close: (id) => {
    const { docs, activeId } = get();
    const idx = docs.findIndex((d) => d.id === id);
    if (idx < 0) return;
    const next = docs.filter((d) => d.id !== id);
    let nextActive = activeId;
    if (activeId === id) nextActive = next[Math.min(idx, next.length - 1)]?.id ?? null;
    set({ docs: next, activeId: nextActive });
    clearCachedEditorState(id);
    void backend.discardRecovery(id).catch(() => {});
  },

  closeAll: async () => {
    for (const d of [...get().docs]) await get().requestClose(d.id);
  },

  markDirty: (id) => {
    const current = get().docs.find((d) => d.id === id);
    if (!current || current.kind !== "text" || current.dirty) return;
    set((state) => ({
      docs: state.docs.map((d) => d.id === id && d.kind === "text"
        ? { ...d, dirty: true, externalChanged: false }
        : d),
    }));
  },

  updateContent: (id, content) => {
    set((st) => ({
      docs: st.docs.map((d) =>
        d.id === id && d.kind === "text"
          ? { ...d, content, dirty: d.meta ? true : d.dirty || content.length > 0, externalChanged: false }
          : d),
    }));
  },

  setEol: (id, eol) => set((st) => ({
    docs: st.docs.map((d) => (d.id === id && d.kind === "text" ? { ...d, eol, mixedEol: false, dirty: true } : d)),
  })),
  setBom: (id, bom) => set((st) => ({
    docs: st.docs.map((d) => (d.id === id && d.kind === "text" ? { ...d, bom, dirty: true } : d)),
  })),
  setLanguage: (id, lang) => set((st) => ({
    docs: st.docs.map((d) => (d.id === id && d.kind === "text" ? { ...d, languageOverride: lang } : d)),
  })),
  convertLossy: (id) => set((st) => ({
    docs: st.docs.map((d) => (d.id === id && d.kind === "text" ? { ...d, lossyAck: true } : d)),
  })),
  markExternal: (id, changed) => set((st) => ({
    docs: st.docs.map((d) => (d.id === id && d.kind === "text" ? { ...d, externalChanged: changed } : d)),
  })),

  reload: async (id) => {
    const d = get().textDoc(id);
    if (!d?.path) return;
    try {
      const p = await backend.openWithEncoding(d.path, d.encoding);
      set((st) => ({
        docs: st.docs.map((x) => (x.id === id ? textFromPayload(id, d.path, d.canonical, p) : x)),
      }));
      ui().toast("success", `Reloaded ${d.name}.`);
    } catch (e) {
      ui().toast("error", `Reload failed: ${errMessage(e)}`);
    }
  },

  save: async (id) => {
    const d = get().textDoc(id);
    if (!d) return false;
    if (!d.exact && !d.lossyAck) {
      ui().setDialog({ type: "lossy", docId: id });
      return false;
    }
    if (!d.path) return get().saveAs(id);
    return doSave(id, d.path, false);
  },

  saveAs: async (id) => {
    const d = get().textDoc(id);
    if (!d) return false;
    const ext = extOf(d.name) || "txt";
    const target = await saveDialog(d.name, ext);
    if (!target) return false;
    const encoding = !d.exact && !d.lossyAck ? "utf-8" : d.encoding;
    const ok = await doSave(id, target, false, encoding);
    if (ok && !d.exact && !d.lossyAck) ui().toast("info", "Saved a converted UTF-8 copy; the original file is untouched.");
    return ok;
  },

  applySaved: (id, path, receipt, encoding) => {
    set((st) => ({
      docs: st.docs.map((d) => {
        if (d.id !== id || d.kind !== "text") return d;
        const meta: FileMeta = { size: receipt.size, mtimeMs: receipt.mtimeMs, readonly: false };
        return {
          ...d, path, canonical: path, name: fileName(path), meta, dirty: false,
          externalChanged: false, encoding: encoding ?? d.encoding,
          exact: d.exact || !!encoding, lossyAck: d.lossyAck || !!encoding,
        };
      }),
    }));
    void backend.discardRecovery(id).catch(() => {});
  },

  restoreRecovered: (meta, content) => {
    const id = uid();
    const doc: TextDocState = {
      id, kind: "text", path: meta.originalPath, canonical: meta.originalPath,
      name: meta.name, content, encoding: meta.encoding, bom: meta.bom, eol: meta.lineEnding,
      mixedEol: false, exact: true, confidence: "default", lossyAck: true, large: false,
      meta: null, dirty: true, externalChanged: false, languageOverride: null,
    };
    set((st) => ({ docs: [...st.docs, doc], activeId: id }));
    void backend.discardRecovery(meta.id).catch(() => {});
  },
}));

async function doSave(id: string, path: string, force: boolean, encodingOverride?: string): Promise<boolean> {
  const liveContent = editorBridge.getContent(id);
  if (liveContent !== null) {
    const latest = useDocsStore.getState().textDoc(id);
    if (latest && latest.content !== liveContent) useDocsStore.getState().updateContent(id, liveContent);
  }
  const d = useDocsStore.getState().textDoc(id);
  if (!d) return false;
  const encoding = encodingOverride ?? d.encoding;
  // Persist a stable snapshot. Text entered while the write is in flight must
  // remain dirty after this snapshot reaches disk.
  const snapshot = {
    content: d.content,
    bom: d.bom,
    eol: d.eol,
    mtimeMs: d.meta?.mtimeMs ?? null,
    size: d.meta?.size ?? null,
  };
  try {
    useUiStore.getState().setBusy(`Saving ${fileName(path)}…`);
    const receipt = await backend.saveText({
      path, content: snapshot.content, encoding, bom: snapshot.bom, lineEnding: snapshot.eol,
      expectedMtimeMs: snapshot.mtimeMs, expectedSize: snapshot.size, force,
    });
    useDocsStore.getState().applySaved(id, path, receipt, encodingOverride);
    const afterSave = useDocsStore.getState().textDoc(id);
    if (afterSave && afterSave.content !== snapshot.content) {
      useDocsStore.setState((state) => ({
        docs: state.docs.map((item) => item.id === id && item.kind === "text"
          ? { ...item, dirty: true }
          : item),
      }));
    }
    useUiStore.getState().toast("success", `Saved ${fileName(path)}.`);
    return true;
  } catch (e) {
    const kind = errKind(e);
    if (kind === "conflict") {
      useUiStore.getState().setDialog({ type: "conflict", docId: id, context: "save" });
    } else if (kind === "unrepresentable") {
      useUiStore.getState().setDialog({ type: "encoding", mode: "convert", docId: id });
      useUiStore.getState().toast("warning", errMessage(e));
    } else {
      useUiStore.getState().toast("error", `Save failed: ${errMessage(e)}`);
    }
    return false;
  } finally {
    useUiStore.getState().setBusy(null);
  }
}

export async function forceSave(id: string): Promise<boolean> {
  const d = useDocsStore.getState().textDoc(id);
  if (!d?.path) return false;
  return doSave(id, d.path, true);
}

export function largeConfirmChoice(path: string, meta: FileMeta, info: TextInfo, choice: "full" | "paged"): void {
  const st = useDocsStore.getState();
  if (choice === "full") {
    void st.openPath(path, { allowLarge: true });
  } else {
    const id = uid();
    const doc: PagedDocState = { id, kind: "paged", path, canonical: path, name: fileName(path), meta, info };
    useDocsStore.setState((s) => ({ docs: [...s.docs, doc], activeId: id }));
  }
}
