import { buildThemeVars, getTheme, type ThemeDef } from "./themes";

export function applyTheme(themeId: string, opacity: number, highContrast: boolean, customThemes: readonly ThemeDef[] = []): void {
  const theme = getTheme(themeId, customThemes);
  const vars = buildThemeVars(theme, { opacity, highContrast });
  const root = document.documentElement;
  Object.entries(vars).forEach(([k, v]) => root.style.setProperty(k, v));
  root.dataset.theme = theme.id;
  root.dataset.contrast = highContrast ? "high" : "normal";
  root.style.colorScheme = theme.dark ? "dark" : "light";
}

export function glassTint(themeId: string, opacity: number, customThemes: readonly ThemeDef[] = []): [number, number, number, number] {
  const t = getTheme(themeId, customThemes);
  const h = t.canvas.replace("#", "");
  const n = parseInt(h.slice(0, 6), 16);
  const alpha = Math.round(Math.min(1, Math.max(0, 1 - opacity)) * 255);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255, alpha];
}
