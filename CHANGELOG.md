# Changelog

## v0.1.0 — 2026-12-16

### Added
- Brand logo (`assets/brand/orion.webp`) and app icon (`assets/icons/ORION_BG.webp`, `orion-icon.png`, `AppIcon.icns`).
- Splash screen with dot-matrix ORION logo and fade in/hold/out.
- JSON presets (`assets/presets/*.json`): load, apply and save current config.
- Real export wiring: SVG static/animated, HTML/JS interactive, GIF89a (LZW), ANSI, MP4/WebM via `ffmpeg`.
- Window icon on launch, version label, keyboard shortcuts (`Cmd+O`, `Cmd+E`, `Cmd+P`), Importar file dialog.
- macOS `.app` bundle script (`scripts/bundle-macos.sh`) + icon pipeline (`scripts/make-icon.sh`).
- GitHub Actions CI (fmt, clippy, tests, release build on macOS + Linux).

### Changed
- `Config` is serde-serializable; `source` and `filter` are skipped and defaulted.
- README overhaul with download, usage and architecture sections.
- License file added (MIT).
