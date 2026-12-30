import { beforeEach, describe, expect, it } from "vitest";
import { mockBackend, outcomeText, textPayload } from "../test/mocks";
import { useDocsStore } from "./docsStore";
import { useUiStore } from "./uiStore";

const backend = mockBackend();

function reset() {
  useDocsStore.setState({ docs: [], activeId: null, untitledCounter: 0 });
  useUiStore.setState({ dialog: null, toasts: [], busy: null });
}

describe("docsStore", () => {
  beforeEach(() => { reset(); backend.openFile.mockClear(); backend.canonicalPath.mockClear(); });

  it("creates untitled documents and tracks dirty state", () => {
    const id = useDocsStore.getState().newDoc();
    const d = useDocsStore.getState().textDoc(id)!;
    expect(d.name).toBe("untitled-1.txt");
    expect(d.dirty).toBe(false);
    useDocsStore.getState().updateContent(id, "typed");
    expect(useDocsStore.getState().textDoc(id)!.content).toBe("typed");
  });

  it("opens text files and deduplicates by canonical path", async () => {
    backend.openFile.mockResolvedValueOnce(outcomeText());
    await useDocsStore.getState().openPath("C:\\a.txt");
    expect(useDocsStore.getState().docs).toHaveLength(1);
    await useDocsStore.getState().openPath("C:\\a.txt");
    expect(useDocsStore.getState().docs).toHaveLength(1);
    expect(backend.openFile).toHaveBeenCalledTimes(1);
  });

  it("opens binary outcomes as read-only binary docs", async () => {
    backend.openFile.mockResolvedValueOnce({ kind: "binary", meta: { size: 4, mtimeMs: 1, readonly: false }, hint: "PNG image" });
    await useDocsStore.getState().openPath("C:\\img.png");
    const d = useDocsStore.getState().active()!;
    expect(d.kind).toBe("binary");
  });

  it("surfaces the large-file confirmation instead of loading blindly", async () => {
    backend.openFile.mockResolvedValueOnce({
      kind: "needsLargeConfirm",
      meta: { size: 20_000_000, mtimeMs: 1, readonly: false },
      info: textPayload(),
    });
    await useDocsStore.getState().openPath("C:\\big.log");
    expect(useDocsStore.getState().docs).toHaveLength(0);
    expect(useUiStore.getState().dialog?.type).toBe("large");
  });

  it("lossy documents block plain save until acknowledged", async () => {
    backend.openFile.mockResolvedValueOnce(outcomeText({ exact: false, confidence: "heuristic", encoding: "windows-1252" }));
    await useDocsStore.getState().openPath("C:\\legacy.txt");
    const id = useDocsStore.getState().active()!.id;
    useDocsStore.getState().updateContent(id, "edited");
    const ok = await useDocsStore.getState().save(id);
    expect(ok).toBe(false);
    expect(useUiStore.getState().dialog?.type).toBe("lossy");
    useDocsStore.getState().convertLossy(id);
    useUiStore.setState({ dialog: null });
    const ok2 = await useDocsStore.getState().save(id);
    expect(ok2).toBe(true);
    expect(backend.saveText).toHaveBeenCalled();
  });

  it("close prompts on dirty docs and honours cancel", async () => {
    const id = useDocsStore.getState().newDoc();
    useDocsStore.getState().updateContent(id, "unsaved");
    const p = useDocsStore.getState().requestClose(id);
    await Promise.resolve();
    const dlg = useUiStore.getState().dialog;
    expect(dlg?.type).toBe("confirm");
    if (dlg?.type === "confirm") dlg.resolve("cancel");
    await p;
    expect(useDocsStore.getState().docs).toHaveLength(1);
  });

  it("cycles tabs and marks saved state", async () => {
    const a = useDocsStore.getState().newDoc();
    const b = useDocsStore.getState().newDoc();
    expect(useDocsStore.getState().activeId).toBe(b);
    useDocsStore.getState().cycle(1);
    expect(useDocsStore.getState().activeId).toBe(a);
    useDocsStore.getState().updateContent(a, "x");
    useDocsStore.getState().applySaved(a, "C:\\x.txt", { mtimeMs: 9, size: 1, bytesWritten: 1 });
    expect(useDocsStore.getState().textDoc(a)!.dirty).toBe(false);
    expect(useDocsStore.getState().textDoc(a)!.path).toBe("C:\\x.txt");
  });
});
