import { useEffect, useState } from "react";
import { X } from "lucide-react";
import { useSettingsStore } from "../../state/settingsStore";
import { useUiStore } from "../../state/uiStore";
import { THEMES } from "../../themes/themes";
import { STYLES } from "../../styles/styles";
import { Field, SelectRow, Slider, Toggle } from "../common/controls";
import { EOL_OPTIONS, SUPPORTED_ENCODINGS } from "../../constants";
import { backend } from "../../services/backend";
import type { AppInfo, Eol } from "../../types";
import { rgba } from "../../utils/contrast";

function fontFamilyName(stack: string): string {
  return stack.split(",")[0]?.trim().replace(/^["']|["']$/g, "") ?? "Cascadia Code";
}

function fontFamilyStack(name: string): string {
  return `${JSON.stringify(name)}, "Cascadia Code", Consolas, monospace`;
}

const SECTIONS = [
  { id: "appearance", label: "Appearance" },
  { id: "editor", label: "Editor" },
  { id: "files", label: "Files" },
  { id: "recovery", label: "Recovery" },
  { id: "workspace", label: "Workspace" },
  { id: "accessibility", label: "Accessibility" },
  { id: "about", label: "About" },
];

export function SettingsPanel() {
  const open = useUiStore((s) => s.settingsOpen);
  const section = useUiStore((s) => s.settingsSection);
  const setSettings = useUiStore((s) => s.setSettings);
  const toast = useUiStore((s) => s.toast);
  const confirm = useUiStore((s) => s.confirm);
  const { settings, update, resetAppearance } = useSettingsStore();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [newExclude, setNewExclude] = useState("");
  const [installedFonts, setInstalledFonts] = useState<string[]>([]);
  const [fontInput, setFontInput] = useState(() => fontFamilyName(settings.fontFamily));

  useEffect(() => { if (open && section === "about") void backend.getAppInfo().then(setInfo); }, [open, section]);
  useEffect(() => {
    if (!open || section !== "editor") return;
    let cancelled = false;
    void backend.listInstalledFonts().then((fonts) => {
      if (!cancelled) setInstalledFonts([...new Set(fonts)].sort((a, b) => a.localeCompare(b)));
    }).catch(() => {
      if (!cancelled) setInstalledFonts(["Cascadia Code", "Cascadia Mono", "Consolas", "Courier New"]);
    });
    return () => { cancelled = true; };
  }, [open, section]);
  useEffect(() => { setFontInput(fontFamilyName(settings.fontFamily)); }, [settings.fontFamily]);
  const applyFont = () => {
    const name = fontInput.trim();
    const fontFamily = name ? fontFamilyStack(name) : settings.fontFamily;
    if (fontFamily !== settings.fontFamily) update({ fontFamily });
  };
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => { if (e.key === "Escape") setSettings(false); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, setSettings]);

  if (!open) return null;

  return (
    <div className="settings-scrim" onMouseDown={(e) => { if (e.target === e.currentTarget) setSettings(false); }}>
      <div className="settings glass-strong" role="dialog" aria-label="Settings">
        <header className="settings-head">
          <h2>Settings</h2>
          <button type="button" className="icon-btn" aria-label="Close settings" onClick={() => setSettings(false)}><X size={16} /></button>
        </header>
        <div className="settings-body">
          <nav className="settings-nav" aria-label="Settings sections">
            {SECTIONS.map((s) => (
              <button key={s.id} type="button" className={`settings-nav-item${section === s.id ? " active" : ""}`} onClick={() => setSettings(true, s.id)}>
                {s.label}
              </button>
            ))}
          </nav>
          <div className="settings-content">
            {section === "appearance" ? (
              <>
                <Field label="Theme" hint="Themes change colour and glass tint across the whole app.">
                  <div className="theme-grid">
                    {THEMES.map((t) => (
                      <button key={t.id} type="button" className={`theme-card${settings.theme === t.id ? " active" : ""}`} onClick={() => update({ theme: t.id })} aria-pressed={settings.theme === t.id}>
                        <span className="theme-swatch" style={{ background: rgba(t.canvas) }}>
                          <span className="swatch-glass" style={{ background: rgba(t.glass) }} />
                          <span className="swatch-accent" style={{ background: rgba(t.accent) }} />
                          <span className="swatch-text" style={{ background: rgba(t.text) }} />
                        </span>
                        <span className="theme-name">{t.name}</span>
                      </button>
                    ))}
                  </div>
                </Field>
                <Field label="Interface style" hint="Styles change density and visible chrome, independently of theme.">
                  <div className="style-grid">
                    {STYLES.map((s) => (
                      <button key={s.id} type="button" className={`style-card${settings.style === s.id ? " active" : ""}`} onClick={() => update({ style: s.id })} aria-pressed={settings.style === s.id}>
                        <span className={`style-preview sp-${s.id}`}><i /><i /><i /></span>
                        <span className="style-name">{s.name}</span>
                        <small>{s.description}</small>
                      </button>
                    ))}
                  </div>
                </Field>
                <Slider label="Glass opacity" value={settings.glassOpacity} min={0.3} max={1} step={0.01} onChange={(v) => update({ glassOpacity: v })} format={(v) => `${Math.round(v * 100)}%`} />
                <Toggle label="Native Windows blur" hint="Acrylic backdrop on Windows 11; CSS fallback elsewhere." checked={settings.nativeBlur} onChange={(v) => update({ nativeBlur: v })} />
                <Slider label="Blur intensity" value={settings.blurIntensity} min={0} max={48} step={1} onChange={(v) => update({ blurIntensity: v })} format={(v) => `${v}px`} />
                <button type="button" className="btn" onClick={resetAppearance}>Reset appearance</button>
              </>
            ) : null}

            {section === "editor" ? (
              <>
                <Field label="Font family" hint="Choose an installed Windows font from the suggestions, or type its exact family name.">
                  <div className="font-family-control">
                    <input
                      className="font-family-input"
                      list="lucent-installed-fonts"
                      value={fontInput}
                      aria-label="Editor font family"
                      placeholder="e.g. Cascadia Code, Consolas, JetBrains Mono…"
                      onChange={(e) => setFontInput(e.target.value)}
                      onBlur={applyFont}
                      onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); applyFont(); } }}
                    />
                    <datalist id="lucent-installed-fonts">
                      {installedFonts.map((font) => <option key={font} value={font} />)}
                    </datalist>
                    <button type="button" className="btn" onClick={applyFont}>Apply</button>
                  </div>
                  <div className="font-family-preview" style={{ fontFamily: settings.fontFamily }}>
                    The quick brown fox · 0123456789 · {"{}"} [] ()
                  </div>
                </Field>
                <Slider label="Font size" value={settings.fontSize} min={8} max={32} step={1} onChange={(v) => update({ fontSize: v })} format={(v) => `${v}px`} />
                <Slider label="Line height" value={settings.lineHeight} min={1} max={2.4} step={0.05} onChange={(v) => update({ lineHeight: v })} format={(v) => v.toFixed(2)} />
                <Slider label="Tab width" value={settings.tabWidth} min={1} max={8} step={1} onChange={(v) => update({ tabWidth: v })} />
                <Toggle label="Insert spaces" hint="Tab key inserts spaces instead of a tab character." checked={settings.insertSpaces} onChange={(v) => update({ insertSpaces: v })} />
                <Toggle label="Line numbers" checked={settings.lineNumbers} onChange={(v) => update({ lineNumbers: v })} />
                <Toggle label="Word wrap" checked={settings.wordWrap} onChange={(v) => update({ wordWrap: v })} />
                <Toggle label="Highlight current line" checked={settings.highlightCurrentLine} onChange={(v) => update({ highlightCurrentLine: v })} />
              </>
            ) : null}

            {section === "files" ? (
              <>
                <SelectRow label="Default encoding (new files)" value={settings.defaultEncoding} options={SUPPORTED_ENCODINGS.map((e) => ({ value: e.label, label: e.name }))} onChange={(v) => update({ defaultEncoding: v })} />
                <SelectRow label="Default line ending" value={settings.defaultLineEnding} options={EOL_OPTIONS.map((e) => ({ value: e.value, label: e.label }))} onChange={(v) => update({ defaultLineEnding: v as Eol })} />
                <Slider label="Full-edit threshold" value={settings.fullEditMaxMb} min={1} max={256} step={1} onChange={(v) => update({ fullEditMaxMb: v })} format={(v) => `${v} MiB`} />
                <Slider label="Large-edit threshold" value={settings.largeEditMaxMb} min={settings.fullEditMaxMb} max={1024} step={1} onChange={(v) => update({ largeEditMaxMb: v })} format={(v) => `${v} MiB`} />
                <Toggle label="Check for external changes" hint="On window focus, open files are checked for disk changes." checked={settings.checkExternalChanges} onChange={(v) => update({ checkExternalChanges: v })} />
                <p className="settings-note">Above the large-edit threshold, text opens as a bounded read-only preview. Binary files always open in the read-only inspector.</p>
              </>
            ) : null}

            {section === "recovery" ? (
              <>
                <Toggle label="Recovery snapshots" hint="Unsaved work is periodically snapshotted into the app data directory." checked={settings.recoveryEnabled} onChange={(v) => update({ recoveryEnabled: v })} />
                <Slider label="Retention" value={settings.recoveryRetentionDays} min={1} max={90} step={1} onChange={(v) => update({ recoveryRetentionDays: v })} format={(v) => `${v} days`} />
                <button type="button" className="btn danger" onClick={async () => {
                  const c = await confirm("Discard all recovery data?", "This removes every recovery snapshot.", [
                    { id: "ok", label: "Discard", kind: "danger" }, { id: "cancel", label: "Cancel" },
                  ]);
                  if (c === "ok") { await backend.discardAllRecovery(); toast("success", "Recovery data discarded."); }
                }}>Discard all recovery data</button>
              </>
            ) : null}

            {section === "workspace" ? (
              <>
                <Toggle label="Show explorer" checked={settings.explorerVisible} onChange={(v) => update({ explorerVisible: v })} />
                <Toggle label="Restore last session" hint="Reopen previously open files at startup." checked={settings.restoreSession} onChange={(v) => update({ restoreSession: v })} />
                <Field label="Excluded folders" hint="Never expanded or listed in the explorer.">
                  <div className="chip-row">
                    {settings.excludedFolders.map((f) => (
                      <span key={f} className="chip">{f}
                        <button type="button" aria-label={`Remove ${f}`} onClick={() => update({ excludedFolders: settings.excludedFolders.filter((x) => x !== f) })}><X size={11} /></button>
                      </span>
                    ))}
                  </div>
                  <div className="chip-add">
                    <input value={newExclude} placeholder="Add folder name…" aria-label="Add excluded folder"
                      onChange={(e) => setNewExclude(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" && newExclude.trim()) {
                          update({ excludedFolders: [...settings.excludedFolders, newExclude.trim()] });
                          setNewExclude("");
                        }
                      }} />
                    <button type="button" className="btn" onClick={() => { if (newExclude.trim()) { update({ excludedFolders: [...settings.excludedFolders, newExclude.trim()] }); setNewExclude(""); } }}>Add</button>
                  </div>
                </Field>
              </>
            ) : null}

            {section === "accessibility" ? (
              <>
                <Toggle label="Reduced motion" hint="Disables transitions and animations." checked={settings.reducedMotion} onChange={(v) => update({ reducedMotion: v })} />
                <Toggle label="Higher contrast" hint="Opaque surfaces and stronger borders." checked={settings.highContrast} onChange={(v) => update({ highContrast: v })} />
                <Slider label="UI scale" value={settings.uiScale} min={0.85} max={1.5} step={0.05} onChange={(v) => update({ uiScale: v })} format={(v) => `${Math.round(v * 100)}%`} />
              </>
            ) : null}

            {section === "about" ? (
              <div className="about">
                <img src="/icons/app.svg" alt="" width={56} height={56} />
                <h3>LUCENT</h3>
                <p>Universal Text & Binary Editor</p>
                <p className="muted">Version {info?.version ?? "0.1.0"} · {info ? `${info.os}/${info.arch}` : "…"}</p>
                <p className="muted">Tauri 2 · Rust · React · CodeMirror 6. Binary inspection is read-only in this release.</p>
              </div>
            ) : null}
          </div>
        </div>
      </div>
    </div>
  );
}
