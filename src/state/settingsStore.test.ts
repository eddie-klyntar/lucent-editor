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

  it("persists custom themes and activates their independent syntax palette", () => {
    const custom = {
      id: "custom-test-persist", name: "Test palette", dark: true,
      canvas: "#11131A", glass: "#1B202CDE", editor: "#0D1018F5",
      text: "#E8EBF2", muted: "#9299A8", accent: "#E0A458",
      syntax: {
        keyword: "#C792EA", string: "#C3E88D", number: "#F78C6C", comment: "#697386",
        function: "#82AAFF", type: "#FFCB6B", variable: "#D6DEEB", operator: "#89DDFF",
        tag: "#F07178", attribute: "#FFCB6B", constant: "#F78C6C", heading: "#82AAFF", link: "#89DDFF",
      },
    };
    useSettingsStore.getState().update({ customThemes: [custom], theme: custom.id });
    expect(useSettingsStore.getState().settings.theme).toBe(custom.id);
    expect(document.documentElement.dataset.theme).toBe(custom.id);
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
