import { useState, type ReactNode } from "react";
import { THEMES, createStarterTheme, type SynRole, type ThemeDef } from "../../themes/themes";
import { useSettingsStore } from "../../state/settingsStore";
import { useUiStore } from "../../state/uiStore";
import { uid } from "../../utils/uid";
import { rgba } from "../../utils/contrast";

type SurfaceColorKey = "canvas" | "glass" | "editor" | "text" | "muted" | "accent";
type ColorKey = SurfaceColorKey | `syntax.${SynRole}`;

const SURFACE_COLORS: { key: SurfaceColorKey; label: string }[] = [
  { key: "canvas", label: "App canvas" },
  { key: "glass", label: "Panels / chrome" },
  { key: "editor", label: "Editor surface" },
  { key: "text", label: "Main text" },
  { key: "muted", label: "Muted text" },
  { key: "accent", label: "Accent" },
];

const SYNTAX_COLORS: { key: SynRole; label: string }[] = [
  { key: "keyword", label: "Keywords" },
  { key: "string", label: "Strings" },
  { key: "number", label: "Numbers" },
  { key: "comment", label: "Comments" },
  { key: "function", label: "Functions" },
  { key: "type", label: "Types / classes" },
  { key: "variable", label: "Variables" },
  { key: "operator", label: "Operators" },
  { key: "tag", label: "Markup tags" },
  { key: "attribute", label: "Attributes / properties" },
  { key: "constant", label: "Constants" },
  { key: "heading", label: "Markdown headings" },
  { key: "link", label: "Links / URLs" },
];

function colorValue(value: string): string {
  return value.slice(0, 7);
}

function withAlpha(color: string, previous: string): string {
  return color + (previous.length === 9 ? previous.slice(7) : "");
}

function isCustom(theme: ThemeDef, customThemes: readonly ThemeDef[]): boolean {
  return customThemes.some((item) => item.id === theme.id);
}

export function ThemeStudio() {
  const settings = useSettingsStore((s) => s.settings);
  const update = useSettingsStore((s) => s.update);
  const toast = useUiStore((s) => s.toast);
  const [draft, setDraft] = useState<ThemeDef | null>(null);
  const allThemes = [...THEMES, ...settings.customThemes];

  const beginNew = () => setDraft(createStarterTheme(uid("custom")));
  const duplicateSelected = () => {
    const selected = allThemes.find((theme) => theme.id === settings.theme) ?? THEMES[0];
    setDraft({ ...structuredClone(selected), id: uid("custom"), name: `${selected.name} copy` });
  };
  const edit = (theme: ThemeDef) => setDraft(structuredClone(theme));

  const changeColor = (key: ColorKey, color: string) => {
    setDraft((current) => {
      if (!current) return current;
      if (key.startsWith("syntax.")) {
        const role = key.slice(7) as SynRole;
        return { ...current, syntax: { ...current.syntax, [role]: withAlpha(color, current.syntax[role]) } };
      }
      const surface = key as SurfaceColorKey;
      return { ...current, [surface]: withAlpha(color, current[surface]) };
    });
  };

  const save = () => {
    if (!draft || !draft.name.trim()) return;
    const customThemes = [
      ...settings.customThemes.filter((theme) => theme.id !== draft.id),
      { ...draft, name: draft.name.trim().slice(0, 32) },
    ];
    update({ customThemes, theme: draft.id });
    toast("success", `Saved “${draft.name.trim()}” as a custom theme.`);
    setDraft(null);
  };

  const remove = () => {
    if (!draft || !isCustom(draft, settings.customThemes)) return;
    const customThemes = settings.customThemes.filter((theme) => theme.id !== draft.id);
    update({ customThemes, theme: settings.theme === draft.id ? "obsidian-glass" : settings.theme });
    toast("info", `Deleted “${draft.name}”.`);
    setDraft(null);
  };

  const renderColor = (key: ColorKey, label: string, value: string) => {
    const inputId = `theme-color-${key.replace(".", "-")}`;
    return (
      <div className="theme-color-row" key={key}>
        <label htmlFor={inputId}>{label}</label>
        <input
          id={inputId}
          type="color"
          value={colorValue(value)}
          onChange={(event) => changeColor(key, event.target.value)}
          aria-label={label}
        />
      </div>
    );
  };

  return (
    <section className="field">
      <span className="field-label">Theme studio</span>
      <span className="field-hint">Build a real palette: app surfaces and all 13 syntax categories are independently editable. Custom themes are saved with your settings.</span>
      <div className="theme-grid">
        {allThemes.map((theme) => {
          const custom = isCustom(theme, settings.customThemes);
          return (
            <div className="theme-card-shell" key={theme.id}>
              <button
                type="button"
                className={`theme-card${settings.theme === theme.id ? " active" : ""}`}
                onClick={() => update({ theme: theme.id })}
                aria-pressed={settings.theme === theme.id}
              >
                <span className="theme-swatch" style={{ background: rgba(theme.canvas) }}>
                  <span className="swatch-glass" style={{ background: rgba(theme.glass) }} />
                  <span className="swatch-accent" style={{ background: rgba(theme.accent) }} />
                  <span className="swatch-text" style={{ background: rgba(theme.text) }} />
                </span>
                <span className="theme-name">{theme.name}{custom ? " · Custom" : ""}</span>
              </button>
              {custom ? <button type="button" className="theme-card-edit" onClick={() => edit(theme)}>Edit palette</button> : null}
            </div>
          );
        })}
      </div>
      <div className="theme-studio-actions">
        <button type="button" className="btn primary" onClick={beginNew} disabled={settings.customThemes.length >= 24}>Create custom theme</button>
        <button type="button" className="btn" onClick={duplicateSelected} disabled={settings.customThemes.length >= 24}>Duplicate selected theme</button>
      </div>
      {draft ? (
        <div className="theme-editor">
          <div className="theme-editor-head">
            <strong>{isCustom(draft, settings.customThemes) ? "Edit custom palette" : "New custom palette"}</strong>
            <span className="muted">19 independent colours</span>
          </div>
          <input
            className="theme-editor-name"
            value={draft.name}
            maxLength={32}
            placeholder="Theme name"
            aria-label="Custom theme name"
            onChange={(event) => setDraft((current) => current ? { ...current, name: event.target.value } : current)}
          />
          <label className="theme-editor-dark">
            <input type="checkbox" checked={draft.dark} onChange={(event) => setDraft((current) => current ? { ...current, dark: event.target.checked } : current)} />
            Dark colour scheme
          </label>
          <section className="theme-color-section">
            <h4>Application surfaces</h4>
            <div className="theme-color-grid">
              {SURFACE_COLORS.map(({ key, label }) => renderColor(key, label, draft[key]))}
            </div>
          </section>
          <section className="theme-color-section">
            <h4>Syntax colours</h4>
            <div className="theme-color-grid">
              {SYNTAX_COLORS.map(({ key, label }) => renderColor(`syntax.${key}`, label, draft.syntax[key]))}
            </div>
          </section>
          <div className="theme-preview-line" style={{ background: rgba(draft.editor), color: draft.text }}>
            <span style={{ color: draft.syntax.keyword }}>const</span>
            <span style={{ color: draft.syntax.variable }}>lucent</span>
            <span style={{ color: draft.syntax.operator }}>=</span>
            <span style={{ color: draft.syntax.string }}>"Arabic / עברית"</span>
            <span style={{ color: draft.syntax.comment }}>// preview</span>
          </div>
          <div className="theme-editor-actions">
            {isCustom(draft, settings.customThemes) ? <button type="button" className="btn danger" onClick={remove}>Delete theme</button> : null}
            <button type="button" className="btn" onClick={() => setDraft(null)}>Cancel</button>
            <button type="button" className="btn primary" onClick={save} disabled={!draft.name.trim()}>Save & apply</button>
          </div>
        </div>
      ) : null}
    </section>
  );
}
