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

// LUCENT's workspace palette, adapted from the supplied Apple-inspired design system.
const EDITOR_BG: u32 = 0xffffff;
const CANVAS: u32 = 0xffffff;
const PARCHMENT: u32 = 0xf5f5f7;
const TEXT: u32 = 0x1d1d1f;
const MUTED: u32 = 0x7a7a7a;
const ACCENT: u32 = 0x0066cc;
const HAIRLINE: u32 = 0xe0e0e0;

pub fn run() {
    application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Light, None, cx);
        // Keep GPUI Kit's built-in controls on the same Action Blue and
        // neutral surfaces as the application-owned shell.
        Theme::update(cx, |theme| {
            theme.colors.primary = rgb(0x0066cc).into();
            theme.colors.primary_hover = rgb(0x0071e3).into();
            theme.colors.primary_active = rgb(0x0066cc).into();
            theme.colors.primary_foreground = rgb(0xffffff).into();
            theme.colors.button_primary = rgb(0x0066cc).into();
            theme.colors.button_primary_hover = rgb(0x0071e3).into();
            theme.colors.button_primary_active = rgb(0x0066cc).into();
            theme.colors.button_primary_foreground = rgb(0xffffff).into();
            theme.colors.link = rgb(0x0066cc).into();
            theme.colors.ring = rgb(0x0071e3).into();
            theme.colors.background = rgb(0xffffff).into();
            theme.colors.foreground = rgb(0x1d1d1f).into();
            theme.colors.border = rgb(0xe0e0e0).into();
            theme.colors.muted_foreground = rgb(0x7a7a7a).into();
        });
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
                // Use a solid native window surface. The editor's own surfaces
                // provide all visual hierarchy without translucent chrome.
                window_background: WindowBackgroundAppearance::Opaque,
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
        self.editor.read(cx).value() != self.saved_content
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
    // These canonical names feed GPUI Kit's existing Syntect highlighter.
    // Unknown or unsupported extensions intentionally remain plain text.
    fn editor_language(path: Option<&Path>) -> Option<&'static str> {
        let path = path?;
        let file_name = path.file_name()?.to_str()?.to_ascii_lowercase();

        // A few important source/build files have no useful extension.
        match file_name.as_str() {
            "dockerfile" | "containerfile" => return Some("dockerfile"),
            "makefile" | "gnumakefile" | "justfile" => return Some("make"),
            "cmakelists.txt" => return Some("cmake"),
            _ if file_name.starts_with("dockerfile.") => return Some("dockerfile"),
            _ => {}
        }

        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        Some(match extension.as_str() {
            "rs" => "rust",
            "md" | "markdown" | "mdx" => "markdown",
            "json" | "jsonc" | "json5" | "jsonl" => "json",
            "toml" => "toml",
            "yaml" | "yml" => "yaml",
            "js" | "jsx" | "mjs" | "cjs" => "javascript",
            "ts" | "tsx" => "typescript",
            "py" | "pyi" | "pyw" => "python",
            "html" | "htm" | "xhtml" => "html",
            "css" | "scss" | "less" => "css",
            "xml" | "svg" => "xml",
            "sql" => "sql",
            "go" => "go",
            "java" => "java",
            "kt" | "kts" => "kotlin",
            "swift" => "swift",
            "c" | "h" => "c",
            "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => "cpp",
            "cs" => "csharp",
            "rb" => "ruby",
            "php" | "phtml" => "php",
            "pl" | "pm" => "perl",
            "lua" => "lua",
            "dart" => "dart",
            "scala" => "scala",
            "groovy" | "gradle" => "groovy",
            "hs" | "lhs" => "haskell",
            "ex" | "exs" => "elixir",
            "erl" | "hrl" => "erlang",
            "ml" | "mli" => "ocaml",
            "fs" | "fsx" => "fsharp",
            "clj" | "cljs" | "cljc" | "edn" => "clojure",
            "r" => "r",
            "jl" => "julia",
            "graphql" | "gql" => "graphql",
            "proto" => "proto",
            "sh" | "bash" | "zsh" => "bash",
            "fish" => "fish",
            "ps1" | "psm1" | "psd1" => "powershell",
            "bat" | "cmd" => "batch",
            "ini" | "cfg" | "conf" => "ini",
            "properties" => "java-properties",
            "diff" | "patch" => "diff",
            "tex" => "latex",
            "nix" => "nix",
            "hcl" | "tf" => "hcl",
            "vim" => "vim",
            "asm" | "s" => "asm",
            "cmake" => "cmake",
            "sol" => "solidity",
            "vue" => "vue",
            "svelte" => "svelte",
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
                        "txt", "md", "markdown", "mdx", "log", "rs", "toml", "json", "jsonc",
                        "json5", "jsonl", "yaml", "yml", "xml", "svg", "html", "htm", "xhtml",
                        "css", "scss", "less", "js", "jsx", "mjs", "cjs", "ts", "tsx", "py",
                        "pyi", "pyw", "go", "c", "h", "cpp", "cc", "cxx", "hpp", "hh", "hxx",
                        "java", "kt", "kts", "swift", "cs", "rb", "php", "phtml", "pl", "pm",
                        "lua", "dart", "scala", "groovy", "gradle", "hs", "lhs", "ex", "exs",
                        "erl", "hrl", "ml", "mli", "fs", "fsx", "clj", "cljs", "cljc", "edn",
                        "r", "jl", "graphql", "gql", "proto", "sql", "sh", "bash", "zsh", "fish",
                        "ps1", "psm1", "psd1", "bat", "cmd", "ini", "cfg", "conf", "properties",
                        "diff", "patch", "tex", "nix", "hcl", "tf", "vim", "asm", "s", "cmake",
                        "sol", "vue", "svelte",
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
                .add_filter(
                    "Text and source files",
                    &[
                        "txt", "md", "rs", "toml", "json", "yaml", "yml", "xml", "html", "css",
                        "js", "jsx", "ts", "tsx", "py", "go", "c", "cpp", "h", "hpp", "java",
                        "kt", "swift", "cs", "rb", "php", "sql", "sh", "ps1", "lua", "dart",
                        "scala", "hs", "ex", "erl", "clj", "r", "jl", "proto", "graphql",
                    ],
                )
                .add_filter("All files", &["*"])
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

        let tabs = self
            .tabs
            .iter()
            .map(|tab| {
                let dirty = tab.is_dirty(cx);
                Tab::new()
                    .label(tab.name.clone())
                    .prefix(
                        div()
                            .size(px(6.))
                            .rounded_full()
                            .bg(rgb(if dirty { ACCENT } else { MUTED })),
                    )
            })
            .collect::<Vec<_>>();

        div()
            .id("lucent-root")
            .key_context("Lucent")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(PARCHMENT))
            .text_color(rgb(TEXT))
            .font_family("Segoe UI Variable")
            .text_size(px(13.))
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
                // One compact document strip replaces the separate identity,
                // command and tab bars. The native Windows caption remains the
                // only application title bar.
                TabBar::new("document-tabs")
                    .underline()
                    .w_full()
                    .h(px(44.))
                    .bg(rgb(CANVAS))
                    .border_b_1()
                    .border_color(rgb(HAIRLINE))
                    .children(tabs)
                    .selected_index(active_index)
                    .on_click(cx.listener(|this, index, window, cx| {
                        this.activate_tab(*index, window, cx);
                    }))
                    .suffix(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .px(px(8.))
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
                    .bg(rgb(PARCHMENT))
                    .text_color(rgb(MUTED)),
            )
    }
}


#[cfg(test)]
mod language_detection_tests {
    use super::LucentApp;
    use std::path::Path;

    #[test]
    fn maps_common_source_and_build_files() {
        let cases = [
            ("src/main.rs", "rust"),
            ("src/App.tsx", "typescript"),
            ("scripts/tool.py", "python"),
            ("Dockerfile.prod", "dockerfile"),
            ("Makefile", "make"),
            ("CMakeLists.txt", "cmake"),
            ("src/View.vue", "vue"),
        ];

        for (path, expected) in cases {
            assert_eq!(
                LucentApp::editor_language(Some(Path::new(path))),
                Some(expected),
                "language detection failed for {path}",
            );
        }
    }

    #[test]
    fn unknown_files_remain_plain_text() {
        assert_eq!(
            LucentApp::editor_language(Some(Path::new("archive.bin"))),
            None,
        );
        assert_eq!(LucentApp::editor_language(Some(Path::new("README"))), None);
        assert_eq!(LucentApp::editor_language(None), None);
    }
}
