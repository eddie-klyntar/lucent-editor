import type { Extension } from "@codemirror/state";
import { autocompletion, closeBrackets, closeBracketsKeymap, completionKeymap } from "@codemirror/autocomplete";
import { localCompletionSource } from "./completion";
import { EditorState } from "@codemirror/state";
import {
  EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter,
  drawSelection, dropCursor, highlightSpecialChars, placeholder,
} from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, indentWithTab, insertNewline } from "@codemirror/commands";
import { bracketMatching, foldGutter, foldKeymap, indentOnInput, indentUnit } from "@codemirror/language";
import { search, searchKeymap, highlightSelectionMatches } from "@codemirror/search";
import type { Settings, TextDocState } from "../types";
import { lucentEditorTheme, lucentHighlight } from "./cmTheme";

export interface ExtensionOpts {
  doc: TextDocState;
  settings: Settings;
  languageId: string;
  readOnly: boolean;
  onUpdate: () => void;
}

export function buildExtensions(o: ExtensionOpts, language: Extension | null = null): Extension[] {
  const { settings, doc } = o;
  const indent = settings.insertSpaces ? " ".repeat(settings.tabWidth) : "\t";
  const exts: Extension[] = [
    lucentEditorTheme,
    highlightSpecialChars(),
    history(),
    drawSelection(),
    dropCursor(),
    EditorView.perLineTextDirection.of(true),
    EditorView.contentAttributes.of({ dir: "auto", spellcheck: "false" }),
    ...(settings.autoClosePairs ? [closeBrackets({ brackets: ["(", "[", "{", "'", '"', "`"] })] : []),
    ...(settings.autocomplete ? [autocompletion({
      override: [localCompletionSource(o.languageId)],
      activateOnTyping: true,
      maxRenderedOptions: 12,
      icons: false,
    })] : []),
    ...(o.languageId === "plain" ? [] : [indentOnInput()]),
    EditorState.tabSize.of(settings.tabWidth),
    indentUnit.of(indent),
    search({ top: true }),
    keymap.of([
      ...(settings.autocomplete ? completionKeymap : []),
      ...(settings.autoClosePairs ? closeBracketsKeymap : []),
      ...(o.languageId === "plain" ? [{ key: "Enter", run: insertNewline }] : []),
      ...defaultKeymap, ...historyKeymap, ...searchKeymap, ...foldKeymap, indentWithTab,
    ]),
    EditorView.updateListener.of((u) => {
      if (u.docChanged) o.onUpdate();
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
    if (language) exts.push(language);
  }
  return exts;
}
