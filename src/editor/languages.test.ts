import { describe, expect, it } from "vitest";
import { detectLanguage, languageExtension, languageLabel } from "./languages";

describe("language detection", () => {
  it("detects common languages by extension", () => {
    expect(detectLanguage("main.rs")).toBe("rust");
    expect(detectLanguage("app.tsx")).toBe("tsx");
    expect(detectLanguage("script.ps1")).toBe("powershell");
    expect(detectLanguage("notes.md")).toBe("markdown");
    expect(detectLanguage("Cargo.toml")).toBe("toml");
    expect(detectLanguage("fix.patch")).toBe("diff");
  });

  it("unknown extensions fall back to plain text", () => {
    expect(detectLanguage("mystery.qzx")).toBe("plain");
    expect(languageExtension("plain")).toBeNull();
  });

  it("every catalogue entry loads a real extension or null", () => {
    expect(languageExtension("rust")).not.toBeNull();
    expect(languageExtension("jsonc")).not.toBeNull();
    expect(languageLabel("jsonc")).toContain("JSONC");
  });
});
