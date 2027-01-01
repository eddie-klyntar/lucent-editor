import { describe, expect, it } from "vitest";
import { STYLES, applyStyle, getStyle } from "./styles";

describe("styles", () => {
  it("defines the five required styles", () => {
    expect(STYLES.map((s) => s.id)).toEqual(["minimal", "balanced", "compact", "comfortable", "focus"]);
  });

  it("styles actually change layout variables", () => {
    applyStyle("compact", false, 1);
    const compact = document.documentElement.style.getPropertyValue("--toolbar-h");
    applyStyle("comfortable", false, 1);
    const comfortable = document.documentElement.style.getPropertyValue("--toolbar-h");
    expect(compact).not.toBe(comfortable);
  });

  it("focus hides toolbar, status and explorer", () => {
    const f = getStyle("focus").flags;
    expect(f.toolbar).toBe(false);
    expect(f.status).toBe(false);
    expect(f.explorerAllowed).toBe(false);
    expect(getStyle("balanced").flags.toolbar).toBe(true);
  });

  it("applies reduced motion and ui scale", () => {
    applyStyle("balanced", true, 1.25);
    expect(document.documentElement.dataset.motion).toBe("reduced");
    expect(document.documentElement.style.getPropertyValue("--ui-scale")).toBe("1.25");
  });
});
