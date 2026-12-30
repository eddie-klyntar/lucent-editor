import { useEffect, useRef, useState, type ReactNode } from "react";

export interface MenuItem { id: string; label: string; hint?: string; active?: boolean; danger?: boolean }

export function Menu(props: { trigger: ReactNode; title: string; items: MenuItem[]; onPick: (id: string) => void; align?: "left" | "right" }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => { window.removeEventListener("mousedown", onDown); window.removeEventListener("keydown", onKey); };
  }, [open]);
  return (
    <div className="menu-wrap" ref={ref}>
      <button type="button" className="menu-trigger" title={props.title} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen((v) => !v)}>
        {props.trigger}
      </button>
      {open ? (
        <div className={`menu glass-strong ${props.align ?? "left"}`} role="menu">
          {props.items.map((it) => (
            <button
              key={it.id} type="button" role="menuitem"
              className={`menu-item${it.active ? " active" : ""}${it.danger ? " danger" : ""}`}
              onClick={() => { setOpen(false); props.onPick(it.id); }}
            >
              <span>{it.label}</span>
              {it.hint ? <small>{it.hint}</small> : null}
            </button>
          ))}
        </div>
      ) : null}
    </div>
  );
}
