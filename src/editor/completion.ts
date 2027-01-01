import type { Completion, CompletionContext, CompletionSource } from "@codemirror/autocomplete";

const markdownCompletions: Completion[] = [
  { label: "mdh1", detail: "Markdown · level 1 heading", apply: "# " },
  { label: "mdh2", detail: "Markdown · level 2 heading", apply: "## " },
  { label: "mdlink", detail: "Markdown · link", apply: "[]()" },
  { label: "mdimage", detail: "Markdown · image", apply: "![]()" },
  { label: "mdcode", detail: "Markdown · fenced code block", apply: "```\n\n```", type: "text" },
  { label: "mdtask", detail: "Markdown · task item", apply: "- [ ] " },
  { label: "mdquote", detail: "Markdown · block quote", apply: "> " },
  { label: "mdtable", detail: "Markdown · table skeleton", apply: "| Column | Value |\n| --- | --- |\n|  |  |", type: "text" },
];

const languageCompletions: Record<string, Completion[]> = {
  javascript: [
    { label: "console.log", detail: "Log to console", apply: "console.log()" },
    { label: "async function", detail: "Async function", apply: "async function name() {\n  \n}" },
  ],
  jsx: [{ label: "useState", detail: "React state hook", apply: "useState()" }],
  typescript: [
    { label: "interface", detail: "TypeScript interface", apply: "interface Name {\n  \n}" },
    { label: "type", detail: "Type alias", apply: "type Name = " },
  ],
  tsx: [{ label: "useState", detail: "React state hook", apply: "useState()" }],
  python: [
    { label: "def", detail: "Python function", apply: "def name():\n    pass" },
    { label: "if __name__", detail: "Python script entry point", apply: 'if __name__ == "__main__":\n    ' },
  ],
  rust: [
    { label: "fn", detail: "Rust function", apply: "fn name() {\n    \n}" },
    { label: "impl", detail: "Rust implementation block", apply: "impl Type {\n    \n}" },
  ],
  json: [
    { label: "true", detail: "JSON boolean" },
    { label: "false", detail: "JSON boolean" },
    { label: "null", detail: "JSON null" },
  ],
};

function documentWords(context: CompletionContext, prefix: string): Completion[] {
  if (prefix.length < 2) return [];
  const sample = context.state.doc.sliceString(0, 300_000);
  const counts = new Map<string, number>();
  const pattern = /[\p{L}_$][\p{L}\p{M}\p{N}_$-]{1,}/gu;
  for (const match of sample.matchAll(pattern)) {
    const word = match[0];
    if (word === prefix || !word.toLocaleLowerCase().startsWith(prefix.toLocaleLowerCase())) continue;
    counts.set(word, (counts.get(word) ?? 0) + 1);
  }
  return [...counts.entries()]
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .slice(0, 12)
    .map(([label, count]) => ({ label, type: "text", detail: "From this document", boost: Math.min(20, count) }));
}

/** Offline, document-aware suggestions. No model, network request, or telemetry. */
export function localCompletionSource(languageId: string): CompletionSource {
  return (context) => {
    const match = context.matchBefore(/[\p{L}\p{M}\p{N}_$-]*/u);
    if ((!match || match.from === match.to) && !context.explicit) return null;
    const prefix = match?.text ?? "";
    const from = match?.from ?? context.pos;
    const seen = new Set<string>();
    const options: Completion[] = [];
    const presets = languageId === "markdown" ? markdownCompletions : (languageCompletions[languageId] ?? []);
    for (const item of presets) {
      if (!prefix || item.label.toLocaleLowerCase().startsWith(prefix.toLocaleLowerCase())) {
        options.push(item);
        seen.add(item.label.toLocaleLowerCase());
      }
    }
    for (const item of documentWords(context, prefix)) {
      if (!seen.has(item.label.toLocaleLowerCase())) options.push(item);
    }
    if (!options.length) return null;
    return { from, options: options.slice(0, 18), validFor: /[\p{L}\p{M}\p{N}_$-]*/u };
  };
}
