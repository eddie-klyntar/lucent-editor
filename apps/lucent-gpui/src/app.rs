use std::path::PathBuf;

use gpui::{
    Context, CursorStyle, KeyBinding, Render, SharedString, Window, WindowOptions,
    div, prelude::*, px, rgb, size,
};
use gpui_platform::application;
use lucent_core::{
    encoding::LineEnding,
    file_engine::{self, FileMeta, OpenOutcome, OpenPolicy},
    save::{self, SaveRequest},
};
use rfd::AsyncFileDialog;

use crate::editor::{Editor, standard_actions};
use crate::{NewDocument, OpenDocument, SaveDocument};

const BG: u32 = 0x101722;
const PANEL: u32 = 0x182332;
const PANEL_LIGHT: u32 = 0x202e3e;
const EDITOR_BG: u32 = 0x0e1520;
const TEXT: u32 = 0xe7edf5;
const MUTED: u32 = 0x8e9aaa;
const ACCENT: u32 = 0xe36b55;
const BORDER: u32 = 0x2a394a;

pub fn run() {
    application().run(|cx| {
        cx.bind_keys([
            KeyBinding::new("backspace", crate::Backspace, Some("TextInput")),
            KeyBinding::new("delete", crate::Delete, Some("TextInput")),
            KeyBinding::new("left", crate::Left, Some("TextInput")),
            KeyBinding::new("right", crate::Right, Some("TextInput")),
            KeyBinding::new("home", crate::Home, Some("TextInput")),
            KeyBinding::new("end", crate::End, Some("TextInput")),
            KeyBinding::new("enter", crate::Enter, Some("TextInput")),
            KeyBinding::new("ctrl-n", NewDocument, Some("Lucent")),
            KeyBinding::new("ctrl-o", OpenDocument, Some("Lucent")),
            KeyBinding::new("ctrl-s", SaveDocument, Some("Lucent")),
        ]);

        // GPUI does not automatically focus a nested custom text input when the
        // native window opens. Wait for the window handle, then focus it.
        let opening = cx.open_window(
            WindowOptions {
                window_min_size: Some(size(px(960.), px(620.))),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| LucentApp::new(window, cx)),
        );
        cx.spawn(async move |cx| {
            if let Ok(window_handle) = opening.await {
                let _ = window_handle.update(cx, |view, window, cx| {
                    view.focus_editor(window, cx);
                    cx.activate(true);
                });
            }
        })
        .detach();
    });
}

struct LucentApp

struct LucentApp {
    editor: gpui::Entity<Editor>,
    _editor_subscription: gpui::Subscription,
    path: Option<PathBuf>,
    saved_content: String,
    encoding: String,
    bom: bool,
    eol: LineEnding,
    meta: Option<FileMeta>,
    message: String,
}

impl LucentApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| Editor::new("", window, cx));
        let value = editor.read(cx).value.clone();
        let editor_subscription = cx.observe(&value, |_this, _value, cx| cx.notify());
        Self {
            editor,
            _editor_subscription: editor_subscription,
            path: None,
            saved_content: String::new(),
            encoding: "utf-8".into(),
            bom: false,
            eol: LineEnding::Lf,
            meta: None,
            message: "Native GPUI experiment · existing Rust file engine retained".into(),
        }
    }

    fn current_text(&self, cx: &gpui::App) -> String {
        self.editor.read(cx).text(cx)
    }

    fn is_dirty(&self, cx: &gpui::App) -> bool {
        self.current_text(cx) != self.saved_content
    }

    fn focus_editor(&self, window: &mut Window, cx: &mut Context<Self>) {
        let focus_handle = self.editor.read(cx).focus_handle.clone();
        window.focus(&focus_handle, cx);
    }

    fn new_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_dirty(cx) {
            self.message = "Unsaved changes — save this document before creating another.".into();
            self.focus_editor(window, cx);
            cx.notify();
            return;
        }
        self.path = None;
        self.saved_content.clear();
        self.meta = None;
        self.encoding = "utf-8".into();
        self.bom = false;
        self.eol = LineEnding::Lf;
        self.editor.update(cx, |editor, cx| {
            editor.set_text(String::new(), window, cx);
        });
        self.message = "New document".into();
        self.focus_editor(window, cx);
        cx.notify();
    }

    fn open_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_dirty(cx) {
            self.message = "Unsaved changes — save this document before opening another.".into();
            self.focus_editor(window, cx);
            cx.notify();
            return;
        }

        self.message = "Opening file…".into();
        cx.notify();

        // Keep the native dialog and the disk read off the UI event path.
        cx.spawn_in(window, async move |this, cx| {
            let Some(file) = AsyncFileDialog::new()
                .set_title("Open a text or source file")
                .add_filter(
                    "Text and source files",
                    &[
                        "txt", "md", "markdown", "log", "rs", "toml", "json", "yaml", "yml",
                        "xml", "html", "css", "js", "ts", "py", "go", "c", "cpp", "h", "hpp",
                        "java", "cs", "sql", "sh", "ps1", "ini", "cfg", "conf",
                    ],
                )
                .add_filter("All files", &["*"])
                .pick_file()
                .await
            else {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.message = "Open cancelled".into();
                    this.focus_editor(window, cx);
                    cx.notify();
                });
                return;
            };

            let path = file.path().to_path_buf();
            let path_for_read = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    file_engine::open_file(&path_for_read, OpenPolicy::default(), false)
                })
                .await;

            let _ = this.update_in(cx, |this, window, cx| {
                this.finish_open(path, result, window, cx);
                this.focus_editor(window, cx);
            });
        })
        .detach();
    }

    fn finish_open(
        &mut self,
        path: PathBuf,
        result: Result<OpenOutcome, lucent_core::LucentError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(OpenOutcome::Text(document)) => {
                if !document.exact {
                    self.message = "Lossy decoding detected. File was not opened for editing.".into();
                } else if document.meta.readonly {
                    self.message = "File is read-only on disk. The prototype keeps it closed.".into();
                } else {
                    self.encoding = document.encoding;
                    self.bom = document.bom;
                    self.eol = document.line_ending.unwrap_or(LineEnding::Lf);
                    self.meta = Some(document.meta);
                    self.saved_content = document.content.clone();
                    self.path = Some(path);
                    self.editor.update(cx, |editor, cx| {
                        editor.set_text(document.content, window, cx);
                    });
                    self.message = "File opened · exact decoding".into();
                }
            }
            Ok(OpenOutcome::NeedsLargeConfirm { meta, .. }) => {
                self.message = format!(
                    "Large file ({:.1} MiB) · confirmation flow is not implemented yet",
                    meta.size as f64 / (1024.0 * 1024.0)
                );
            }
            Ok(OpenOutcome::PagedText { meta, .. }) => {
                self.message = format!(
                    "File is too large for this editable prototype ({:.1} MiB)",
                    meta.size as f64 / (1024.0 * 1024.0)
                );
            }
            Ok(OpenOutcome::Binary { hint, .. }) => {
                self.message = format!(
                    "Binary file detected{} · binary viewer is a follow-up milestone",
                    hint.map(|value| format!(" ({value})")).unwrap_or_default()
                );
            }
            Err(error) => self.message = format!("Open failed: {error}"),
        }
        cx.notify();
    }

    fn save_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.path.clone() {
            self.save_to(path, cx);
            self.focus_editor(window, cx);
        } else {
            self.pick_save_path("untitled.txt".into(), window, cx);
        }
    }

    fn save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let suggested = self.path.as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "untitled.txt".into());
        self.pick_save_path(suggested, window, cx);
    }

    fn pick_save_path(&mut self, suggested: String, window: &mut Window, cx: &mut Context<Self>) {
        self.message = "Choose a destination…".into();
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let Some(file) = AsyncFileDialog::new()
                .set_title("Save document")
                .set_file_name(suggested)
                .add_filter("Text files", &["txt", "md", "rs", "log"])
                .save_file()
                .await
            else {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.message = "Save cancelled".into();
                    this.focus_editor(window, cx);
                    cx.notify();
                });
                return;
            };

            let path = file.path().to_path_buf();
            let _ = this.update_in(cx, |this, window, cx| {
                this.save_to(path, cx);
                this.focus_editor(window, cx);
            });
        })
        .detach();
    }

    fn save_to(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if path.exists() && self.path.as_ref() != Some(&path) {
            self.message = "Destination exists. This prototype will not overwrite an unopened file.".into();
            cx.notify();
            return;
        }
        let text = self.current_text(cx);
        let same_path = self.path.as_ref() == Some(&path);
        let expected_mtime_ms = if same_path {
            self.meta.as_ref().and_then(|meta| meta.mtime_ms)
        } else {
            None
        };
        let expected_size = if same_path {
            self.meta.as_ref().map(|meta| meta.size)
        } else {
            None
        };
        let request = SaveRequest {
            path: &path,
            text_lf: &text,
            encoding: &self.encoding,
            bom: self.bom,
            eol: self.eol,
            expected_mtime_ms,
            expected_size,
            force: false,
        };
        match save::save(&request) {
            Ok(receipt) => {
                self.path = Some(path);
                self.meta = Some(FileMeta {
                    size: receipt.size,
                    mtime_ms: receipt.mtime_ms,
                    readonly: false,
                });
                self.saved_content = text;
                self.message = "Saved · atomic write completed".into();
            }
            Err(error) => self.message = format!("Save failed: {error}"),
        }
        cx.notify();
    }

    fn file_name(&self) -> String {
        self.path.as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "untitled-1.txt".into())
    }
}

impl Render for LucentApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dirty = self.is_dirty(cx);
        let file_name = self.file_name();
        let file_path = self.path.as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "Not saved yet".into());
        let encoding = self.encoding.to_uppercase();
        let editor = self.editor.clone();
        let focus_handle = editor.read(cx).focus_handle.clone();
        let editor_surface = div()
            .id("editor-input")
            .key_context("TextInput")
            .track_focus(&focus_handle)
            .cursor(CursorStyle::IBeam)
            .map(standard_actions(editor.clone()))
            .child(editor.clone());

        div()
            .id("lucent-root")
            .key_context("Lucent")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family("Segoe UI")
            .text_size(px(13.))
            .on_action(cx.listener(|this, _: &SaveDocument, window, cx| this.save_document(window, cx)))
            .on_action(cx.listener(|this, _: &OpenDocument, window, cx| this.open_document(window, cx)))
            .on_action(cx.listener(|this, _: &NewDocument, window, cx| this.new_document(window, cx)))
            .child(
                div()
                    .h(px(38.)).w_full().px(px(16.))
                    .flex().items_center().justify_between()
                    .bg(rgb(PANEL)).border_b_1().border_color(rgb(BORDER))
                    .child(
                        div().flex().items_center().gap(px(10.))
                            .child(div().size(px(8.)).rounded_full().bg(rgb(ACCENT)))
                            .child(div().text_color(rgb(TEXT)).child("LUCENT"))
                            .child(div().text_color(rgb(MUTED)).text_xs().child("GPUI NATIVE EXPERIMENT")),
                    )
                    .child(div().text_color(rgb(MUTED)).text_xs().child("Rust · Direct3D 11 · DirectWrite")),
            )
            .child(
                div()
                    .h(px(42.)).w_full().px(px(14.))
                    .flex().items_center().gap(px(8.))
                    .bg(rgb(PANEL)).border_b_1().border_color(rgb(BORDER))
                    .child(
                        div().id("new-button").px(px(12.)).py(px(7.)).rounded_md()
                            .bg(rgb(PANEL_LIGHT)).text_color(rgb(TEXT))
                            .hover(|style| style.bg(rgb(0x2b3b4f)))
                            .child("New")
                            .on_click(cx.listener(|this, _event, window, cx| this.new_document(window, cx))),
                    )
                    .child(
                        div().id("open-button").px(px(12.)).py(px(7.)).rounded_md()
                            .bg(rgb(PANEL_LIGHT)).text_color(rgb(TEXT))
                            .hover(|style| style.bg(rgb(0x2b3b4f)))
                            .child("Open")
                            .on_click(cx.listener(|this, _event, window, cx| this.open_document(window, cx))),
                    )
                    .child(
                        div().id("save-button").px(px(12.)).py(px(7.)).rounded_md()
                            .bg(rgb(ACCENT)).text_color(rgb(0x111722))
                            .hover(|style| style.bg(rgb(0xf08069)))
                            .child("Save")
                            .on_click(cx.listener(|this, _event, window, cx| this.save_document(window, cx))),
                    )
                    .child(
                        div().id("save-as-button").px(px(12.)).py(px(7.)).rounded_md()
                            .bg(rgb(PANEL_LIGHT)).text_color(rgb(TEXT))
                            .hover(|style| style.bg(rgb(0x2b3b4f)))
                            .child("Save As")
                            .on_click(cx.listener(|this, _event, window, cx| this.save_as(window, cx))),
                    )
                    .child(div().flex_1())
                    .child(div().text_color(rgb(MUTED)).text_xs().child("Ctrl+N  ·  Ctrl+O  ·  Ctrl+S")),
            )
            .child(
                div()
                    .h(px(36.)).w_full().px(px(14.))
                    .flex().items_end()
                    .bg(rgb(0x141d29)).border_b_1().border_color(rgb(BORDER))
                    .child(
                        div().h(px(34.)).px(px(12.)).flex().items_center().gap(px(8.))
                            .bg(rgb(EDITOR_BG)).border_1().border_b_0().border_color(rgb(BORDER))
                            .child(div().size(px(6.)).rounded_full().bg(rgb(if dirty { ACCENT } else { 0x60758d })))
                            .child(div().text_color(rgb(TEXT)).child(file_name)),
                    ),
            )
            .child(
                div()
                    .id("editor-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .bg(rgb(EDITOR_BG))
                    .child(
                        div().w_full().px(px(14.)).py(px(12.))
                            .font_family("Cascadia Code").text_size(px(14.))
                            .text_color(rgb(0xdbe5f2))
                            .child(editor_surface),
                    ),
            )
            .child(
                div()
                    .h(px(28.)).w_full().px(px(12.))
                    .flex().items_center().gap(px(16.))
                    .bg(rgb(PANEL)).border_t_1().border_color(rgb(BORDER))
                    .child(div().text_color(rgb(MUTED)).text_xs().child(SharedString::from(self.message.clone())))
                    .child(div().flex_1())
                    .child(div().text_color(rgb(MUTED)).text_xs().child(encoding))
                    .child(div().text_color(rgb(MUTED)).text_xs().child(self.eol.label()))
                    .child(div().text_color(rgb(if dirty { ACCENT } else { MUTED })).text_xs().child(if dirty { "Modified" } else { "Saved" }))
                    .child(div().text_color(rgb(MUTED)).text_xs().child(SharedString::from(file_path))),
            )
    }
}
