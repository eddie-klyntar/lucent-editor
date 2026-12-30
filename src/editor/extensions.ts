import type { Extension } from "@codemirror/state";
import { EditorState } from "@codemirror/state";
import {
  EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter,
  drawSelection, dropCursor, highlightSpecialChars, placeholder,
} from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, foldGutter, foldKeymap, indentOnInput, indentUnit } from "@codemirror/language";
import { search, searchKeymap, highlightSelectionMatches } from "@codemirror/search";
import type { Settings, TextDocState } from "../types";
import { languageExtension } from "./languages";
import { lucentEditorTheme, lucentHighlight } from "./cmTheme";

export interface ExtensionOpts {
  doc: TextDocState;
  settings: Settings;
  languageId: string;
  readOnly: boolean;
  onUpdate: (content: string) => void;
}

export function buildExtensions(o: ExtensionOpts): Extension[] {
  const { settings, doc } = o;
  const indent = settings.insertSpaces ? " ".repeat(settings.tabWidth) : "\t";
  const exts: Extension[] = [
    lucentEditorTheme,
    highlightSpecialChars(),
    history(),
    drawSelection(),
    dropCursor(),
    indentOnInput(),
    EditorState.tabSize.of(settings.tabWidth),
    indentUnit.of(indent),
    search({ top: true }),
    keymap.of([...defaultKeymap, ...historyKeymap, ...searchKeymap, ...foldKeymap, indentWithTab]),
    EditorView.updateListener.of((u) => {
      if (u.docChanged) o.onUpdate(u.state.doc.toString());
    }),
    EditorState.readOnly.of(o.readOnly),
    placeholder("Start typing…"),
  ];

  if (settings.lineNumbers) {
    exts.push(lineNumbers());
    if (settings.highlightCurrentLine) exts.push(highlightActiveLineGutter());
  }
  if (settings.highlightCurrentLine) exts.push(highlightActiveLine());
  if (settings.wordWrap && !doc.large) exts.push(EditorView.lineWrapping);

  if (!doc.large) {
    exts.push(bracketMatching(), foldGutter(), highlightSelectionMatches(), lucentHighlight);
    const lang = languageExtension(o.languageId);
    if (lang) exts.push(lang);
  }
  return exts;
}
