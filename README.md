# LUCENT — Universal Text & Binary Editor

Planned Rust + Tauri desktop editor with a minimalist liquid-glass interface, CodeMirror-based source editing, encoding-aware text handling and read-only binary inspection.

## Current status
See IMPLEMENTATION_STATUS.md. The backend and Tauri foundations are being staged. The React frontend, dependency lockfile, icons and support files remain incomplete. No build or test success is claimed.

## Build target
Windows x64 through GitHub Actions. Intended artifacts: portable ZIP, standalone EXE and NSIS installer.

Important: npm ci requires a committed package-lock.json. Do not expect the workflow to pass until the frontend and lockfile are supplied.
