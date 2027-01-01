import { describe, expect, it } from "vitest";
import { THEMES, buildThemeVars, createStarterTheme, getTheme, normaliseCustomThemes } from "./themes";
import { applyTheme } from "./apply";
import { contrastRatio, flatten } from "../utils/contrast";

describe("themes", () => {
  it("defines exactly the ten required themes", () => {
    expect(THEMES.map((t) => t.id)).toEqual([
      "obsidian-glass", "midnight-blue", "aurora", "nord", "dracula",
      "monokai", "arctic-light", "solarized-light", "paper", "rose-quartz",
    ]);
  });

  it("primary text meets WCAG AA on the editor surface for every theme", () => {
    for (const t of THEMES) {
      const editor = flatten(t.editor, t.canvas);
      expect(contrastRatio(t.text, editor), t.id).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("muted text is auto-adjusted to at least 3:1", () => {
    for (const t of THEMES) {
      const vars = buildThemeVars(t, { opacity: 0.82, highContrast: false });
      const editor = flatten(t.editor, t.canvas);
      const muted = vars["--muted"];
      const rgb = /rgba\((\d+), (\d+), (\d+)/.exec(muted);
      expect(rgb).not.toBeNull();
      const hex = `#${[rgb![1], rgb![2], rgb![3]].map((n) => Number(n).toString(16).padStart(2, "0")).join("")}`;
      expect(contrastRatio(hex, editor), t.id).toBeGreaterThanOrEqual(2.95);
    }
  });

  it("emits valid rgba tokens and syntax roles", () => {
    const vars = buildThemeVars(getTheme("nord"), { opacity: 0.8, highContrast: false });
    for (const v of Object.values(vars)) expect(v).toMatch(/^rgba\(\d+, \d+, \d+, [\d.]+\)$/);
    expect(vars["--syn-keyword"]).toBeDefined();
    expect(vars["--syn-comment"]).toBeDefined();
  });

  it("applyTheme writes variables and data attribute to the document", () => {
    applyTheme("dracula", 0.8, false);
    expect(document.documentElement.dataset.theme).toBe("dracula");
    expect(document.documentElement.style.getPropertyValue("--accent")).toContain("rgba");
    applyTheme("paper", 0.9, true);
    expect(document.documentElement.dataset.contrast).toBe("high");
  });

  it("unknown theme ids fall back to the default", () => {
    expect(getTheme("does-not-exist").id).toBe("obsidian-glass");
  });

  it("validates and resolves independent custom palettes", () => {
    const draft = createStarterTheme("custom-studio-test");
    draft.syntax.keyword = "#123456";
    const custom = normaliseCustomThemes([draft, { id: "bad id", name: "Invalid" }]);
    expect(custom).toHaveLength(1);
    expect(custom[0].syntax.keyword).toBe("#123456");
    expect(getTheme("custom-studio-test", custom).canvas).toBe("#11131A");
    expect(getTheme("custom-studio-test").id).toBe("obsidian-glass");
  });
});
