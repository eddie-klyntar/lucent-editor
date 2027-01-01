import type { EditorView } from "@codemirror/view";
import { EditorSelection } from "@codemirror/state";
import { EditorView as EV } from "@codemirror/view";
import { undo, redo } from "@codemirror/commands";
import { openSearchPanel, setSearchQuery, SearchQuery, findNext, findPrevious } from "@codemirror/search";

let view: EditorView | null = null;
let docId: string | null = null;
let flushCurrentContent: (() => string | null) | null = null;

export const editorBridge = {
  set(v: EditorView | null, id: string | null, flush?: () => string | null) {
    view = v;
    docId = id;
    flushCurrentContent = v && id ? (flush ?? null) : null;
  },
  getContent(id: string): string | null {
    if (!view || docId !== id) return null;
    return flushCurrentContent ? flushCurrentContent() : view.state.doc.toString();
  },
  get(): EditorView | null { return view; },
  docId(): string | null { return docId; },
  focus() { view?.focus(); },
  undo() { if (view) undo(view); },
  redo() { if (view) redo(view); },
  openFind(replace: boolean) {
    if (!view) return;
    openSearchPanel(view);
    if (replace) {
      window.setTimeout(() => {
        const el = view?.dom.querySelector<HTMLInputElement>(".cm-search input[name=replace]");
        el?.focus();
      }, 30);
    }
  },
  setQuery(q: string, opts: { caseSensitive?: boolean; wholeWord?: boolean; regexp?: boolean }) {
    if (!view) return;
    view.dispatch({ effects: setSearchQuery.of(new SearchQuery({ search: q, ...opts })) });
  },
  findNext() { if (view) findNext(view); },
  findPrevious() { if (view) findPrevious(view); },
  gotoLine(line: number) {
    if (!view) return;
    const total = view.state.doc.lines;
    const n = Math.min(Math.max(1, Math.floor(line)), total);
    const pos = view.state.doc.line(n).from;
    view.dispatch({
      selection: EditorSelection.single(pos),
      effects: EV.scrollIntoView(pos, { y: "center" }),
    });
    view.focus();
  },
  cursor(): { line: number; col: number; sel: number } {
    if (!view) return { line: 1, col: 1, sel: 0 };
    const head = view.state.selection.main.head;
    const line = view.state.doc.lineAt(head);
    const sel = view.state.selection.ranges.reduce((a, r) => a + (r.to - r.from), 0);
    return { line: line.number, col: head - line.from + 1, sel };
  },
};
