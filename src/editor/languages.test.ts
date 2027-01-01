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
    expect(detectLanguage("Dockerfile")).toBe("dockerfile");
    expect(detectLanguage("CMakeLists.txt")).toBe("cmake");
    expect(detectLanguage("analysis.jl")).toBe("julia");
    expect(detectLanguage("build.gradle")).toBe("groovy");
    expect(detectLanguage("nginx.default.conf")).toBe("nginx");
  });

  it("unknown extensions fall back to plain text", async () => {
    expect(detectLanguage("mystery.qzx")).toBe("plain");
    await expect(languageExtension("plain")).resolves.toBeNull();
  });

  it("loads language extensions on demand", async () => {
    await expect(languageExtension("rust")).resolves.not.toBeNull();
    await expect(languageExtension("jsonc")).resolves.not.toBeNull();
    for (const id of ["dockerfile", "cmake", "coffeescript", "dart", "haskell", "julia", "nginx", "perl", "scala", "protobuf", "groovy", "clojure", "pascal", "fortran", "cobol"]) {
      await expect(languageExtension(id), id).resolves.not.toBeNull();
    }
    expect(languageLabel("jsonc")).toContain("JSONC");
  });
});
