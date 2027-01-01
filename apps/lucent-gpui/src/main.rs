#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod editor;
mod windows_backdrop;

use gpui::actions;

actions!(lucent, [NewDocument, OpenDocument, SaveDocument]);
actions!(text_input, [Backspace, Delete, Left, Right, Home, End, Enter]);

fn main() {
    app::run();
}
