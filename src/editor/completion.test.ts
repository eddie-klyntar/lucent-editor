import { describe, expect, it } from "vitest";
import { EditorState } from "@codemirror/state";
import { CompletionContext } from "@codemirror/autocomplete";
import { localCompletionSource } from "./completion";

describe("local completion", () => {
  it("offers Markdown structure shortcuts", async () => {
    const state = EditorState.create({ doc: "mdh" });
    const context = new CompletionContext(state, state.doc.length, true);
    const result = await localCompletionSource("markdown")(context);
    expect(result?.options.map((item) => item.label)).toContain("mdh1");
  });

  it("suggests words already present in the same document", async () => {
    const state = EditorState.create({ doc: "مرحبا بالعالم\nمر" });
    const context = new CompletionContext(state, state.doc.length, true);
    const result = await localCompletionSource("plain")(context);
    expect(result?.options.some((item) => item.label === "مرحبا")).toBe(true);
  });
});
