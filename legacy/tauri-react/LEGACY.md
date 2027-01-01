# Archived application stack

This folder preserves the previous LUCENT React 19 + Vite + CodeMirror 6 +
Tauri 2 implementation as a legacy reference. It is intentionally outside the
active Cargo workspace and is not used by the root Windows GPUI build workflow.

The active application is in `apps/lucent-gpui`; the UI-independent document
engine remains in `crates/lucent-core`.

The original Tauri build workflow is retained as `build-windows.tauri.yml`
for historical reference only. It is not under `.github/workflows` and is
therefore not executed by GitHub Actions.
