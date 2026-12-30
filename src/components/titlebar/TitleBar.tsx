import { Copy, Minus, Square, X } from "lucide-react";
import { useDocsStore } from "../../state/docsStore";
import { useUiStore } from "../../state/uiStore";
import { isTauri, windowControls } from "../../services/tauri";

export function TitleBar() {
  const active = useDocsStore((s) => s.docs.find((d) => d.id === s.activeId) ?? null);
  const workspace = useUiStore((s) => s.workspace);
  const native = isTauri();
  const title = active
    ? `${active.dirty && active.kind === "text" ? "● " : ""}${active.name}`
    : "LUCENT";
  const sub = active?.path ?? workspace ?? "Universal Text & Binary Editor";

  return (
    <header className="titlebar glass" data-tauri-drag-region>
      <div className="titlebar-brand" data-tauri-drag-region>
        <img src="/icons/app.svg" alt="" width={20} height={20} draggable={false} />
        <span className="brand-name" data-tauri-drag-region>LUCENT</span>
      </div>
      <div className="titlebar-doc" data-tauri-drag-region>
        <span className="doc-title" data-tauri-drag-region>{title}</span>
        <span className="doc-sub" data-tauri-drag-region>{sub}</span>
      </div>
      <div className="titlebar-controls">
        <button type="button" className="win-btn" aria-label="Minimize" disabled={!native} onClick={() => void windowControls.minimize()}><Minus size={14} /></button>
        <button type="button" className="win-btn" aria-label="Maximize or restore" disabled={!native} onClick={() => void windowControls.toggleMaximize()}>
          <Square size={12} className="max-icon" /><Copy size={12} className="restore-icon" />
        </button>
        <button type="button" className="win-btn close" aria-label="Close window" disabled={!native} onClick={() => void windowControls.close()}><X size={15} /></button>
      </div>
    </header>
  );
}
