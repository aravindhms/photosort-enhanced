# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [3.0.0] - 2026-12-11

### Added
- **Rust Core Engine (`photosort-core`):** Multi-threaded Rayon pipeline with thread-safe `DestinationRegistry`, path-safety guards (`source == destination` and nested destination rejection), and prefix retention on `_1`/`_2` collision renames.
- **BLAKE3 Integrity & Deduplication:** Streaming 64 KiB BLAKE3 hashing for duplicate detection (`Skip` / `Quarantine` to `_Duplicates/`) and hash-verified Safe Move.
- **Extended Metadata Parsing:** EXIF (`kamadak-exif`) plus ISO BMFF/QuickTime `moov/mvhd` container atom extraction (`.mp4`, `.mov`, `.m4v`, `.3gp`) and PNG `tEXt` chunk date extraction.
- **Custom Templates & Policies:** Custom folder and filename templates (`{YYYY}`, `{MM}`, `{MonthName}`, `{DD}`, `{Date}`, `{Ext}`, `{Camera}`, `{Original}`, `{Prefix}`), extension/size/hidden/symlink filters, and configurable missing-date and collision policies.
- **SQLite Multi-Run History & Undo:** AppData `history.db` tracking runs, per-file operations (including partial/cancelled runs), saved presets, and bottom-up empty-directory cleanup on Undo.
- **Tauri v2 + React Desktop App (`photosort-app`):** Virtualized Dry Run preview, side-by-side collision/duplicate thumbnail peek, pause/resume/cancel execution controls, filterable activity log, drag-and-drop folders, preset manager, and Dark/Light/System theme switching.
- **Headless CLI (`photosort`):** `sort`, `dry-run`, `history`, `undo`, and `presets` subcommands with `--json` and `--history-db` support.
- **Automated Test Suite & CI/CD:** Unit, integration, CLI binary, Tauri command, and Vitest React tests, plus GitHub Actions CI and cross-platform Release workflows.
