import { describe, expect, it, beforeEach } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { mockBackend } from "../../test/mocks";
import { TabStrip } from "./TabStrip";
import { useDocsStore } from "../../state/docsStore";

mockBackend();

describe("TabStrip", () => {
  beforeEach(() => useDocsStore.setState({ docs: [], activeId: null, untitledCounter: 0 }));

  it("renders tabs with active and dirty indicators", () => {
    const a = useDocsStore.getState().newDoc();
    useDocsStore.getState().newDoc();
    useDocsStore.getState().updateContent(a, "changed");
    useDocsStore.getState().setActive(a);
    render(<TabStrip />);
    const tabs = screen.getAllByRole("tab");
    expect(tabs).toHaveLength(2);
    expect(tabs[0].getAttribute("aria-selected")).toBe("true");
    expect(screen.getByLabelText("Unsaved changes")).toBeTruthy();
  });

  it("switches active tab on click", () => {
    const a = useDocsStore.getState().newDoc();
    const b = useDocsStore.getState().newDoc();
    render(<TabStrip />);
    fireEvent.click(screen.getAllByRole("tab")[0]);
    expect(useDocsStore.getState().activeId).toBe(a);
    expect(useDocsStore.getState().activeId).not.toBe(b);
  });

  it("closes clean tabs via the close button", () => {
    useDocsStore.getState().newDoc();
    render(<TabStrip />);
    fireEvent.click(screen.getByLabelText(/Close untitled-1/));
    expect(useDocsStore.getState().docs).toHaveLength(0);
  });
});
