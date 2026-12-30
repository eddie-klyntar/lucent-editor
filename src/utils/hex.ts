export function formatOffset(n: number): string {
  return Math.max(0, Math.floor(n)).toString(16).toUpperCase().padStart(12, "0");
}

/** Accepts "0x1F", "1Fh", "31", "0b101" is NOT supported (decimal/hex only). */
export function parseOffset(input: string): number | null {
  const s = input.trim().toLowerCase().replace(/\s+/g, "");
  if (!s) return null;
  let m = /^0x([0-9a-f]+)$/.exec(s);
  if (m) return safe(parseInt(m[1], 16));
  m = /^([0-9a-f]+)h$/.exec(s);
  if (m) return safe(parseInt(m[1], 16));
  if (/^[0-9]+$/.test(s)) return safe(parseInt(s, 10));
  if (/^[0-9a-f]+$/.test(s)) return safe(parseInt(s, 16));
  return null;
}
function safe(n: number): number | null {
  return Number.isFinite(n) && n >= 0 && n <= Number.MAX_SAFE_INTEGER ? n : null;
}

export function byteHex(b: number): string {
  return b.toString(16).toUpperCase().padStart(2, "0");
}

export function bytesToHex(bytes: Uint8Array, sep = " "): string {
  return Array.from(bytes, byteHex).join(sep);
}

export function asciiChar(b: number): string {
  return b >= 0x20 && b <= 0x7e ? String.fromCharCode(b) : ".";
}

export function bytesToAscii(bytes: Uint8Array): string {
  return Array.from(bytes, asciiChar).join("");
}

/** Parse "89 50 4E", "89504e", "0x89,0x50" into bytes; null when invalid. */
export function parseHexNeedle(input: string): Uint8Array | null {
  const cleaned = input.replace(/0x/gi, "").replace(/[,;\s]+/g, "");
  if (!cleaned || cleaned.length % 2 !== 0 || !/^[0-9a-f]+$/i.test(cleaned)) return null;
  const out = new Uint8Array(cleaned.length / 2);
  for (let i = 0; i < out.length; i += 1) out[i] = parseInt(cleaned.slice(i * 2, i * 2 + 2), 16);
  return out;
}

export function asciiNeedle(input: string): Uint8Array {
  return new TextEncoder().encode(input);
}

export interface HexRow { offset: number; bytes: number[] }

export function chunkRows(bytes: Uint8Array, baseOffset: number, perRow = 16): HexRow[] {
  const rows: HexRow[] = [];
  for (let i = 0; i < bytes.length; i += perRow) {
    rows.push({ offset: baseOffset + i, bytes: Array.from(bytes.subarray(i, i + perRow)) });
  }
  return rows;
}
