import { useState } from "react";
import { Modal } from "../common/Modal";
import { useUiStore } from "../../state/uiStore";
import { useDocsStore, forceSave, largeConfirmChoice } from "../../state/docsStore";
import { backend } from "../../services/backend";
import { editorBridge } from "../../editor/bridge";
import { SUPPORTED_ENCODINGS } from "../../constants";
import { formatBytes } from "../../utils/format";
import { errMessage } from "../../utils/errors";
import type { RecoveryEntry } from "../../types";

export function Dialogs() {
  const dialog = useUiStore((s) => s.dialog);
  const setDialog = useUiStore((s) => s.setDialog);
  const toast = useUiStore((s) => s.toast);
  const docs = useDocsStore();
  if (!dialog) return null;

  if (dialog.type === "confirm") {
    return (
      <Modal title={dialog.title} onClose={() => dialog.resolve(null)}
        footer={dialog.actions.map((a) => (
          <button key={a.id} type="button" className={`btn ${a.kind ?? ""}`} onClick={() => dialog.resolve(a.id)}>{a.label}</button>
        ))}>
        <p className="dialog-body-text">{dialog.body}</p>
      </Modal>
    );
  }

  if (dialog.type === "goto") {
    return <GotoDialog onClose={() => setDialog(null)} />;
  }

  if (dialog.type === "encoding") {
    const doc = docs.textDoc(dialog.docId);
    if (!doc) { setDialog(null); return null; }
    const isReopen = dialog.mode === "reopen";
    return (
      <Modal title={isReopen ? "Reopen with Encoding" : "Convert / Save As"} onClose={() => setDialog(null)} wide>
        <p className="dialog-body-text">
          {isReopen
            ? "Re-decode the file from disk with a different encoding. Unsaved edits are discarded after confirmation."
            : "Choose a target encoding. If a character cannot be represented, the save is refused — nothing is silently lost. Saving a converted copy leaves the original untouched."}
        </p>
        <div className="encoding-grid">
          {SUPPORTED_ENCODINGS.map((e) => (
            <button
              key={e.label} type="button"
              className={`encoding-option${e.label === doc.encoding ? " active" : ""}`}
              onClick={async () => {
                setDialog(null);
                if (isReopen) {
                  if (!doc.path) return;
                  if (doc.dirty) {
                    const c = await useUiStore.getState().confirm("Discard unsaved edits?", "Reopening re-reads the file from disk.", [
                      { id: "ok", label: "Reopen", kind: "primary" }, { id: "cancel", label: "Cancel" },
                    ]);
                    if (c !== "ok") return;
                  }
                  try {
                    const p = await backend.openWithEncoding(doc.path, e.label);
                    useDocsStore.setState((s) => ({
                      docs: s.docs.map((d) => d.id === doc.id && d.kind === "text"
                        ? { ...d, content: p.content, encoding: p.encoding, bom: p.bom, exact: p.exact, confidence: p.confidence, eol: p.lineEnding ?? d.eol, mixedEol: p.mixedEol, meta: p.meta, dirty: false, lossyAck: false }
                        : d),
                    }));
                    toast(p.exact ? "success" : "warning", `Reopened as ${e.name}${p.exact ? "" : " (lossy — read-only until converted)"}.`);
                  } catch (err) {
                    toast("error", `Reopen failed: ${errMessage(err)}`);
                  }
                } else {
                  docs.convertLossy(doc.id);
                  useDocsStore.setState((s) => ({ docs: s.docs.map((d) => d.id === doc.id && d.kind === "text" ? { ...d, encoding: e.label } : d) }));
                  const ok = await useDocsStore.getState().saveAs(doc.id);
                  if (ok) toast("success", `Converted copy saved as ${e.name}.`);
                }
              }}
            >
              <span>{e.name}</span>
              <small>{e.label}</small>
            </button>
          ))}
        </div>
      </Modal>
    );
  }

  if (dialog.type === "large") {
    return (
      <Modal title="Large file" onClose={() => setDialog(null)}
        footer={[
          <button key="paged" type="button" className="btn primary" onClick={() => { largeConfirmChoice(dialog.path, dialog.meta, dialog.info, "paged"); setDialog(null); }}>Open paged preview</button>,
          <button key="full" type="button" className="btn" onClick={() => { largeConfirmChoice(dialog.path, dialog.meta, dialog.info, "full"); setDialog(null); }}>Load fully (may be slow)</button>,
          <button key="cancel" type="button" className="btn" onClick={() => setDialog(null)}>Cancel</button>,
        ]}>
        <p className="dialog-body-text">
          “{dialog.path}” is {formatBytes(dialog.meta.size)}. The paged preview is read-only and uses bounded reads; a full load enables editing with reduced highlighting.
        </p>
      </Modal>
    );
  }

  if (dialog.type === "lossy") {
    const doc = docs.textDoc(dialog.docId);
    if (!doc) { setDialog(null); return null; }
    return (
      <Modal title="Lossy decode — protected file" onClose={() => setDialog(null)}
        footer={[
          <button key="saveas" type="button" className="btn primary" onClick={() => { setDialog(null); void docs.saveAs(doc.id); }}>Save As converted copy</button>,
          <button key="convert" type="button" className="btn danger" onClick={() => { docs.convertLossy(doc.id); setDialog(null); toast("warning", "Conversion accepted. Saving will overwrite the original with replacement characters where bytes were invalid."); }}>Convert & enable editing</button>,
          <button key="cancel" type="button" className="btn" onClick={() => setDialog(null)}>Cancel</button>,
        ]}>
        <p className="dialog-body-text">
          Some bytes in this file could not be decoded exactly and are shown as replacement characters. Overwriting the original now would destroy those bytes. Save a converted copy, or explicitly accept the conversion.
        </p>
      </Modal>
    );
  }

  if (dialog.type === "conflict") {
    const doc = docs.textDoc(dialog.docId);
    if (!doc) { setDialog(null); return null; }
    return (
      <Modal title="File changed on disk" onClose={() => setDialog(null)}
        footer={[
          <button key="reload" type="button" className="btn" onClick={() => { setDialog(null); void docs.reload(doc.id); }}>Reload theirs</button>,
          <button key="keep" type="button" className="btn danger" onClick={() => { setDialog(null); void forceSave(doc.id); }}>Keep my version</button>,
          <button key="saveas" type="button" className="btn primary" onClick={() => { setDialog(null); void docs.saveAs(doc.id); }}>Save As…</button>,
          <button key="cancel" type="button" className="btn" onClick={() => setDialog(null)}>Cancel</button>,
        ]}>
        <p className="dialog-body-text">
          “{doc.name}” was modified by another program since you opened it. LUCENT will not silently overwrite those changes.
        </p>
      </Modal>
    );
  }

  if (dialog.type === "recovery") {
    return <RecoveryDialog entries={dialog.entries} onClose={() => setDialog(null)} />;
  }

  return null;
}

function GotoDialog({ onClose }: { onClose: () => void }) {
  const [value, setValue] = useState("");
  const submit = () => {
    const n = parseInt(value, 10);
    if (Number.isFinite(n) && n > 0) { editorBridge.gotoLine(n); onClose(); }
  };
  return (
    <Modal title="Go to Line" onClose={onClose}
      footer={[<button key="go" type="button" className="btn primary" onClick={submit}>Go</button>]}>
      <input
        autoFocus className="dialog-input" placeholder="Line number" aria-label="Line number"
        value={value} onChange={(e) => setValue(e.target.value)}
        onKeyDown={(e) => { if (e.key === "Enter") submit(); }}
      />
    </Modal>
  );
}

function RecoveryDialog({ entries, onClose }: { entries: RecoveryEntry[]; onClose: () => void }) {
  const docs = useDocsStore();
  const toast = useUiStore((s) => s.toast);
  const [list, setList] = useState(entries);
  return (
    <Modal title="Recover unsaved work" onClose={onClose} wide
      footer={[
        <button key="all" type="button" className="btn danger" onClick={async () => { await backend.discardAllRecovery(); setList([]); onClose(); toast("info", "Recovery data discarded."); }}>Discard all</button>,
        <button key="done" type="button" className="btn" onClick={onClose}>Later</button>,
      ]}>
      <p className="dialog-body-text">LUCENT found recovery snapshots from a previous session. Restore them as unsaved documents, or discard them.</p>
      <div className="recovery-list">
        {list.length === 0 ? <div className="palette-empty">Nothing to recover.</div> : null}
        {list.map((e) => (
          <div key={e.meta.id} className="recovery-row">
            <div className="recovery-info">
              <strong>{e.meta.name}</strong>
              <small>{e.meta.originalPath ?? "untitled"} · {formatBytes(e.size)} · {new Date(e.meta.savedAtMs).toLocaleString()}</small>
            </div>
            <button type="button" className="btn primary" onClick={async () => {
              const snap = await backend.readRecovery(e.meta.id);
              docs.restoreRecovered(snap.meta, snap.content);
              setList((l) => l.filter((x) => x.meta.id !== e.meta.id));
              toast("success", `Restored ${e.meta.name} as an unsaved document.`);
            }}>Restore</button>
            <button type="button" className="btn" onClick={async () => {
              await backend.discardRecovery(e.meta.id);
              setList((l) => l.filter((x) => x.meta.id !== e.meta.id));
            }}>Discard</button>
          </div>
        ))}
      </div>
    </Modal>
  );
}
