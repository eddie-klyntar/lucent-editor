import type { Extension } from "@codemirror/state";
import { StreamLanguage } from "@codemirror/language";
import { json } from "@codemirror/lang-json";
import { markdown } from "@codemirror/lang-markdown";
import { yaml } from "@codemirror/lang-yaml";
import { html } from "@codemirror/lang-html";
import { xml } from "@codemirror/lang-xml";
import { css } from "@codemirror/lang-css";
import { sass } from "@codemirror/lang-sass";
import { javascript } from "@codemirror/lang-javascript";
import { python } from "@codemirror/lang-python";
import { rust } from "@codemirror/lang-rust";
import { go } from "@codemirror/lang-go";
import { java } from "@codemirror/lang-java";
import { cpp } from "@codemirror/lang-cpp";
import { sql } from "@codemirror/lang-sql";
import { php } from "@codemirror/lang-php";
import { shell } from "@codemirror/legacy-modes/mode/shell";
import { powerShell } from "@codemirror/legacy-modes/mode/powershell";
import { toml } from "@codemirror/legacy-modes/mode/toml";
import { properties } from "@codemirror/legacy-modes/mode/properties";
import { swift } from "@codemirror/legacy-modes/mode/swift";
import { lua } from "@codemirror/legacy-modes/mode/lua";
import { ruby } from "@codemirror/legacy-modes/mode/ruby";
import { diff } from "@codemirror/legacy-modes/mode/diff";
import { csharp, kotlin } from "@codemirror/legacy-modes/mode/clike";
import { extOf } from "../utils/format";

export interface LanguageEntry { id: string; label: string; exts: string[]; load: () => Extension | null }

const stream = (p: Parameters<typeof StreamLanguage.define>[0]) => () => StreamLanguage.define(p);

export const LANGUAGES: LanguageEntry[] = [
  { id: "plain", label: "Plain text", exts: ["txt", "log", "text", ""], load: () => null },
  { id: "markdown", label: "Markdown", exts: ["md", "markdown", "mdown"], load: () => markdown() },
  { id: "json", label: "JSON", exts: ["json", "jsonl", "map"], load: () => json() },
  // JSONC has no dedicated verified grammar; the JavaScript grammar is used as
  // a documented approximation (comments + literals highlight correctly).
  { id: "jsonc", label: "JSONC (JS grammar)", exts: ["jsonc"], load: () => javascript() },
  { id: "yaml", label: "YAML", exts: ["yaml", "yml"], load: () => yaml() },
  { id: "toml", label: "TOML", exts: ["toml"], load: stream(toml) },
  { id: "ini", label: "INI / properties", exts: ["ini", "cfg", "conf", "properties", "env"], load: stream(properties) },
  { id: "html", label: "HTML", exts: ["html", "htm", "xhtml"], load: () => html() },
  { id: "xml", label: "XML", exts: ["xml", "xsd", "svg", "csproj", "plist"], load: () => xml() },
  { id: "css", label: "CSS", exts: ["css"], load: () => css() },
  { id: "scss", label: "SCSS", exts: ["scss", "sass"], load: () => sass() },
  { id: "javascript", label: "JavaScript", exts: ["js", "mjs", "cjs"], load: () => javascript() },
  { id: "jsx", label: "JSX", exts: ["jsx"], load: () => javascript({ jsx: true }) },
  { id: "typescript", label: "TypeScript", exts: ["ts", "mts", "cts"], load: () => javascript({ typescript: true }) },
  { id: "tsx", label: "TSX", exts: ["tsx"], load: () => javascript({ jsx: true, typescript: true }) },
  { id: "python", label: "Python", exts: ["py", "pyi", "pyw"], load: () => python() },
  { id: "rust", label: "Rust", exts: ["rs"], load: () => rust() },
  { id: "go", label: "Go", exts: ["go"], load: () => go() },
  { id: "java", label: "Java", exts: ["java"], load: () => java() },
  { id: "cpp", label: "C / C++", exts: ["c", "h", "cpp", "cc", "cxx", "hpp", "hh"], load: () => cpp() },
  { id: "csharp", label: "C#", exts: ["cs"], load: stream(csharp) },
  { id: "sql", label: "SQL", exts: ["sql"], load: () => sql() },
  { id: "shell", label: "Shell / Bash", exts: ["sh", "bash", "zsh", "ksh"], load: stream(shell) },
  { id: "powershell", label: "PowerShell", exts: ["ps1", "psm1", "psd1"], load: stream(powerShell) },
  { id: "php", label: "PHP", exts: ["php", "phtml"], load: () => php() },
  { id: "ruby", label: "Ruby", exts: ["rb", "rake", "gemspec"], load: stream(ruby) },
  { id: "kotlin", label: "Kotlin", exts: ["kt", "kts"], load: stream(kotlin) },
  { id: "swift", label: "Swift", exts: ["swift"], load: stream(swift) },
  { id: "lua", label: "Lua", exts: ["lua"], load: stream(lua) },
  { id: "diff", label: "Diff / patch", exts: ["diff", "patch"], load: stream(diff) },
];

export function detectLanguage(name: string): string {
  const ext = extOf(name);
  const lower = name.toLowerCase();
  if (lower === "dockerfile") return "shell";
  if (lower === "makefile") return "shell";
  const hit = LANGUAGES.find((l) => l.exts.includes(ext));
  return hit ? hit.id : "plain";
}

export function languageExtension(id: string): Extension | null {
  const entry = LANGUAGES.find((l) => l.id === id);
  return entry ? entry.load() : null;
}

export function languageLabel(id: string): string {
  return LANGUAGES.find((l) => l.id === id)?.label ?? "Plain text";
}
