import type { EditorState } from "@codemirror/state";

const cachedStates = new Map<string, EditorState>();

export function takeCachedEditorState(id: string): EditorState | null {
  const state = cachedStates.get(id) ?? null;
  cachedStates.delete(id);
  return state;
}

export function setCachedEditorState(id: string, state: EditorState): void {
  cachedStates.set(id, state);
}

export function clearCachedEditorState(id: string): void {
  cachedStates.delete(id);
}
