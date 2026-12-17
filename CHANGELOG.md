# Changelog

## v0.4.1 — 2026-12-16

### Changed
- Removed the `.studio` suffix from the header wordmark: the app is now simply **ORION**. Removed the redundant header tagline for a cleaner bar.
- Removed the animated comet border and the ambient stage wash. The preview card now uses only static `#181818` / `#131313` surfaces with quiet hairline rings.
- Splash is static for ~1.1 s and schedules a single wake-up to close, instead of rendering a 30 fps fade.
- Toasts stay static until expiry and schedule one wake-up for removal, instead of running a fade animation loop.

### Performance
- No animation frames remain. An idle or unfocused window does zero repaints and the process drops to 0.0% CPU.
- GPU device utilization measured at 0–1% idle, down from 83–89% in v0.3.0.
- Rendering work is still limited to input, the ~50 ms slider debounce, and worker results; preview glyphs and split-view texture remain cached.
- App version bumped to `0.4.1`.

## v0.4.0 — 2026-12-16

### Changed
- Restyled the studio to match libraries.dev more closely: near-black `#121212` canvas, `#181818` cards (radius 24) with `#131313` inset stages (radius 14), translucent hairline rings, and `#0071fc` as the single blue accent.
- Bundled Inter (regular/medium/semibold) and Roboto Mono (regular/medium) under SIL OFL 1.1 for clean display, UI and monospace typography.
- Export is now the blue primary CTA; pills are taller (34 px) with medium-weight labels. The `LIVE` badge is a subtle blue tint.
- Replaced the full-perimeter rainbow border beam with a restrained blue-white comet beam with a faint halo.
- Reduced the stage ambient wash to a barely-there blue glow; removed the old ambient blobs and wireframe grid painting.
- Splash simplified to a quiet black canvas with the constellation mark, wordmark and thin progress line.

### Performance
- Theme is installed once; removed per-frame `apply_theme` and continuous repaint loops. Idle or unfocused windows now request zero repaints.
- Border beam animates at a capped 24 fps only while the pointer is over the viewport and the window is focused. Rendering from the worker wakes the UI only when a result is ready; slider debounce and toast fade-outs schedule precise repaints.
- Glows and the border beam are drawn as vertex-colored triangle meshes instead of stacked translucent circles or hundreds of line segments.
- Preview glyphs are shaped once per preview/grid/size change and cached as galleys plus dot positions; split-view source is uploaded as one texture instead of per-block rect painting.
- Replaced the arbitrary line-grid stage with flat surfaces and single-mesh effects.
- Local Apple Silicon debug measurement: GPU device utilization fell from 83–89% (v0.3.0) to ~16% during hover animation and 0–1% idle; idle process CPU ~0%.
- App version bumped to `0.4.0`.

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
