# LUCENT — Implementation Status (honest ledger)

## Complete in source (Part 1 + Part 2)
- Rust file engine `crates/lucent-core`: classification, encoding/BOM/EOL,
  bounded range reads, atomic conflict-checked save (Win32 ReplaceFileW FFI),
  cancellable chunked binary search, recovery, validated settings, session.
  30 data-safety integration tests in `crates/lucent-core/tests/engine.rs`.
- Tauri 2 shell `src-tauri`: 20 validated commands, raw-byte IPC range reads,
  blocking-pool I/O, acrylic + rounded-corner platform module, restrictive
  capabilities (no fs/shell plugin exposed), NSIS bundle config.
- Full React/TS frontend: shell, CodeMirror 6 editor with per-tab undo history,
  binary hex inspector, paged large-text preview, explorer, palette, settings,
  dialogs, toasts, 10 themes, 5 styles, shortcuts, recovery/session effects.
- Frontend tests: themes (incl. contrast), styles, docs store (dedup, lossy
  guard, large-file gate, close confirm), settings clamping/persistence,
  palette commands + fuzzy filter, hex utilities, language detection, TabStrip.
- Windows GitHub Actions workflow: push/PR/manual; lockfile bootstrap; real
  icon generation; typecheck/lint/test/build; fmt/clippy/test; release build;
  portable ZIP + EXE + NSIS artifacts; lockfiles artifact. No secret token.
- Icon generation script (deterministic Pillow) + committed SVG app mark.
- README, CONTRIBUTING, LICENSE, .gitignore, eslint flat config.

## NOT executed in the authoring environment (no claims of success)
- The sandbox lost its execution tool mid-project; containers also recycled
  repeatedly earlier. Therefore **no** `cargo test`, `npm ci`, `tsc`, `eslint`,
  `vitest`, `vite build`, or Windows build was run to completion here.
- No source ZIP was produced or attached: no file-attachment mechanism exists
  in this chat and external file hosts were unreachable/blocked.
- `package-lock.json` / `Cargo.lock` could not be generated without npm/cargo;
  the workflow generates them on first run and uploads them as the
  `LUCENT-lockfiles` artifact to commit back.

## Verification route
GitHub Actions (`windows-latest`) is the source of truth: it runs every check
and fails on real errors. First push → commit the uploaded lockfiles → re-run.

## Known design limits (documented, not hidden)
- Binary view read-only; JSONC via JS grammar; focus-based external-change
  checks (no watcher dependency); mixed-EOL normalisation disclosed in UI;
  Markdown preview deferred.

## Next implementation steps
1. Run the workflow; fix any compile/lint findings it reports (expected to be
   minor; the code was written against verified APIs but not compiler-checked).
2. Commit generated lockfiles; enable `cargo clippy -- -D warnings` once clean.
3. Add a filesystem watcher (notify) if event-based external detection is wanted.
4. Optional Markdown split preview after integrity is proven on real files.
