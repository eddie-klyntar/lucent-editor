import { backend } from "../../services/backend";
import { editorBridge } from "../../editor/bridge";
import { useDocsStore } from "../../state/docsStore";
import { useSettingsStore } from "../../state/settingsStore";
import { useUiStore } from "../../state/uiStore";
import { openFolderDialog } from "../../services/tauri";
import { THEMES } from "../../themes/themes";
import { STYLES } from "../../styles/styles";

export interface PaletteCommand {
  id: string;
  title: string;
  group: string;
  hint?: string;
  run: () => void;
}

export function buildCommands(): PaletteCommand[] {
  const docs = useDocsStore.getState();
  const settings = useSettingsStore.getState();
  const ui = useUiStore.getState();
  const active = docs.active();
  const cmds: PaletteCommand[] = [
    { id: "new", title: "New Document", group: "File", hint: "Ctrl+N", run: () => docs.newDoc() },
    { id: "open", title: "Open File…", group: "File", hint: "Ctrl+O", run: () => void docs.openDialog() },
    {
      id: "open-folder", title: "Open Folder…", group: "File", hint: "Ctrl+Shift+O",
      run: () => void openFolderDialog().then((f) => { if (f) { ui.setWorkspace(f); ui.setExplorer(true); } }),
    },
    { id: "save", title: "Save", group: "File", hint: "Ctrl+S", run: () => { if (active?.kind === "text") void docs.save(active.id); } },
    { id: "save-as", title: "Save As…", group: "File", hint: "Ctrl+Shift+S", run: () => { if (active?.kind === "text") void docs.saveAs(active.id); } },
    { id: "close", title: "Close Tab", group: "File", hint: "Ctrl+W", run: () => { if (active) void docs.requestClose(active.id); } },
    { id: "close-all", title: "Close All Tabs", group: "File", run: () => void docs.closeAll() },
    { id: "reload", title: "Reload from Disk", group: "File", run: () => { if (active?.kind === "text") void docs.reload(active.id); } },
    {
      id: "reopen-encoding", title: "Reopen with Encoding…", group: "File",
      run: () => { if (active?.kind === "text") ui.setDialog({ type: "encoding", mode: "reopen", docId: active.id }); },
    },
    { id: "find", title: "Find", group: "Edit", hint: "Ctrl+F", run: () => editorBridge.openFind(false) },
    { id: "replace", title: "Replace", group: "Edit", hint: "Ctrl+H", run: () => editorBridge.openFind(true) },
    { id: "goto", title: "Go to Line…", group: "Edit", hint: "Ctrl+G", run: () => ui.setDialog({ type: "goto" }) },
    { id: "undo", title: "Undo", group: "Edit", hint: "Ctrl+Z", run: () => editorBridge.undo() },
    { id: "redo", title: "Redo", group: "Edit", hint: "Ctrl+Y", run: () => editorBridge.redo() },
    { id: "wrap", title: "Toggle Word Wrap", group: "View", run: () => settings.update({ wordWrap: !settings.settings.wordWrap }) },
    { id: "line-numbers", title: "Toggle Line Numbers", group: "View", run: () => settings.update({ lineNumbers: !settings.settings.lineNumbers }) },
    {
      id: "explorer", title: "Toggle Explorer", group: "View",
      run: () => ui.setExplorer(!ui.explorerVisible),
    },
    {
      id: "focus", title: "Toggle Focus Mode", group: "View",
      run: () => settings.update({ style: settings.settings.style === "focus" ? "balanced" : "focus" }),
    },
    { id: "settings", title: "Open Settings", group: "View", run: () => ui.setSettings(true) },
    {
      id: "discard-recovery", title: "Discard All Recovery Data", group: "Recovery",
      run: () => void ui.confirm("Discard recovery data?", "All saved recovery snapshots will be removed.", [
        { id: "ok", label: "Discard", kind: "danger" }, { id: "cancel", label: "Cancel" },
      ]).then((c) => { if (c === "ok") void backend.discardAllRecovery().then(() => ui.toast("success", "Recovery data discarded.")); }),
    },
  ];
  THEMES.forEach((t) => cmds.push({ id: `theme-${t.id}`, title: `Theme: ${t.name}`, group: "Theme", run: () => settings.update({ theme: t.id }) }));
  STYLES.forEach((s) => cmds.push({ id: `style-${s.id}`, title: `Style: ${s.name}`, group: "Style", run: () => settings.update({ style: s.id }) }));
  return cmds;
}
