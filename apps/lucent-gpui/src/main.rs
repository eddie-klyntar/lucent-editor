#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod windows_backdrop;

use gpui::actions;

actions!(lucent, [NewDocument, OpenDocument, SaveDocument]);

fn main() {
    app::run();
}
