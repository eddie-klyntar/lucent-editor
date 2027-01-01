mod commands;
mod platform;

use commands::SearchState;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(SearchState::default())
        .setup(|app| {
            use tauri::Manager;
            if let Some(w) = app.get_webview_window("main") {
                platform::init_window(&w);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::get_app_info,
            commands::list_installed_fonts,
            commands::inspect_file,
            commands::open_file,
            commands::open_with_encoding,
            commands::read_range,
            commands::save_text,
            commands::list_dir,
            commands::canonical_path,
            commands::search_bytes,
            commands::cancel_search,
            commands::list_recovery,
            commands::write_recovery,
            commands::read_recovery,
            commands::discard_recovery,
            commands::discard_all_recovery,
            commands::load_session,
            commands::save_session,
            commands::set_glass
        ])
        .run(tauri::generate_context!())
        .expect("error while running LUCENT");
}
