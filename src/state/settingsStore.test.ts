import { describe, expect, it } from "vitest";
import { mockBackend } from "../test/mocks";
import { useSettingsStore } from "./settingsStore";
import { DEFAULT_SETTINGS } from "../constants";

const backend = mockBackend();

describe("settingsStore", () => {
  it("clamps invalid values on update", () => {
    useSettingsStore.setState({ settings: { ...DEFAULT_SETTINGS }, loaded: true });
    useSettingsStore.getState().update({ fontSize: 999, glassOpacity: 5, tabWidth: 0 });
    const s = useSettingsStore.getState().settings;
    expect(s.fontSize).toBe(32);
    expect(s.glassOpacity).toBe(1);
    expect(s.tabWidth).toBe(1);
  });

  it("persists theme and style choices and applies them to the document", () => {
    useSettingsStore.getState().update({ theme: "nord", style: "compact" });
    expect(document.documentElement.dataset.theme).toBe("nord");
    expect(document.documentElement.dataset.style).toBe("compact");
    expect(useSettingsStore.getState().settings.theme).toBe("nord");
  });

  it("loads settings from the backend on init", async () => {
    backend.getSettings.mockResolvedValueOnce({
      settings: { ...DEFAULT_SETTINGS, theme: "dracula" }, wasMalformed: false, wasMissing: false,
    });
    await useSettingsStore.getState().init();
    expect(useSettingsStore.getState().settings.theme).toBe("dracula");
    expect(document.documentElement.dataset.theme).toBe("dracula");
  });
});
