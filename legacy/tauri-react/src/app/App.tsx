import { useEffect } from "react";
import { TitleBar } from "../components/titlebar/TitleBar";
import { Toolbar } from "../components/toolbar/Toolbar";
import { TabStrip } from "../components/tabs/TabStrip";
import { Explorer } from "../components/explorer/Explorer";
import { EditorPane } from "../components/editor/EditorPane";
import { BinaryViewer } from "../components/binary-viewer/BinaryViewer";
import { PagedTextViewer } from "../components/binary-viewer/PagedTextViewer";
import { StatusBar } from "../components/statusbar/StatusBar";
import { CommandPalette } from "../components/command-palette/CommandPalette";
import { SettingsPanel } from "../components/settings/SettingsPanel";
import { Dialogs } from "../components/dialogs/Dialogs";
import { Toasts } from "../components/common/Toasts";
import { Welcome } from "../components/Welcome";
import { useDocsStore } from "../state/docsStore";
import { useSettingsStore } from "../state/settingsStore";
import { useUiStore } from "../state/uiStore";
import { getStyle } from "../styles/styles";
import { backend } from "../services/backend";
import { isTauri, windowControls } from "../services/tauri";
import { installShortcuts } from "./shortcuts";
import { errMessage } from "../utils/errors";
import { Minimize2 } from "lucide-react";

export function App() {
  const activeId = useDocsStore((s) => s.activeId);
  const activeKind = useDocsStore((s) => s.docs.find((d) => d.id === s.activeId)?.kind ?? null);
  const binaryDoc = useDocsStore((s) => {
    const d = s.docs.find((item) => item.id === s.activeId);
    return d?.kind === "binary" ? d : null;
  });
  const pagedDoc = useDocsStore((s) => {
    const d = s.docs.find((item) => item.id === s.activeId);
    return d?.kind === "paged" ? d : null;
  });
  const settings = useSettingsStore((s) => s.settings);
  const loaded = useSettingsStore((s) => s.loaded);
  const explorerVisible = useUiStore((s) => s.explorerVisible);
  const workspace = useUiStore((s) => s.workspace);
  const busy = useUiStore((s) => s.busy);
  const style = getStyle(settings.style);

  // Bootstrap: settings, session, recovery.
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      await useSettingsStore.getState().init();
      const s = useSettingsStore.getState().settings;
      useUiStore.getState().setExplorer(s.explorerVisible);
      try {
        const entries = await backend.listRecovery();
        if (!cancelled && entries.length > 0) useUiStore.getState().setDialog({ type: "recovery", entries });
      } catch { /* recovery is best-effort */ }
      if (s.restoreSession) {
        try {
          const session = await backend.loadSession();
          if (!cancelled) {
            if (session.workspace) useUiStore.getState().setWorkspace(session.workspace);
            for (const p of session.paths) await useDocsStore.getState().openPath(p);
            if (session.active) {
              const match = useDocsStore.getState().docs.find((d) => d.path === session.active);
              if (match) useDocsStore.getState().setActive(match.id);
            }
          }
        } catch { /* session restore is best-effort */ }
      }
    })();
    return () => { cancelled = true; };
  }, []);

  // Shortcuts.
  useEffect(() => installShortcuts(), []);

  // Native close guard + drag-drop.
  useEffect(() => {
    let unClose: (() => void) | undefined;
    let unDrop: (() => void) | undefined;
    void windowControls.onCloseRequested(async () => {
      const st = useDocsStore.getState();
      const dirty = st.docs.some((d) => d.kind === "text" && d.dirty);
      if (!dirty) return true;
      const choice = await useUiStore.getState().confirm(
        "Close LUCENT?", "Some documents have unsaved changes.",
        [
          { id: "save", label: "Save all & close", kind: "primary" },
          { id: "discard", label: "Discard & close", kind: "danger" },
          { id: "cancel", label: "Cancel" },
        ],
      );
      if (choice === "save") {
        for (const d of st.docs) if (d.kind === "text" && d.dirty) {
          const ok = await st.save(d.id);
          if (!ok) return false;
        }
        return true;
      }
      return choice === "discard";
    }).then((un) => { unClose = un; });
    void windowControls.onDragDrop((paths) => {
      for (const p of paths) void useDocsStore.getState().openPath(p);
    }).then((un) => { unDrop = un; });
    return () => { unClose?.(); unDrop?.(); };
  }, []);

  // Recovery snapshots (debounced per document).
  useEffect(() => {
    const timers = new Map<string, number>();
    const unsub = useDocsStore.subscribe((state, prev) => {
      if (!useSettingsStore.getState().settings.recoveryEnabled) return;
      for (const d of state.docs) {
        if (d.kind !== "text") continue;
        const before = prev.docs.find((x) => x.id === d.id);
        const changed = !before || (before.kind === "text" && before.content !== d.content);
        if (!changed) continue;
        if (d.dirty) {
          const old = timers.get(d.id);
          if (old) window.clearTimeout(old);
          timers.set(d.id, window.setTimeout(() => {
            void backend.writeRecovery({
              id: d.id, name: d.name, originalPath: d.path, encoding: d.encoding,
              bom: d.bom, lineEnding: d.eol, savedAtMs: 0,
            }, d.content).catch(() => {});
          }, 2000));
        }
      }
      for (const p of prev.docs) {
        if (!state.docs.some((d) => d.id === p.id)) {
          const t = timers.get(p.id);
          if (t) window.clearTimeout(t);
          timers.delete(p.id);
        }
      }
    });
    return () => { unsub(); timers.forEach((t) => window.clearTimeout(t)); };
  }, []);

  // Session persistence (paths only).
  useEffect(() => {
    let timer: number | null = null;
    const unsub = useDocsStore.subscribe((state) => {
      if (timer) window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        const paths = state.docs.map((d) => d.path).filter((p): p is string => !!p);
        const activeDoc = state.docs.find((d) => d.id === state.activeId);
        void backend.saveSession({
          paths, active: activeDoc?.path ?? null,
          workspace: useUiStore.getState().workspace,
        }).catch(() => {});
      }, 600);
    });
    return () => { unsub(); if (timer) window.clearTimeout(timer); };
  }, []);

  // External-change checks on window focus.
  useEffect(() => {
    const check = async () => {
      if (!useSettingsStore.getState().settings.checkExternalChanges) return;
      const st = useDocsStore.getState();
      for (const d of st.docs) {
        if (d.kind !== "text" || !d.path || !d.meta || d.meta.mtimeMs === null) continue;
        try {
          const insp = await backend.inspectFile(d.path);
          const changed = insp.meta.mtimeMs !== d.meta.mtimeMs || insp.meta.size !== d.meta.size;
          if (!changed) continue;
          if (!d.dirty) {
            useUiStore.getState().toast("info", `${d.name} changed on disk.`, { label: "Reload", run: () => void useDocsStore.getState().reload(d.id) });
          } else {
            st.markExternal(d.id, true);
            useUiStore.getState().toast("warning", `${d.name} changed on disk while you have unsaved edits.`);
          }
        } catch (e) {
          if (String(errMessage(e)).toLowerCase().includes("not found")) {
            st.markExternal(d.id, true);
          }
        }
      }
    };
    const onFocus = () => void check();
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, []);

  const showExplorer = explorerVisible && style.flags.explorerAllowed && (!!workspace || !isTauri());

  return (
    <div className="app-shell">
      <TitleBar />
      {style.flags.toolbar ? <Toolbar /> : null}
      <TabStrip />
      <div className="workspace">
        {showExplorer ? <Explorer /> : null}
        <main className="workspace-main">
          {activeKind === null ? <Welcome /> : null}
          {activeKind === "text" && activeId ? <EditorPane key={activeId} docId={activeId} /> : null}
          {binaryDoc ? <BinaryViewer key={binaryDoc.id} doc={binaryDoc} /> : null}
          {pagedDoc ? <PagedTextViewer key={pagedDoc.id} doc={pagedDoc} /> : null}
        </main>
      </div>
      {style.flags.status ? <StatusBar /> : null}
      {settings.style === "focus" ? (
        <button type="button" className="focus-exit glass" onClick={() => useSettingsStore.getState().update({ style: "balanced" })}>
          <Minimize2 size={14} /> Exit focus
        </button>
      ) : null}
      {busy ? <div className="busy glass-strong" role="status">{busy}</div> : null}
      <CommandPalette />
      <SettingsPanel />
      <Dialogs />
      <Toasts />
      {!loaded ? <div className="boot-scrim">Loading LUCENT…</div> : null}
    </div>
  );
}
