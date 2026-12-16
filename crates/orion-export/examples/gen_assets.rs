//! Regenerates the demo assets used by the README.
//!
//! ```sh
//! cargo run -p orion-export --example gen_assets
//! ```
//!
//! Writes into `assets/demo/`:
//! - one static SVG per style (`ascii.svg`, `halftone.svg`, ...)
//! - `dot-grid-warp-animated.svg` (SMIL frame cycling)
//! - `orion-demo.gif` (animated dot-grid warp, produced by the GIF encoder)
//! - `ascii.txt` (plain terminal ASCII render)
//!
//! The source scene is synthetic: a lit planet over a horizon with a star
//! field. No external image is required, so the assets stay reproducible.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use image::{Rgb, RgbImage};
use orion_core::config::{
    Animation, Camera3d, CharSet, Config, ImageAdjust, PostFx, Procedural, ProceduralKind, Source,
    Style, Warp,
};
use orion_core::{hash2, render_frame};
use orion_export::{
    export_gif_scaled, export_svg_animated, export_svg_static,
};

/// Logical grid of the demo renders.
const COLS: u32 = 48;
const ROWS: u32 = 27;
/// Source pixels per cell.
const CELL_PX: u32 = 6;
/// Frames in the animated demo.
const FRAMES: usize = 24;

fn scene(width: u32, height: u32) -> RgbImage {
    let mut img = RgbImage::new(width, height);
    let horizon = height as f32 * 0.74;
    let cx = width as f32 * 0.38;
    let cy = height as f32 * 0.40;
    let radius = height as f32 * 0.30;
    let light = [0.52f32, -0.60, 0.60];

    for y in 0..height {
        for x in 0..width {
            let fx = x as f32;
            let fy = y as f32;
            let t = fy / height as f32;

            // Night sky with a horizon glow.
            let mut v = 0.04 + 0.10 * t;
            let band = 1.0 - ((fy - horizon).abs() / (height as f32 * 0.06)).min(1.0);
            v += 0.42 * band * band;

            // Sparse star field.
            if hash2(x, y, 99) > 0.9975 {
                v += 0.85;
            }

            // Lit planet.
            let dx = (fx - cx) / radius;
            let dy = (fy - cy) / radius;
            let d2 = dx * dx + dy * dy;
            if d2 <= 1.0 {
                let z = (1.0 - d2).sqrt();
                let ndl = (dx * light[0] + dy * light[1] + z * light[2]).max(0.0);
                let rim = (1.0 - z).powi(3) * 0.30;
                v = 0.05 + 0.95 * ndl.powf(0.85) + rim;
            }

            let c = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            img.put_pixel(x, y, Rgb([c, c, c]));
        }
    }
    img
}

fn base_config(style: Style) -> Config {
    let source = scene(COLS * CELL_PX, ROWS * CELL_PX);
    Config {
        source: Source::Image(source),
        style,
        cols: COLS,
        rows: ROWS,
        invert: false,
        image: ImageAdjust::default(),
        warp: Warp::default(),
        animation: Animation {
            kind: orion_core::config::AnimationKind::Wave,
            duration_secs: 4.0,
            delay_secs: 0.0,
            loop_: true,
            fps: 24.0,
        },
        camera: Camera3d::default(),
        post: PostFx::default(),
        char_set: CharSet::Dense,
        fg_color: [0x9A, 0xD4, 0xFF],
        bg_color: [0x0A, 0x0A, 0x0C],
        filter: image::imageops::FilterType::Triangle,
    }
}

fn demo_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/demo")
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).with_context(|| format!("write {path:?}"))?;
    println!("{:<42} {:>8} bytes", path.display(), bytes.len());
    Ok(())
}

fn main() -> Result<()> {
    let dir = demo_dir();
    fs::create_dir_all(&dir).with_context(|| format!("create {dir:?}"))?;

    // Static gallery: one SVG per style.
    let gallery = [
        ("ascii", Style::Ascii),
        ("halftone", Style::Halftone),
        ("dither", Style::Dither),
        ("dot-grid-warp", Style::DotGridWarp),
        ("braille", Style::Braille),
        ("line-art", Style::LineArt),
        ("dot-matrix", Style::DotMatrixText),
    ];
    for (name, style) in gallery {
        let mut cfg = base_config(style);
        if style == Style::DotGridWarp {
            cfg.warp = Warp {
                noise_amount: 0.06,
                wave_amount: 0.35,
                displacement: 0.0,
                lens: 0.25,
                swirl: 0.55,
                seed: 7,
            };
        }
        let frame = render_frame(&cfg, 0.6);
        let svg = export_svg_static(&frame, &cfg)?;
        write(&dir.join(format!("{name}.svg")), &svg)?;
    }

    // Animated dot-grid warp: flowing dots driven by the warp `t` parameter.
    let mut warp_cfg = base_config(Style::DotGridWarp);
    warp_cfg.warp = Warp {
        noise_amount: 0.06,
        wave_amount: 0.45,
        displacement: 0.0,
        lens: 0.30,
        swirl: 0.60,
        seed: 7,
    };
    let frames: Vec<_> = (0..FRAMES)
        .map(|i| {
            let t = i as f32 / FRAMES as f32 * std::f32::consts::TAU;
            render_frame(&warp_cfg, t)
        })
        .collect();
    write(
        &dir.join("dot-grid-warp-animated.svg"),
        &export_svg_animated(&frames, &warp_cfg)?,
    )?;
    write(
        &dir.join("orion-demo.gif"),
        &export_gif_scaled(&frames, &warp_cfg, 10)?,
    )?;

    // Plain terminal ASCII render, for docs and copy/paste.
    let mut ascii_cfg = base_config(Style::Ascii);
    ascii_cfg.cols = 72;
    ascii_cfg.rows = 30;
    let frame = render_frame(&ascii_cfg, 0.0);
    let mut text = vec![vec![' '; ascii_cfg.cols as usize]; ascii_cfg.rows as usize];
    for g in &frame.glyphs {
        let x = g.x.floor().max(0.0) as usize;
        let y = g.y.floor().max(0.0) as usize;
        if let Some(row) = text.get_mut(y) {
            if let Some(cell) = row.get_mut(x) {
                *cell = g.ch;
            }
        }
    }
    let body: String = text
        .iter()
        .map(|row| format!("{}\n", row.iter().collect::<String>().trim_end()))
        .collect();
    write(&dir.join("ascii.txt"), body.as_bytes())?;

    // Procedural fallback render, so the tool stays useful without an image.
    let mut proc_cfg = base_config(Style::Halftone);
    proc_cfg.source = Source::Procedural(Procedural {
        kind: ProceduralKind::Circles,
        width: COLS * CELL_PX,
        height: ROWS * CELL_PX,
        seed: 3,
    });
    let frame = render_frame(&proc_cfg, 0.0);
    write(
        &dir.join("procedural-circles.svg"),
        &export_svg_static(&frame, &proc_cfg)?,
    )?;

    Ok(())
}
