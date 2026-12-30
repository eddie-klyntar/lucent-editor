import { useEffect, useRef } from "react";
import { EditorState, StateEffect } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import type { TextDocState } from "../../types";
import { useDocsStore } from "../../state/docsStore";
import { useSettingsStore } from "../../state/settingsStore";
import { buildExtensions } from "../../editor/extensions";
import { detectLanguage } from "../../editor/languages";
import { editorBridge } from "../../editor/bridge";

const stateCache = new Map<string, EditorState>();

export function EditorPane({ doc }: { doc: TextDocState }) {
  const host = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const settings = useSettingsStore((s) => s.settings);
  const updateContent = useDocsStore((s) => s.updateContent);
  const docIdRef = useRef(doc.id);
  const contentRef = useRef(doc.content);
  contentRef.current = doc.content;

  const languageId = doc.languageOverride ?? detectLanguage(doc.name);
  const readOnly = (!doc.exact && !doc.lossyAck) || (doc.meta?.readonly ?? false);

  // Mount / swap document state.
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const prevId = docIdRef.current;
    if (viewRef.current && prevId !== doc.id) {
      stateCache.set(prevId, viewRef.current.state);
      viewRef.current.destroy();
      viewRef.current = null;
    }
    docIdRef.current = doc.id;

    const cached = stateCache.get(doc.id);
    const extensions = buildExtensions({
      doc, settings, languageId, readOnly,
      onUpdate: (content) => updateContent(doc.id, content),
    });
    const state = cached
      ? cached.update({ effects: StateEffect.reconfigure.of(extensions) }).state
      : EditorState.create({ doc: contentRef.current, extensions });

    const view = new EditorView({ state, parent: el });
    viewRef.current = view;
    editorBridge.set(view, doc.id);
    view.focus();
    return () => {
      if (viewRef.current === view) {
        stateCache.set(doc.id, view.state);
        view.destroy();
        viewRef.current = null;
        editorBridge.set(null, null);
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [doc.id]);

  // Reconfigure on settings / language / readonly changes without losing history.
  useEffect(() => {
    const view = viewRef.current;
    if (!view || docIdRef.current !== doc.id) return;
    const extensions = buildExtensions({
      doc, settings, languageId, readOnly,
      onUpdate: (content) => updateContent(doc.id, content),
    });
    view.dispatch({ effects: StateEffect.reconfigure.of(extensions) });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [settings, languageId, readOnly, doc.large]);

  // External content changes (reload / recovery) replace the buffer.
  useEffect(() => {
    const view = viewRef.current;
    if (!view || docIdRef.current !== doc.id) return;
    const current = view.state.doc.toString();
    if (current !== doc.content) {
      view.dispatch({ changes: { from: 0, to: current.length, insert: doc.content } });
    }
  }, [doc.content, doc.id]);

  useEffect(() => () => { stateCache.delete(doc.id); }, [doc.id]);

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

export function clearEditorCache(id: string) { stateCache.delete(id); }
