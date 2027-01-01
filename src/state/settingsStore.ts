import { create } from "zustand";
import type { Settings } from "../types";
import { clampSettings, DEFAULT_SETTINGS } from "../constants";
import { backend } from "../services/backend";
import { applyTheme, glassTint } from "../themes/apply";
import { applyStyle } from "../styles/styles";
import { setGlass } from "../services/tauri";
import { useUiStore } from "./uiStore";
import { errMessage } from "../utils/errors";

interface SettingsState {
  settings: Settings;
  loaded: boolean;
  init(): Promise<void>;
  update(partial: Partial<Settings>): void;
  resetAppearance(): void;
}

let persistTimer: number | null = null;

function applyAll(s: Settings) {
  applyTheme(s.theme, s.glassOpacity, s.highContrast, s.customThemes);
  applyStyle(s.style, s.reducedMotion, s.uiScale);
  document.documentElement.style.setProperty("--blur", `${s.nativeBlur ? Math.min(s.blurIntensity, 28) : s.blurIntensity}px`);
  document.documentElement.style.setProperty("--font-editor", `${s.fontFamily}, "Segoe UI", Tahoma, Arial, sans-serif`);
  document.documentElement.style.setProperty("--font-size-editor", `${s.fontSize}px`);
  document.documentElement.style.setProperty("--line-height-editor", String(s.lineHeight));
  document.documentElement.style.setProperty("--editor-line-height", `${s.fontSize * s.lineHeight}px`);
}

async function syncGlass(s: Settings) {
  const mode = s.nativeBlur ? "acrylic" : "none";
  const ok = await setGlass(mode, glassTint(s.theme, s.glassOpacity, s.customThemes));
  useUiStore.getState().setNativeGlass(ok);
  document.documentElement.dataset.glass = ok ? "native" : "css";
}

export const useSettingsStore = create<SettingsState>((set, get) => ({
  settings: { ...DEFAULT_SETTINGS },
  loaded: false,

  init: async () => {
    try {
      const loaded = await backend.getSettings();
      const settings = clampSettings(loaded.settings);
      set({ settings, loaded: true });
      applyAll(settings);
      void syncGlass(settings);
      if (loaded.wasMalformed) {
        useUiStore.getState().toast("warning", "Settings file was malformed; safe defaults were loaded.");
      }
    } catch (e) {
      set({ loaded: true });
      applyAll(get().settings);
      useUiStore.getState().toast("error", `Could not load settings: ${errMessage(e)}`);
    }
  },

  update: (partial) => {
    const next = clampSettings({ ...get().settings, ...partial });
    set({ settings: next });
    applyAll(next);
    if ("nativeBlur" in partial || "glassOpacity" in partial || "theme" in partial || "customThemes" in partial) void syncGlass(next);
    if (persistTimer !== null) window.clearTimeout(persistTimer);
    persistTimer = window.setTimeout(() => {
      backend.saveSettings(next).catch((e) =>
        useUiStore.getState().toast("error", `Could not save settings: ${errMessage(e)}`));
    }, 400);
  },

  resetAppearance: () => {
    const d = DEFAULT_SETTINGS;
    get().update({
      theme: d.theme, style: d.style, glassOpacity: d.glassOpacity, nativeBlur: d.nativeBlur,
      blurIntensity: d.blurIntensity, reducedMotion: d.reducedMotion, highContrast: d.highContrast, uiScale: d.uiScale,
    });
  },
}));
