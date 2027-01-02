# LUCENT — Native Rust desktop editor experiment

LUCENT is being rebuilt as a native desktop application using **Rust + GPUI**.
The previous React/Vite/Tauri stack is preserved under
[legacy/tauri-react](legacy/tauri-react/).

## Active architecture

- **UI and rendering:** GPUI 0.3.0 + gpui_platform 0.3.0, with GPUI Kit 1.2.0 (Apache-2.0) for the code editor and common controls.
- **Application language:** Rust (edition 2024).
- **Document engine:** the existing, UI-independent `crates/lucent-core`
  remains active. It owns file classification, encoding/BOM/EOL handling,
  bounded reads, atomic conflict-checked saves, recovery, settings and session
  persistence.
- **Native dialogs:** rfd, using the platform's native file open/save dialogs.
- **Windows renderer:** Win32 + Direct3D 11 + DirectWrite. No WebView2 runtime
  is required for the GPUI application.

## First GPUI slice

The current native prototype includes:

- A native GPUI application window with a centered initial work area, a hidden Windows system caption, a 12px top-edge reveal strip, native drag/minimize/maximize/close hit zones, and a custom LUCENT executable icon.
- Deliberately opaque light and dark workspaces. Light mode uses a white editor canvas/gutter, a subtle parchment current line and parchment chrome; dark mode uses `#252527` for the continuous editor/gutter surface, `#2a2a2c` for the active line and tab surface, and `#272729` for chrome. Line numbers are deliberately muted, active line numbers are stronger, and the single Action Blue remains the interactive accent. The selected theme is saved in the user's configuration directory; no Acrylic or translucent chrome is used.
- Multi-document tabs: New and Open create separate tabs, opening an already-open path activates its existing tab, and each tab keeps its own editor and file metadata.
- New / Open / Save / Save As actions and Ctrl+N / Ctrl+O / Ctrl+S. The Light / Dark switch is in the tab/action strip and can also be toggled with Ctrl+Shift+T.
- Optional offline word prediction, adapted from Ferrite's small statistical model and integrated through GPUI Kit's existing completion-provider interface. **Local Off** is the default. Turning **Local On** learns from currently open documents and subsequently opened documents plus words completed while typing. Prefix completions and next-word ghost suggestions are local-only; no text is sent over the network. The model is saved under the user's LUCENT configuration directory and can be erased with **Clear**.
- Optional per-document **Document Intelligence**. When a newly opened text file contains enough content and has no current profile, LUCENT asks before analysing it. Analysis runs off the UI thread, ignores fenced/inline Markdown code, and builds a bounded local vocabulary plus two- and three-word phrase patterns. Source files also contribute split identifier terms. Only the derived profile is stored (not a copy of the document), keyed to the file and content fingerprint. Document-specific completions are ranked alongside the existing local predictor; likely spelling corrections appear as explicit suggestions and are never applied silently. No network access or AI model is involved.
- GPUI Kit's maintained code editor, including selection, line-number gutters, soft wrapping and native text input, with Syntect-backed syntax highlighting for mapped source-language extensions. Recognized code files also use GPUI Kit's built-in automatic bracket/quote closing and smart indentation.
- GPUI Kit buttons, TabBar and StatusBar replace the hand-built common controls.
- The existing core's safe text classification, encoding detection and
  atomic conflict-checked save path.
- Conservative file handling: lossy, read-only, binary and oversized files
  are not silently opened as ordinary editable text.

The file engine, document model, encoding and save/conflict logic remain LUCENT-owned. The editor widget and common controls are composed from GPUI Kit instead of being reimplemented locally.

This is a **framework and rendering experiment**, not yet a feature-complete
replacement. Find/replace, language-server-backed completion and code actions,
context-aware markup closing, recovery/session UI, mixed-line-ending-preserving
edits, large-file preview and binary inspection remain follow-up milestones.
Syntect provides highlighting but not the syntax-context information required
for fully context-aware pairing inside strings and comments. Dirty tabs are protected from
accidental closure; the current close-tab flow asks you to save first. Arabic and
Hebrew shaping must be manually tested on Windows before it is called
production-ready.

## Preserved legacy application

The complete former web/Tauri source is kept in `legacy/tauri-react/`,
including the React frontend, Vite configuration, CodeMirror implementation,
Tauri Rust shell, capabilities, build config, icon generator, package manifest,
and the previous Windows workflow snapshot. It is not a workspace member and
is not referenced by the active GPUI build workflow.

To inspect the former stack, start at
[legacy/tauri-react/README.md](legacy/tauri-react/README.md). It is a source
archive; the active root workflow does not run npm, Vite, React or Tauri.

## Build on Windows

Requirements:

- Stable Rust (MSVC target).
- Visual Studio C++ Build Tools and a Windows 10/11 SDK.
- Windows SDK `fxc.exe` (used by GPUI to compile shaders for release).

Local commands from the repository root:

```powershell
rustup update stable
rustup target add x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo test --workspace
cargo run -p lucent-gpui
cargo build --release -p lucent-gpui
```

GitHub Actions uses `windows-latest`, configures the MSVC environment, locates
`fxc.exe`, runs formatting/Clippy/tests, builds the standalone
`LUCENT.exe`, and uploads standalone and portable artifacts. Changes confined
to `legacy/tauri-react/**` do not trigger that workflow.

## Repository layout

```text
apps/lucent-gpui/   active GPUI application
crates/lucent-core/ active file engine
legacy/tauri-react/ preserved former React + Vite + Tauri stack
.github/workflows/ active native Windows build
```

The editor shell deliberately uses opaque surfaces so text remains the visual focus and the workspace stays predictable across Windows accessibility, contrast, remote-session and power settings. On Windows, GPUI hides the system caption and the app reveals its custom caption only while the pointer is at the top edge; the controls still use native Windows hit testing.

The editor renderer is the experiment's highest-risk component. Do not mark
Unicode bidi, selection, syntax highlighting, large-file performance or
document integrity complete until each is explicitly tested on Windows.
