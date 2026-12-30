import {
  Command, FilePlus2, FolderOpen, PanelLeft, Save, SaveAll, Search, Settings2, Type, WrapText, Focus, ListOrdered,
} from "lucide-react";
import { IconButton } from "../common/controls";
import { useDocsStore } from "../../state/docsStore";
import { useSettingsStore } from "../../state/settingsStore";
import { useUiStore } from "../../state/uiStore";
import { getStyle } from "../../styles/styles";
import { openFolderDialog } from "../../services/tauri";
import { editorBridge } from "../../editor/bridge";

export function Toolbar() {
  const style = useSettingsStore((s) => getStyle(s.settings.style));
  const wrap = useSettingsStore((s) => s.settings.wordWrap);
  const lineNumbers = useSettingsStore((s) => s.settings.lineNumbers);
  const updateSettings = useSettingsStore((s) => s.update);
  const explorerVisible = useUiStore((s) => s.explorerVisible);
  const setExplorer = useUiStore((s) => s.setExplorer);
  const setWorkspace = useUiStore((s) => s.setWorkspace);
  const setPalette = useUiStore((s) => s.setPalette);
  const setSettings = useUiStore((s) => s.setSettings);
  const docs = useDocsStore((s) => s);
  const active = docs.docs.find((d) => d.id === docs.activeId) ?? null;
  const labels = style.flags.toolbarLabels;
  const canSave = active?.kind === "text";

  const openFolder = async () => {
    const folder = await openFolderDialog();
    if (folder) { setWorkspace(folder); setExplorer(true); }
  };

  return (
    <div className="toolbar glass" role="toolbar" aria-label="Primary actions">
      <div className="toolbar-group">
        <IconButton title="New document (Ctrl+N)" label={labels ? "New" : undefined} onClick={() => docs.newDoc()}><FilePlus2 size={16} /></IconButton>
        <IconButton title="Open files (Ctrl+O)" label={labels ? "Open" : undefined} onClick={() => void docs.openDialog()}><FolderOpen size={16} /></IconButton>
        <IconButton title="Open folder (Ctrl+Shift+O)" label={labels ? "Folder" : undefined} onClick={() => void openFolder()}><PanelLeft size={16} /></IconButton>
      </div>
      <div className="toolbar-sep" />
      <div className="toolbar-group">
        <IconButton title="Save (Ctrl+S)" label={labels ? "Save" : undefined} disabled={!canSave} onClick={() => active && void docs.save(active.id)}><Save size={16} /></IconButton>
        <IconButton title="Save As (Ctrl+Shift+S)" label={labels ? "Save As" : undefined} disabled={!canSave} onClick={() => active && void docs.saveAs(active.id)}><SaveAll size={16} /></IconButton>
        <IconButton title="Find / Replace (Ctrl+F / Ctrl+H)" label={labels ? "Find" : undefined} disabled={active?.kind !== "text"} onClick={() => editorBridge.openFind(false)}><Search size={16} /></IconButton>
      </div>
      <div className="toolbar-spacer" />
      <div className="toolbar-group">
        <IconButton title="Toggle line numbers" active={lineNumbers} onClick={() => updateSettings({ lineNumbers: !lineNumbers })}><ListOrdered size={16} /></IconButton>
        <IconButton title="Toggle word wrap" active={wrap} onClick={() => updateSettings({ wordWrap: !wrap })}><WrapText size={16} /></IconButton>
        <IconButton title="Toggle explorer" active={explorerVisible && style.flags.explorerAllowed} disabled={!style.flags.explorerAllowed} onClick={() => setExplorer(!explorerVisible)}><Type size={16} className="hidden" /><PanelLeft size={16} /></IconButton>
        <IconButton title="Focus mode" onClick={() => updateSettings({ style: "focus" })}><Focus size={16} /></IconButton>
        <IconButton title="Command palette (Ctrl+Shift+P)" label={labels ? "Commands" : undefined} onClick={() => setPalette(true)}><Command size={16} /></IconButton>
        <IconButton title="Settings" onClick={() => setSettings(true)}><Settings2 size={16} /></IconButton>
      </div>
    </div>
  );
}
