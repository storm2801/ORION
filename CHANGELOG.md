# Changelog

## v0.3.0 — 2026-12-16

### Changed
- New studio UI inspired by libraries.dev: dark `#121212` canvas, rounded panels, pill controls, translucent white borders, Inter-style typography, ambient glow blobs, dot-grid stage and a rotating border beam around the preview card.
- Header and splash now show a clean typographic **ORION** wordmark with an accent dot. The dot-matrix header logo (`DEUDE`-looking garbled dots) is gone.
- Preview viewport fits the card to the source image aspect, keeps glyph size proportional to the cell, and supports split view with an aspect-correct preview.
- Sidebar rebuilt as numbered accordion sections (`01 Source` … `09 Presets`) inside a panel card; presets list restyled as pill rows and Export formats as pill buttons.
- `Fit grid to image aspect` is now on by default; changing `cols` or importing an image keeps `rows` in sync with the image aspect.
- Toasts moved below the top bar so they no longer cover the stage toolbar; status line and render summary rewritten in English.
- App version bumped to `0.3.0`.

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
