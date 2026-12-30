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

  it("unknown extensions fall back to plain text", async () => {
    expect(detectLanguage("mystery.qzx")).toBe("plain");
    await expect(languageExtension("plain")).resolves.toBeNull();
  });

  it("loads language extensions on demand", async () => {
    await expect(languageExtension("rust")).resolves.not.toBeNull();
    await expect(languageExtension("jsonc")).resolves.not.toBeNull();
    expect(languageLabel("jsonc")).toContain("JSONC");
  });
});
