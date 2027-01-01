import { editorBridge } from "../editor/bridge";
import { useDocsStore } from "../state/docsStore";
import { useSettingsStore } from "../state/settingsStore";
import { useUiStore } from "../state/uiStore";
import { openFolderDialog } from "../services/tauri";

function isEditableTarget(t: EventTarget | null): boolean {
  if (!(t instanceof HTMLElement)) return false;
  const tag = t.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || t.isContentEditable;
}

export function installShortcuts(): () => void {
  const onKey = (e: KeyboardEvent) => {
    const ui = useUiStore.getState();
    const docs = useDocsStore.getState();
    const settings = useSettingsStore.getState();
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();

    // Palette works everywhere.
    if (mod && e.shiftKey && key === "p") { e.preventDefault(); ui.setPalette(!ui.paletteOpen); return; }
    if (e.key === "Escape") {
      if (ui.paletteOpen) { ui.setPalette(false); return; }
    }
    if (isEditableTarget(e.target) && !(e.target instanceof HTMLElement && e.target.closest(".cm-editor"))) {
      // Do not steal shortcuts from form fields (CM inputs are handled by CM itself).
      if (!(mod && (key === "s" || key === "o" || key === "n" || key === "w"))) return;
    }

    if (!mod) {
      if (e.key === "F3") { e.preventDefault(); if (e.shiftKey) editorBridge.findPrevious(); else editorBridge.findNext(); }
      return;
    }

    if (e.shiftKey) {
      switch (key) {
        case "o": e.preventDefault(); void openFolderDialog().then((f) => { if (f) { ui.setWorkspace(f); ui.setExplorer(true); } }); return;
        case "s": e.preventDefault(); { const a = docs.active(); if (a?.kind === "text") void docs.saveAs(a.id); } return;
        case "tab": e.preventDefault(); docs.cycle(-1); return;
        default: break;
      }
    }

    switch (key) {
      case "n": e.preventDefault(); docs.newDoc(); return;
      case "o": e.preventDefault(); void docs.openDialog(); return;
      case "s": e.preventDefault(); { const a = docs.active(); if (a?.kind === "text") void docs.save(a.id); } return;
      case "w": e.preventDefault(); { const a = docs.active(); if (a) void docs.requestClose(a.id); } return;
      case "tab": e.preventDefault(); docs.cycle(1); return;
      case "f": e.preventDefault(); editorBridge.openFind(false); return;
      case "h": e.preventDefault(); editorBridge.openFind(true); return;
      case "g": e.preventDefault(); ui.setDialog({ type: "goto" }); return;
      case "z": if (!e.target || !(e.target instanceof HTMLElement) || !e.target.closest(".cm-editor")) { e.preventDefault(); editorBridge.undo(); } return;
      case "y": if (!e.target || !(e.target instanceof HTMLElement) || !e.target.closest(".cm-editor")) { e.preventDefault(); editorBridge.redo(); } return;
      case "=": case "+": e.preventDefault(); settings.update({ fontSize: settings.settings.fontSize + 1 }); return;
      case "-": e.preventDefault(); settings.update({ fontSize: settings.settings.fontSize - 1 }); return;
      default: return;
    }
  };
  window.addEventListener("keydown", onKey);
  return () => window.removeEventListener("keydown", onKey);
}
