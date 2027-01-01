export function hexToRgb(hex: string): [number, number, number] {
  const h = hex.replace("#", "");
  const n = parseInt(h.slice(0, 6), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function alphaOf(hex: string): number {
  const h = hex.replace("#", "");
  return h.length >= 8 ? parseInt(h.slice(6, 8), 16) / 255 : 1;
}

export function rgba(hex: string, alphaOverride?: number): string {
  const [r, g, b] = hexToRgb(hex);
  const a = alphaOverride ?? alphaOf(hex);
  return `rgba(${r}, ${g}, ${b}, ${Number(a.toFixed(3))})`;
}

function chan(v: number): number {
  const s = v / 255;
  return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
}

export function luminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex);
  return 0.2126 * chan(r) + 0.7152 * chan(g) + 0.0722 * chan(b);
}

/** Composite a possibly-translucent foreground over an opaque background. */
export function flatten(fg: string, bg: string): string {
  const a = alphaOf(fg);
  const [fr, fg2, fb] = hexToRgb(fg);
  const [br, bg2, bb] = hexToRgb(bg);
  const mix = (f: number, b: number) => Math.round(f * a + b * (1 - a));
  const to = (n: number) => n.toString(16).padStart(2, "0");
  return `#${to(mix(fr, br))}${to(mix(fg2, bg2))}${to(mix(fb, bb))}`;
}

export function contrastRatio(fg: string, bg: string): number {
  const l1 = luminance(flatten(fg, bg));
  const l2 = luminance(flatten(bg, bg));
  const [hi, lo] = l1 >= l2 ? [l1, l2] : [l2, l1];
  return (hi + 0.05) / (lo + 0.05);
}

export function mixHex(a: string, b: string, t: number): string {
  const [ar, ag, ab] = hexToRgb(a);
  const [br, bg, bb] = hexToRgb(b);
  const m = (x: number, y: number) => Math.round(x + (y - x) * t);
  const to = (n: number) => n.toString(16).padStart(2, "0");
  return `#${to(m(ar, br))}${to(m(ag, bg))}${to(m(ab, bb))}`;
}

/** Nudge a colour toward black/white until it reaches `min` contrast on bg. */
export function ensureContrast(color: string, bg: string, min: number): string {
  if (contrastRatio(color, bg) >= min) return color;
  const target = luminance(bg) > 0.4 ? "#000000" : "#ffffff";
  let c = color;
  for (let i = 0; i < 24; i += 1) {
    c = mixHex(c, target, 0.08);
    if (contrastRatio(c, bg) >= min) break;
  }
  return c;
}
