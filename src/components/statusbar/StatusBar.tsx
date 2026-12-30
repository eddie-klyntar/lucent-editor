import { useEffect, useState } from "react";
import { AlertTriangle, RefreshCw } from "lucide-react";
import { useDocsStore, forceSave } from "../../state/docsStore";
import { useSettingsStore } from "../../state/settingsStore";
import { useUiStore } from "../../state/uiStore";
import { editorBridge } from "../../editor/bridge";
import { detectLanguage, languageLabel, LANGUAGES } from "../../editor/languages";
import { Menu } from "../common/Menu";
import { SUPPORTED_ENCODINGS, EOL_OPTIONS } from "../../constants";
import { formatBytes } from "../../utils/format";
import { backend } from "../../services/backend";
import { errMessage } from "../../utils/errors";
import type { Eol } from "../../types";

export function StatusBar() {
  const docs = useDocsStore();
  const settings = useSettingsStore((s) => s.settings);
  const ui = useUiStore();
  const active = docs.docs.find((d) => d.id === docs.activeId) ?? null;
  const [cursor, setCursor] = useState({ line: 1, col: 1, sel: 0 });

  useEffect(() => {
    const t = window.setInterval(() => setCursor(editorBridge.cursor()), 250);
    return () => window.clearInterval(t);
  }, []);

  if (!active) {
    return (
      <footer className="statusbar glass">
        <span className="status-seg">Ready</span>
        <span className="status-spacer" />
        <span className="status-seg muted">{settings.theme} · {settings.style}</span>
      </footer>
    );
  }

  if (active.kind !== "text") {
    return (
      <footer className="statusbar glass">
        <span className="status-seg ro">Read-only inspection</span>
        <span className="status-seg">{formatBytes(active.meta.size)}</span>
        <span className="status-spacer" />
        <span className="status-seg muted">{active.kind === "binary" ? (active.hint ?? "Binary") : "Paged text preview"}</span>
      </footer>
    );
  }

  const langId = active.languageOverride ?? detectLanguage(active.name);
  const lossy = !active.exact && !active.lossyAck;

  const reopen = async (encoding: string) => {
    if (!active.path) return;
    try {
      const p = await backend.openWithEncoding(active.path, encoding);
      useDocsStore.setState((s) => ({
        docs: s.docs.map((d) => d.id === active.id && d.kind === "text"
          ? { ...d, content: p.content, encoding: p.encoding, bom: p.bom, exact: p.exact, confidence: p.confidence, eol: p.lineEnding ?? d.eol, mixedEol: p.mixedEol, meta: p.meta, dirty: false, lossyAck: false }
          : d),
      }));
      ui.toast(p.exact ? "success" : "warning", p.exact ? `Reopened as ${encoding}.` : `Reopened as ${encoding} (lossy — read-only until converted).`);
    } catch (e) {
      ui.toast("error", `Reopen failed: ${errMessage(e)}`);
    }
  };

  return (
    <footer className="statusbar glass">
      <button type="button" className="status-seg clickable" onClick={() => ui.setDialog({ type: "goto" })} title="Go to line (Ctrl+G)">
        Ln {cursor.line}, Col {cursor.col}{cursor.sel > 0 ? ` (${cursor.sel} sel)` : ""}
      </button>
      <Menu
        title="Language"
        trigger={<span className="status-seg clickable">{languageLabel(langId)}</span>}
        items={LANGUAGES.map((l) => ({ id: l.id, label: l.label, active: l.id === langId }))}
        onPick={(id) => docs.setLanguage(active.id, id === "plain" ? null : id)}
      />
      <Menu
        title="Encoding"
        trigger={<span className={`status-seg clickable${lossy ? " warn" : ""}`}>{active.encoding.toUpperCase()}{active.bom ? " BOM" : ""}{active.confidence === "heuristic" ? " (guess)" : ""}</span>}
        items={[
          ...SUPPORTED_ENCODINGS.map((e) => ({ id: `reopen:${e.label}`, label: `Reopen as ${e.name}`, active: e.label === active.encoding })),
          { id: "convert", label: "Convert / Save As…", hint: "explicit" },
          { id: "bom", label: active.bom ? "Remove BOM on save" : "Add BOM on save" },
        ]}
        onPick={(id) => {
          if (id === "bom") { docs.setBom(active.id, !active.bom); return; }
          if (id === "convert") { ui.setDialog({ type: "encoding", mode: "convert", docId: active.id }); return; }
          if (id.startsWith("reopen:")) void reopen(id.slice(7));
        }}
      />
      <Menu
        title="Line endings"
        trigger={<span className="status-seg clickable">{active.eol.toUpperCase()}{active.mixedEol ? " (mixed)" : ""}</span>}
        items={EOL_OPTIONS.map((e) => ({ id: e.value, label: e.label, active: e.value === active.eol }))}
        onPick={(id) => docs.setEol(active.id, id as Eol)}
      />
      {lossy ? <span className="status-seg warn"><AlertTriangle size={12} /> lossy · read-only</span> : null}
      {active.large ? <span className="status-seg">large-file mode</span> : null}
      {active.meta?.readonly ? <span className="status-seg warn">file read-only</span> : null}
      <span className="status-spacer" />
      {active.externalChanged ? (
        <>
          <span className="status-seg warn"><AlertTriangle size={12} /> changed on disk</span>
          <button type="button" className="status-seg clickable" onClick={() => void docs.reload(active.id)}><RefreshCw size={12} /> Reload</button>
          <button type="button" className="status-seg clickable" onClick={() => void forceSave(active.id)}>Keep mine</button>
          <button type="button" className="status-seg clickable" onClick={() => void docs.saveAs(active.id)}>Save As</button>
        </>
      ) : null}
      <span className="status-seg">{active.dirty ? "Modified" : "Saved"}</span>
      {active.meta ? <span className="status-seg muted">{formatBytes(active.meta.size)}</span> : null}
    </footer>
  );
}
