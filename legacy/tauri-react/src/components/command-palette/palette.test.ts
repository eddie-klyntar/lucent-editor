import { describe, expect, it } from "vitest";
import { mockBackend } from "../../test/mocks";
import { buildCommands } from "./commands";
import { fuzzyScore } from "../../utils/fuzzy";
import { useDocsStore } from "../../state/docsStore";
import { useSettingsStore } from "../../state/settingsStore";

mockBackend();

describe("command palette", () => {
  it("exposes real commands including themes and styles", () => {
    const cmds = buildCommands();
    const ids = cmds.map((c) => c.id);
    expect(ids).toContain("save");
    expect(ids).toContain("reopen-encoding");
    expect(ids).toContain("theme-nord");
    expect(ids).toContain("style-focus");
    expect(cmds.length).toBeGreaterThanOrEqual(30);
  });

  it("commands mutate real state", () => {
    useDocsStore.setState({ docs: [], activeId: null, untitledCounter: 0 });
    const newCmd = buildCommands().find((c) => c.id === "new")!;
    newCmd.run();
    expect(useDocsStore.getState().docs).toHaveLength(1);
    const themeCmd = buildCommands().find((c) => c.id === "theme-monokai")!;
    themeCmd.run();
    expect(useSettingsStore.getState().settings.theme).toBe("monokai");
  });

  it("fuzzy filter ranks exact-ish matches first and rejects non-matches", () => {
    expect(fuzzyScore("save as", "File Save As…")).toBeGreaterThan(fuzzyScore("save as", "View Toggle Word Wrap"));
    expect(fuzzyScore("zzzz", "Save")).toBe(-1);
    expect(fuzzyScore("", "anything")).toBe(0);
  });
});
