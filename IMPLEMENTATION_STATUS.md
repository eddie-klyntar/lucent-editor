# LUCENT — Implementation Status

## Active GPUI migration

- [x] GPUI 0.3.0 application crate added under `apps/lucent-gpui`.
- [x] Root Cargo workspace no longer includes the Tauri application.
- [x] Previous React/Vite/Tauri implementation moved under
      `legacy/tauri-react` and excluded from the workspace.
- [x] Native GPUI window, solid dark shell, toolbar and document tab surface.
- [x] Basic multiline text input and a line-number gutter painted by the GPUI
      editor element (not HTML/CSS).
- [x] Grapheme-aware horizontal navigation and deletion.
- [x] New/Open/Save/Save As wired to native file dialogs and lucent-core.
- [x] Lossy/read-only/binary/oversized cases are not silently treated as
      ordinary editable text.
- [x] Windows workflow now configures MSVC + Windows SDK, locates fxc.exe,
      runs Cargo formatting/Clippy/tests, builds GPUI, and uploads EXE/ZIP.
- [x] Legacy-only changes are ignored by the active workflow triggers.

## Prototype limitations

- This is the first GPUI integration slice, not full feature parity.
- Selection, mouse caret placement, multi-document tabs, syntax highlighting,
  autocomplete, find/replace, recovery/session UI, paged large-file preview,
  and binary inspection are not implemented in the GPUI UI yet.
- RTL/complex-script shaping depends on GPUI's platform text system and still
  requires manual Windows verification with Arabic/Hebrew mixed with LTR text.
- No Windows Actions run has yet verified the first GPUI executable.

## Retained core

The existing `crates/lucent-core` remains active and retains classification,
encoding/BOM/EOL handling, bounded reads, atomic conflict-checked saves,
recovery, settings, sessions, and its existing tests.
