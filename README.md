# ORION

Generative-art desktop tool: images, video and 3D models → ASCII, halftone,
dot-matrix, Braille, line-art and procedural dot-grid warps. Real-time preview,
dark editorial UI (egui/eframe), offline, cross-platform (macOS first, then
Linux/Windows).

## Structure

- `crates/orion-core` — pure render engine (no UI): config, styles, dithering,
  warp, 3D pipeline.
- `crates/orion-app` — eframe/egui desktop application.
- `crates/orion-export` — SVG (static/animated), HTML/JS, GIF, ANSI, ffmpeg
  MP4/WebM wrapper.
- `assets/` — presets and resources.

## Build

```sh
cargo build --release
```

## Requirements

- `cargo check --workspace`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings` (must pass clean)
