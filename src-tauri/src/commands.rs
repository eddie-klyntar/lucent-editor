//! Tauri command layer. Thin, validated wrappers around lucent-core.
//! All file I/O runs on the blocking thread pool (never the main thread);
//! range reads return raw IPC bytes (ArrayBuffer on the frontend).

use lucent_core::encoding::LineEnding;
use lucent_core::error::LucentError;
use lucent_core::{binary, file_engine, paths, recovery, save, session, settings};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State};

#[derive(Default)]
pub struct SearchState(pub Mutex<HashMap<u64, Arc<AtomicBool>>>);

async fn io_block<T, F>(f: F) -> Result<T, LucentError>
where
    F: FnOnce() -> Result<T, LucentError> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| LucentError::Io(e.to_string()))?
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, LucentError> {
    app.path().app_data_dir().map_err(|e| LucentError::Io(e.to_string()))
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, LucentError> {
    Ok(data_dir(app)?.join("settings.json"))
}

fn recovery_dir(app: &AppHandle) -> Result<PathBuf, LucentError> {
    Ok(data_dir(app)?.join("recovery"))
}

fn session_path(app: &AppHandle) -> Result<PathBuf, LucentError> {
    Ok(data_dir(app)?.join("session.json"))
}

fn policy(app: &AppHandle) -> Result<file_engine::OpenPolicy, LucentError> {
    let s = settings::load(&settings_path(app)?).settings;
    Ok(file_engine::OpenPolicy {
        full_edit_max: s.full_edit_max_mb as u64 * 1024 * 1024,
        large_edit_max: s.large_edit_max_mb as u64 * 1024 * 1024,
    })
}

fn parse_eol(s: &str) -> Result<LineEnding, LucentError> {
    match s {
        "lf" => Ok(LineEnding::Lf),
        "crlf" => Ok(LineEnding::Crlf),
        "cr" => Ok(LineEnding::Cr),
        other => Err(LucentError::InvalidArgument(format!("unknown line ending: {other}"))),
    }
}

#[tauri::command]
pub async fn get_settings(app: AppHandle) -> Result<settings::LoadedSettings, LucentError> {
    let p = settings_path(&app)?;
    io_block(move || Ok(settings::load(&p))).await
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: settings::Settings) -> Result<(), LucentError> {
    let p = settings_path(&app)?;
    io_block(move || settings::store(&p, &settings)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo { pub version: String, pub os: String, pub arch: String }

#[cfg(windows)]
fn installed_fonts_from_registry() -> Vec<String> {
    use std::collections::BTreeSet;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    const FONT_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts";
    const SUFFIXES: &[&str] = &[
        " (TrueType Collection)", " (OpenType Collection)", " (TrueType)", " (OpenType)",
    ];

    let mut families = BTreeSet::new();
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        if let Ok(key) = RegKey::predef(hive).open_subkey(FONT_KEY) {
            for entry in key.enum_values() {
                if let Ok((display_name, _)) = entry {
                    let mut family = display_name.trim();
                    for suffix in SUFFIXES {
                        if let Some(stripped) = family.strip_suffix(suffix) {
                            family = stripped.trim();
                            break;
                        }
                    }
                    if !family.is_empty() {
                        families.insert(family.to_owned());
                    }
                }
            }
        }
    }

    for fallback in ["Cascadia Code", "Cascadia Mono", "Consolas", "Courier New"] {
        families.insert(fallback.to_owned());
    }
    families.into_iter().collect()
}

fn fallback_font_families() -> Vec<String> {
    vec![
        "Cascadia Code".into(),
        "Cascadia Mono".into(),
        "Consolas".into(),
        "Courier New".into(),
        "Lucida Console".into(),
    ]
}

#[tauri::command]
pub async fn list_installed_fonts() -> Vec<String> {
    #[cfg(windows)]
    {
        return tauri::async_runtime::spawn_blocking(installed_fonts_from_registry)
            .await
            .unwrap_or_else(|_| fallback_font_families());
    }

    #[cfg(not(windows))]
    {
        fallback_font_families()
    }
}

#[tauri::command]
pub fn get_app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
    }
}

#[tauri::command]
pub async fn inspect_file(path: String) -> Result<file_engine::Inspection, LucentError> {
    let p = paths::validate_absolute(&path)?;
    io_block(move || file_engine::inspect(&p)).await
}

#[tauri::command]
pub async fn open_file(app: AppHandle, path: String, allow_large: bool) -> Result<file_engine::OpenOutcome, LucentError> {
    let p = paths::validate_absolute(&path)?;
    let pol = policy(&app)?;
    io_block(move || file_engine::open_file(&p, pol, allow_large)).await
}

#[tauri::command]
pub async fn open_with_encoding(app: AppHandle, path: String, encoding: String) -> Result<file_engine::TextDoc, LucentError> {
    let p = paths::validate_absolute(&path)?;
    let pol = policy(&app)?;
    io_block(move || file_engine::open_with_encoding(&p, &encoding, pol)).await
}

/// Bounded range read; returns raw bytes (frontend receives an ArrayBuffer).
#[tauri::command]
pub async fn read_range(path: String, offset: u64, len: usize) -> Result<tauri::ipc::Response, LucentError> {
    let p = paths::validate_absolute(&path)?;
    let page = io_block(move || file_engine::read_range(&p, offset, len)).await?;
    Ok(tauri::ipc::Response::new(page.bytes))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn save_text(
    path: String,
    content: String,
    encoding: String,
    bom: bool,
    line_ending: String,
    expected_mtime_ms: Option<u64>,
    expected_size: Option<u64>,
    force: bool,
) -> Result<save::SaveReceipt, LucentError> {
    let p = paths::validate_absolute(&path)?;
    let eol = parse_eol(&line_ending)?;
    io_block(move || {
        save::save(&save::SaveRequest {
            path: &p,
            text_lf: &content,
            encoding: &encoding,
            bom,
            eol,
            expected_mtime_ms,
            expected_size,
            force,
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntryInfo { pub name: String, pub path: String, pub is_dir: bool, pub is_symlink: bool }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirListing { pub entries: Vec<DirEntryInfo>, pub truncated: bool }

/// Lazy, single-level directory listing. Symlinks are reported but never
/// traversed; excluded folder names are filtered; output is capped.
#[tauri::command]
pub async fn list_dir(path: String, excluded: Vec<String>) -> Result<DirListing, LucentError> {
    let p = paths::validate_absolute(&path)?;
    io_block(move || {
        let mut entries = Vec::new();
        let mut truncated = false;
        let excluded_lower: Vec<String> = excluded.iter().map(|s| s.to_ascii_lowercase()).collect();
        for e in std::fs::read_dir(&p)? {
            let e = e?;
            if entries.len() >= 5000 { truncated = true; break; }
            let name = e.file_name().to_string_lossy().into_owned();
            let ft = e.file_type()?;
            let is_symlink = ft.is_symlink();
            let is_dir = ft.is_dir(); // does not follow symlinks
            if is_dir && excluded_lower.contains(&name.to_ascii_lowercase()) { continue; }
            entries.push(DirEntryInfo {
                name,
                path: e.path().to_string_lossy().into_owned(),
                is_dir,
                is_symlink,
            });
        }
        entries.sort_by(|a, b| {
            b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(DirListing { entries, truncated })
    })
    .await
}

#[tauri::command]
pub async fn canonical_path(path: String) -> Result<String, LucentError> {
    let p = paths::validate_absolute(&path)?;
    io_block(move || Ok(paths::canonical(&p).to_string_lossy().into_owned())).await
}

#[tauri::command]
pub async fn search_bytes(
    state: State<'_, SearchState>,
    path: String,
    needle: Vec<u8>,
    from: u64,
    forward: bool,
    wrap: bool,
    search_id: u64,
) -> Result<Option<u64>, LucentError> {
    let p = paths::validate_absolute(&path)?;
    if needle.is_empty() || needle.len() > 4096 {
        return Err(LucentError::InvalidArgument("search pattern must be 1..=4096 bytes".into()));
    }
    let token = Arc::new(AtomicBool::new(false));
    {
        let mut map = state.0.lock().map_err(|e| LucentError::Io(e.to_string()))?;
        map.insert(search_id, token.clone());
    }
    let result = io_block(move || binary::search_bytes(&p, &needle, from, forward, wrap, &token)).await;
    if let Ok(mut map) = state.0.lock() { map.remove(&search_id); }
    result
}

#[tauri::command]
pub async fn cancel_search(state: State<'_, SearchState>, search_id: u64) -> Result<(), LucentError> {
    let map = state.0.lock().map_err(|e| LucentError::Io(e.to_string()))?;
    if let Some(t) = map.get(&search_id) { t.store(true, Ordering::Relaxed); }
    Ok(())
}

#[tauri::command]
pub async fn list_recovery(app: AppHandle) -> Result<Vec<recovery::RecoveryEntry>, LucentError> {
    let root = recovery_dir(&app)?;
    let days = settings::load(&settings_path(&app)?).settings.recovery_retention_days as u64;
    io_block(move || {
        let _ = recovery::purge_older_than(&root, days);
        recovery::list(&root)
    })
    .await
}

#[tauri::command]
pub async fn write_recovery(app: AppHandle, meta: recovery::RecoveryMeta, content: String) -> Result<(), LucentError> {
    let root = recovery_dir(&app)?;
    io_block(move || recovery::write_snapshot(&root, meta, &content)).await
}

#[tauri::command]
pub async fn read_recovery(app: AppHandle, id: String) -> Result<serde_json::Value, LucentError> {
    let root = recovery_dir(&app)?;
    io_block(move || {
        let (meta, content) = recovery::read_snapshot(&root, &id)?;
        Ok(serde_json::json!({ "meta": meta, "content": content }))
    })
    .await
}

#[tauri::command]
pub async fn discard_recovery(app: AppHandle, id: String) -> Result<(), LucentError> {
    let root = recovery_dir(&app)?;
    io_block(move || recovery::discard(&root, &id)).await
}

#[tauri::command]
pub async fn discard_all_recovery(app: AppHandle) -> Result<(), LucentError> {
    let root = recovery_dir(&app)?;
    io_block(move || recovery::discard_all(&root)).await
}

#[tauri::command]
pub async fn load_session(app: AppHandle) -> Result<session::Session, LucentError> {
    let p = session_path(&app)?;
    io_block(move || Ok(session::load(&p))).await
}

#[tauri::command]
pub async fn save_session(app: AppHandle, session: session::Session) -> Result<(), LucentError> {
    let p = session_path(&app)?;
    io_block(move || session::store(&p, &session)).await
}

#[tauri::command]
pub fn set_glass(window: tauri::WebviewWindow, mode: String, tint: Option<[u8; 4]>) -> Result<bool, String> {
    crate::platform::apply_glass(&window, &mode, tint)
}
