# Contributing to LUCENT

## Principles
- File integrity beats features. Never add a path that can silently overwrite
  or lossily re-encode user data.
- Keep themes/styles centralised in `src/themes` and `src/styles`; no scattered
  hard-coded colours.
- All file-critical logic lives in `crates/lucent-core` (pure, testable) and is
  exposed through thin validated commands in `src-tauri/src/commands.rs`.
- No fake UI: every visible control must call a working feature.

## Workflow
1. `npm install` then `npm run tauri dev`.
2. Before pushing: `npm run typecheck && npm run lint && npm run test` and
   `cargo test --workspace` (plus `cargo fmt --all`).
3. Add tests for any behaviour that could destroy or misrepresent data.
4. The Windows build runs on GitHub Actions; do not claim a native build
   succeeded unless you actually ran it on Windows.

## Commit lockfiles
`package-lock.json` and `Cargo.lock` must be committed. If a change alters
dependencies, regenerate and commit both.
