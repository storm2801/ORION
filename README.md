<p align="center">
  <img src="assets/brand/orion.webp" width="560" alt="ORION — dot-matrix logo">
</p>

<p align="center">
  <strong>Offline generative-art studio.</strong> Turn images into ASCII, halftone,
  dither, dot-matrix, Braille, line-art and dot-grid warps with a real-time
  preview, then export to SVG, HTML, GIF, ANSI, MP4 or WebM and save your own presets.
  The studio UI follows the quiet, near-black libraries.dev aesthetic.
</p>

<p align="center">
  <a href="https://github.com/storm2801/ORION/actions/workflows/ci.yml"><img src="https://github.com/storm2801/ORION/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/storm2801/ORION/releases/latest"><img src="https://img.shields.io/github/v/release/storm2801/ORION?color=9AD4FF" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-9AD4FF.svg" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/rust-2021-orange.svg?logo=rust" alt="Rust 2021">
  <img src="https://img.shields.io/badge/platform-macOS%20first-black.svg" alt="macOS first">
</p>

<p align="center">
  <img src="assets/demo/orion-demo.gif" width="640" alt="ORION animated dot-grid warp">
</p>

---

## Download and try it (macOS)

### Option A — ready-to-run app

1. Download **[ORION-macos-arm64.zip](https://github.com/storm2801/ORION/releases/latest)** from Releases.
2. Unzip `ORION.app` and move it to Applications.
3. Open it with a double click. The app is ad-hoc signed (not notarized): if macOS
   blocks it, right-click → **Open**, or run:

   ```bash
   xattr -dr com.apple.quarantine /Applications/ORION.app
   open /Applications/ORION.app
   ```

You will see an animated **ORION** wordmark splash (~2 s) and then the studio.

### Option B — from source

You need stable Rust (2021). To export MP4/WebM, `ffmpeg` must be on `PATH`.

```bash
git clone https://github.com/storm2801/ORION.git
cd ORION
cargo build --release
./target/release/orion
```

### How to use the tool

| Step | Action |
|------|--------|
| 1. Import | Click **Import** (`Cmd+O`) or drop an image (PNG/JPG/WebP/BMP/GIF) onto the viewport. A procedural source is also available. |
| 2. Pick a style | Sidebar → **Style**: Classic ASCII, Halftone, Dither, Dot-Grid Warp, Braille, Line Art, Dot-Matrix Text. |
| 2b. Aspect fit | **Fit grid to image aspect** is on by default: the grid and preview card adapt to the imported image, and the stage shows a fitted card with a quiet hairline frame. |
| 3. Tune it | Sliders with ~50 ms debounce: warp (noise/waves/displacement/lens/swirl), brightness, contrast, gamma, sharpen, saturation, threshold, cols/rows, colors. |
| 4. Presets | **Presets** button (`Cmd+P`): 5 JSON presets ship in `assets/presets/`. Apply one or save your current config under a new name. |
| 5. Export | **Export** button (`Cmd+E`) or the Export panel: SVG, animated SVG, interactive HTML/JS, GIF, ANSI, MP4, WebM. |

- **Viewport**: scroll = zoom, drag = pan, split view compares source vs. result.
- **Shortcuts**: `Cmd+O` import · `Cmd+E` export · `Cmd+P` presets.
- **Preset storage**: dev runs save to `assets/presets/`; the bundled `.app` saves to
  `~/Library/Application Support/ORION/presets` and loads the built-in presets from
  `ORION.app/Contents/Resources/presets`.

### What to try first

1. Drop a photo onto the viewport and cycle through the styles in the sidebar.
2. Move the **Warp** and **Brightness** sliders while watching the live preview.
3. Load the **Retro Halftone** or **Classic ASCII** preset.
4. Export to **GIF** or **HTML** and open the file: the HTML reacts to the cursor.
5. Save your own preset under a new name in the Presets panel.

---

## Style gallery

The same synthetic planet rendered style by style (static SVGs, open in any browser):

| Style | Preview | File |
|-------|---------|------|
| ASCII | <img src="assets/demo/ascii.svg" width="160"> | `assets/demo/ascii.svg` |
| Halftone | <img src="assets/demo/halftone.svg" width="160"> | `assets/demo/halftone.svg` |
| Dither | <img src="assets/demo/dither.svg" width="160"> | `assets/demo/dither.svg` |
| Dot-grid warp | <img src="assets/demo/dot-grid-warp.svg" width="160"> | `assets/demo/dot-grid-warp.svg` |
| Braille | <img src="assets/demo/braille.svg" width="160"> | `assets/demo/braille.svg` |
| Line-art | <img src="assets/demo/line-art.svg" width="160"> | `assets/demo/line-art.svg` |
| Dot-matrix | <img src="assets/demo/dot-matrix.svg" width="160"> | `assets/demo/dot-matrix.svg` |

<a href="assets/demo/dot-grid-warp-animated.svg"><img src="assets/demo/dot-grid-warp-animated.svg" width="260" alt="Animated dot-grid warp (SMIL)"></a>

Cyclic dot-grid warp animation (SMIL, `repeatCount='indefinite'`).

**Terminal ASCII** (`assets/demo/ascii.txt`):

```
assets/demo/ascii.txt
```

---

## Stack

| Layer | Technology | Role |
|-------|------------|------|
| Language | Rust 2021 | Three-crate workspace, no `unwrap()`/`expect()` in production |
| UI | `egui` / `eframe` 0.29 | libraries.dev-style dark theme, panels, drag & drop, splash, viewport |
| Fonts | Inter + Roboto Mono (embedded) | Display/body and monospace labels, SIL OFL 1.1 |
| Dialogs | `rfd` 0.13 | Native open/save file dialogs |
| Data | `serde` + `serde_json` | Serializable config and JSON presets |
| Imaging | `image` 0.25 | Decode/encode and rasterization |
| Concurrency | `crossbeam-channel` + `AtomicBool` | Background render worker with cancel token |
| Errors | `thiserror` (libs) / `anyhow` (app, export) | No panics for recoverable failures |
| Video | `ffmpeg` CLI | MP4/WebM encoding from PNG frame sequences |
| 3D | Custom math (`Vec3`, `Mat4`) | Sphere model projection as a source |
| Quality | `cargo test`, `clippy -D warnings`, `rustfmt`, GitHub Actions | 41 tests, CI on macOS + Linux |

Minimal dependencies, no web runtime, no network, no accounts: **100% offline**.

---

## Architecture

```text
ORION/
├── assets/
│   ├── brand/                  # orion.webp (dot-matrix logo)
│   ├── demo/                   # README renders (SVG/GIF/TXT)
│   ├── fonts/                  # Inter + Roboto Mono TTFs and OFL licenses
│   ├── icons/                  # ORION_BG.webp, orion-icon.png, AppIcon.icns
│   └── presets/                # 5 ready-to-load JSON presets
├── crates/
│   ├── orion-core/             # pure engine (no UI)
│   │   ├── config.rs           #   Config + sub-types, serde, defaults
│   │   ├── styles.rs           #   7 styles, 64x64 synthetic unit tests
│   │   ├── pipeline.rs         #   CancelToken, render()
│   │   ├── warp.rs             #   hash2, warp_offset, noise/waves/lens/swirl
│   │   ├── image.rs            #   image loading and adjustments
│   │   ├── dither.rs           #   dithering (Bayer, etc.)
│   │   ├── three.rs            #   Vec3, Mat4, Model3d, render_scene()
│   │   └── error.rs
│   ├── orion-app/              # eframe/egui studio
│   │   ├── main.rs             #   entry point, window icon, minimum size
│   │   ├── lib.rs              #   splash, presets, export, worker, viewport, shortcuts
│   │   ├── fx.rs               #   vertex-colored mesh glow, dashed outlines
│   │   └── theme.rs            #   libraries.dev tokens (#121212 / #181818 / #131313 / #0071fc)
│   └── orion-export/           # exporters
│       ├── lib.rs              #   SVG static/animated, HTML/JS, GIF89a+LZW, ANSI,
│       │                       #   ffmpeg MP4/WebM, frame_to_rgb rasterizer
│       └── examples/gen_assets.rs
├── scripts/
│   ├── make-icon.sh            # webp -> rounded 1024 PNG + AppIcon.icns
│   ├── make-icon.swift         # macOS corner mask
│   └── bundle-macos.sh         # ORION.app + distribution zip
├── .github/workflows/ci.yml    # fmt + clippy + tests + release build
├── CHANGELOG.md
└── LICENSE (MIT)
```

- **`orion-core`** — pure rendering: luma → `Frame` (glyphs + dots in cell units),
  7 styles, deterministic procedural warp (seeded), custom 3D math, and a pipeline
  with a `CancelToken` (`AtomicBool`) to cancel in-flight renders. `Config`
  serializes to JSON without `source`/`filter` (defaulted on load).
- **`orion-app`** — static constellation-mark splash (~1.1 s), top bar (Import /
  Presets / blue Export CTA), 9-section accordion sidebar, viewport card with
  zoom/pan/split, drag & drop, toasts, bottom status bar and version. The card uses
  a `#181818` shell (radius 24), a `#131313` inset stage (radius 14) and quiet
  hairline rings. Rendering runs on a worker thread (`crossbeam-channel`); sliders
  debounce ~50 ms. Glyphs are shaped once per preview/resize and cached.

### Rendering budget

The UI is built to stay quiet when you are not using it:

- The theme is installed once at startup; there is no per-frame theme apply.
- The render worker wakes the UI only when a fresh frame is ready.
- An idle or unfocused window requests zero repaints. There are no ambient
  animations: the splash is static for ~1.1 s and schedules one wake-up to close.
- Toasts are static and schedule one wake-up for removal; no fade animation loop.
- The only continuous work is user input, the 50 ms render debounce, and the
  worker waking the UI when a fresh preview is ready.
- The preview caches laid-out galleys and dot positions; split view samples one
  uploaded source texture. The empty drop zone uses one vertex-colored mesh glow.
- Local Apple Silicon measurement: GPU device utilization fell from 83–89% in
  v0.3.0 to 0–1% idle, with the process at 0.0% CPU once the window is idle.
- **`orion-export`** — static and animated SVG (SMIL), interactive HTML/JS
  (cursor-reactive), truecolor ANSI, GIF89a with LZW (64-color palette, infinite
  loop, scalable), `ffmpeg` wrapper for MP4/WebM, and a `frame_to_rgb` rasterizer.

---

## Quality and tests

Required gates before every release:

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace          # 41 tests (29 core + 12 export)
cargo clippy --workspace --all-targets -- -D warnings
```

CI runs these gates on macOS and Linux for every push/PR (`.github/workflows/ci.yml`).

---

## Development

### Regenerate demo assets

```bash
cargo run -p orion-export --example gen_assets
```

Writes into `assets/demo/`: seven static SVGs, one animated (SMIL), one dot-grid
warp GIF, a terminal ASCII sample and a procedural circle.

### Regenerate the app icon

```bash
./scripts/make-icon.sh          # assets/icons/orion-icon.png + AppIcon.icns
```

### Release build and `.app`

```bash
cargo build --release           # opt-level 3, LTO fat, 1 codegen-unit,
                                # panic=abort, strip -> ~8 MB arm64 binary
./scripts/bundle-macos.sh       # dist/ORION.app + dist/ORION-macos-arm64.zip
```

---

## Roadmap

- [x] `orion-core` engine: 7 styles + warp + 3D + cancel token
- [x] `orion-app` studio UI: dark theme, viewport, worker + debounce
- [x] `orion-export` exporters: SVG, HTML/JS, GIF, ANSI, MP4/WebM
- [x] Real export with native dialog + JSON presets (load/apply/save)
- [x] Dot-matrix splash + brand logo + app icon + `.icns`
- [x] Downloadable macOS `.app` + CI + MIT LICENSE
- [x] v0.4.0: libraries.dev-style studio and on-demand GPU/repaint optimizations
- [ ] Video and webcam sources
- [ ] Signing/notarization for warning-free distribution
- [ ] Windows/Linux builds

---

## License

MIT — see [`LICENSE`](LICENSE). Bundled fonts are under the SIL Open Font
License 1.1 (`assets/fonts/*-OFL.txt`).

Built with Rust, egui and dark editorial energy. Interface inspired by
[libraries.dev](https://libraries.dev/).
