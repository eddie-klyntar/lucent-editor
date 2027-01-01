export type Confidence = "bom" | "validated" | "heuristic" | "default";
export type Eol = "lf" | "crlf" | "cr";

export type ThemeRole =
  | "keyword" | "string" | "number" | "comment" | "function" | "type"
  | "variable" | "operator" | "tag" | "attribute" | "constant" | "heading" | "link";

export interface CustomTheme {
  id: string;
  name: string;
  dark: boolean;
  canvas: string;
  glass: string;
  editor: string;
  text: string;
  muted: string;
  accent: string;
  syntax: Record<ThemeRole, string>;
}

export interface FileMeta {
  size: number;
  mtimeMs: number | null;
  readonly: boolean;
}

export interface TextInfo {
  encoding: string;
  bom: boolean;
  confidence: Confidence;
  exact: boolean;
  lineEnding: Eol | null;
  mixedEol: boolean;
}

export type Classification =
  | ({ kind: "text" } & TextInfo)
  | { kind: "binary"; hint: string | null };

export interface Inspection {
  meta: FileMeta;
  kind: "text" | "binary";
  encoding?: string;
  bom?: boolean;
  confidence?: Confidence;
  exact?: boolean;
  lineEnding?: Eol | null;
  mixedEol?: boolean;
  hint?: string | null;
}

export interface TextDocPayload extends TextInfo {
  content: string;
  meta: FileMeta;
  large: boolean;
}

export type OpenOutcome =
  | ({ kind: "text" } & TextDocPayload)
  | { kind: "needsLargeConfirm"; meta: FileMeta; info: TextInfo }
  | { kind: "pagedText"; meta: FileMeta; info: TextInfo }
  | { kind: "binary"; meta: FileMeta; hint: string | null };

export interface SaveReceipt {
  mtimeMs: number | null;
  size: number;
  bytesWritten: number;
}

export interface SaveArgs {
  path: string;
  content: string;
  encoding: string;
  bom: boolean;
  lineEnding: Eol;
  expectedMtimeMs: number | null;
  expectedSize: number | null;
  force: boolean;
}

export interface DirEntry {
  name: string;
  path: string;
  isDir: boolean;
  isSymlink: boolean;
}
export interface DirListing { entries: DirEntry[]; truncated: boolean }

export interface RecoveryMeta {
  id: string;
  name: string;
  originalPath: string | null;
  encoding: string;
  bom: boolean;
  lineEnding: Eol;
  savedAtMs: number;
}
export interface RecoveryEntry { meta: RecoveryMeta; size: number }
export interface RecoverySnapshot { meta: RecoveryMeta; content: string }

export interface Session {
  paths: string[];
  active: string | null;
  workspace: string | null;
}

export interface AppInfo { version: string; os: string; arch: string }

export interface Settings {
  theme: string;
  customThemes: CustomTheme[];
  autoClosePairs: boolean;
  autocomplete: boolean;
  style: string;
  glassOpacity: number;
  nativeBlur: boolean;
  blurIntensity: number;
  reducedMotion: boolean;
  highContrast: boolean;
  uiScale: number;
  fontFamily: string;
  fontSize: number;
  lineHeight: number;
  tabWidth: number;
  insertSpaces: boolean;
  lineNumbers: boolean;
  wordWrap: boolean;
  highlightCurrentLine: boolean;
  defaultEncoding: string;
  defaultLineEnding: Eol;
  fullEditMaxMb: number;
  largeEditMaxMb: number;
  checkExternalChanges: boolean;
  recoveryEnabled: boolean;
  recoveryRetentionDays: number;
  restoreSession: boolean;
  explorerVisible: boolean;
  excludedFolders: string[];
}

export interface LoadedSettings {
  settings: Settings;
  wasMalformed: boolean;
  wasMissing: boolean;
}

export interface LucentErrorShape {
  kind: string;
  message: string;
  detail?: { count?: number; line?: number; col?: number; encoding?: string; path?: string };
}

/* ---- document model (frontend) ---- */

interface DocBase {
  id: string;
  path: string | null;
  canonical: string | null;
  name: string;
}

export interface TextDocState extends DocBase {
  kind: "text";
  content: string;
  encoding: string;
  bom: boolean;
  eol: Eol;
  mixedEol: boolean;
  exact: boolean;
  confidence: Confidence;
  /** User explicitly accepted a lossy decode and chose to convert/edit. */
  lossyAck: boolean;
  large: boolean;
  meta: FileMeta | null;
  dirty: boolean;
  externalChanged: boolean;
  languageOverride: string | null;
}

export interface BinaryDocState extends DocBase {
  kind: "binary";
  meta: FileMeta;
  hint: string | null;
}

export interface PagedDocState extends DocBase {
  kind: "paged";
  meta: FileMeta;
  info: TextInfo;
}

export type DocState = TextDocState | BinaryDocState | PagedDocState;

export type DialogState =
  | { type: "confirm"; title: string; body: string; actions: { id: string; label: string; kind?: "danger" | "primary" }[]; resolve: (id: string | null) => void }
  | { type: "encoding"; mode: "reopen" | "convert"; docId: string }
  | { type: "goto" }
  | { type: "recovery"; entries: RecoveryEntry[] }
  | { type: "large"; path: string; meta: FileMeta; info: TextInfo }
  | { type: "lossy"; docId: string }
  | { type: "conflict"; docId: string; context: "save" | "external" };

export interface Toast {
  id: string;
  kind: "info" | "success" | "warning" | "error";
  message: string;
  action?: { label: string; run: () => void };
}
