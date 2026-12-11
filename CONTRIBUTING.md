# Contributing to PhotoSort

Thank you for your interest in contributing!

## Local Setup

1. Install [Rust](https://rustup.rs/) (`stable`) and [Node.js](https://nodejs.org/) (20+).
2. On Linux, install Tauri WebKitGTK dependencies:
   ```bash
   sudo apt-get update
   sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
   ```
3. Install frontend dependencies:
   ```bash
   npm install
   ```

## Running Checks Before Opening a PR

All pull requests must pass formatting, tests, and builds:

```bash
cargo fmt --all -- --check
cargo test --workspace
npm test
npm run build
```

## Guidelines

- Keep core sorting, hashing, metadata, and persistence logic inside `crates/photosort-core` so both the desktop app and CLI share identical behavior.
- Never weaken path-safety checks or hash verification before file deletion in Safe Move / Undo paths.
- Add unit or integration tests in `crates/photosort-core`, `crates/photosort-cli`, or `src/` for any new behavior or bug fix.
