import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { ChevronFirst, ChevronLast, ChevronLeft, ChevronRight, Copy, Search, X } from "lucide-react";
import type { BinaryDocState } from "../../types";
import { backend } from "../../services/backend";
import { copyText } from "../../services/tauri";
import { useUiStore } from "../../state/uiStore";
import { BINARY_PAGE_LEN } from "../../constants";
import { asciiChar, byteHex, bytesToAscii, bytesToHex, chunkRows, formatOffset, parseHexNeedle, asciiNeedle, parseOffset } from "../../utils/hex";
import { formatBytes } from "../../utils/format";
import { errMessage } from "../../utils/errors";
import { uid } from "../../utils/uid";

export function BinaryViewer({ doc }: { doc: BinaryDocState }) {
  const [offset, setOffset] = useState(0);
  const [bytes, setBytes] = useState<Uint8Array>(new Uint8Array());
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [jump, setJump] = useState("");
  const [query, setQuery] = useState("");
  const [mode, setMode] = useState<"hex" | "ascii">("hex");
  const [searching, setSearching] = useState(false);
  const [hit, setHit] = useState<number | null>(null);
  const [sel, setSel] = useState<[number, number] | null>(null);
  const dragging = useRef(false);
  const toast = useUiStore((s) => s.toast);

  const pageCount = Math.max(1, Math.ceil(doc.meta.size / BINARY_PAGE_LEN));
  const pageIndex = Math.floor(offset / BINARY_PAGE_LEN);

  const load = useCallback(async (off: number) => {
    setLoading(true); setError(null);
    try {
      const data = await backend.readRange(doc.path!, off, BINARY_PAGE_LEN);
      setBytes(data);
      setOffset(off);
      setSel(null);
    } catch (e) {
      setError(errMessage(e));
    } finally {
      setLoading(false);
    }
  }, [doc.path]);

  useEffect(() => { void load(0); }, [load]);

  const rows = useMemo(() => chunkRows(bytes, offset, 16), [bytes, offset]);

  const goPage = (idx: number) => {
    const clamped = Math.min(Math.max(0, idx), pageCount - 1);
    void load(clamped * BINARY_PAGE_LEN);
  };

  const doJump = () => {
    const n = parseOffset(jump);
    if (n === null) { toast("warning", "Enter a decimal or 0x hexadecimal offset."); return; }
    if (n >= doc.meta.size) { toast("warning", "Offset is beyond end of file."); return; }
    void load(Math.floor(n / BINARY_PAGE_LEN) * BINARY_PAGE_LEN);
    setHit(n);
  };

  const doSearch = async (forward: boolean) => {
    const needle = mode === "hex" ? parseHexNeedle(query) : asciiNeedle(query);
    if (!needle || needle.length === 0) { toast("warning", mode === "hex" ? "Invalid hex sequence." : "Enter text to search."); return; }
    setSearching(true);
    const id = Date.now() % 1_000_000_000;
    try {
      const from = forward ? (hit !== null ? hit + 1 : offset) : (hit !== null ? hit : offset);
      const found = await backend.searchBytes(doc.path!, needle, from, forward, true, id);
      if (found === null) { toast("info", "No matches found."); setHit(null); return; }
      setHit(found);
      void load(Math.floor(found / BINARY_PAGE_LEN) * BINARY_PAGE_LEN);
    } catch (e) {
      if (!String(errMessage(e)).includes("cancelled")) toast("error", `Search failed: ${errMessage(e)}`);
    } finally {
      setSearching(false);
    }
  };

  const selectedBytes = (): Uint8Array => {
    if (!sel) return bytes;
    const [a, b] = sel[0] <= sel[1] ? sel : [sel[1], sel[0]];
    const start = Math.max(0, a - offset);
    const end = Math.min(bytes.length, b - offset + 1);
    return bytes.slice(start, Math.max(start, end));
  };

  const copyHex = async () => { await copyText(bytesToHex(selectedBytes())); toast("success", "Copied hex."); };
  const copyAscii = async () => { await copyText(bytesToAscii(selectedBytes())); toast("success", "Copied printable preview."); };

  const byteIndex = (rowOff: number, col: number) => rowOff + col;
  const inSel = (abs: number) => {
    if (!sel) return false;
    const [a, b] = sel[0] <= sel[1] ? sel : [sel[1], sel[0]];
    return abs >= a && abs <= b;
  };

  return (
    <div
      className="binary-viewer" tabIndex={0}
      onKeyDown={(e) => {
        if (e.key === "PageDown") { e.preventDefault(); goPage(pageIndex + 1); }
        if (e.key === "PageUp") { e.preventDefault(); goPage(pageIndex - 1); }
        if (e.key === "Home" && e.ctrlKey) { e.preventDefault(); goPage(0); }
        if (e.key === "End" && e.ctrlKey) { e.preventDefault(); goPage(pageCount - 1); }
      }}
      onMouseUp={() => { dragging.current = false; }}
    >
      <div className="binary-head glass">
        <span className="ro-badge">Binary · Read-only inspection</span>
        <span className="binary-meta">{doc.hint ?? "Unknown format"} · {formatBytes(doc.meta.size)} · {doc.path}</span>
      </div>

      <div className="binary-controls glass">
        <div className="bin-nav">
          <button type="button" className="icon-btn" aria-label="First page" onClick={() => goPage(0)}><ChevronFirst size={15} /></button>
          <button type="button" className="icon-btn" aria-label="Previous page" onClick={() => goPage(pageIndex - 1)}><ChevronLeft size={15} /></button>
          <span className="page-label">Page {pageIndex + 1} / {pageCount}</span>
          <button type="button" className="icon-btn" aria-label="Next page" onClick={() => goPage(pageIndex + 1)}><ChevronRight size={15} /></button>
          <button type="button" className="icon-btn" aria-label="Last page" onClick={() => goPage(pageCount - 1)}><ChevronLast size={15} /></button>
        </div>
        <div className="bin-jump">
          <input
            value={jump} placeholder="Jump to offset (0x… or decimal)" aria-label="Jump to offset"
            onChange={(e) => setJump(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") doJump(); }}
          />
          <button type="button" className="btn" onClick={doJump}>Go</button>
        </div>
        <div className="bin-search">
          <select value={mode} onChange={(e) => setMode(e.target.value as "hex" | "ascii")} aria-label="Search mode">
            <option value="hex">Hex</option>
            <option value="ascii">ASCII</option>
          </select>
          <input
            value={query} placeholder={mode === "hex" ? "89 50 4E 47" : "text…"} aria-label="Search bytes"
            onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") void doSearch(true); }}
          />
          <button type="button" className="icon-btn" aria-label="Search forward" disabled={searching} onClick={() => void doSearch(true)}><Search size={14} /></button>
          <button type="button" className="btn" disabled={searching} onClick={() => void doSearch(false)}>Prev</button>
          {hit !== null ? <span className="hit-label">@ 0x{formatOffset(hit)}</span> : null}
          {searching ? <button type="button" className="icon-btn" aria-label="Cancel search" onClick={() => void backend.cancelSearch(Date.now() % 1_000_000_000)}><X size={14} /></button> : null}
        </div>
        <div className="bin-copy">
          <button type="button" className="btn" onClick={() => void copyHex()}><Copy size={13} /> Hex</button>
          <button type="button" className="btn" onClick={() => void copyAscii()}><Copy size={13} /> ASCII</button>
        </div>
      </div>

      {error ? <div className="pane-banner error">{error}</div> : null}
      {loading ? <div className="pane-banner info">Loading page…</div> : null}
      {!loading && !error && bytes.length === 0 ? <div className="pane-banner info">Empty file — no bytes to display.</div> : null}

      <div className="hex-grid" role="grid" aria-label="Hex bytes">
        <div className="hex-row hex-header" role="row">
          <span className="hex-offset">Offset</span>
          <span className="hex-cells">{Array.from({ length: 16 }, (_, i) => <span key={i} className="hex-cell head">{i.toString(16).toUpperCase().padStart(2, "0")}</span>)}</span>
          <span className="hex-ascii head">ASCII</span>
        </div>
        {rows.map((row) => (
          <div className="hex-row" role="row" key={row.offset}>
            <span className="hex-offset">{formatOffset(row.offset)}</span>
            <span className="hex-cells">
              {Array.from({ length: 16 }, (_, col) => {
                const b = row.bytes[col];
                if (b === undefined) return <span key={col} className="hex-cell empty" />;
                const abs = byteIndex(row.offset, col);
                const isHit = hit !== null && abs >= hit && abs < hit + (mode === "hex" ? (parseHexNeedle(query)?.length ?? 1) : query.length || 1);
                return (
                  <span
                    key={col} role="gridcell"
                    className={`hex-cell${inSel(abs) ? " sel" : ""}${isHit ? " hit" : ""}${b === 0 ? " zero" : ""}`}
                    onMouseDown={() => { dragging.current = true; setSel([abs, abs]); }}
                    onMouseEnter={() => { if (dragging.current && sel) setSel([sel[0], abs]); }}
                    title={`0x${formatOffset(abs)} = ${b} (${asciiChar(b)})`}
                  >
                    {byteHex(b)}
                  </span>
                );
              })}
            </span>
            <span className="hex-ascii">
              {row.bytes.map((b, i) => (
                <span key={i} className={inSel(byteIndex(row.offset, i)) ? "sel" : ""}>{asciiChar(b)}</span>
              ))}
            </span>
          </div>
        ))}
      </div>
      <div className="binary-foot">
        Showing bytes {formatOffset(offset)}–{formatOffset(offset + bytes.length)} of {formatOffset(doc.meta.size)} · drag to select bytes · this view never modifies the file.
      </div>
    </div>
  );
}
