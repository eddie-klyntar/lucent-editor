import { useRef } from "react";
import { Binary, FileText, FileClock, X } from "lucide-react";
import { useDocsStore } from "../../state/docsStore";
import type { DocState } from "../../types";

function tabIcon(d: DocState) {
  if (d.kind === "binary") return <Binary size={13} />;
  if (d.kind === "paged") return <FileClock size={13} />;
  return <FileText size={13} />;
}

export function TabStrip() {
  const docs = useDocsStore((s) => s.docs);
  const activeId = useDocsStore((s) => s.activeId);
  const setActive = useDocsStore((s) => s.setActive);
  const requestClose = useDocsStore((s) => s.requestClose);
  const ref = useRef<HTMLDivElement>(null);

  if (docs.length === 0) return null;
  return (
    <div
      className="tabstrip glass" role="tablist" aria-label="Open documents" ref={ref}
      onWheel={(e) => { if (ref.current && Math.abs(e.deltaY) > Math.abs(e.deltaX)) ref.current.scrollLeft += e.deltaY; }}
    >
      {docs.map((d) => {
        const dirty = d.kind === "text" && d.dirty;
        const active = d.id === activeId;
        return (
          <div
            key={d.id} role="tab" aria-selected={active} tabIndex={active ? 0 : -1}
            className={`tab${active ? " active" : ""}${d.kind !== "text" ? " readonly" : ""}`}
            title={d.path ?? d.name}
            onClick={() => setActive(d.id)}
            onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") setActive(d.id); }}
            onAuxClick={(e) => { if (e.button === 1) void requestClose(d.id); }}
          >
            <span className="tab-icon">{tabIcon(d)}</span>
            <span className="tab-name">{d.name}</span>
            {dirty ? <span className="tab-dot" aria-label="Unsaved changes" /> : null}
            {d.kind !== "text" ? <span className="tab-badge">RO</span> : null}
            <button
              type="button" className="tab-close" aria-label={`Close ${d.name}`}
              onClick={(e) => { e.stopPropagation(); void requestClose(d.id); }}
            >
              <X size={12} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
