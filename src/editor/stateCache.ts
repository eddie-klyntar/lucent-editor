import type { EditorState } from "@codemirror/state";

const cachedStates = new Map<string, EditorState>();

export function getCachedEditorState(id: string): EditorState | null {
  return cachedStates.get(id) ?? null;
}

export function setCachedEditorState(id: string, state: EditorState): void {
  cachedStates.set(id, state);
}

export function clearCachedEditorState(id: string): void {
  cachedStates.delete(id);
}
