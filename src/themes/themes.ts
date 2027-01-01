import { ensureContrast, flatten, mixHex, rgba } from "../utils/contrast";
import type { CustomTheme, ThemeRole } from "../types";

export type SynRole = ThemeRole;

export interface ThemeDef extends CustomTheme {}

const S = (
  keyword: string, string: string, number: string, comment: string, fn: string,
  type: string, variable: string, operator: string, tag: string, attribute: string,
  constant: string, heading: string, link: string,
): Record<SynRole, string> => ({
  keyword, string, number, comment, function: fn, type, variable, operator, tag, attribute, constant, heading, link,
});

export const THEMES: ThemeDef[] = [
  {
    id: "obsidian-glass", name: "Obsidian Glass", dark: true,
    canvas: "#0A0E13", glass: "#151C26CC", editor: "#101820F0",
    text: "#EDF2F7", muted: "#91A0B2", accent: "#8EA8FF",
    syntax: S("#8EA8FF", "#9ECE8A", "#E8B44C", "#6B7A8C", "#7CB8FF", "#6FE0B3", "#EDF2F7", "#91A0B2", "#FF8FA3", "#E8B44C", "#BD93F9", "#8EA8FF", "#7CB8FF"),
  },
  {
    id: "midnight-blue", name: "Midnight Blue", dark: true,
    canvas: "#08111F", glass: "#111E33CC", editor: "#0D192AF0",
    text: "#E8F1FF", muted: "#91A7C8", accent: "#7CB8FF",
    syntax: S("#7CB8FF", "#8FD48A", "#F0B45C", "#5F7391", "#9CCBFF", "#6FE0D0", "#E8F1FF", "#91A7C8", "#FF9BB3", "#F0B45C", "#C9A6FF", "#7CB8FF", "#9CCBFF"),
  },
  {
    id: "aurora", name: "Aurora", dark: true,
    canvas: "#0C1214", glass: "#132622CC", editor: "#0F1C1AF0",
    text: "#E7F7F0", muted: "#8DAA9F", accent: "#6FE0B3",
    syntax: S("#6FE0B3", "#A8D98A", "#E8C06A", "#5E7A70", "#8AD8FF", "#B8E986", "#E7F7F0", "#8DAA9F", "#FF9E9E", "#E8C06A", "#C9A6FF", "#6FE0B3", "#8AD8FF"),
  },
  {
    id: "nord", name: "Nord", dark: true,
    canvas: "#2E3440", glass: "#3B4252D9", editor: "#2F3643F0",
    text: "#ECEFF4", muted: "#AAB4C3", accent: "#88C0D0",
    syntax: S("#81A1C1", "#A3BE8C", "#B48EAD", "#616E88", "#88C0D0", "#8FBCBB", "#D8DEE9", "#81A1C1", "#BF616A", "#D08770", "#B48EAD", "#88C0D0", "#8FBCBB"),
  },
  {
    id: "dracula", name: "Dracula", dark: true,
    canvas: "#282A36", glass: "#343746D9", editor: "#292B37F0",
    text: "#F8F8F2", muted: "#A6A7B9", accent: "#BD93F9",
    syntax: S("#FF79C6", "#F1FA8C", "#BD93F9", "#6272A4", "#50FA7B", "#8BE9FD", "#F8F8F2", "#FF79C6", "#FF79C6", "#50FA7B", "#BD93F9", "#BD93F9", "#8BE9FD"),
  },
  {
    id: "monokai", name: "Monokai", dark: true,
    canvas: "#202025", glass: "#2B2A31DD", editor: "#242329F2",
    text: "#F8F8F2", muted: "#A6A3A1", accent: "#A6E22E",
    syntax: S("#F92672", "#E6DB74", "#AE81FF", "#75715E", "#A6E22E", "#66D9EF", "#F8F8F2", "#F92672", "#F92672", "#FD971F", "#AE81FF", "#A6E22E", "#66D9EF"),
  },
  {
    id: "arctic-light", name: "Arctic Light", dark: false,
    canvas: "#E8F0F7", glass: "#F7FBFFDD", editor: "#FFFFFFF2",
    text: "#1C2A39", muted: "#65798D", accent: "#3478C8",
    syntax: S("#2B6CB0", "#2F7A4D", "#B45309", "#7A8CA0", "#3478C8", "#0E7490", "#1C2A39", "#5B6B7C", "#C4373C", "#B45309", "#7C3AED", "#2B6CB0", "#0E7490"),
  },
  {
    id: "solarized-light", name: "Solarized Light", dark: false,
    canvas: "#FDF6E3", glass: "#FFFDF5DE", editor: "#FDF6E3F2",
    text: "#586E75", muted: "#839496", accent: "#268BD2",
    syntax: S("#859900", "#2AA198", "#D33682", "#93A1A1", "#268BD2", "#B58900", "#586E75", "#657B83", "#DC322F", "#CB4B16", "#6C71C4", "#268BD2", "#2AA198"),
  },
  {
    id: "paper", name: "Paper", dark: false,
    canvas: "#F2EFE8", glass: "#FFFEFAD9", editor: "#FBF9F3F2",
    text: "#28251F", muted: "#827B70", accent: "#A65A3A",
    syntax: S("#8A4B2A", "#4C7A3F", "#A65A3A", "#9A9284", "#3F6C8A", "#7A5C9E", "#28251F", "#6B6459", "#B0413E", "#A65A3A", "#7A5C9E", "#8A4B2A", "#3F6C8A"),
  },
  {
    id: "rose-quartz", name: "Rose Quartz", dark: false,
    canvas: "#F4EDF2", glass: "#FFF8FDDD", editor: "#FCF8FBF0",
    text: "#312633", muted: "#8F7E8B", accent: "#A65D89",
    syntax: S("#A65D89", "#5C8A57", "#B0713C", "#9C8C97", "#6C7BB0", "#8A6CA8", "#312633", "#7C6E79", "#C2455E", "#B0713C", "#8A6CA8", "#A65D89", "#6C7BB0"),
  },
];

export const THEME_IDS = THEMES.map((t) => t.id);

const SYNTAX_ROLES: SynRole[] = [
  "keyword", "string", "number", "comment", "function", "type", "variable",
  "operator", "tag", "attribute", "constant", "heading", "link",
];
const isHexColor = (value: unknown): value is string =>
  typeof value === "string" && /^#[\\da-f]{6}(?:[\\da-f]{2})?$/i.test(value);

/** Validate user-defined palettes before they reach CSS or persisted settings. */
export function normaliseCustomThemes(value: unknown): ThemeDef[] {
  if (!Array.isArray(value)) return [];
  const base = THEMES[0];
  const result: ThemeDef[] = [];
  const seen = new Set<string>();
  for (const raw of value.slice(0, 24)) {
    if (!raw || typeof raw !== "object") continue;
    const item = raw as Record<string, unknown>;
    const id = typeof item.id === "string" ? item.id : "";
    const name = typeof item.name === "string" ? item.name.trim().slice(0, 32) : "";
    if (!/^custom-[a-z0-9-]{1,54}$/.test(id) || seen.has(id) || !name) continue;
    const syntaxInput = item.syntax && typeof item.syntax === "object"
      ? item.syntax as Record<string, unknown> : {};
    const syntax = {} as Record<SynRole, string>;
    for (const role of SYNTAX_ROLES) {
      syntax[role] = isHexColor(syntaxInput[role]) ? syntaxInput[role] : base.syntax[role];
    }
    result.push({
      id, name, dark: typeof item.dark === "boolean" ? item.dark : true,
      canvas: isHexColor(item.canvas) ? item.canvas : base.canvas,
      glass: isHexColor(item.glass) ? item.glass : base.glass,
      editor: isHexColor(item.editor) ? item.editor : base.editor,
      text: isHexColor(item.text) ? item.text : base.text,
      muted: isHexColor(item.muted) ? item.muted : base.muted,
      accent: isHexColor(item.accent) ? item.accent : base.accent,
      syntax,
    });
    seen.add(id);
  }
  return result;
}

export function createStarterTheme(id: string): ThemeDef {
  return {
    id, name: "Untitled palette", dark: true,
    canvas: "#11131A", glass: "#1B202CDE", editor: "#0D1018F5",
    text: "#E8EBF2", muted: "#9299A8", accent: "#E0A458",
    syntax: S(
      "#C792EA", "#C3E88D", "#F78C6C", "#697386", "#82AAFF", "#FFCB6B",
      "#D6DEEB", "#89DDFF", "#F07178", "#FFCB6B", "#F78C6C", "#82AAFF", "#89DDFF",
    ),
  };
}

export const getTheme = (id: string, customThemes: readonly ThemeDef[] = []): ThemeDef =>
  customThemes.find((t) => t.id === id) ?? THEMES.find((t) => t.id === id) ?? THEMES[0];

/** Build the full semantic token map for a theme. Pure; used by tests too. */
export function buildThemeVars(theme: ThemeDef, opts: { opacity: number; highContrast: boolean }): Record<string, string> {
  const editorOpaque = flatten(theme.editor, theme.canvas);
  const muted = ensureContrast(theme.muted, editorOpaque, 3.0);
  const borderBase = mixHex(theme.text, theme.accent, 0.3);
  const glassAlpha = opts.highContrast ? 1 : Math.min(1, Math.max(0.3, opts.opacity));
  const vars: Record<string, string> = {
    "--canvas": rgba(theme.canvas),
    "--glass": rgba(theme.glass, glassAlpha * (opts.highContrast ? 1 : 0.8)),
    "--glass-strong": rgba(theme.glass, opts.highContrast ? 1 : Math.min(1, glassAlpha + 0.14)),
    "--editor": opts.highContrast ? rgba(editorOpaque) : rgba(theme.editor),
    "--editor-opaque": rgba(editorOpaque),
    "--text": rgba(theme.text),
    "--muted": rgba(muted),
    "--accent": rgba(theme.accent),
    "--accent-soft": rgba(theme.accent, 0.16),
    "--border": rgba(borderBase, opts.highContrast ? 0.55 : theme.dark ? 0.16 : 0.2),
    "--border-strong": rgba(borderBase, opts.highContrast ? 0.8 : 0.34),
    "--hover": rgba(theme.text, opts.highContrast ? 0.12 : 0.07),
    "--active-tab": rgba(theme.accent, 0.16),
    "--selection": rgba(theme.accent, 0.32),
    "--cursor": rgba(theme.accent),
    "--line-hl": rgba(theme.text, 0.05),
    "--search": rgba(theme.accent, 0.34),
    "--search-current": rgba(theme.accent, 0.6),
    "--danger": rgba(theme.dark ? "#FF6B6B" : "#C4373C"),
    "--warning": rgba(theme.dark ? "#E8B44C" : "#9A6B15"),
    "--success": rgba(theme.dark ? "#4CC38A" : "#1F7A4D"),
    "--info": rgba(theme.accent),
    "--shadow": theme.dark ? rgba("#000000", 0.5) : rgba("#1E283C", 0.18),
    "--scrim": theme.dark ? rgba("#04060A", 0.55) : rgba("#283246", 0.35),
  };
  (Object.keys(theme.syntax) as SynRole[]).forEach((role) => {
    let c = theme.syntax[role];
    if (role === "comment") c = ensureContrast(c, editorOpaque, 3.0);
    vars[`--syn-${role}`] = rgba(c);
  });
  return vars;
}
