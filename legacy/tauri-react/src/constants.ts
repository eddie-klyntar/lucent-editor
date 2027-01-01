import type { Eol, Settings } from "./types";
import { normaliseCustomThemes } from "./themes/themes";

export const SUPPORTED_ENCODINGS: { label: string; name: string }[] = [
  { label: "utf-8", name: "UTF-8" },
  { label: "utf-16le", name: "UTF-16 LE" },
  { label: "utf-16be", name: "UTF-16 BE" },
  { label: "utf-32le", name: "UTF-32 LE" },
  { label: "utf-32be", name: "UTF-32 BE" },
  { label: "windows-1252", name: "Windows-1252 (Western)" },
  { label: "windows-1250", name: "Windows-1250 (Central European)" },
  { label: "windows-1251", name: "Windows-1251 (Cyrillic)" },
  { label: "windows-1253", name: "Windows-1253 (Greek)" },
  { label: "windows-1254", name: "Windows-1254 (Turkish)" },
  { label: "iso-8859-2", name: "ISO-8859-2" },
  { label: "iso-8859-5", name: "ISO-8859-5" },
  { label: "iso-8859-7", name: "ISO-8859-7" },
  { label: "iso-8859-15", name: "ISO-8859-15" },
  { label: "koi8-r", name: "KOI8-R" },
  { label: "shift_jis", name: "Shift_JIS" },
  { label: "euc-jp", name: "EUC-JP" },
  { label: "gbk", name: "GBK" },
  { label: "big5", name: "Big5" },
  { label: "euc-kr", name: "EUC-KR" },
];

export const EOL_OPTIONS: { value: Eol; label: string }[] = [
  { value: "lf", label: "LF" },
  { value: "crlf", label: "CRLF" },
  { value: "cr", label: "CR" },
];

export const BINARY_PAGE_LEN = 4096;
export const TEXT_PREVIEW_PAGE_LEN = 128 * 1024;

export const FONT_STACKS: { label: string; value: string }[] = [
  { label: "Cascadia / Consolas", value: '"Cascadia Code", "Cascadia Mono", Consolas, "Courier New", monospace' },
  { label: "Consolas", value: 'Consolas, "Courier New", monospace' },
  { label: "Courier New", value: '"Courier New", monospace' },
  { label: "System monospace", value: "ui-monospace, monospace" },
];

export const DEFAULT_SETTINGS: Settings = {
  theme: "obsidian-glass",
  customThemes: [],
  autoClosePairs: true,
  autocomplete: true,
  style: "balanced",
  glassOpacity: 0.82,
  nativeBlur: true,
  blurIntensity: 24,
  reducedMotion: false,
  highContrast: false,
  uiScale: 1.0,
  fontFamily: FONT_STACKS[0].value,
  fontSize: 14,
  lineHeight: 1.55,
  tabWidth: 4,
  insertSpaces: true,
  lineNumbers: true,
  wordWrap: false,
  highlightCurrentLine: true,
  defaultEncoding: "utf-8",
  defaultLineEnding: "lf",
  fullEditMaxMb: 8,
  largeEditMaxMb: 64,
  checkExternalChanges: true,
  recoveryEnabled: true,
  recoveryRetentionDays: 7,
  restoreSession: true,
  explorerVisible: true,
  excludedFolders: [".git", "node_modules", "target", "dist", ".next", "__pycache__", ".venv"],
};

export function clampSettings(s: Settings): Settings {
  const d = DEFAULT_SETTINGS;
  const clamp = (v: number, lo: number, hi: number) =>
    Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : lo;
  const out = { ...s };
  out.customThemes = normaliseCustomThemes((s as Partial<Settings>).customThemes);
  out.autoClosePairs = typeof s.autoClosePairs === "boolean" ? s.autoClosePairs : d.autoClosePairs;
  out.autocomplete = typeof s.autocomplete === "boolean" ? s.autocomplete : d.autocomplete;
  out.glassOpacity = clamp(s.glassOpacity, 0.3, 1);
  out.blurIntensity = Math.round(clamp(s.blurIntensity, 0, 48));
  out.uiScale = clamp(s.uiScale, 0.85, 1.5);
  out.fontSize = Math.round(clamp(s.fontSize, 8, 32));
  out.lineHeight = clamp(s.lineHeight, 1.0, 2.4);
  out.tabWidth = Math.round(clamp(s.tabWidth, 1, 8));
  out.fullEditMaxMb = Math.round(clamp(s.fullEditMaxMb, 1, 256));
  out.largeEditMaxMb = Math.round(Math.max(out.fullEditMaxMb, clamp(s.largeEditMaxMb, 1, 1024)));
  out.recoveryRetentionDays = Math.round(clamp(s.recoveryRetentionDays, 1, 90));
  if (!SUPPORTED_ENCODINGS.some((e) => e.label === out.defaultEncoding)) out.defaultEncoding = d.defaultEncoding;
  if (!["lf", "crlf", "cr"].includes(out.defaultLineEnding)) out.defaultLineEnding = d.defaultLineEnding;
  if (!out.fontFamily.trim()) out.fontFamily = d.fontFamily;
  out.excludedFolders = out.excludedFolders
    .filter((f) => f && f.length <= 128 && !f.includes("/") && !f.includes("\\"))
    .slice(0, 64);
  return out;
}
