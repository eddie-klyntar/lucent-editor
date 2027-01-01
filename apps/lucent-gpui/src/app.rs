use std::path::{Path, PathBuf};

use gpui::{
    Context, Focusable, KeyBinding, Render, SharedString, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, div, prelude::*, px, rgb, rgba,
    relative, size,
};
use gpui_platform::application;
use gpui_kit::component::{
    button::{Button, ButtonVariants as _},
    input::{Editor as CodeEditor, EditorState, TabSize},
    status_bar::StatusBar,
    tab::{Tab, TabBar},
    theme::{Theme, ThemeMode},
};
use lucent_core::{
    encoding::LineEnding,
    file_engine::{self, FileMeta, OpenOutcome, OpenPolicy},
    save::{self, SaveRequest},
};
use rfd::AsyncFileDialog;

use crate::{NewDocument, OpenDocument, SaveDocument};

const EDITOR_BG: u32 = 0x0d1622;
const TEXT: u32 = 0xeaf0f8;
const MUTED: u32 = 0x91a1b4;
const ACCENT: u32 = 0x8ea8ff;

pub fn run() {
    application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        cx.bind_keys([
            KeyBinding::new("ctrl-n", NewDocument, Some("Lucent")),
            KeyBinding::new("ctrl-o", OpenDocument, Some("Lucent")),
            KeyBinding::new("ctrl-s", SaveDocument, Some("Lucent")),
        ]);

        let opening = cx.open_window(
            WindowOptions {
                // Start inside the visible work area rather than inheriting a
                // stale/off-screen maximized rectangle from the platform.
                window_bounds: Some(WindowBounds::centered(
                    None,
                    size(px(1360.), px(760.)),
                    cx,
                )),
                window_min_size: Some(size(px(960.), px(620.))),
                // GPUI's Windows backend activates native Acrylic blur composition.
                // windows_backdrop applies LUCENT's tint once the HWND is created.
                window_background: WindowBackgroundAppearance::Blurred,
                app_id: Some("com.lucent.editor".into()),
                // Keep the genuine Windows caption controls and hit-testing.
                // Do not draw a fake titlebar over the native control area.
                titlebar: Some(TitlebarOptions {
                    title: Some("LUCENT".into()),
                    appears_transparent: false,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| LucentApp::new(window, cx)),
        );

        cx.spawn(async move |cx| {
            if let Ok(window_handle) = opening.await {
                let _ = window_handle.update(cx, |view, window, cx| {
                    view.focus_editor(window, cx);
                    cx.activate(true);
                    crate::windows_backdrop::apply_to_lucent_window();
                });
            }
        })
        .detach();
    });
}

struct NewTextDocument {
    text: String,
    path: Option<PathBuf>,
    encoding: String,
    bom: bool,
    eol: LineEnding,
    meta: Option<FileMeta>,
}

struct DocumentTab {
    editor: gpui::Entity<EditorState>,
    _subscription: gpui::Subscription,
    name: String,
    path: Option<PathBuf>,
    saved_content: String,
    encoding: String,
    bom: bool,
    eol: LineEnding,
    meta: Option<FileMeta>,
}

impl DocumentTab {
    fn is_dirty(&self, cx: &gpui::App) -> bool {
        self.editor.read(cx).value().to_string() != self.saved_content
    }

    fn current_text(&self, cx: &gpui::App) -> String {
        self.editor.read(cx).value().to_string()
    }
}

struct LucentApp {
    tabs: Vec<DocumentTab>,
    active_tab: usize,
    untitled_counter: usize,
    message: String,
}

impl LucentApp {
    fn editor_language(path: Option<&Path>) -> Option<&'static str> {
        let extension = path?.extension()?.to_str()?.to_ascii_lowercase();
        Some(match extension.as_str() {
            "rs" => "rust",
            "md" | "markdown" => "markdown",
            "json" => "json",
            "toml" => "toml",
            "yaml" | "yml" => "yaml",
            "js" | "jsx" | "mjs" | "cjs" => "javascript",
            "ts" | "tsx" => "typescript",
            "py" => "python",
            "html" | "htm" => "html",
            "css" | "scss" => "css",
            "xml" => "xml",
            "sql" => "sql",
            "go" => "go",
            "java" => "java",
            "c" | "h" => "c",
            "cpp" | "cc" | "cxx" | "hpp" => "cpp",
            "sh" | "bash" => "bash",
            "ps1" => "powershell",
            "lua" => "lua",
            _ => return None,
        })
    }

    fn create_editor_state(
        text: String,
        path: Option<&Path>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Entity<EditorState> {
        let language = Self::editor_language(path);
        cx.new(|cx| {
            let state = EditorState::new(window, cx)
                .line_number(true)
                .soft_wrap(true)
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: false,
                })
                .placeholder("Start typing...")
                .default_value(text);
            match language {
                Some(language) => state.language(language),
                None => state,
            }
        })
    }

    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut app = Self {
            tabs: Vec::new(),
            active_tab: 0,
            untitled_counter: 0,
            message: "Ready".into(),
        };
        app.create_text_tab(
            NewTextDocument {
                text: String::new(),
                path: None,
                encoding: "utf-8".into(),
                bom: false,
                eol: LineEnding::Lf,
                meta: None,
            },
            window,
            cx,
        );
        app
    }

    fn create_text_tab(
        &mut self,
        document: NewTextDocument,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = if let Some(path) = document.path.as_ref() {
            path.file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "Untitled".into())
        } else {
            self.untitled_counter += 1;
            format!("untitled-{}.txt", self.untitled_counter)
        };

        let editor = Self::create_editor_state(
            document.text.clone(),
            document.path.as_deref(),
            window,
            cx,
        );
        let subscription = cx.observe(&editor, |_this, _editor, cx| cx.notify());

        self.tabs.push(DocumentTab {
            editor,
            _subscription: subscription,
            name,
            path: document.path,
            saved_content: document.text,
            encoding: document.encoding,
            bom: document.bom,
            eol: document.eol,
            meta: document.meta,
        });
        self.active_tab = self.tabs.len().saturating_sub(1);
    }

    fn active_index(&self) -> Option<usize> {
        if self.tabs.is_empty() {
            None
        } else {
            Some(self.active_tab.min(self.tabs.len() - 1))
        }
    }

    fn active_document(&self) -> Option<&DocumentTab> {
        self.active_index().and_then(|index| self.tabs.get(index))
    }

    fn is_dirty(&self, cx: &gpui::App) -> bool {
        self.active_document()
            .map(|tab| tab.is_dirty(cx))
            .unwrap_or(false)
    }

    fn focus_editor(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.active_document() {
            let focus_handle = tab.editor.focus_handle(cx);
            window.focus(&focus_handle, cx);
        }
    }

    fn activate_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.len() {
            return;
        }
        self.active_tab = index;
        self.message = format!("{} · active", self.tabs[index].name);
        self.focus_editor(window, cx);
        cx.notify();
    }

    fn new_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.create_text_tab(
            NewTextDocument {
                text: String::new(),
                path: None,
                encoding: "utf-8".into(),
                bom: false,
                eol: LineEnding::Lf,
                meta: None,
            },
            window,
            cx,
        );
        self.message = format!("Created {}", self.tabs[self.active_tab].name);
        self.focus_editor(window, cx);
        cx.notify();
    }

    fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.len() {
            return;
        }

        if self.tabs[index].is_dirty(cx) {
            self.message = format!(
                "{} has unsaved changes. Save it before closing this tab.",
                self.tabs[index].name
            );
            self.active_tab = index;
            self.focus_editor(window, cx);
            cx.notify();
            return;
        }

        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.create_text_tab(
                NewTextDocument {
                    text: String::new(),
                    path: None,
                    encoding: "utf-8".into(),
                    bom: false,
                    eol: LineEnding::Lf,
                    meta: None,
                },
                window,
                cx,
            );
        } else if self.active_tab > index {
            self.active_tab -= 1;
        } else if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }

        self.message = "Tab closed".into();
        self.focus_editor(window, cx);
        cx.notify();
    }

    fn open_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Opening a file never replaces the active document. A new file becomes
        // a new tab, and selecting an already-open path simply activates it.
        self.message = "Choose a file to open…".into();
        cx.notify();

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
                    self.message =
                        "Lossy decoding detected. The file was not opened for editing.".into();
                } else if document.meta.readonly {
                    self.message =
                        "This file is read-only on disk and cannot be edited here.".into();
                } else if let Some(existing) = self
                    .tabs
                    .iter()
                    .position(|tab| tab.path.as_ref() == Some(&path))
                {
                    self.active_tab = existing;
                    self.message = format!("{} is already open", self.tabs[existing].name);
                } else {
                    let name = path
                        .file_name()
                        .map(|value| value.to_string_lossy().to_string())
                        .unwrap_or_else(|| "document.txt".into());
                    let content = document.content;
                    let editor = Self::create_editor_state(
                        content.clone(),
                        Some(path.as_path()),
                        window,
                        cx,
                    );
                    let subscription = cx.observe(&editor, |_this, _editor, cx| cx.notify());

                    self.tabs.push(DocumentTab {
                        editor,
                        _subscription: subscription,
                        name,
                        path: Some(path),
                        saved_content: content,
                        encoding: document.encoding,
                        bom: document.bom,
                        eol: document.line_ending.unwrap_or(LineEnding::Lf),
                        meta: Some(document.meta),
                    });
                    self.active_tab = self.tabs.len() - 1;
                    self.message = "File opened in a new tab · exact decoding".into();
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
                    "File is too large for this editable view ({:.1} MiB)",
                    meta.size as f64 / (1024.0 * 1024.0)
                );
            }
            Ok(OpenOutcome::Binary { hint, .. }) => {
                self.message = format!(
                    "Binary file detected{} · binary inspection is a follow-up milestone",
                    hint.map(|value| format!(" ({value})")).unwrap_or_default()
                );
            }
            Err(error) => self.message = format!("Open failed: {error}"),
        }

        self.focus_editor(window, cx);
        cx.notify();
    }

    fn save_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.active_index() else {
            return;
        };
        if let Some(path) = self.tabs[index].path.clone() {
            self.save_to(index, path, cx);
            self.focus_editor(window, cx);
        } else {
            let suggested = self.tabs[index].name.clone();
            self.pick_save_path(index, suggested, window, cx);
        }
    }

    fn save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.active_index() else {
            return;
        };
        let suggested = self.tabs[index].name.clone();
        self.pick_save_path(index, suggested, window, cx);
    }

    fn pick_save_path(
        &mut self,
        tab_index: usize,
        suggested: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
                this.save_to(tab_index, path, cx);
                this.focus_editor(window, cx);
            });
        })
        .detach();
    }

    fn save_to(&mut self, tab_index: usize, path: PathBuf, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(tab_index) else {
            return;
        };

        let same_path = tab.path.as_ref() == Some(&path);
        if path.exists() && !same_path {
            self.message = "That destination already exists. Choose another name for now.".into();
            cx.notify();
            return;
        }

        let text = tab.current_text(cx);
        let request = SaveRequest {
            path: &path,
            text_lf: &text,
            encoding: &tab.encoding,
            bom: tab.bom,
            eol: tab.eol,
            expected_mtime_ms: if same_path {
                tab.meta.as_ref().and_then(|meta| meta.mtime_ms)
            } else {
                None
            },
            expected_size: if same_path {
                tab.meta.as_ref().map(|meta| meta.size)
            } else {
                None
            },
            force: false,
        };

        match save::save(&request) {
            Ok(receipt) => {
                let tab = &mut self.tabs[tab_index];
                tab.path = Some(path.clone());
                tab.name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| "document.txt".into());
                tab.meta = Some(FileMeta {
                    size: receipt.size,
                    mtime_ms: receipt.mtime_ms,
                    readonly: false,
                });
                tab.saved_content = text;
                self.message = format!("Saved {}", tab.name);
            }
            Err(error) => self.message = format!("Save failed: {error}"),
        }
        cx.notify();
    }
}

impl Render for LucentApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active_index = self.active_index().unwrap_or(0);
        let active_name = self
            .active_document()
            .map(|tab| tab.name.clone())
            .unwrap_or_else(|| "Untitled".into());
        let active_path = self
            .active_document()
            .and_then(|tab| tab.path.as_ref())
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "Not saved yet".into());
        let dirty = self.is_dirty(cx);
        let encoding = self
            .active_document()
            .map(|tab| tab.encoding.to_uppercase())
            .unwrap_or_else(|| "UTF-8".into());
        let eol = self
            .active_document()
            .map(|tab| tab.eol.label().to_string())
            .unwrap_or_else(|| "LF".into());

        let editor_surface = if let Some(tab) = self.active_document() {
            div()
                .id("editor-input")
                .size_full()
                .child(
                    CodeEditor::new(&tab.editor)
                        .appearance(false)
                        .bordered(false)
                        .font_family("Cascadia Code")
                        .text_size(px(14.))
                        .h(relative(1.))
                        .w_full(),
                )
        } else {
            div().id("editor-input").child("No document")
        };

        let tabs = self.tabs.iter().map(|tab| {
            let dirty = tab.is_dirty(cx);
            Tab::new()
                .label(tab.name.clone())
                .prefix(
                    div()
                        .size(px(6.))
                        .rounded_full()
                        .bg(rgb(if dirty { ACCENT } else { 0x71839b })),
                )
        }).collect::<Vec<_>>();

        div()
            .id("lucent-root")
            .key_context("Lucent")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgba(0x09131c18))
            .text_color(rgb(TEXT))
            .font_family("Segoe UI Variable")
            .text_size(px(13.))
            .child(
                div()
                    .h(px(1.))
                    .w_full()
                    .bg(rgba(0xf1f6ff74)),
            )
            .on_action(cx.listener(|this, _: &SaveDocument, window, cx| {
                this.save_document(window, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenDocument, window, cx| {
                this.open_document(window, cx)
            }))
            .on_action(cx.listener(|this, _: &NewDocument, window, cx| {
                this.new_document(window, cx)
            }))
            .child(
                // App identity and active-document context. Native window controls
                // remain in the operating-system title bar above this surface.
                div()
                    .h(px(46.))
                    .w_full()
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .bg(rgba(0x28435f58))
                    .border_t_1()
                    .border_b_1()
                    .border_color(rgba(0xe8f1ff62))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .size(px(29.))
                                    .rounded_lg()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .bg(rgba(0x7698d95d))
                                    .border_1()
                                    .border_color(rgba(0xf0f5ffb0))
                                    .child(
                                        div()
                                            .text_color(rgb(0xf3f6ff))
                                            .text_size(px(17.))
                                            .child("L"),
                                    ),
                            )
                            .child(
                                div()
                                    .text_color(rgb(TEXT))
                                    .text_size(px(13.))
                                    .child("LUCENT"),
                            )
                            .child(
                                div()
                                    .text_color(rgb(MUTED))
                                    .text_xs()
                                    .child("TEXT STUDIO"),
                            ),
                    )
                    .child(
                        div()
                            .text_color(rgb(MUTED))
                            .text_size(px(11.))
                            .child(SharedString::from(active_name)),
                    ),
            )
            .child(
                // Compact toolbar with soft layered surfaces and quiet borders.
                div()
                    .h(px(46.))
                    .w_full()
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .bg(rgba(0x29446045))
                    .border_b_1()
                    .border_color(rgba(0xe6f0ff50))
                    .child(
                        Button::new("new-button")
                            .label("New tab")
                            .ghost()
                            .compact()
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.new_document(window, cx)
                            })),
                    )
                    .child(
                        Button::new("open-button")
                            .label("Open")
                            .ghost()
                            .compact()
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.open_document(window, cx)
                            })),
                    )
                    .child(
                        Button::new("save-button")
                            .label("Save")
                            .primary()
                            .compact()
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.save_document(window, cx)
                            })),
                    )
                    .child(
                        Button::new("save-as-button")
                            .label("Save As")
                            .ghost()
                            .compact()
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.save_as(window, cx)
                            })),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_color(rgb(MUTED))
                            .text_xs()
                            .child("Ctrl+N   Ctrl+O   Ctrl+S"),
                    ),
            )
            .child(
                TabBar::new("document-tabs")
                    .folder()
                    .w_full()
                    .h(px(42.))
                    .bg(rgba(0x1b33463e))
                    .border_b_1()
                    .border_color(rgba(0xdbeaff48))
                    .children(tabs)
                    .selected_index(active_index)
                    .on_click(cx.listener(|this, index, window, cx| {
                        this.activate_tab(*index, window, cx);
                    }))
                    .suffix(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.))
                            .child(
                                Button::new("add-tab-button")
                                    .label("+")
                                    .ghost()
                                    .compact()
                                    .on_click(cx.listener(|this, _event, window, cx| {
                                        this.new_document(window, cx)
                                    })),
                            )
                            .child(
                                Button::new("close-active-tab")
                                    .label("×")
                                    .ghost()
                                    .compact()
                                    .on_click(cx.listener(|this, _event, window, cx| {
                                        if let Some(index) = this.active_index() {
                                            this.close_tab(index, window, cx);
                                        }
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("editor-scroll")
                    .flex_1()
                    .bg(rgb(EDITOR_BG))
                    .child(editor_surface),
            )
            .child(
                StatusBar::new()
                    .left(SharedString::from(self.message.clone()))
                    .right(encoding)
                    .right(eol)
                    .right(if dirty { "Modified" } else { "Saved" })
                    .right(SharedString::from(active_path))
                    .bg(rgba(0x1d3a5047))
                    .text_color(rgb(MUTED)),
            )
    }
}
