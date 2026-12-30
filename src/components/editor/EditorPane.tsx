import { useEffect, useRef, useState } from "react";
import type { Extension } from "@codemirror/state";
import { EditorState, StateEffect } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import type { TextDocState } from "../../types";
import { useDocsStore } from "../../state/docsStore";
import { useSettingsStore } from "../../state/settingsStore";
import { buildExtensions } from "../../editor/extensions";
import { detectLanguage, languageExtension } from "../../editor/languages";
import { editorBridge } from "../../editor/bridge";
import { getCachedEditorState, setCachedEditorState } from "../../editor/stateCache";

export function EditorPane({ docId }: { docId: string }) {
  const doc = useDocsStore((s) => {
    const item = s.docs.find((entry) => entry.id === docId);
    return item?.kind === "text" ? item : null;
  });
  const host = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const docIdRef = useRef(docId);
  const contentRef = useRef(doc?.content ?? "");
  const settings = useSettingsStore((s) => s.settings);
  const updateContent = useDocsStore((s) => s.updateContent);
  const [languageSupport, setLanguageSupport] = useState<{ id: string; extension: Extension | null } | null>(null);

  contentRef.current = doc?.content ?? "";
  const languageId = doc ? (doc.languageOverride ?? detectLanguage(doc.name)) : "plain";
  const readOnly = !doc || (!doc.exact && !doc.lossyAck) || (doc.meta?.readonly ?? false);
  const activeLanguage = languageSupport?.id === languageId ? languageSupport.extension : null;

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

    const cached = getCachedEditorState(doc.id);
    const extensions = buildExtensions({
      doc, settings, languageId, readOnly,
      onUpdate: (content) => updateContent(doc.id, content),
    }, activeLanguage);
    const state = cached
      ? cached.update({ effects: StateEffect.reconfigure.of(extensions) }).state
      : EditorState.create({ doc: contentRef.current, extensions });

    const view = new EditorView({ state, parent: el });
    viewRef.current = view;
    editorBridge.set(view, doc.id);
    view.focus();

    return () => {
      if (viewRef.current === view) {
        setCachedEditorState(doc.id, view.state);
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
      onUpdate: (content) => updateContent(doc.id, content),
    }, activeLanguage);
    view.dispatch({ effects: StateEffect.reconfigure.of(extensions) });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [settings, languageId, readOnly, doc?.large, languageSupport]);

  // Synchronise explicit replacements (reload/recovery) without echoing editor transactions.
  useEffect(() => {
    const view = viewRef.current;
    if (!doc || !view || docIdRef.current !== doc.id) return;
    const current = view.state.doc.toString();
    if (current !== doc.content) {
      view.dispatch({ changes: { from: 0, to: current.length, insert: doc.content } });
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

export function clearEditorCache(id: string) {
  useDocsStore.getState().close(id);
}
