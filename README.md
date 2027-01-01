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

- A native GPUI application window with a centered initial work area, genuine Windows caption controls, and a custom LUCENT executable icon.
- Native Windows Acrylic blur (GPUI `Blurred` plus Win32 `ACCENT_ENABLE_ACRYLICBLURBEHIND`) behind low-opacity chrome, with a restrained blue-violet tint and a deliberately opaque editor canvas. The Acrylic policy is applied explicitly after the HWND is created, avoiding the earlier clear-window regression. The app keeps native caption controls and embeds its own multi-resolution icon.
- Multi-document tabs: New and Open create separate tabs, opening an already-open path activates its existing tab, and each tab keeps its own editor and file metadata.
- New / Open / Save / Save As actions and Ctrl+N / Ctrl+O / Ctrl+S.
- GPUI Kit's maintained code editor, including selection, line-number gutters, soft wrapping, language-aware editing state and native text-input integration.
- GPUI Kit buttons, TabBar and StatusBar replace the hand-built common controls.
- The existing core's safe text classification, encoding detection and
  atomic conflict-checked save path.
- Conservative file handling: lossy, read-only, binary and oversized files
  are not silently opened as ordinary editable text.

The file engine, document model, encoding and save/conflict logic remain LUCENT-owned. The editor widget and common controls are composed from GPUI Kit instead of being reimplemented locally.

This is a **framework and rendering experiment**, not yet a feature-complete
replacement. Text selection, mouse-based caret positioning, find/replace,
syntax highlighting, completion, recovery/session UI, large-file preview and
binary inspection are follow-up milestones. Dirty tabs are protected from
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

The shell requests Windows Acrylic blur through Win32 composition instead of simulating blur with alpha values alone. Windows can alter or disable backdrop materials based on power, contrast, accessibility, remote sessions and system policy.

The editor renderer is the experiment's highest-risk component. Do not mark
Unicode bidi, selection, syntax highlighting, large-file performance or
document integrity complete until each is explicitly tested on Windows.
