# Contributing to LUCENT

## Active stack

The active application is **Rust + GPUI** in `apps/lucent-gpui`. The
UI-independent file engine remains in `crates/lucent-core`.

The former React/Vite/Tauri implementation is preserved in
`legacy/tauri-react`. Do not add active build dependencies or workflow steps
for that directory. Changes confined to the legacy snapshot should not trigger
the native GPUI Windows workflow.

## Principles

- File integrity beats features. Never silently overwrite external changes or
  re-encode text lossily.
- Keep file-critical logic in `crates/lucent-core`, independently testable.
- Keep UI and rendering code in the GPUI application crate.
- Avoid claiming text-selection, bidi, syntax or large-file support until it
  has been exercised on Windows and covered by tests.
- Keep the Windows workflow Rust-only. The active build must not invoke npm,
  Vite, React or Tauri.

## Before pushing

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p lucent-gpui
```

The Windows Actions workflow is the source of truth for the MSVC release build.
GPUI's release build requires the Windows SDK shader compiler (`fxc.exe`).
