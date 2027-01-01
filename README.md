# LUCENT — Universal Text & Binary Editor

A minimal, liquid-glass Windows editor for source code, configuration, Markdown,
plain text, logs, unknown text formats, and safe read-only binary inspection.

**Stack:** Tauri 2 · Rust · React 19 · TypeScript (strict) · Vite · CodeMirror 6.
**First-release target:** Windows 11 x64, built remotely by GitHub Actions.

## Implemented features

- Custom title bar, compact toolbar, document tabs, status bar, floating command
  palette (`Ctrl+Shift+P`), settings surface.
- **Ten built-in themes** plus up to 24 fully editable custom palettes. The
  theme studio exposes independent app-surface and 13 syntax-token colours;
  custom palettes persist in the normal settings file. Five interface styles
  (Minimal, Balanced, Compact, Comfortable, Focus) independently change chrome density.
- Liquid-glass surfaces with a native Windows acrylic backdrop
  (`window-vibrancy`) and a CSS fallback; opacity, blur, reduced-motion and
  high-contrast controls.
- CodeMirror 6 editing: undo/redo, find/replace (case/whole-word/regex), go to
  line, line numbers, word wrap, current-line highlight, bracket matching,
  folding, automatic bracket/quote pairing, and offline document-aware
  completions with Markdown and language snippets.
- Bidirectional document text: per-line direction detection, browser shaping,
  and font fallback for Arabic and Hebrew in mixed LTR/RTL paragraphs. The app
  chrome remains left-to-right; no special RTL keyboard layout is required.
- Expanded syntax modes: CoffeeScript, Dockerfile, CMake, Dart, Haskell, Julia,
  Nginx, Perl, Scala, Protocol Buffers, Groovy/Gradle, Clojure/EDN, Pascal,
  Fortran, and COBOL, loaded on demand.
- Real New / Open / Save / Save As / Close with unsaved-change confirmation,
  canonical-path tab deduplication, session restore, and recovery snapshots.
- **Universal opening:** byte-level classification in Rust (BOM detection,
  UTF-8 validation, NUL/control heuristics, signature hints, `chardetng` legacy
  guesses marked as guesses). Unknown valid text opens as plain text; binary
  opens in a **read-only hex inspector** (16-byte rows, ASCII preview, 64-bit
  offsets, paging, jump-to-offset, hex/ASCII search, copy).
- Encoding safety: per-document encoding/BOM/EOL metadata; lossy decodes are
  read-only until an explicit convert or Save As; unrepresentable characters
  refuse the save instead of silently corrupting data.
- Atomic, conflict-checked saves (temp file + flush + `ReplaceFileW` on Windows);
  external-change detection on focus with Reload / Keep / Save As.
- Large-file policy: ≤8 MiB fully editable; 8–64 MiB asks before a full load
  (reduced highlighting); above that, a bounded read-only paged preview.
  Thresholds are configurable.
- Lazy workspace explorer with excluded folders; drag-and-drop opening.

## Explicit limitations (first release)

- Binary inspector is **read-only**. No binary editing.
- JSONC uses the JavaScript grammar as a documented approximation.
- Languages without a verified grammar fall back to plain text (never fake
  highlighting). Additional modes are listed above. JSONC still uses the JS
  grammar as a documented approximation.
- Mixed-line-ending files: saving normalises to the selected EOL (shown in the
  status bar). Byte-for-byte fidelity is only promised for unmodified files.
- External-change detection is focus-based, not a filesystem watcher.
- No Markdown split preview yet (deferred until core integrity is proven).
- Completion is deliberately local and deterministic: document vocabulary,
  common language snippets, and bracket pairing. No bundled neural model is
  claimed; a compact model can be evaluated later against latency, memory,
  quality, and download-size targets before making it part of the installer.

## Windows runtime prerequisite

LUCENT uses the system **Microsoft Edge WebView2 Runtime**, preinstalled on
Windows 11. The app is not fully self-contained without it. The NSIS installer
uses the silent `downloadBootstrapper`, so machines missing WebView2 fetch it
from Microsoft during install (internet required). The portable EXE assumes
WebView2 is present.

## Get the app from GitHub Actions (no local toolchain needed)

1. Create a GitHub repository (default branch **`main`**).
2. **Extract the source ZIP and commit its contents to the repository root.**
   `.github/workflows/build-windows.yml` must exist as a real file at that path.
   Uploading `LUCENT-source.zip` as a single file does **not** unpack it and
   will **not** activate the workflow.
3. Push to `main`, open a PR targeting `main`, or run it manually:
   **Actions → “Build Windows” → “Run workflow”.**
4. Open the completed run → **Artifacts**:
   - `LUCENT-windows-portable` → `LUCENT-portable-win-x64.zip`
   - `LUCENT-windows-exe` → `LUCENT.exe`
   - `LUCENT-windows-setup` → `LUCENT_0.1.0_x64-setup.exe`
   - `LUCENT-lockfiles` → commit `package-lock.json` + `Cargo.lock` back into
     the repo to make subsequent builds reproducible.

No secret token is required for artifact upload.

### Troubleshooting a failed workflow

- **`npm ci` fails:** the lockfile bootstrap step generates it on first run;
  re-run the workflow, then commit the uploaded lockfiles.
- **Icon step fails:** ensure `scripts/generate-icons.py` is present; the step
  installs Pillow automatically.
- **Rust compile errors:** read the `cargo test` / `clippy` logs; the workflow
  fails on real errors by design (no `continue-on-error`).
- **Missing artifact:** check the “Package portable ZIP” step; it throws if the
  EXE is absent rather than uploading an empty archive.

## Local development (optional, for contributors)

```bash
npm install
npm run dev          # browser preview (Rust engine not connected)
npm run tauri dev    # full app (requires Rust + Node locally)
npm run typecheck && npm run lint && npm run test
python scripts/generate-icons.py
