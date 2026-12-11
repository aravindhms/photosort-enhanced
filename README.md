<div align="center">
  <img src="assets/icon.png" alt="PhotoSort Logo" width="112" height="112" />
  <h1>PhotoSort</h1>
  <p><strong>A fast, BLAKE3-verified, cross-platform photo &amp; media organizer built with Rust, Tauri v2, and React.</strong></p>

  <p>
    <a href="https://github.com/aravindhms/photosort-enhanced/actions/workflows/ci.yml"><img src="https://github.com/aravindhms/photosort-enhanced/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
    <a href="https://github.com/aravindhms/photosort-enhanced/releases"><img src="https://img.shields.io/github/v/release/aravindhms/photosort-enhanced?color=10b981" alt="Release" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT" /></a>
    <img src="https://img.shields.io/badge/rust-stable-orange.svg" alt="Rust" />
    <img src="https://img.shields.io/badge/tauri-v2-24C8DB.svg" alt="Tauri v2" />
  </p>
</div>

---

## Overview

**PhotoSort** is a ground-up revamp of the original Python/CustomTkinter [PhotoSort](https://github.com/aravindhms/PhotoSort) utility. It preserves the core date-and-metadata sorting workflow while replacing the runtime, UI, hashing, persistence, and packaging with a native **Rust** engine (`photosort-core`), a **Tauri v2 + React/TypeScript** desktop app, and a standalone **CLI (`photosort`)**.

Everything runs **100% locally**—no cloud uploads, no telemetry, and full cryptographic integrity checks before any original file is removed.

---

## Key Features

- **BLAKE3 Safe Move & Deduplication:** Streaming 64 KiB BLAKE3 verification ensures copied bytes match the source before removing originals in Move mode, and skips or quarantines exact content duplicates.
- **Metadata-First Date Extraction:**
  - Reads EXIF tags (`DateTimeOriginal`, `DateTimeDigitized`, `DateTime`, `Make`, `Model`) via `kamadak-exif` across JPEG, TIFF, HEIC, WebP, PNG, and RAW formats.
  - Parses ISO BMFF / QuickTime `moov -> mvhd` creation atoms directly for `.mp4`, `.mov`, `.m4v`, and `.3gp` videos.
  - Scans PNG `tEXt` metadata chunks before falling back to file modified time or configurable `Unknown_Date` / `Unsorted_No_EXIF` routing.
- **7 Classic Presets + Custom Templates:**
  - Classic layouts: `Y`, `YM`, `YMD`, `YMN`, `EXT`, `YEXT`, `FLAT`.
  - Custom folder & filename templates with path-traversal protection and tokens: `{YYYY}`, `{MM}`, `{MonthName}`, `{DD}`, `{Date}`, `{Ext}`, `{ext}`, `{Make}`, `{Model}`, `{Camera}`, `{Original}`, `{Prefix}`.
- **Interactive Dry Run & Side-by-Side Thumbnail Peek:** Preview tens of thousands of planned file mappings in a virtualized table (`@tanstack/react-virtual`) and inspect source vs. existing collision thumbnails side-by-side before modifying disk.
- **Live Controls & Filterable Log:** Pause, resume, or cancel mid-run; track real-time progress, throughput, and ETA; filter logs by Transfers, Renamed, Skipped, Quarantined, or Errors.
- **Multi-Run SQLite History & Smart Undo:** Every non-simulation run—even cancelled or partial runs—is recorded incrementally in an AppData SQLite database (`history.db`), allowing per-run inspection, one-click undo, and automatic bottom-up empty-folder pruning.
- **Drag-and-Drop, Presets & Themes:** Drop folders onto Source/Destination zones, save reusable presets in SQLite, and switch between Dark, Light, and System themes.
- **Headless CLI (`photosort`):** Shares the exact same `photosort-core` engine with `--json` output for scripting.

---

## Supported Formats

| Category | Default Extensions |
| :--- | :--- |
| **Images** | `.jpg`, `.jpeg`, `.png`, `.gif`, `.webp`, `.heic`, `.tiff`, `.bmp` |
| **RAW** | `.nef`, `.cr2`, `.raw`, `.arw`, `.dng` |
| **Video** | `.mp4`, `.mov`, `.avi`, `.mkv`, `.wmv` |

Additional extensions (such as `.m4v`, `.3gp`), min/max file size bounds, hidden dotfiles/dotfolders, symlinks, and excluded directory names (`.git`, `@eaDir`, `$RECYCLE.BIN`, etc.) can be configured per run or preset.

---

## Installation

### Prebuilt Binaries

Download installers, portable binaries, and CLI archives from the [Releases](https://github.com/aravindhms/photosort-enhanced/releases) page:

- **Windows:** `.msi` installer, `-setup.exe` NSIS installer, portable `photosort-app.exe`, and `photosort-cli-windows-x64.zip`
- **macOS:** Universal `.dmg` / `.app` and `photosort-cli-macos-*.tar.gz`
- **Linux:** `.AppImage` / `.deb` and `photosort-cli-linux-x64.tar.gz`

### Build From Source

**Prerequisites:**
- [Rust](https://rustup.rs/) (stable toolchain)
- [Node.js](https://nodejs.org/) 20+ (`npm`)
- **Linux only (Tauri WebView):** `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf`

```bash
git clone https://github.com/aravindhms/photosort-enhanced.git
cd photosort-enhanced
npm install

# Run desktop app in dev mode
npm run tauri dev

# Build production desktop installers & binary
npm run tauri build

# Build standalone CLI binary
cargo build --release -p photosort-cli
```

---

## CLI Usage

```bash
# Preview a sort without touching disk
photosort dry-run ./Unsorted ./Archive --structure ymd --prefix Trip

# Safe Move with a custom folder template
photosort sort ./Unsorted ./Archive --mode move --template "{YYYY}/{MonthName}/{Camera}"

# Filter extensions and quarantine duplicates instead of skipping
photosort sort ./SDCard ./Library --extensions jpg,cr2,mp4 --duplicate quarantine

# Inspect SQLite run history and undo the latest run (JSON output supported)
photosort history
photosort undo
photosort --json history
```

Run `photosort --help` or `photosort sort --help` for all flags. Set `--history-db <PATH>` or `PHOTOSORT_HISTORY_DB` for portable/custom database locations.

---

## Architecture

```text
crates/
  photosort-core/   # Core engine: scanner, metadata extractors, BLAKE3 hasher, template resolver, SQLite history
  photosort-cli/    # Headless CLI (`photosort`) built on clap + indicatif
src-tauri/          # Tauri v2 desktop backend, IPC commands, RunController, PNG thumbnail decoder
src/                # React + TypeScript + Tailwind CSS desktop UI
```

---

## Testing

```bash
# Rust unit, integration, CLI binary, and Tauri backend tests
cargo test --workspace

# Frontend Vitest component & utility tests
npm test

# TypeScript check + Vite production bundle
npm run build
```

---

## Contributing & Security

- Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).
- To report a vulnerability or data-safety issue, see [SECURITY.md](SECURITY.md).
- Release history is tracked in [CHANGELOG.md](CHANGELOG.md).

## License

MIT — see [LICENSE](LICENSE).
