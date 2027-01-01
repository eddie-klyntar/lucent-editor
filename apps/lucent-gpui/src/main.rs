mod app;
mod editor;

use gpui::actions;

actions!(lucent, [NewDocument, OpenDocument, SaveDocument]);
actions!(text_input, [Backspace, Delete, Left, Right, Home, End, Enter]);

fn main() {
    app::run();
}
