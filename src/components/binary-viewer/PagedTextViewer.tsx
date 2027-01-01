import { useCallback, useEffect, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import type { PagedDocState } from "../../types";
import { backend } from "../../services/backend";
import { TEXT_PREVIEW_PAGE_LEN } from "../../constants";
import { formatBytes } from "../../utils/format";
import { formatOffset } from "../../utils/hex";
import { errMessage } from "../../utils/errors";

function decode(bytes: Uint8Array, encoding: string): string {
  if (encoding === "utf-32le" || encoding === "utf-32be") {
    const le = encoding === "utf-32le";
    const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    let out = "";
    for (let i = 0; i + 4 <= bytes.length; i += 4) {
      const cp = dv.getUint32(i, le);
      out += cp <= 0x10ffff && !(cp >= 0xd800 && cp <= 0xdfff) ? String.fromCodePoint(cp) : "\uFFFD";
    }
    return out;
  }
  try {
    return new TextDecoder(encoding).decode(bytes);
  } catch {
    return new TextDecoder("utf-8").decode(bytes);
  }
}

export function PagedTextViewer({ doc }: { doc: PagedDocState }) {
  const [start, setStart] = useState(0);
  const [text, setText] = useState("");
  const [next, setNext] = useState<number | null>(null);
  const [history, setHistory] = useState<number[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async (off: number) => {
    setLoading(true); setError(null);
    try {
      const data = await backend.readRange(doc.path!, off, TEXT_PREVIEW_PAGE_LEN);
      let cut = data.length;
      if (off + data.length < doc.meta.size) {
        const lastNl = data.lastIndexOf(0x0a);
        if (lastNl > 0) cut = lastNl + 1;
      }
      setText(decode(data.subarray(0, cut), doc.info.encoding));
      setNext(off + cut < doc.meta.size ? off + cut : null);
      setStart(off);
    } catch (e) {
      setError(errMessage(e));
    } finally {
      setLoading(false);
    }
  }, [doc.path, doc.meta.size, doc.info.encoding]);

  useEffect(() => { void load(0); setHistory([]); }, [load]);

  return (
    <div className="paged-viewer">
      <div className="binary-head glass">
        <span className="ro-badge">Large text · Read-only preview</span>
        <span className="binary-meta">{formatBytes(doc.meta.size)} · {doc.info.encoding} · {doc.path}</span>
        <div className="bin-nav">
          <button type="button" className="icon-btn" aria-label="Previous page" disabled={history.length === 0}
            onClick={() => { const h = [...history]; const prev = h.pop()!; setHistory(h); void load(prev); }}>
            <ChevronLeft size={15} />
          </button>
          <span className="page-label">@ {formatOffset(start)}</span>
          <button type="button" className="icon-btn" aria-label="Next page" disabled={next === null}
            onClick={() => { if (next !== null) { setHistory((h) => [...h, start]); void load(next); } }}>
            <ChevronRight size={15} />
          </button>
        </div>
      </div>
      {error ? <div className="pane-banner error">{error}</div> : null}
      {loading ? <div className="pane-banner info">Loading preview page…</div> : null}
      <pre className="paged-pre" dir="auto">{text}</pre>
      <div className="binary-foot">
        Paged preview backed by bounded reads. Files above the large-file threshold are not loaded fully into the editor.
      </div>
    </div>
  );
}
