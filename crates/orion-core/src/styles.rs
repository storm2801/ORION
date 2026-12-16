//! Generative art styles: ASCII, halftone, Braille, dot-matrix, line-art,
//! dot-grid warp. Each turns a luma field into a `Frame` of glyphs and/or dots.

use crate::config::{CharSet, Config, Style};
use crate::dither;
use crate::image::{adjust_luma, to_luma};
use crate::warp::{hash2, warp_offset};

/// A rendered frame, consumable by the UI and all exporters.
///
/// Coordinates are **cell units**: one unit equals one glyph cell, so `x`/`y`
/// run over `0..cols` and `0..rows`. `cell_w`/`cell_h` record how many source
/// pixels one cell covers, which consumers use to keep the source aspect.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    pub cols: u32,
    pub rows: u32,
    /// Source pixels per cell (aspect metadata, not a coordinate scale).
    pub cell_w: f32,
    pub cell_h: f32,
    /// Text glyphs (ASCII / line-art / dot-matrix text).
    pub glyphs: Vec<Glyph>,
    /// Dots (halftone / Braille-as-dots / dot-grid / dot-matrix).
    pub dots: Vec<Dot>,
}

/// A single text glyph, centered on its cell.
#[derive(Debug, Clone, Copy)]
pub struct Glyph {
    pub ch: char,
    pub x: f32,
    pub y: f32,
    /// Brightness 0..1 for shading.
    pub level: f32,
}

/// A single dot, centered on its cell.
#[derive(Debug, Clone, Copy)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
    /// Radius in cell units (0.5 fills one cell).
    pub r: f32,
    pub level: f32,
}

/// Charsets ordered dark->light (index 0 = darkest).
const CHAR_STANDARD: &[char] = &['@', '%', '#', '*', '+', '=', '-', ':', '.', ' '];
const CHAR_DENSE: &[char] = &['@', '#', 'S', '%', '?', '*', '+', ';', ':', ',', '.', ' '];

fn charset(chars: CharSet) -> &'static [char] {
    match chars {
        CharSet::Standard => CHAR_STANDARD,
        CharSet::Dense => CHAR_DENSE,
        CharSet::Braille | CharSet::DotMatrix => CHAR_STANDARD,
    }
}

/// Average luma over a rectangular cell of the source image.
fn cell_luma(luma: &[f32], w: u32, h: u32, cx: u32, cy: u32, cols: u32, rows: u32) -> f32 {
    let sx0 = (cx as f32 * w as f32 / cols as f32) as u32;
    let sx1 = ((cx + 1) as f32 * w as f32 / cols as f32) as u32;
    let sy0 = (cy as f32 * h as f32 / rows as f32) as u32;
    let sy1 = ((cy + 1) as f32 * h as f32 / rows as f32) as u32;
    let sx1 = sx1.max(sx0 + 1).min(w);
    let sy1 = sy1.max(sy0 + 1).min(h);
    let mut acc = 0.0f32;
    let mut n = 0u32;
    for y in sy0..sy1 {
        for x in sx0..sx1 {
            acc += luma[(y * w + x) as usize];
            n += 1;
        }
    }
    if n == 0 {
        0.0
    } else {
        acc / n as f32
    }
}

/// Sobel edge magnitude at (x,y).
fn sobel(luma: &[f32], w: u32, h: u32, x: u32, y: u32) -> f32 {
    let gx = [[-1, 0, 1], [-2, 0, 2], [-1, 0, 1]];
    let gy = [[-1, -2, -1], [0, 0, 0], [1, 2, 1]];
    let mut mx = 0.0f32;
    let mut my = 0.0f32;
    for dy in 0..3 {
        for dx in 0..3 {
            let nx = x as i32 + dx as i32 - 1;
            let ny = y as i32 + dy as i32 - 1;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let v = luma[(ny as u32 * w + nx as u32) as usize];
            mx += v * gx[dy][dx] as f32;
            my += v * gy[dy][dx] as f32;
        }
    }
    (mx * mx + my * my).sqrt()
}

/// Build a `Frame` from a source image + config.
pub fn render_frame(cfg: &Config, t: f32) -> Frame {
    let (img_w, img_h, luma) = source_luma(cfg);
    let luma = adjust_luma(&luma, img_w, img_h, &cfg.image);

    // optional dither pass for styles that want binary input
    let binary = dither::dither(&luma, img_w, img_h, dither::Dither::None, cfg.warp.seed).ok();

    match cfg.style {
        Style::Ascii => ascii_frame(cfg, &luma, img_w, img_h, t),
        Style::Halftone => halftone_frame(cfg, &luma, img_w, img_h, t),
        Style::Dither => {
            let bin = binary.unwrap_or_else(|| luma.clone());
            dither_frame(cfg, &bin, img_w, img_h, t)
        }
        Style::DotGridWarp => dot_grid_warp_frame(cfg, &luma, img_w, img_h, t),
        Style::Braille => braille_frame(cfg, &luma, img_w, img_h, t),
        Style::LineArt => line_art_frame(cfg, &luma, img_w, img_h, t),
        Style::DotMatrixText => dot_matrix_frame(cfg, &luma, img_w, img_h, t),
    }
}

fn source_luma(cfg: &Config) -> (u32, u32, Vec<f32>) {
    match &cfg.source {
        crate::config::Source::Image(img) => {
            let (w, h) = img.dimensions();
            let luma = to_luma(img);
            (w, h, luma)
        }
        crate::config::Source::Procedural(p) => {
            let w = p.width.max(1);
            let h = p.height.max(1);
            let mut luma = Vec::with_capacity((w * h) as usize);
            for y in 0..h {
                for x in 0..w {
                    let v = match p.kind {
                        crate::config::ProceduralKind::Noise => hash2(x, y, p.seed),
                        crate::config::ProceduralKind::Grid => {
                            if (x % 16) < 2 || (y % 16) < 2 {
                                0.2
                            } else {
                                0.9
                            }
                        }
                        crate::config::ProceduralKind::Circles => {
                            let cx = w as f32 * 0.5;
                            let cy = h as f32 * 0.5;
                            let d = ((x as f32 - cx) * (x as f32 - cx)
                                + (y as f32 - cy) * (y as f32 - cy))
                                .sqrt();
                            (1.0 - (d / (w as f32).max(h as f32))).clamp(0.0, 1.0)
                        }
                    };
                    luma.push(v.clamp(0.0, 1.0));
                }
            }
            (w, h, luma)
        }
        crate::config::Source::Path(_) => {
            // Path sources are resolved by the app; fall back to procedural.
            let w = 64u32;
            let h = 64u32;
            let luma: Vec<f32> = (0..(w * h)).map(|_| 0.5).collect();
            (w, h, luma)
        }
    }
}

/// Map luma 0..1 -> charset index. Darker -> denser char -> lower index.
fn luma_to_char(level: f32, chars: &[char]) -> char {
    let idx = ((1.0 - level.clamp(0.0, 1.0)) * (chars.len() as f32 - 1.0)).round() as usize;
    chars[idx.min(chars.len() - 1)]
}

fn ascii_frame(cfg: &Config, luma: &[f32], w: u32, h: u32, _t: f32) -> Frame {
    let cols = cfg.cols.max(1);
    let rows = cfg.rows.max(1);
    let chars = charset(cfg.char_set);
    let cell_w = w as f32 / cols as f32;
    let cell_h = h as f32 / rows as f32;
    let mut glyphs = Vec::with_capacity((cols * rows) as usize);
    for cy in 0..rows {
        for cx in 0..cols {
            let level = cell_luma(luma, w, h, cx, cy, cols, rows);
            let ch = luma_to_char(level, chars);
            glyphs.push(Glyph {
                ch,
                x: cx as f32 + 0.5,
                y: cy as f32 + 0.5,
                level,
            });
        }
    }
    Frame {
        cols,
        rows,
        cell_w,
        cell_h,
        glyphs,
        dots: Vec::new(),
    }
}

/// Maximum dot radius in cell units (radius 0.5 fills one cell edge to edge).
const MAX_DOT_R: f32 = 0.5;
/// Dots smaller than this are skipped; they would not survive rasterization.
const MIN_DOT_R: f32 = 0.06;

fn halftone_frame(cfg: &Config, luma: &[f32], w: u32, h: u32, _t: f32) -> Frame {
    let cols = cfg.cols.max(1);
    let rows = cfg.rows.max(1);
    let cell_w = w as f32 / cols as f32;
    let cell_h = h as f32 / rows as f32;
    let mut dots = Vec::with_capacity((cols * rows) as usize);
    for cy in 0..rows {
        for cx in 0..cols {
            let level = cell_luma(luma, w, h, cx, cy, cols, rows);
            // darker => bigger dot (ink on paper)
            let r = (1.0 - level.clamp(0.0, 1.0)) * MAX_DOT_R;
            if r > MIN_DOT_R {
                dots.push(Dot {
                    x: cx as f32 + 0.5,
                    y: cy as f32 + 0.5,
                    r,
                    level,
                });
            }
        }
    }
    Frame {
        cols,
        rows,
        cell_w,
        cell_h,
        glyphs: Vec::new(),
        dots,
    }
}

fn dither_frame(cfg: &Config, bin: &[f32], w: u32, h: u32, _t: f32) -> Frame {
    let cols = cfg.cols.max(1);
    let rows = cfg.rows.max(1);
    let cell_w = w as f32 / cols as f32;
    let cell_h = h as f32 / rows as f32;
    let mut glyphs = Vec::with_capacity((cols * rows) as usize);
    for cy in 0..rows {
        for cx in 0..cols {
            let lvl = cell_luma(bin, w, h, cx, cy, cols, rows);
            let ch = if lvl >= 0.5 { '#' } else { '.' };
            glyphs.push(Glyph {
                ch,
                x: cx as f32 + 0.5,
                y: cy as f32 + 0.5,
                level: lvl,
            });
        }
    }
    Frame {
        cols,
        rows,
        cell_w,
        cell_h,
        glyphs,
        dots: Vec::new(),
    }
}

fn dot_grid_warp_frame(cfg: &Config, luma: &[f32], w: u32, h: u32, t: f32) -> Frame {
    let cols = cfg.cols.max(1);
    let rows = cfg.rows.max(1);
    let src_cell_w = w as f32 / cols as f32;
    let src_cell_h = h as f32 / rows as f32;
    let mut dots = Vec::with_capacity((cols * rows) as usize);
    for cy in 0..rows {
        for cx in 0..cols {
            let (dx, dy) = warp_offset(cx, cy, cols, rows, t, &cfg.warp);
            let gx = ((cx as f32 + dx) * src_cell_w).clamp(0.0, w as f32 - 1.0) as u32;
            let gy = ((cy as f32 + dy) * src_cell_h).clamp(0.0, h as f32 - 1.0) as u32;
            let level = luma[(gy * w + gx) as usize];
            let r = (1.0 - level.clamp(0.0, 1.0)) * MAX_DOT_R;
            if r > MIN_DOT_R {
                dots.push(Dot {
                    x: (cx as f32 + 0.5 + dx).clamp(0.0, cols as f32),
                    y: (cy as f32 + 0.5 + dy).clamp(0.0, rows as f32),
                    r,
                    level,
                });
            }
        }
    }
    Frame {
        cols,
        rows,
        cell_w: src_cell_w,
        cell_h: src_cell_h,
        glyphs: Vec::new(),
        dots,
    }
}

fn braille_frame(_cfg: &Config, luma: &[f32], w: u32, h: u32, _t: f32) -> Frame {
    // Braille cell = 2 source columns x 4 source rows.
    let bw = 2u32;
    let bh = 4u32;
    let cols = (w / bw).max(1);
    let rows = (h / bh).max(1);
    let cell_w = bw as f32;
    let cell_h = bh as f32;
    // braille dot positions (col, row) -> bit
    let dot_pos: [(u32, u32, u8); 8] = [
        (0, 0, 1 << 0), // dot1
        (0, 1, 1 << 1), // dot2
        (0, 2, 1 << 2), // dot3
        (0, 3, 1 << 6), // dot7
        (1, 0, 1 << 3), // dot4
        (1, 1, 1 << 4), // dot5
        (1, 2, 1 << 5), // dot6
        (1, 3, 1 << 7), // dot8
    ];
    let mut glyphs = Vec::with_capacity((cols * rows) as usize);
    for cy in 0..rows {
        for cx in 0..cols {
            let mut bits: u8 = 0;
            for &(dx, dy, bit) in &dot_pos {
                let sx = cx * bw + dx;
                let sy = cy * bh + dy;
                if sx < w && sy < h && luma[(sy * w + sx) as usize] > 0.5 {
                    bits |= bit;
                }
            }
            let ch = char::from_u32(0x2800 + bits as u32).unwrap_or(' ');
            glyphs.push(Glyph {
                ch,
                x: cx as f32 + 0.5,
                y: cy as f32 + 0.5,
                level: if bits == 0 { 0.0 } else { 1.0 },
            });
        }
    }
    Frame {
        cols,
        rows,
        cell_w,
        cell_h,
        glyphs,
        dots: Vec::new(),
    }
}

fn line_art_frame(cfg: &Config, luma: &[f32], w: u32, h: u32, _t: f32) -> Frame {
    let cols = cfg.cols.max(1);
    let rows = cfg.rows.max(1);
    let cell_w = w as f32 / cols as f32;
    let cell_h = h as f32 / rows as f32;
    let mut glyphs = Vec::with_capacity((cols * rows) as usize);
    let threshold = 0.15f32;
    for cy in 0..rows {
        for cx in 0..cols {
            let sx = ((cx as f32 + 0.5) * cell_w).clamp(0.0, w as f32 - 1.0) as u32;
            let sy = ((cy as f32 + 0.5) * cell_h).clamp(0.0, h as f32 - 1.0) as u32;
            let mag = sobel(luma, w, h, sx, sy);
            let ch = if mag > threshold { '#' } else { '.' };
            let level = mag.clamp(0.0, 1.0);
            glyphs.push(Glyph {
                ch,
                x: cx as f32 + 0.5,
                y: cy as f32 + 0.5,
                level,
            });
        }
    }
    Frame {
        cols,
        rows,
        cell_w,
        cell_h,
        glyphs,
        dots: Vec::new(),
    }
}

fn dot_matrix_frame(cfg: &Config, luma: &[f32], w: u32, h: u32, _t: f32) -> Frame {
    let cols = cfg.cols.max(1);
    let rows = cfg.rows.max(1);
    let cell_w = w as f32 / cols as f32;
    let cell_h = h as f32 / rows as f32;
    let mut dots = Vec::with_capacity((cols * rows) as usize);
    for cy in 0..rows {
        for cx in 0..cols {
            let level = cell_luma(luma, w, h, cx, cy, cols, rows);
            let r = (1.0 - level.clamp(0.0, 1.0)) * MAX_DOT_R;
            if r > MIN_DOT_R {
                dots.push(Dot {
                    x: cx as f32 + 0.5,
                    y: cy as f32 + 0.5,
                    r,
                    level,
                });
            }
        }
    }
    Frame {
        cols,
        rows,
        cell_w,
        cell_h,
        glyphs: Vec::new(),
        dots,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ImageAdjust, Source, Warp};

    fn default_cfg() -> Config {
        Config {
            source: Source::Procedural(crate::config::Procedural {
                kind: crate::config::ProceduralKind::Noise,
                width: 64,
                height: 64,
                seed: 1,
            }),
            style: Style::Ascii,
            cols: 8,
            rows: 8,
            invert: false,
            image: ImageAdjust::default(),
            warp: Warp::default(),
            animation: crate::config::Animation::default(),
            camera: crate::config::Camera3d::default(),
            post: crate::config::PostFx::default(),
            char_set: CharSet::Standard,
            fg_color: [0x9A, 0xD4, 0xFF],
            bg_color: [0x0A, 0x0A, 0x0C],
            filter: image::imageops::FilterType::Triangle,
        }
    }

    #[test]
    fn ascii_dims_and_range() {
        let cfg = default_cfg();
        let frame = render_frame(&cfg, 0.0);
        assert_eq!(frame.cols, 8);
        assert_eq!(frame.rows, 8);
        assert!(!frame.glyphs.is_empty());
        for g in &frame.glyphs {
            assert!(g.x >= 0.0 && g.x < frame.cols as f32);
            assert!(g.y >= 0.0 && g.y < frame.rows as f32);
        }
    }

    #[test]
    fn halftone_dots_ranged() {
        let mut cfg = default_cfg();
        cfg.style = Style::Halftone;
        let frame = render_frame(&cfg, 0.0);
        for d in &frame.dots {
            assert!(d.r > 0.0 && d.r <= MAX_DOT_R);
            assert!(d.x >= 0.0 && d.x <= frame.cols as f32);
            assert!(d.y >= 0.0 && d.y <= frame.rows as f32);
        }
    }

    #[test]
    fn braille_valid_chars() {
        let mut cfg = default_cfg();
        cfg.style = Style::Braille;
        let frame = render_frame(&cfg, 0.0);
        for g in &frame.glyphs {
            assert!(g.ch as u32 >= 0x2800 && g.ch as u32 <= 0x28FF);
        }
    }

    #[test]
    fn line_art_no_panic() {
        let mut cfg = default_cfg();
        cfg.style = Style::LineArt;
        let frame = render_frame(&cfg, 0.0);
        assert_eq!(frame.glyphs.len(), 64);
    }

    #[test]
    fn dot_grid_warp_no_panic() {
        let mut cfg = default_cfg();
        cfg.style = Style::DotGridWarp;
        cfg.warp.noise_amount = 1.0;
        cfg.warp.swirl = 1.0;
        cfg.warp.lens = 1.0;
        let frame = render_frame(&cfg, 0.0);
        for d in &frame.dots {
            assert!(d.x >= 0.0 && d.x <= frame.cols as f32);
            assert!(d.y >= 0.0 && d.y <= frame.rows as f32);
        }
    }

    #[test]
    fn dither_style_binary() {
        let mut cfg = default_cfg();
        cfg.style = Style::Dither;
        cfg.image.threshold = Some(0.5);
        let frame = render_frame(&cfg, 0.0);
        for g in &frame.glyphs {
            assert!(g.ch == '#' || g.ch == '.');
        }
    }

    #[test]
    fn dot_matrix_dots_ranged() {
        let mut cfg = default_cfg();
        cfg.style = Style::DotMatrixText;
        let frame = render_frame(&cfg, 0.0);
        for d in &frame.dots {
            assert!(d.x >= 0.0 && d.x <= frame.cols as f32);
            assert!(d.y >= 0.0 && d.y <= frame.rows as f32);
        }
    }

    #[test]
    fn clamp_extreme_warp() {
        let mut cfg = default_cfg();
        cfg.style = Style::DotGridWarp;
        cfg.warp.swirl = 10.0;
        cfg.warp.lens = 10.0;
        let frame = render_frame(&cfg, 0.0);
        for d in &frame.dots {
            assert!(d.x >= 0.0 && d.x <= frame.cols as f32);
            assert!(d.y >= 0.0 && d.y <= frame.rows as f32);
        }
    }
}
