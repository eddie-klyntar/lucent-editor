let counter = 0;
export function uid(prefix = "doc"): string {
  counter += 1;
  const c = globalThis.crypto;
  if (c && typeof c.randomUUID === "function") return `${prefix}-${c.randomUUID()}`;
  return `${prefix}-${Date.now().toString(36)}-${counter}`;
}
