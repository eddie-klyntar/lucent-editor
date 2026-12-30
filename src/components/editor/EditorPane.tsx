import { useEffect, useRef, useState } from "react";
import type { Extension } from "@codemirror/state";
import { EditorState, StateEffect } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { useDocsStore } from "../../state/docsStore";
import { useSettingsStore } from "../../state/settingsStore";
import { buildExtensions } from "../../editor/extensions";
import { detectLanguage, languageExtension } from "../../editor/languages";
import { editorBridge } from "../../editor/bridge";
import { takeCachedEditorState, setCachedEditorState, clearCachedEditorState } from "../../editor/stateCache";

const CONTENT_SYNC_DELAY_MS = 160;

export function EditorPane({ docId }: { docId: string }) {
  const doc = useDocsStore((s) => {
    const item = s.docs.find((entry) => entry.id === docId);
    return item?.kind === "text" ? item : null;
  });
  const host = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const docIdRef = useRef(docId);
  const contentRef = useRef(doc?.content ?? "");
  const syncTimerRef = useRef<number | null>(null);
  const syncingExternalRef = useRef(false);
  const settings = useSettingsStore((s) => s.settings);
  const updateContent = useDocsStore((s) => s.updateContent);
  const markDirty = useDocsStore((s) => s.markDirty);
  const [languageSupport, setLanguageSupport] = useState<{ id: string; extension: Extension | null } | null>(null);

  contentRef.current = doc?.content ?? "";
  const languageId = doc ? (doc.languageOverride ?? detectLanguage(doc.name)) : "plain";
  const readOnly = !doc || (!doc.exact && !doc.lossyAck) || (doc.meta?.readonly ?? false);
  const activeLanguage = languageSupport?.id === languageId ? languageSupport.extension : null;

  const flushContent = (id: string): string | null => {
    if (syncTimerRef.current !== null) {
      window.clearTimeout(syncTimerRef.current);
      syncTimerRef.current = null;
    }
    const view = viewRef.current;
    if (!view || docIdRef.current !== id) return null;
    const content = view.state.doc.toString();
    const latest = useDocsStore.getState().textDoc(id);
    if (latest && latest.content !== content) {
      useDocsStore.getState().updateContent(id, content);
    }
    return content;
  };

  const scheduleContentSync = () => {
    if (!doc) return;
    markDirty(doc.id);
    if (syncTimerRef.current !== null) window.clearTimeout(syncTimerRef.current);
    syncTimerRef.current = window.setTimeout(() => {
      syncTimerRef.current = null;
      const view = viewRef.current;
      if (!view || docIdRef.current !== doc.id) return;
      updateContent(doc.id, view.state.doc.toString());
    }, CONTENT_SYNC_DELAY_MS);
  };

  // Load only the grammar required by this document. Plain text needs no parser.
  useEffect(() => {
    let cancelled = false;
    setLanguageSupport(null);
    if (!doc || doc.large || languageId === "plain") {
      return () => { cancelled = true; };
    }
    void languageExtension(languageId).then((extension) => {
      if (!cancelled) setLanguageSupport({ id: languageId, extension });
    }).catch(() => {
      if (!cancelled) setLanguageSupport({ id: languageId, extension: null });
    });
    return () => { cancelled = true; };
  }, [docId, languageId, doc?.large]);

  // Mount the active CodeMirror view and preserve its state while another tab is active.
  useEffect(() => {
    const el = host.current;
    if (!el || !doc) return;
    docIdRef.current = doc.id;

    const cached = takeCachedEditorState(doc.id);
    const extensions = buildExtensions({
      doc, settings, languageId, readOnly,
      onUpdate: () => {
        if (!syncingExternalRef.current) scheduleContentSync();
      },
    }, activeLanguage);
    const state = cached
      ? cached.update({ effects: StateEffect.reconfigure.of(extensions) }).state
      : EditorState.create({ doc: contentRef.current, extensions });

    const view = new EditorView({ state, parent: el });
    viewRef.current = view;
    editorBridge.set(view, doc.id, () => flushContent(doc.id));
    view.focus();

    return () => {
      if (syncTimerRef.current !== null) {
        window.clearTimeout(syncTimerRef.current);
        syncTimerRef.current = null;
      }
      if (viewRef.current === view) {
        const stored = useDocsStore.getState().textDoc(doc.id);
        const current = view.state.doc.toString();
        if (stored) {
          if (stored.content !== current) {
            useDocsStore.getState().updateContent(doc.id, current);
          }
          setCachedEditorState(doc.id, view.state);
        } else {
          // The tab was closed while this view was unmounting; don't resurrect
          // its EditorState in the cache after docsStore.close cleared it.
          clearCachedEditorState(doc.id);
        }
        view.destroy();
        viewRef.current = null;
        editorBridge.set(null, null);
      }
    };
    // The view is recreated only when the active document changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [docId]);

  // Reconfigure settings and asynchronously loaded language support without losing history.
  useEffect(() => {
    const view = viewRef.current;
    if (!doc || !view || docIdRef.current !== doc.id) return;
    const extensions = buildExtensions({
      doc, settings, languageId, readOnly,
      onUpdate: () => {
        if (!syncingExternalRef.current) scheduleContentSync();
      },
    }, activeLanguage);
    view.dispatch({ effects: StateEffect.reconfigure.of(extensions) });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [settings, languageId, readOnly, doc?.large, languageSupport]);

  // Apply explicit reload/recovery replacements without marking them as user edits.
  useEffect(() => {
    const view = viewRef.current;
    if (!doc || !view || docIdRef.current !== doc.id) return;
    const current = view.state.doc.toString();
    if (current !== doc.content) {
      syncingExternalRef.current = true;
      try {
        view.dispatch({ changes: { from: 0, to: current.length, insert: doc.content } });
      } finally {
        syncingExternalRef.current = false;
      }
    }
  }, [doc?.content, doc?.id]);

  if (!doc) return <div className="editor-pane" />;

  return (
    <div className="editor-pane">
      {readOnly ? (
        <div className="pane-banner warning">
          Read-only — {doc.meta?.readonly ? "file is marked read-only on disk." : "lossy decode. Use “Convert & edit” or Save As to make changes safely."}
        </div>
      ) : null}
      {doc.large ? <div className="pane-banner info">Large-file mode — highlighting and wrapping are reduced.</div> : null}
      {doc.externalChanged ? <div className="pane-banner warning">This file changed on disk. Reload from the status bar or keep your version.</div> : null}
      <div className="editor-host" ref={host} />
    </div>
  );
}
