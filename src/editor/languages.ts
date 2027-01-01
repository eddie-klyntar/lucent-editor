import type { Extension } from "@codemirror/state";
import { StreamLanguage } from "@codemirror/language";
import { extOf } from "../utils/format";

export interface LanguageEntry {
  id: string;
  label: string;
  exts: string[];
  load: () => Promise<Extension | null>;
}

export const LANGUAGES: LanguageEntry[] = [
  { id: "plain", label: "Plain text", exts: ["txt", "log", "text", ""], load: async () => null },
  { id: "markdown", label: "Markdown", exts: ["md", "markdown", "mdown"], load: async () => (await import("@codemirror/lang-markdown")).markdown() },
  { id: "json", label: "JSON", exts: ["json", "jsonl", "map"], load: async () => (await import("@codemirror/lang-json")).json() },
  // JSONC has no dedicated verified grammar; the JavaScript grammar is used as a documented approximation.
  { id: "jsonc", label: "JSONC (JS grammar)", exts: ["jsonc"], load: async () => (await import("@codemirror/lang-javascript")).javascript() },
  { id: "yaml", label: "YAML", exts: ["yaml", "yml"], load: async () => (await import("@codemirror/lang-yaml")).yaml() },
  { id: "toml", label: "TOML", exts: ["toml"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/toml")).toml) },
  { id: "ini", label: "INI / properties", exts: ["ini", "cfg", "conf", "properties", "env"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/properties")).properties) },
  { id: "html", label: "HTML", exts: ["html", "htm", "xhtml"], load: async () => (await import("@codemirror/lang-html")).html() },
  { id: "xml", label: "XML", exts: ["xml", "xsd", "svg", "csproj", "plist"], load: async () => (await import("@codemirror/lang-xml")).xml() },
  { id: "css", label: "CSS", exts: ["css"], load: async () => (await import("@codemirror/lang-css")).css() },
  { id: "scss", label: "SCSS", exts: ["scss", "sass"], load: async () => (await import("@codemirror/lang-sass")).sass() },
  { id: "javascript", label: "JavaScript", exts: ["js", "mjs", "cjs"], load: async () => (await import("@codemirror/lang-javascript")).javascript() },
  { id: "jsx", label: "JSX", exts: ["jsx"], load: async () => (await import("@codemirror/lang-javascript")).javascript({ jsx: true }) },
  { id: "typescript", label: "TypeScript", exts: ["ts", "mts", "cts"], load: async () => (await import("@codemirror/lang-javascript")).javascript({ typescript: true }) },
  { id: "tsx", label: "TSX", exts: ["tsx"], load: async () => (await import("@codemirror/lang-javascript")).javascript({ jsx: true, typescript: true }) },
  { id: "python", label: "Python", exts: ["py", "pyi", "pyw"], load: async () => (await import("@codemirror/lang-python")).python() },
  { id: "rust", label: "Rust", exts: ["rs"], load: async () => (await import("@codemirror/lang-rust")).rust() },
  { id: "go", label: "Go", exts: ["go"], load: async () => (await import("@codemirror/lang-go")).go() },
  { id: "java", label: "Java", exts: ["java"], load: async () => (await import("@codemirror/lang-java")).java() },
  { id: "cpp", label: "C / C++", exts: ["c", "h", "cpp", "cc", "cxx", "hpp", "hh"], load: async () => (await import("@codemirror/lang-cpp")).cpp() },
  { id: "csharp", label: "C#", exts: ["cs"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/clike")).csharp) },
  { id: "sql", label: "SQL", exts: ["sql"], load: async () => (await import("@codemirror/lang-sql")).sql() },
  { id: "shell", label: "Shell / Bash", exts: ["sh", "bash", "zsh", "ksh"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/shell")).shell) },
  { id: "powershell", label: "PowerShell", exts: ["ps1", "psm1", "psd1"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/powershell")).powerShell) },
  { id: "php", label: "PHP", exts: ["php", "phtml"], load: async () => (await import("@codemirror/lang-php")).php() },
  { id: "ruby", label: "Ruby", exts: ["rb", "rake", "gemspec"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/ruby")).ruby) },
  { id: "kotlin", label: "Kotlin", exts: ["kt", "kts"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/clike")).kotlin) },
  { id: "swift", label: "Swift", exts: ["swift"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/swift")).swift) },
  { id: "lua", label: "Lua", exts: ["lua"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/lua")).lua) },
  { id: "dockerfile", label: "Dockerfile", exts: ["dockerfile"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/dockerfile")).dockerFile) },
  { id: "cmake", label: "CMake", exts: ["cmake", "cmake.in"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/cmake")).cmake) },
  { id: "coffeescript", label: "CoffeeScript", exts: ["coffee"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/coffeescript")).coffeeScript) },
  { id: "dart", label: "Dart", exts: ["dart"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/clike")).dart) },
  { id: "haskell", label: "Haskell", exts: ["hs", "lhs"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/haskell")).haskell) },
  { id: "julia", label: "Julia", exts: ["jl"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/julia")).julia) },
  { id: "nginx", label: "Nginx", exts: ["nginx"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/nginx")).nginx) },
  { id: "perl", label: "Perl", exts: ["pl", "pm"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/perl")).perl) },
  { id: "scala", label: "Scala", exts: ["scala"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/clike")).scala) },
  { id: "protobuf", label: "Protocol Buffers", exts: ["proto"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/protobuf")).protobuf) },
  { id: "groovy", label: "Groovy / Gradle", exts: ["groovy", "gradle"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/groovy")).groovy) },
  { id: "clojure", label: "Clojure / EDN", exts: ["clj", "cljc", "edn"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/clojure")).clojure) },
  { id: "pascal", label: "Pascal", exts: ["pas", "p"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/pascal")).pascal) },
  { id: "fortran", label: "Fortran", exts: ["f", "f90", "f95", "for"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/fortran")).fortran) },
  { id: "cobol", label: "COBOL", exts: ["cbl", "cob"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/cobol")).cobol) },
  { id: "diff", label: "Diff / patch", exts: ["diff", "patch"], load: async () => StreamLanguage.define((await import("@codemirror/legacy-modes/mode/diff")).diff) },
];

const extensionCache = new Map<string, Promise<Extension | null>>();

export function detectLanguage(name: string): string {
  const ext = extOf(name);
  const lower = name.toLowerCase();
  if (lower === "dockerfile" || lower === ".dockerignore") return "dockerfile";
  if (lower === "cmakelists.txt") return "cmake";
  if (lower === "jenkinsfile") return "groovy";
  if (/^nginx.*\.conf$/i.test(name)) return "nginx";
  if (lower === "makefile") return "shell";
  return LANGUAGES.find((language) => language.exts.includes(ext))?.id ?? "plain";
}

export function languageExtension(id: string): Promise<Extension | null> {
  const cached = extensionCache.get(id);
  if (cached) return cached;
  const entry = LANGUAGES.find((language) => language.id === id);
  if (!entry) return Promise.resolve(null);
  const pending = entry.load();
  extensionCache.set(id, pending);
  return pending;
}

export function languageLabel(id: string): string {
  return LANGUAGES.find((language) => language.id === id)?.label ?? "Plain text";
}
