use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    env, fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use gpui::{
    Context, Focusable, KeyBinding, Render, SharedString, TitlebarOptions, Window,
    Task, WindowBackgroundAppearance, WindowBounds, WindowControlArea, WindowOptions, div,
    prelude::*, px, rgb, relative, size,
};
use gpui_platform::application;
use gpui_kit::component::{
    button::{Button, ButtonVariants as _},
    input::{
        CompletionProvider, Editor as CodeEditor, EditorState, Rope, RopeExt, TabSize,
    },
    status_bar::StatusBar,
    tab::{Tab, TabBar},
    theme::{Theme, ThemeMode},
};
use lucent_core::{
    document_intelligence::{DocumentKind, DocumentProfile},
    encoding::LineEnding,
    file_engine::{self, FileMeta, OpenOutcome, OpenPolicy},
    predictor::{Candidate, Predictor},
    save::{self, SaveRequest},
};
use rfd::AsyncFileDialog;
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse,
    InlineCompletionContext, InlineCompletionItem, InlineCompletionResponse,
    InsertTextFormat,
};

use crate::{NewDocument, OpenDocument, SaveDocument, ToggleTheme};

const PREDICTION_LEARN_LIMIT: usize = 1 << 20;
const MAX_LOCAL_COMPLETIONS: usize = 8;

fn predictor_path() -> Option<PathBuf> {
    theme_preference_path().and_then(|path| path.parent().map(|dir| dir.join("word-model.bin")))
}

fn prediction_preference_path() -> Option<PathBuf> {
    theme_preference_path().and_then(|path| path.parent().map(|dir| dir.join("suggestions.txt")))
}

fn document_profile_path(path: &Path) -> Option<PathBuf> {
    let app_directory = theme_preference_path()?.parent()?.to_path_buf();
    let identity = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let mut key = identity.to_string_lossy().to_string();
    if cfg!(target_os = "windows") {
        key = key.to_lowercase();
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    Some(
        app_directory
            .join("document-intelligence")
            .join(format!("{:016x}.json", hasher.finish())),
    )
}

fn load_prediction_preference() -> bool {
    prediction_preference_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|value| value.trim().parse::<bool>().ok())
        .unwrap_or(false)
}

fn save_prediction_preference(enabled: bool) {
    let Some(path) = prediction_preference_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, if enabled { "true" } else { "false" });
}

fn line_before_cursor(rope: &Rope, offset: usize) -> String {
    // Round-trip through RopeExt to clamp out-of-range and mid-character offsets.
    let point = rope.offset_to_point(offset);
    let offset = rope.point_to_offset(point);
    let start = rope.line_start_offset(point.row);
    rope.slice(start..offset).to_string()
}

fn is_prediction_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn is_prediction_boundary(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\r' | '\n' | '.' | ',' | ';' | '!' | '?' | ':' | ')' | ']' | '}')
}

fn trailing_word(text: &str) -> (&str, usize) {
    let start = text
        .char_indices()
        .rev()
        .take_while(|(_, ch)| is_prediction_word_char(*ch))
        .last()
        .map_or(text.len(), |(index, _)| index);
    (&text[start..], start)
}

fn previous_words(text: &str, limit: usize) -> Vec<String> {
    let mut remaining = text.trim_end_matches(is_prediction_boundary);
    let mut words = Vec::new();
    for _ in 0..limit {
        let (word, start) = trailing_word(remaining);
        if word.is_empty() {
            break;
        }
        words.push(word.to_string());
        remaining = remaining[..start].trim_end_matches(is_prediction_boundary);
    }
    words.reverse();
    words
}

fn completed_word_boundary_offset(before: &str, cursor_offset: usize, prefix_start: usize) -> usize {
    cursor_offset.saturating_sub(before.len().saturating_sub(prefix_start))
}

#[derive(Clone)]
struct CompletionModels {
    model: Rc<RefCell<Predictor>>,
    profile: Rc<RefCell<Option<DocumentProfile>>>,
    enabled: Rc<Cell<bool>>,
    dirty: Rc<Cell<bool>>,
}

struct LocalPredictorProvider {
    model: Rc<RefCell<Predictor>>,
    profile: Rc<RefCell<Option<DocumentProfile>>>,
    enabled: Rc<Cell<bool>>,
    dirty: Rc<Cell<bool>>,
    last_learned: RefCell<Option<(usize, String, String)>>,
}

impl LocalPredictorProvider {
    fn new(
        model: Rc<RefCell<Predictor>>,
        profile: Rc<RefCell<Option<DocumentProfile>>>,
        enabled: Rc<Cell<bool>>,
        dirty: Rc<Cell<bool>>,
    ) -> Self {
        Self {
            model,
            profile,
            enabled,
            dirty,
            last_learned: RefCell::new(None),
        }
    }

    fn learn_finished_word(&self, before: &str, offset: usize) {
        if !self.enabled.get()
            || !before
                .chars()
                .next_back()
                .is_some_and(is_prediction_boundary)
        {
            return;
        }

        // Strip a run of punctuation/whitespace, so "word, " and "word  "
        // finish the same token as "word ".
        let trimmed = before.trim_end_matches(is_prediction_boundary);
        let (word, start) = trailing_word(trimmed);
        if word.is_empty() || word.chars().any(char::is_numeric) {
            return;
        }
        let earlier = trimmed[..start].trim_end_matches(is_prediction_boundary);
        let (previous, _) = trailing_word(earlier);
        let previous = previous.to_string();
        let word = word.to_string();
        let key = (offset, previous.clone(), word.clone());
        if self.last_learned.borrow().as_ref() == Some(&key) {
            return;
        }

        self.model
            .borrow_mut()
            .learn_pair((!previous.is_empty()).then_some(previous.as_str()), &word);
        self.last_learned.replace(Some(key));
        self.dirty.set(true);
    }

    fn inline_item(text: String) -> InlineCompletionResponse {
        InlineCompletionResponse::Array(vec![InlineCompletionItem {
            insert_text: text,
            filter_text: None,
            range: None,
            command: None,
            insert_text_format: Some(InsertTextFormat::PLAIN_TEXT),
        }])
    }
}

impl CompletionProvider for LocalPredictorProvider {
    fn completions(
        &self,
        rope: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        _cx: &mut gpui::App,
    ) -> Task<anyhow::Result<CompletionResponse>> {
        if !self.enabled.get() && self.profile.borrow().is_none() {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        }
        let before = line_before_cursor(rope, offset);
        let (prefix, prefix_start) = trailing_word(&before);
        // Learning from the boundary before the current prefix means a fast
        // typist is not dependent on the debounced inline suggestion timer.
        if prefix_start > 0 {
            let boundary_offset =
                completed_word_boundary_offset(&before, offset, prefix_start);
            self.learn_finished_word(&before[..prefix_start], boundary_offset);
        }
        if prefix.chars().count() < 2 {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        }

        let mut candidates = Vec::<(Candidate, &'static str)>::new();
        let document_candidates = self
            .profile
            .borrow()
            .as_ref()
            .map(|profile| profile.complete(prefix, MAX_LOCAL_COMPLETIONS))
            .unwrap_or_default();
        for candidate in document_candidates {
            candidates.push((candidate, "From this document"));
        }

        if self.enabled.get() {
            let learned_candidates = self
                .model
                .borrow_mut()
                .complete(prefix, MAX_LOCAL_COMPLETIONS);
            for candidate in learned_candidates {
                if !candidates.iter().any(|(existing, _)| {
                    existing.text.eq_ignore_ascii_case(&candidate.text)
                }) {
                    candidates.push((candidate, "Learned locally"));
                }
            }
        }

        // If no exact prefix match exists, offer carefully bounded spelling
        // suggestions from this document. These are never applied silently.
        if candidates.is_empty() {
            let corrections = self.profile
                .borrow()
                .as_ref()
                .map(|profile| profile.corrections(prefix, 3))
                .unwrap_or_default();
            for candidate in corrections {
                candidates.push((candidate, "Possible spelling correction"));
            }
        }

        let items = candidates
            .into_iter()
            .take(MAX_LOCAL_COMPLETIONS)
            .map(|(candidate, detail)| CompletionItem {
                label: candidate.text.clone(),
                kind: Some(CompletionItemKind::TEXT),
                detail: Some(detail.into()),
                filter_text: Some(prefix.to_string()),
                insert_text: Some(candidate.text),
                sort_text: Some(format!("{:010}", u32::MAX - candidate.score)),
                ..Default::default()
            })
            .collect();
        Task::ready(Ok(CompletionResponse::Array(items)))
    }

    fn inline_completion(
        &self,
        rope: &Rope,
        offset: usize,
        _trigger: InlineCompletionContext,
        _window: &mut Window,
        _cx: &mut gpui::App,
    ) -> Task<anyhow::Result<InlineCompletionResponse>> {
        if !self.enabled.get() && self.profile.borrow().is_none() {
            return Task::ready(Ok(InlineCompletionResponse::Array(Vec::new())));
        }
        let before = line_before_cursor(rope, offset);
        self.learn_finished_word(&before, offset);

        let (prefix, _) = trailing_word(&before);

        if prefix.chars().count() >= 2 {
            let document_candidate = self.profile
                .borrow()
                .as_ref()
                .and_then(|profile| profile.complete(prefix, 1).into_iter().next());
            if let Some(candidate) = document_candidate
                && let Some(suffix) = candidate.text.strip_prefix(prefix)
                && !suffix.is_empty()
            {
                return Task::ready(Ok(Self::inline_item(suffix.to_string())));
            }

            if self.enabled.get()
                && let Some(candidate) = self.model.borrow_mut().complete(prefix, 1).first().cloned()
                && let Some(suffix) = candidate.text.strip_prefix(prefix)
                && !suffix.is_empty()
            {
                return Task::ready(Ok(Self::inline_item(suffix.to_string())));
            }
        }

        // Prefer a two-word document context (trigrams), then fall back to the
        // global one-word model. Both remain quiet inline ghost-text suggestions.
        if before.chars().next_back().is_some_and(is_prediction_boundary) {
            let context = previous_words(&before, 2);
            let context_refs = context.iter().map(String::as_str).collect::<Vec<_>>();
            if let Some(candidate) = self.profile
                .borrow()
                .as_ref()
                .and_then(|profile| profile.next_words(&context_refs, 1).into_iter().next())
            {
                return Task::ready(Ok(Self::inline_item(candidate.text)));
            }

            if self.enabled.get()
                && let Some(previous) = context.last()
                && let Some(candidate) = self.model.borrow().next_words(previous, 1).first()
            {
                return Task::ready(Ok(Self::inline_item(candidate.text.clone())));
            }
        }

        Task::ready(Ok(InlineCompletionResponse::Array(Vec::new())))
    }

    fn inline_completion_debounce(&self) -> Duration {
        Duration::from_millis(180)
    }

    fn is_completion_trigger(
        &self,
        _offset: usize,
        new_text: &str,
        _cx: &mut gpui::App,
    ) -> bool {
        (self.enabled.get() || self.profile.borrow().is_some())
            && !new_text.is_empty()
            && new_text.chars().all(is_prediction_word_char)
    }
}

// Light and dark surfaces follow the supplied LUCENT design system.
// Action Blue remains the single primary action color in both modes.
#[derive(Clone, Copy)]
struct LucentPalette {
    editor_bg: u32,
    editor_active_line: u32,
    editor_line_number: u32,
    editor_active_line_number: u32,
    editor_invisible: u32,
    canvas: u32,
    chrome: u32,
    text: u32,
    muted: u32,
    accent: u32,
    link_accent: u32,
    focus: u32,
    hairline: u32,
    control_hover: u32,
}

const LIGHT_PALETTE: LucentPalette = LucentPalette {
    // The editor and its line-number gutter are one continuous white surface.
    editor_bg: 0xffffff,
    editor_active_line: 0xf5f5f7,
    editor_line_number: 0x7a7a7a,
    editor_active_line_number: 0x1d1d1f,
    editor_invisible: 0xc7c7cc,
    canvas: 0xffffff,
    chrome: 0xf5f5f7,
    text: 0x1d1d1f,
    muted: 0x7a7a7a,
    accent: 0x0066cc,
    link_accent: 0x0066cc,
    focus: 0x0071e3,
    hairline: 0xe0e0e0,
    control_hover: 0xe8e8ed,
};

const DARK_PALETTE: LucentPalette = LucentPalette {
    // Near-black surfaces are deliberately close in value, not separate
    // black panels. Gutter == canvas; only the active line steps up one shade.
    editor_bg: 0x252527,
    editor_active_line: 0x2a2a2c,
    editor_line_number: 0x7a7a7a,
    editor_active_line_number: 0xffffff,
    editor_invisible: 0x626266,
    canvas: 0x2a2a2c,
    chrome: 0x272729,
    text: 0xffffff,
    muted: 0xcccccc,
    accent: 0x0066cc,
    link_accent: 0x2997ff,
    focus: 0x0071e3,
    hairline: 0x3a3a3c,
    control_hover: 0x3a3a3d,
};

fn palette(dark_mode: bool) -> LucentPalette {
    if dark_mode {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    }
}

impl LucentPalette {
    fn editor_gutter_background(self) -> u32 {
        // A shared colour is intentional: line numbers sit on the editor
        // canvas and do not read as a separate sidebar or dock.
        self.editor_bg
    }
}

fn theme_preference_path() -> Option<PathBuf> {
    if let Some(app_data) = env::var_os("APPDATA") {
        return Some(PathBuf::from(app_data).join("LUCENT").join("theme.txt"));
    }

    if let Some(config_home) = env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(config_home).join("lucent").join("theme.txt"));
    }

    env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(".config")
            .join("lucent")
            .join("theme.txt")
    })
}

fn load_theme_preference() -> bool {
    theme_preference_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("dark"))
}

fn save_theme_preference(dark_mode: bool) {
    let Some(path) = theme_preference_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, if dark_mode { "dark" } else { "light" });
}

fn apply_lucent_theme(dark_mode: bool, cx: &mut gpui::App) {
    let colors = palette(dark_mode);
    Theme::change(
        if dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );

    Theme::update(cx, |theme| {
        let background = rgb(colors.editor_bg).into();
        let editor_gutter_background = rgb(colors.editor_gutter_background()).into();
        let editor_active_line = rgb(colors.editor_active_line).into();
        let editor_line_number = rgb(colors.editor_line_number).into();
        let editor_active_line_number = rgb(colors.editor_active_line_number).into();
        let editor_invisible = rgb(colors.editor_invisible).into();
        let canvas = rgb(colors.canvas).into();
        let chrome = rgb(colors.chrome).into();
        let text = rgb(colors.text).into();
        let muted = rgb(colors.muted).into();
        let action_blue = rgb(colors.accent).into();
        let link_blue = rgb(colors.link_accent).into();
        let focus_blue = rgb(colors.focus).into();
        let hairline = rgb(colors.hairline).into();

        theme.colors.primary = action_blue;
        theme.colors.primary_hover = focus_blue;
        theme.colors.primary_active = action_blue;
        theme.colors.primary_foreground = rgb(0xffffff).into();
        theme.colors.button_primary = action_blue;
        theme.colors.button_primary_hover = focus_blue;
        theme.colors.button_primary_active = action_blue;
        theme.colors.button_primary_foreground = rgb(0xffffff).into();

        theme.colors.accent = link_blue;
        theme.colors.accent_foreground = text;
        theme.colors.link = link_blue;
        theme.colors.ring = focus_blue;

        theme.colors.background = background;
        theme.colors.foreground = text;
        theme.colors.border = hairline;
        theme.colors.input = hairline;
        theme.colors.caret = action_blue;
        theme.colors.muted = chrome;
        theme.colors.muted_foreground = muted;

        theme.colors.button = chrome;
        theme.colors.button_foreground = text;
        theme.colors.button_hover = canvas;
        theme.colors.popover = canvas;
        theme.colors.popover_foreground = text;

        theme.colors.title_bar = chrome;
        theme.colors.status_bar = chrome;
        theme.colors.tab_bar = canvas;
        theme.colors.tab = canvas;
        theme.colors.tab_active = chrome;
        theme.colors.tab_foreground = muted;
        theme.colors.tab_active_foreground = text;

        // Keep any future sidebar/panel surfaces continuous with the editor.
        // The text editor's own gutter is styled below from the same value.
        theme.colors.sidebar = background;
        theme.colors.sidebar_border = background;
        theme.colors.sidebar_foreground = text;
        theme.colors.list = canvas;
        theme.colors.list_hover = chrome;
        theme.colors.list_active = chrome;
        theme.colors.scrollbar = background;
        theme.colors.scrollbar_thumb = muted;
        theme.colors.scrollbar_thumb_hover = text;
        theme.colors.selection = focus_blue;

        // Preserve the mode's existing syntax-token colours, but override the
        // editor chrome. In particular, never let the default dark theme turn
        // the line-number gutter into a separate black column.
        let mut highlight_theme = (*theme.highlight_theme).clone();
        highlight_theme.style.editor_background = Some(background);
        highlight_theme.style.editor_foreground = Some(text);
        highlight_theme.style.editor_gutter_background = Some(editor_gutter_background);
        highlight_theme.style.editor_active_line = Some(editor_active_line);
        highlight_theme.style.editor_line_number = Some(editor_line_number);
        highlight_theme.style.editor_active_line_number = Some(editor_active_line_number);
        highlight_theme.style.editor_invisible = Some(editor_invisible);
        theme.highlight_theme = Arc::new(highlight_theme);
    });
}

pub fn run() {
    application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
        gpui_kit::init(cx);
        let dark_mode = load_theme_preference();
        apply_lucent_theme(dark_mode, cx);
        cx.bind_keys([
            KeyBinding::new("ctrl-n", NewDocument, Some("Lucent")),
            KeyBinding::new("ctrl-o", OpenDocument, Some("Lucent")),
            KeyBinding::new("ctrl-s", SaveDocument, Some("Lucent")),
            KeyBinding::new("ctrl-shift-t", ToggleTheme, Some("Lucent")),
        ]);

        let predictor = Rc::new(RefCell::new(
            predictor_path()
                .and_then(|path| Predictor::load(&path))
                .unwrap_or_default(),
        ));
        let predictor_dirty = Rc::new(Cell::new(false));
        let predictor_enabled = Rc::new(Cell::new(load_prediction_preference()));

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
                is_movable: true,
                is_resizable: true,
                is_minimizable: true,
                // The Windows caption is hidden. LUCENT reveals a compact custom
                // caption on top-edge hover and registers native Windows hit zones
                // for drag, minimize, maximize and close.
                window_background: WindowBackgroundAppearance::Opaque,
                app_id: Some("com.lucent.editor".into()),
                titlebar: Some(TitlebarOptions {
                    title: Some("LUCENT".into()),
                    appears_transparent: cfg!(target_os = "windows"),
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            move |window, cx| {
                let predictor = predictor.clone();
                let predictor_dirty = predictor_dirty.clone();
                let predictor_enabled = predictor_enabled.clone();
                cx.new(move |cx| {
                    LucentApp::new(
                        window,
                        cx,
                        dark_mode,
                        predictor,
                        predictor_dirty,
                        predictor_enabled,
                    )
                })
            },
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
    analysis_profile: Rc<RefCell<Option<DocumentProfile>>>,
    analysis_pending: bool,
    analysis_running: bool,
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
    dark_mode: bool,
    caption_revealed: bool,
    predictor: Rc<RefCell<Predictor>>,
    predictor_dirty: Rc<Cell<bool>>,
    predictor_enabled: Rc<Cell<bool>>,
    learned_document_fingerprints: HashSet<u64>,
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

    fn document_kind(path: Option<&Path>) -> DocumentKind {
        let extension = path
            .and_then(Path::extension)
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(extension.as_str(), "md" | "markdown" | "mdx") {
            DocumentKind::Markdown
        } else if Self::editor_language(path).is_some() {
            DocumentKind::SourceCode
        } else {
            DocumentKind::PlainText
        }
    }

    fn should_offer_document_analysis(text: &str) -> bool {
        text.split_whitespace().count() >= 5
    }

    fn create_editor_state(
        text: String,
        path: Option<&Path>,
        completion: CompletionModels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::Entity<EditorState> {
        let language = Self::editor_language(path);
        let completion = completion.clone();
        cx.new(move |cx| {
            let mut state = EditorState::new(window, cx)
                .line_number(true)
                .soft_wrap(true)
                .auto_close(language.is_some())
                .smart_indent(language.is_some())
                .tab_size(TabSize {
                    tab_size: 4,
                    hard_tabs: false,
                })
                .placeholder("Start typing...")
                .default_value(text);
            if let Some(language) = language {
                state = state.language(language);
            }
            state.lsp_mut().completion_provider = Some(Rc::new(LocalPredictorProvider::new(
                completion.model.clone(),
                completion.profile.clone(),
                completion.enabled.clone(),
                completion.dirty.clone(),
            )));
            state
        })
    }

    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        dark_mode: bool,
        predictor: Rc<RefCell<Predictor>>,
        predictor_dirty: Rc<Cell<bool>>,
        predictor_enabled: Rc<Cell<bool>>,
    ) -> Self {
        let mut app = Self {
            tabs: Vec::new(),
            active_tab: 0,
            untitled_counter: 0,
            message: if predictor_enabled.get() {
                "Ready · local suggestions enabled".into()
            } else {
                "Ready · local suggestions off".into()
            },
            dark_mode,
            caption_revealed: false,
            predictor,
            predictor_dirty,
            predictor_enabled,
            learned_document_fingerprints: HashSet::new(),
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

        let analysis_profile = Rc::new(RefCell::new(None));
        let editor = Self::create_editor_state(
            document.text.clone(),
            document.path.as_deref(),
            CompletionModels {
                model: self.predictor.clone(),
                profile: analysis_profile.clone(),
                enabled: self.predictor_enabled.clone(),
                dirty: self.predictor_dirty.clone(),
            },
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
            analysis_profile,
            analysis_pending: false,
            analysis_running: false,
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

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        apply_lucent_theme(self.dark_mode, cx);
        save_theme_preference(self.dark_mode);
        self.message = if self.dark_mode {
            "Dark theme enabled".into()
        } else {
            "Light theme enabled".into()
        };
        cx.notify();
    }

    fn toggle_prediction(&mut self, cx: &mut Context<Self>) {
        let enabled = !self.predictor_enabled.get();
        self.predictor_enabled.set(enabled);
        save_prediction_preference(enabled);
        if enabled {
            // Enabling is explicit consent to learn from the documents already
            // open in this session. Fingerprints prevent repeated toggles from
            // artificially inflating the same document's word frequencies.
            let texts = self.tabs.iter().map(|tab| tab.current_text(cx)).collect::<Vec<_>>();
            for text in texts {
                self.learn_from_document(&text);
            }
        }
        self.message = if enabled {
            "Local suggestions enabled · learned data stays on this device".into()
        } else {
            "Local suggestions paused".into()
        };
        cx.notify();
    }

    fn clear_prediction_history(&mut self, cx: &mut Context<Self>) {
        self.predictor.borrow_mut().clear();
        self.learned_document_fingerprints.clear();
        self.predictor_dirty.set(true);
        let saved = predictor_path()
            .is_some_and(|path| self.predictor.borrow().save(&path).is_ok());
        if saved {
            self.predictor_dirty.set(false);
        }
        self.message = "Local suggestion history cleared".into();
        cx.notify();
    }

    fn learn_from_document(&mut self, text: &str) {
        if !self.predictor_enabled.get() || text.is_empty() {
            return;
        }
        let mut end = text.len().min(PREDICTION_LEARN_LIMIT);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        text[..end].hash(&mut hasher);
        if !self.learned_document_fingerprints.insert(hasher.finish()) {
            return;
        }
        self.predictor.borrow_mut().learn(&text[..end]);
        self.predictor_dirty.set(true);
    }

    fn dismiss_document_analysis(&mut self, cx: &mut Context<Self>) {
        if let Some(index) = self.active_index()
            && self.tabs[index].analysis_pending
            && !self.tabs[index].analysis_running
        {
            self.tabs[index].analysis_pending = false;
            self.message = "Document analysis skipped for this session".into();
            cx.notify();
        }
    }

    fn analyze_active_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.active_index() else {
            return;
        };
        if !self.tabs[index].analysis_pending || self.tabs[index].analysis_running {
            return;
        }

        let content = self.tabs[index].current_text(cx);
        if content.len() > 8 * 1024 * 1024 {
            self.tabs[index].analysis_pending = false;
            self.message = "Document exceeds the 8 MiB analysis limit".into();
            cx.notify();
            return;
        }

        let kind = Self::document_kind(self.tabs[index].path.as_deref());
        let profile_handle = self.tabs[index].analysis_profile.clone();
        let profile_path = self.tabs[index]
            .path
            .as_deref()
            .and_then(document_profile_path);
        self.tabs[index].analysis_running = true;
        self.message = "Analysing document locally in the background…".into();
        cx.notify();

        cx.spawn_in(window, async move |this, cx| {
            let result = cx.background_executor()
                .spawn(async move {
                    let profile = DocumentProfile::analyze(&content, kind)?;
                    Ok::<_, std::io::Error>((profile, content))
                })
                .await;

            let _ = this.update_in(cx, |this, _window, cx| {
                let Some(index) = this.tabs.iter().position(|tab| {
                    Rc::ptr_eq(&tab.analysis_profile, &profile_handle)
                }) else {
                    return;
                };

                this.tabs[index].analysis_running = false;
                match result {
                    Ok((profile, analyzed_content)) => {
                        let current_content = this.tabs[index].current_text(cx);
                        if current_content != analyzed_content {
                            this.tabs[index].analysis_pending = true;
                            this.message = "Document changed during analysis · analyse again to refresh its profile".into();
                        } else {
                            let stats = profile.stats();
                            let persisted = profile_path
                                .as_ref()
                                .is_some_and(|path| profile.save(path).is_ok());
                            *profile_handle.borrow_mut() = Some(profile);
                            this.tabs[index].analysis_pending = false;
                            this.message = format!(
                                "Document analysed · {} words · {} phrase patterns{}",
                                stats.words,
                                stats.bigrams + stats.trigrams,
                                if persisted { " · saved locally" } else { " · available this session" }
                            );
                        }
                    }
                    Err(error) => {
                        this.tabs[index].analysis_pending = false;
                        this.message = format!("Document analysis failed: {error}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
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
                    self.learn_from_document(&content);
                    let loaded_profile = document_profile_path(&path)
                        .and_then(|profile_path| DocumentProfile::load(&profile_path))
                        .filter(|profile| profile.matches_content(&content));
                    let analysis_pending = loaded_profile.is_none()
                        && Self::should_offer_document_analysis(&content);
                    let analysis_profile = Rc::new(RefCell::new(loaded_profile));
                    let editor = Self::create_editor_state(
                        content.clone(),
                        Some(path.as_path()),
                        CompletionModels {
                            model: self.predictor.clone(),
                            profile: analysis_profile.clone(),
                            enabled: self.predictor_enabled.clone(),
                            dirty: self.predictor_dirty.clone(),
                        },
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
                        analysis_profile,
                        analysis_pending,
                        analysis_running: false,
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
        let colors = palette(self.dark_mode);
        let active_index = self.active_index().unwrap_or(0);
        let active_name = self
            .active_document()
            .map(|tab| tab.name.clone())
            .unwrap_or_else(|| "Untitled".into());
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

        let analysis_pending = self
            .active_document()
            .map(|tab| tab.analysis_pending)
            .unwrap_or(false);
        let analysis_running = self
            .active_document()
            .map(|tab| tab.analysis_running)
            .unwrap_or(false);
        let analysis_banner = div()
            .id("document-analysis-banner")
            .when(analysis_pending, |banner| {
                if analysis_running {
                    banner
                        .w_full()
                        .px(px(18.))
                        .py(px(10.))
                        .bg(rgb(colors.chrome))
                        .border_b_1()
                        .border_color(rgb(colors.hairline))
                        .child(
                            div()
                                .text_color(rgb(colors.muted))
                                .child("Analysing this document locally in the background…"),
                        )
                } else {
                    banner
                        .w_full()
                        .px(px(18.))
                        .py(px(9.))
                        .bg(rgb(colors.chrome))
                        .border_b_1()
                        .border_color(rgb(colors.hairline))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(16.))
                        .child(
                            div()
                                .flex_1()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_color(rgb(colors.text))
                                        .text_size(px(13.))
                                        .child("Analyse this document?"),
                                )
                                .child(
                                    div()
                                        .text_color(rgb(colors.muted))
                                        .text_size(px(11.))
                                        .child("Build a local vocabulary and phrase profile to improve autocomplete and spelling suggestions. Nothing is uploaded."),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .child(
                                    Button::new("analyse-document")
                                        .label("Analyse")
                                        .primary()
                                        .compact()
                                        .on_click(cx.listener(|this, _event, window, cx| {
                                            this.analyze_active_document(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("skip-document-analysis")
                                        .label("Not now")
                                        .ghost()
                                        .compact()
                                        .on_click(cx.listener(|this, _event, _window, cx| {
                                            this.dismiss_document_analysis(cx);
                                        })),
                                ),
                        )
                }
            });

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
                            .bg(rgb(if dirty { colors.accent } else { colors.muted })),
                    )
            })
            .collect::<Vec<_>>();

        let caption_overlay = if cfg!(target_os = "windows") {
            div()
                .id("caption-reveal")
                .w_full()
                .h(if self.caption_revealed { px(36.) } else { px(12.) })
                .on_hover(cx.listener(|this, hovered, _window, cx| {
                    let revealed = *hovered;
                    if this.caption_revealed != revealed {
                        this.caption_revealed = revealed;
                        cx.notify();
                    }
                }))
                .when(self.caption_revealed, |bar| {
                    bar.bg(rgb(colors.canvas))
                        .border_b_1()
                        .border_color(rgb(colors.hairline))
                        .child(
                            div()
                                .w_full()
                                .h(px(36.))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .h_full()
                                        .px(px(12.))
                                        .flex()
                                        .items_center()
                                        .gap(px(9.))
                                        .window_control_area(WindowControlArea::Drag)
                                        .child(
                                            div()
                                                .size(px(20.))
                                                .rounded_md()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .bg(rgb(colors.accent))
                                                .text_color(rgb(0xffffff))
                                                .text_size(px(12.))
                                                .child("L"),
                                        )
                                        .child(
                                            div()
                                                .text_color(rgb(colors.text))
                                                .text_size(px(12.))
                                                .child("LUCENT"),
                                        )
                                        .child(
                                            div()
                                                .text_color(rgb(colors.muted))
                                                .text_size(px(11.))
                                                .child(SharedString::from(active_name.clone())),
                                        ),
                                )
                                .child(
                                    div()
                                        .h_full()
                                        .flex_1()
                                        .window_control_area(WindowControlArea::Drag),
                                )
                                .child(
                                    div()
                                        .h_full()
                                        .flex()
                                        .items_center()
                                        .child(
                                            div()
                                                .id("caption-minimize")
                                                .w(px(46.)).h(px(36.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_color(rgb(colors.text))
                                                .text_size(px(16.))
                                                .window_control_area(WindowControlArea::Min)
                                                .hover(|style| style.bg(rgb(colors.control_hover)))
                                                .child("−"),
                                        )
                                        .child(
                                            div()
                                                .id("caption-maximize")
                                                .w(px(46.)).h(px(36.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_color(rgb(colors.text))
                                                .text_size(px(13.))
                                                .window_control_area(WindowControlArea::Max)
                                                .hover(|style| style.bg(rgb(colors.control_hover)))
                                                .child("□"),
                                        )
                                        .child(
                                            div()
                                                .id("caption-close")
                                                .w(px(46.)).h(px(36.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_color(rgb(colors.text))
                                                .text_size(px(17.))
                                                .window_control_area(WindowControlArea::Close)
                                                .hover(|style| {
                                                    style
                                                        .bg(rgb(0xc42b1c))
                                                        .text_color(rgb(0xffffff))
                                                })
                                                .child("×"),
                                        ),
                                ),
                        )
                })
        } else {
            // Keep the conditional branches the same GPUI element type.
            // Non-Windows platforms do not render or reserve caption space.
            div()
                .id("caption-reveal-disabled")
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(0.))
        };

        div()
            .id("lucent-root")
            .key_context("Lucent")
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(colors.chrome))
            .text_color(rgb(colors.text))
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
            .on_action(cx.listener(|this, _: &ToggleTheme, _window, cx| {
                this.toggle_theme(cx)
            }))
            .child(caption_overlay)
            .child(
                TabBar::new("document-tabs")
                    .underline()
                    .w_full()
                    .h(px(48.))
                    .bg(rgb(colors.canvas))
                    .border_b_1()
                    .border_color(rgb(colors.hairline))
                    // Give the first document tab a real inset from the
                    // window edge instead of clipping its dirty-state marker.
                    .prefix(div().w(px(12.)))
                    .max_width(px(280.))
                    .children(tabs)
                    .selected_index(active_index)
                    .on_click(cx.listener(|this, index, window, cx| {
                        this.activate_tab(*index, window, cx);
                    }))
                    .suffix(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .px(px(14.))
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
                                div()
                                    .w(px(1.))
                                    .h(px(22.))
                                    .mx(px(3.))
                                    .bg(rgb(colors.hairline)),
                            )
                            .child(
                                Button::new("theme-toggle")
                                    .label(if self.dark_mode { "Light" } else { "Dark" })
                                    .ghost()
                                    .compact()
                                    .on_click(cx.listener(|this, _event, _window, cx| {
                                        this.toggle_theme(cx);
                                    })),
                            )
                            .child(
                                Button::new("prediction-toggle")
                                    .label(if self.predictor_enabled.get() { "Local On" } else { "Local Off" })
                                    .ghost()
                                    .compact()
                                    .on_click(cx.listener(|this, _event, _window, cx| {
                                        this.toggle_prediction(cx);
                                    })),
                            )
                            .when(!self.predictor.borrow().is_empty(), |actions| {
                                actions.child(
                                    Button::new("clear-prediction-history")
                                        .label("Clear")
                                        .ghost()
                                        .compact()
                                        .on_click(cx.listener(|this, _event, _window, cx| {
                                            this.clear_prediction_history(cx);
                                        })),
                                )
                            })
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
            .child(analysis_banner)
            .child(
                div()
                    .id("editor-scroll")
                    .flex_1()
                    .bg(rgb(colors.editor_bg))
                    .child(editor_surface),
            )
            .child(
                StatusBar::new()
                    .left(SharedString::from(self.message.clone()))
                    .right(encoding)
                    .right(eol)
                    .right(if dirty { "Modified" } else { "Saved" })
                    .px(px(12.))
                    .bg(rgb(colors.chrome))
                    .text_color(rgb(colors.muted)),
            )

    }
}




impl Drop for LucentApp {
    fn drop(&mut self) {
        if self.predictor_dirty.get()
            && let Some(path) = predictor_path()
        {
            let _ = self.predictor.borrow().save(&path);
        }
    }
}

#[cfg(test)]
mod language_detection_tests {
    use super::{LucentApp, Predictor};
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

    #[test]
    fn dark_palette_uses_the_defined_near_black_surfaces_and_link_blue() {
        let palette = super::palette(true);
        assert_eq!(palette.chrome, 0x272729);
        assert_eq!(palette.canvas, 0x2a2a2c);
        assert_eq!(palette.editor_bg, 0x252527);
        assert_eq!(palette.editor_active_line, 0x2a2a2c);
        assert_eq!(palette.editor_gutter_background(), palette.editor_bg);
        assert_eq!(palette.link_accent, 0x2997ff);
        assert_eq!(palette.accent, 0x0066cc);
    }

    #[test]
    fn light_editor_and_gutter_share_the_white_canvas() {
        let palette = super::palette(false);
        assert_eq!(palette.editor_bg, 0xffffff);
        assert_eq!(palette.editor_gutter_background(), palette.editor_bg);
        assert_eq!(palette.editor_active_line, 0xf5f5f7);
        assert_eq!(palette.chrome, 0xf5f5f7);
    }

    #[test]
    fn typed_prefix_growth_keeps_the_same_completed_word_boundary() {
        let first = "one hello, w";
        let second = "one hello, wo";
        let third = "one hello, wor";
        let (_, first_start) = super::trailing_word(first);
        let (_, second_start) = super::trailing_word(second);
        let (_, third_start) = super::trailing_word(third);

        assert_eq!(
            super::completed_word_boundary_offset(first, first.len(), first_start),
            11,
        );
        assert_eq!(
            super::completed_word_boundary_offset(second, second.len(), second_start),
            11,
        );
        assert_eq!(
            super::completed_word_boundary_offset(third, third.len(), third_start),
            11,
        );
    }

    #[test]
    fn local_learning_handles_punctuation_and_deduplicates_a_boundary() {
        use std::{cell::{Cell, RefCell}, rc::Rc};

        let mut learned = Predictor::new();
        learned.learn("one");
        let model = Rc::new(RefCell::new(learned));
        let enabled = Rc::new(Cell::new(true));
        let dirty = Rc::new(Cell::new(false));
        let profile = Rc::new(RefCell::new(None));
        let provider = super::LocalPredictorProvider::new(
            model.clone(),
            profile,
            enabled,
            dirty.clone(),
        );

        provider.learn_finished_word("one hello, ", 11);
        provider.learn_finished_word("one hello, ", 11);

        assert!(dirty.get());
        assert_eq!(model.borrow().next_words("one", 1)[0].text, "hello");
        assert_eq!(model.borrow().next_words("one", 1)[0].score, 1);
    }
}
