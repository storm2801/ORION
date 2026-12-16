# Changelog

## v0.2.0 — 2026-12-16

### Added
- New dot-matrix ORION logo (`assets/brand/orion.webp`) at the top of the README.
- Bundled presets are copied into `ORION.app/Contents/Resources/presets` and loaded at launch.
- User presets saved from the bundled app go to `~/Library/Application Support/ORION/presets`.

### Changed
- Whole repository translated to English: README, CHANGELOG, app UI, statuses, sliders and preset names.
- Presets renamed (`ascii-classic.json`, `braille-contrast.json`, …) and cleaned of skipped fields.
- Removed the last `unwrap()` in `save_current_as_preset` (error is now reported as a toast).

## v0.1.0 — 2026-12-16

### Added
- Brand logo and app icon (`assets/icons/ORION_BG.webp`, `orion-icon.png`, `AppIcon.icns`).
- Splash screen with dot-matrix ORION logo and fade in/hold/out.
- JSON presets (`assets/presets/*.json`): load, apply and save current config.
- Real export wiring: SVG static/animated, HTML/JS interactive, GIF89a (LZW), ANSI, MP4/WebM via `ffmpeg`.
- Window icon on launch, version label, keyboard shortcuts (`Cmd+O`, `Cmd+E`, `Cmd+P`), Import file dialog.
- macOS `.app` bundle script (`scripts/bundle-macos.sh`) + icon pipeline (`scripts/make-icon.sh`).
- GitHub Actions CI (fmt, clippy, tests, release build on macOS + Linux).
- MIT `LICENSE`.

### Changed
- `Config` is serde-serializable; `source` and `filter` are skipped and defaulted.
- Workspace formatted with `rustfmt`.
