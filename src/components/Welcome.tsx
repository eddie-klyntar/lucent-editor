import { FilePlus2, FolderOpen, Command, Binary } from "lucide-react";
import { useDocsStore } from "../state/docsStore";
import { useUiStore } from "../state/uiStore";
import { isTauri, openFolderDialog } from "../services/tauri";
import { backend } from "../services/backend";
import { browserBackend } from "../services/browserFallback";

export function Welcome() {
  const docs = useDocsStore();
  const ui = useUiStore();
  const native = isTauri();

  const openFolder = async () => {
    const f = await openFolderDialog();
    if (f) { ui.setWorkspace(f); ui.setExplorer(true); }
  };

  return (
    <div className="welcome">
      <div className="welcome-card glass-strong">
        <img src="/icons/app.svg" alt="" width={64} height={64} />
        <h1>LUCENT</h1>
        <p className="welcome-tag">Universal Text & Binary Editor</p>
        {!native ? (
          <p className="welcome-preview-note">
            Browser preview — the Rust file engine is not connected. Sample documents below are demo content; run the Tauri app to edit real files.
          </p>
        ) : null}
        <div className="welcome-actions">
          <button type="button" className="btn primary" onClick={() => docs.newDoc()}><FilePlus2 size={15} /> New document</button>
          <button type="button" className="btn" onClick={() => void docs.openDialog()} disabled={!native}><FolderOpen size={15} /> Open files</button>
          <button type="button" className="btn" onClick={() => void openFolder()} disabled={!native}><FolderOpen size={15} /> Open folder</button>
          <button type="button" className="btn" onClick={() => ui.setPalette(true)}><Command size={15} /> Commands</button>
        </div>
        {!native ? (
          <div className="welcome-samples">
            <span className="muted">Sample documents:</span>
            {browserBackend.demoPaths().map((p) => (
              <button key={p} type="button" className="btn" onClick={() => void docs.openPath(p)}>
                {p.endsWith(".bin") ? <Binary size={14} /> : <FilePlus2 size={14} />} {p.split("\\").pop()}
              </button>
            ))}
          </div>
        ) : null}
        <div className="welcome-keys">
          <span><kbd>Ctrl+N</kbd> new</span>
          <span><kbd>Ctrl+O</kbd> open</span>
          <span><kbd>Ctrl+S</kbd> save</span>
          <span><kbd>Ctrl+F</kbd> find</span>
          <span><kbd>Ctrl+Shift+P</kbd> commands</span>
        </div>
        <p className="welcome-foot muted">
          Any file opens: text in the editor, everything else in a safe read-only hex inspector.
          {!native ? " Recovery and session features use the browser preview store here." : ""}
        </p>
      </div>
    </div>
  );
}

export async function openRecent(paths: string[]) {
  const docs = useDocsStore.getState();
  for (const p of paths) {
    try { await docs.openPath(p); } catch { /* missing files are skipped */ }
  }
  void backend; // keep import used for future recent-list source
}
