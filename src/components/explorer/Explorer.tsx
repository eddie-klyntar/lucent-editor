import { useCallback, useEffect, useState } from "react";
import { ChevronDown, ChevronRight, File, Folder, FolderOpen, RefreshCw, X } from "lucide-react";
import type { DirEntry } from "../../types";
import { backend } from "../../services/backend";
import { useUiStore } from "../../state/uiStore";
import { useDocsStore } from "../../state/docsStore";
import { useSettingsStore } from "../../state/settingsStore";
import { fileName } from "../../utils/format";
import { errMessage } from "../../utils/errors";

function TreeNode({ entry, depth }: { entry: DirEntry; depth: number }) {
  const [open, setOpen] = useState(false);
  const [children, setChildren] = useState<DirEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const excluded = useSettingsStore((s) => s.settings.excludedFolders);
  const openPath = useDocsStore((s) => s.openPath);

  const toggle = async () => {
    if (!entry.isDir) { void openPath(entry.path); return; }
    if (entry.isSymlink) return; // never traverse links automatically
    const nextOpen = !open;
    setOpen(nextOpen);
    if (nextOpen && children === null) {
      try {
        const listing = await backend.listDir(entry.path, excluded);
        setChildren(listing.entries);
      } catch (e) {
        setError(errMessage(e));
      }
    }
  };

  return (
    <div className="tree-node">
      <button
        type="button" className="tree-row" style={{ paddingLeft: `${8 + depth * 14}px` }}
        onClick={() => void toggle()} title={entry.path}
      >
        {entry.isDir ? (open ? <ChevronDown size={13} /> : <ChevronRight size={13} />) : <span className="tree-spacer" />}
        {entry.isDir ? (open ? <FolderOpen size={14} /> : <Folder size={14} />) : <File size={14} />}
        <span className="tree-name">{entry.name}</span>
        {entry.isSymlink ? <span className="tree-link">link</span> : null}
      </button>
      {error ? <div className="tree-error" style={{ paddingLeft: `${22 + depth * 14}px` }}>{error}</div> : null}
      {open && children ? children.map((c) => <TreeNode key={c.path} entry={c} depth={depth + 1} />) : null}
      {open && children && children.length === 0 ? <div className="tree-empty" style={{ paddingLeft: `${22 + depth * 14}px` }}>empty</div> : null}
    </div>
  );
}

export function Explorer() {
  const workspace = useUiStore((s) => s.workspace);
  const setWorkspace = useUiStore((s) => s.setWorkspace);
  const setExplorer = useUiStore((s) => s.setExplorer);
  const excluded = useSettingsStore((s) => s.settings.excludedFolders);
  const [entries, setEntries] = useState<DirEntry[] | null>(null);
  const [filter, setFilter] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [tick, setTick] = useState(0);

  const refresh = useCallback(async () => {
    if (!workspace) return;
    setError(null);
    try {
      const listing = await backend.listDir(workspace, excluded);
      setEntries(listing.entries);
    } catch (e) {
      setError(errMessage(e));
      setEntries([]);
    }
  }, [workspace, excluded]);

  useEffect(() => { void refresh(); }, [refresh, tick]);

  const visible = (entries ?? []).filter((e) => !filter || e.name.toLowerCase().includes(filter.toLowerCase()));

  return (
    <aside className="explorer glass" aria-label="Workspace explorer">
      <div className="explorer-head">
        <span className="explorer-title" title={workspace ?? ""}>{workspace ? fileName(workspace) : "Explorer"}</span>
        <button type="button" className="icon-btn tiny" aria-label="Refresh" onClick={() => setTick((t) => t + 1)}><RefreshCw size={13} /></button>
        <button type="button" className="icon-btn tiny" aria-label="Close explorer" onClick={() => { setExplorer(false); setWorkspace(null); }}><X size={13} /></button>
      </div>
      <input className="explorer-filter" placeholder="Filter files…" value={filter} onChange={(e) => setFilter(e.target.value)} aria-label="Filter files" />
      <div className="explorer-tree">
        {!workspace ? <div className="explorer-empty">Open a folder to browse files.</div> : null}
        {error ? <div className="tree-error">{error}</div> : null}
        {visible.map((e) => <TreeNode key={e.path + tick} entry={e} depth={0} />)}
      </div>
    </aside>
  );
}
