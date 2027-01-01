//! Persisted user settings with validation and safe fallbacks. A malformed
//! settings file never prevents startup; defaults are used and reported.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const THEMES: &[&str] = &[
    "obsidian-glass", "midnight-blue", "aurora", "nord", "dracula",
    "monokai", "arctic-light", "solarized-light", "paper", "rose-quartz",
];
pub const STYLES: &[&str] = &["minimal", "balanced", "compact", "comfortable", "focus"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: String,
    pub custom_themes: Vec<serde_json::Value>,
    pub auto_close_pairs: bool,
    pub autocomplete: bool,
    pub style: String,
    pub glass_opacity: f64,
    pub native_blur: bool,
    pub blur_intensity: u32,
    pub reduced_motion: bool,
    pub high_contrast: bool,
    pub ui_scale: f64,
    pub font_family: String,
    pub font_size: u32,
    pub line_height: f64,
    pub tab_width: u32,
    pub insert_spaces: bool,
    pub line_numbers: bool,
    pub word_wrap: bool,
    pub highlight_current_line: bool,
    pub default_encoding: String,
    pub default_line_ending: String,
    pub full_edit_max_mb: u32,
    pub large_edit_max_mb: u32,
    pub check_external_changes: bool,
    pub recovery_enabled: bool,
    pub recovery_retention_days: u32,
    pub restore_session: bool,
    pub explorer_visible: bool,
    pub excluded_folders: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "obsidian-glass".into(),
            custom_themes: Vec::new(),
            auto_close_pairs: true,
            autocomplete: true,
            style: "balanced".into(),
            glass_opacity: 0.82,
            native_blur: true,
            blur_intensity: 24,
            reduced_motion: false,
            high_contrast: false,
            ui_scale: 1.0,
            font_family: "\"Cascadia Code\", \"Cascadia Mono\", Consolas, \"Courier New\", monospace".into(),
            font_size: 14,
            line_height: 1.55,
            tab_width: 4,
            insert_spaces: true,
            line_numbers: true,
            word_wrap: false,
            highlight_current_line: true,
            default_encoding: "utf-8".into(),
            default_line_ending: "lf".into(),
            full_edit_max_mb: 8,
            large_edit_max_mb: 64,
            check_external_changes: true,
            recovery_enabled: true,
            recovery_retention_days: 7,
            restore_session: true,
            explorer_visible: true,
            excluded_folders: [".git", "node_modules", "target", "dist", ".next", "__pycache__", ".venv"]
                .iter().map(|s| s.to_string()).collect(),
        }
    }
}

impl Settings {
    /// Clamp/repair values; unknown theme/style/encoding fall back to defaults.
    pub fn validated(mut self) -> Self {
        let d = Settings::default();
        self.custom_themes.retain(|theme| {
            let Some(id) = theme.get("id").and_then(serde_json::Value::as_str) else { return false; };
            id.starts_with("custom-")
                && id.len() <= 64
                && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                && serde_json::to_vec(theme).is_ok_and(|bytes| bytes.len() <= 12 * 1024)
        });
        self.custom_themes.truncate(24);
        if serde_json::to_vec(&self.custom_themes).map_or(true, |bytes| bytes.len() > 256 * 1024) {
            self.custom_themes.clear();
        }
        let custom_theme_exists = self.custom_themes.iter()
            .any(|theme| theme.get("id").and_then(serde_json::Value::as_str) == Some(self.theme.as_str()));
        if !THEMES.contains(&self.theme.as_str()) && !custom_theme_exists { self.theme = d.theme; }
        if !STYLES.contains(&self.style.as_str()) { self.style = d.style; }
        if !self.glass_opacity.is_finite() { self.glass_opacity = d.glass_opacity; }
        self.glass_opacity = self.glass_opacity.clamp(0.30, 1.0);
        self.blur_intensity = self.blur_intensity.min(48);
        if !self.ui_scale.is_finite() { self.ui_scale = 1.0; }
        self.ui_scale = self.ui_scale.clamp(0.85, 1.5);
        self.font_size = self.font_size.clamp(8, 32);
        if !self.line_height.is_finite() { self.line_height = d.line_height; }
        self.line_height = self.line_height.clamp(1.0, 2.4);
        self.tab_width = self.tab_width.clamp(1, 8);
        if crate::encoding::resolve(&self.default_encoding).is_none() { self.default_encoding = d.default_encoding; }
        if !["lf", "crlf", "cr"].contains(&self.default_line_ending.as_str()) { self.default_line_ending = d.default_line_ending; }
        self.full_edit_max_mb = self.full_edit_max_mb.clamp(1, 256);
        self.large_edit_max_mb = self.large_edit_max_mb.clamp(self.full_edit_max_mb, 1024);
        self.recovery_retention_days = self.recovery_retention_days.clamp(1, 90);
        if self.font_family.trim().is_empty() { self.font_family = d.font_family; }
        self.excluded_folders.retain(|s| !s.is_empty() && s.len() <= 128 && !s.contains('/') && !s.contains('\\'));
        if self.excluded_folders.len() > 64 { self.excluded_folders.truncate(64); }
        self
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedSettings { pub settings: Settings, pub was_malformed: bool, pub was_missing: bool }

pub fn load(path: &Path) -> LoadedSettings {
    match std::fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<Settings>(&bytes) {
            Ok(s) => LoadedSettings { settings: s.validated(), was_malformed: false, was_missing: false },
            Err(_) => LoadedSettings { settings: Settings::default(), was_malformed: true, was_missing: false },
        },
        Err(_) => LoadedSettings { settings: Settings::default(), was_malformed: false, was_missing: true },
    }
}

pub fn store(path: &Path, settings: &Settings) -> Result<(), crate::error::LucentError> {
    let s = settings.clone().validated();
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    let json = serde_json::to_vec_pretty(&s).map_err(|e| crate::error::LucentError::Io(e.to_string()))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn older_settings_files_receive_new_editor_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"theme":"nord"}"#).unwrap();
        assert!(settings.auto_close_pairs);
        assert!(settings.autocomplete);
        assert!(settings.custom_themes.is_empty());
        assert_eq!(settings.validated().theme, "nord");
    }

    #[test]
    fn a_saved_custom_theme_can_be_selected() {
        let settings = Settings {
            theme: "custom-copper".into(),
            custom_themes: vec![serde_json::json!({"id":"custom-copper","name":"Copper"})],
            ..Settings::default()
        };
        assert_eq!(settings.validated().theme, "custom-copper");
    }

    #[test]
    fn unknown_custom_theme_ids_are_rejected() {
        let settings = Settings {
            theme: "custom-missing".into(),
            ..Settings::default()
        };
        assert_eq!(settings.validated().theme, "obsidian-glass");
    }
}
