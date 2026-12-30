import { useEffect, useMemo, useRef, useState } from "react";
import { Command } from "lucide-react";
import { buildCommands } from "./commands";
import { useUiStore } from "../../state/uiStore";
import { fuzzyScore } from "../../utils/fuzzy";

export function CommandPalette() {
  const open = useUiStore((s) => s.paletteOpen);
  const setOpen = useUiStore((s) => s.setPalette);
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  const commands = useMemo(() => (open ? buildCommands() : []), [open]);
  const results = useMemo(() => {
    if (!query.trim()) return commands;
    return commands
      .map((c) => ({ c, score: fuzzyScore(query, `${c.group} ${c.title}`) }))
      .filter((r) => r.score >= 0)
      .sort((a, b) => b.score - a.score)
      .map((r) => r.c);
  }, [commands, query]);

  useEffect(() => {
    if (open) { setQuery(""); setIndex(0); window.setTimeout(() => inputRef.current?.focus(), 20); }
  }, [open]);
  useEffect(() => { setIndex(0); }, [query]);
  useEffect(() => {
    const el = listRef.current?.children[index] as HTMLElement | undefined;
    el?.scrollIntoView({ block: "nearest" });
  }, [index]);

  if (!open) return null;

  const run = (i: number) => {
    const cmd = results[i];
    if (!cmd) return;
    setOpen(false);
    cmd.run();
  };

  return (
    <div className="palette-scrim" onMouseDown={(e) => { if (e.target === e.currentTarget) setOpen(false); }}>
      <div className="palette glass-strong" role="dialog" aria-label="Command palette">
        <div className="palette-input">
          <Command size={16} />
          <input
            ref={inputRef} value={query} placeholder="Type a command…" aria-label="Search commands"
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") { e.preventDefault(); setIndex((i) => Math.min(i + 1, results.length - 1)); }
              if (e.key === "ArrowUp") { e.preventDefault(); setIndex((i) => Math.max(i - 1, 0)); }
              if (e.key === "Enter") { e.preventDefault(); run(index); }
              if (e.key === "Escape") setOpen(false);
            }}
          />
          <kbd>esc</kbd>
        </div>
        <div className="palette-list" ref={listRef} role="listbox">
          {results.length === 0 ? <div className="palette-empty">No matching commands.</div> : null}
          {results.map((c, i) => (
            <button
              key={c.id} type="button" role="option" aria-selected={i === index}
              className={`palette-item${i === index ? " active" : ""}`}
              onMouseEnter={() => setIndex(i)} onClick={() => run(i)}
            >
              <span className="palette-group">{c.group}</span>
              <span className="palette-title">{c.title}</span>
              {c.hint ? <kbd>{c.hint}</kbd> : null}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
