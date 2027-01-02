#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;

use gpui::actions;

actions!(lucent, [NewDocument, OpenDocument, SaveDocument, ToggleTheme]);

fn main() {
    app::run();
}
