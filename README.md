# LUCENT — Native Rust desktop editor experiment

LUCENT is being rebuilt as a native desktop application using **Rust + GPUI**.
The previous React/Vite/Tauri stack is preserved under
[legacy/tauri-react](legacy/tauri-react/).

## Active architecture

- **UI and rendering:** GPUI 0.3.0 + gpui_platform 0.3.0.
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
- Windows 11 Desktop Acrylic (DWM `DWMSBT_TRANSIENTWINDOW`) behind low-opacity GPUI glass layers, with a restrained blue-violet tint, fine specular edges and a deliberately opaque editor canvas. Windows 10 uses the legacy Acrylic composition fallback where supported. The app keeps native caption controls and embeds its own multi-resolution icon.
- Multi-document tabs: New and Open create separate tabs, opening an already-open path activates its existing tab, and each tab keeps its own editor and file metadata.
- New / Open / Save / Save As actions and Ctrl+N / Ctrl+O / Ctrl+S.
- A multiline text surface with a dedicated GPUI-painted line-number gutter.
- Grapheme-aware left/right/backspace/delete navigation, including combining
  marks and emoji clusters.
- Native text-input integration through GPUI's `EntityInputHandler`.
- The existing core's safe text classification, encoding detection and
  atomic conflict-checked save path.
- Conservative file handling: lossy, read-only, binary and oversized files
  are not silently opened as ordinary editable text.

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

The shell requests a genuine Windows system material rather than simulating blur with alpha values alone. Desktop Acrylic requires Windows 11 build 22621 or later; older Windows builds use the legacy Acrylic composition effect where available. Windows can alter or disable backdrop materials based on power, contrast, accessibility, remote sessions and system policy.

The editor renderer is the experiment's highest-risk component. Do not mark
Unicode bidi, selection, syntax highlighting, large-file performance or
document integrity complete until each is explicitly tested on Windows.
