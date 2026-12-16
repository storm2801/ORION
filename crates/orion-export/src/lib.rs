//! ORION exporters — SVG (static/animated), HTML/JS interactive, GIF,
//! ANSI terminal, and ffmpeg MP4/WebM wrapper.
//!
//! Frames come from `orion_core::Frame`. Export is offline and dependency-light.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use image::RgbImage;
use orion_core::{config::Config, Frame};

/// Render a `Frame` into an RGB8 image (cell_px pixels per logical cell).
/// Glyphs become filled blocks; dots become filled circles.
pub fn frame_to_rgb(frame: &Frame, fg: [u8; 3], bg: [u8; 3], cell_px: u32) -> RgbImage {
    let w = frame.cols * cell_px;
    let h = frame.rows * cell_px;
    let mut img = RgbImage::from_pixel(w, h, image::Rgb(bg));

    let put_block = |img: &mut RgbImage, cx: f32, cy: f32, color: [u8; 3]| {
        let s = (cell_px as f32 * 0.75).round() as i32;
        let x0 = (cx as i32).saturating_sub(s / 2).max(0) as u32;
        let y0 = (cy as i32).saturating_sub(s / 2).max(0) as u32;
        for dy in 0..s as u32 {
            let yy = y0 + dy;
            if yy >= h { continue; }
            for dx in 0..s as u32 {
                let xx = x0 + dx;
                if xx >= w { continue; }
                img.put_pixel(xx, yy, image::Rgb(color));
            }
        }
    };

    let put_circle = |img: &mut RgbImage, cx: f32, cy: f32, r: f32, color: [u8; 3]| {
        let r_cell = (r * cell_px as f32 * 0.5).round();
        let r2 = r_cell * r_cell;
        let r_px = r_cell as i32;
        let x0 = (cx as i32).saturating_sub(r_px).max(0) as u32;
        let x1 = ((cx as i32) + r_px).min(w as i32) as u32;
        let y0 = (cy as i32).saturating_sub(r_px).max(0) as u32;
        let y1 = ((cy as i32) + r_px).min(h as i32) as u32;
        let ccx = cx;
        let ccy = cy;
        for yy in y0..=y1 {
            if yy >= h { continue; }
            for xx in x0..=x1 {
                if xx >= w { continue; }
                let dx = xx as f32 - ccx;
                let dy = yy as f32 - ccy;
                if dx * dx + dy * dy <= r2 {
                    img.put_pixel(xx, yy, image::Rgb(color));
                }
            }
        }
    };

    let fg_at = |level: f32| {
        let l = level.clamp(0.0, 1.0);
        [
            (fg[0] as f32 * l) as u8,
            (fg[1] as f32 * l) as u8,
            (fg[2] as f32 * l) as u8,
        ]
    };

    for g in &frame.glyphs {
        put_block(&mut img, g.x, g.y, fg_at(g.level));
    }
    for d in &frame.dots {
        put_circle(&mut img, d.x, d.y, d.r, fg_at(d.level));
    }
    img
}

/// Build a 64-entry ramp palette: index 0 = bg, 1..=63 = fg at level i/63.
fn ramp_palette(fg: [u8; 3], bg: [u8; 3]) -> [[u8; 3]; 64] {
    let mut p = [[0u8; 3]; 64];
    p[0] = bg;
    for (i, cell) in p.iter_mut().enumerate().skip(1) {
        let l = (i as f32 + 1.0) / 63.0;
        *cell = [
            (fg[0] as f32 * l) as u8,
            (fg[1] as f32 * l) as u8,
            (fg[2] as f32 * l) as u8,
        ];
    }
    p
}

fn fg_at(level: f32, fg: [u8; 3]) -> [u8; 3] {
    let l = level.clamp(0.0, 1.0);
    [
        (fg[0] as f32 * l) as u8,
        (fg[1] as f32 * l) as u8,
        (fg[2] as f32 * l) as u8,
    ]
}

/// SVG (static)
/// Static SVG for a single frame.
pub fn export_svg_static(frame: &Frame, cfg: &Config) -> Result<Vec<u8>> {
    let fg = cfg.fg_color;
    let bg = cfg.bg_color;
    let w = frame.cols as f32;
    let h = frame.rows as f32;
    let mut out = String::new();
    out.push_str(&format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {} {}' width='{}' height='{}'>\n",
        w, h, w, h
    ));
    out.push_str(&format!(
        "<rect width='{}' height='{}' fill='rgb({}, {}, {})'/>\n",
        w, h, bg[0], bg[1], bg[2]
    ));
    for g in &frame.glyphs {
        let c = fg_at(g.level, fg);
        out.push_str(&format!(
            "<text x='{}' y='{}' font-family='monospace' font-size='1' fill='rgb({}, {}, {})' text-anchor='middle' dominant-baseline='central'>{}</text>\n",
            g.x, g.y, c[0], c[1], c[2], g.ch
        ));
    }
    for d in &frame.dots {
        let c = fg_at(d.level, fg);
        let r = d.r * 0.5;
        out.push_str(&format!(
            "<circle cx='{}' cy='{}' r='{}' fill='rgb({}, {}, {})'/>\n",
            d.x, d.y, r, c[0], c[1], c[2]
        ));
    }
    out.push_str("</svg>\n");
    Ok(out.into_bytes())
}

/// Animated SVG (SMIL): each frame is a group whose opacity is animated so
/// frames cycle in a loop over the configured duration.
pub fn export_svg_animated(frames: &[Frame], cfg: &Config) -> Result<Vec<u8>> {
    let n = frames.len().max(1);
    let dur = cfg.animation.duration_secs.max(0.1);
    let slot = dur / n as f32;
    let mut out = String::new();
    let fg = cfg.fg_color;
    let bg = cfg.bg_color;
    let w = frames[0].cols as f32;
    let h = frames[0].rows as f32;
    out.push_str(&format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {} {}' width='{}' height='{}'>\n",
        w, h, w, h
    ));
    out.push_str(&format!(
        "<rect width='{}' height='{}' fill='rgb({}, {}, {})'/>\n",
        w, h, bg[0], bg[1], bg[2]
    ));
    for (i, frame) in frames.iter().enumerate() {
        let begin = i as f32 * slot;
        let a = begin / dur;
        let b = ((i + 1) as f32 * slot) / dur;
        out.push_str(&format!(
            "<g opacity='0'>\n  <animate attributeName='opacity' dur='{}s' repeatCount='indefinite' begin='0s' values='0;0;1;1;0;0' keyTimes='0;{};{};{};{};1' calcMode='linear'/>\n",
            dur, a, a, b, b
        ));
        for g in &frame.glyphs {
            let c = fg_at(g.level, fg);
            out.push_str(&format!(
                "    <text x='{}' y='{}' font-family='monospace' font-size='1' fill='rgb({}, {}, {})' text-anchor='middle' dominant-baseline='central'>{}</text>\n",
                g.x, g.y, c[0], c[1], c[2], g.ch
            ));
        }
        for d in &frame.dots {
            let c = fg_at(d.level, fg);
            let r = d.r * 0.5;
            out.push_str(&format!(
                "    <circle cx='{}' cy='{}' r='{}' fill='rgb({}, {}, {})'/>\n",
                d.x, d.y, r, c[0], c[1], c[2]
            ));
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    Ok(out.into_bytes())
}

/// HTML / JS interactive
/// Self-contained HTML with an interactive canvas. Dots/glyphs react to the
/// cursor. Frames are embedded as JSON.
pub fn export_html(frames: &[Frame], cfg: &Config) -> Result<Vec<u8>> {
    let cell = 10.0;
    let w = frames[0].cols as f32 * cell;
    let h = frames[0].rows as f32 * cell;
    let fps = cfg.animation.fps.max(1.0);
    let fg = cfg.fg_color;
    let bg = cfg.bg_color;

    let mut frames_json = String::from("[");
    for (i, frame) in frames.iter().enumerate() {
        if i > 0 { frames_json.push(','); }
        frames_json.push_str("{\"dots\":[");
        for (j, d) in frame.dots.iter().enumerate() {
            if j > 0 { frames_json.push(','); }
            frames_json.push_str(&format!("{{x:{},y:{},r:{},l:{}}}", d.x, d.y, d.r, d.level));
        }
        frames_json.push_str("],\"glyphs\":[");
        for (j, g) in frame.glyphs.iter().enumerate() {
            if j > 0 { frames_json.push(','); }
            frames_json.push_str(&format!("{{x:{},y:{},ch:{:?},l:{}}}", g.x, g.y, g.ch, g.level));
        }
        frames_json.push_str("]}");
    }
    frames_json.push(']');

    let html = format!(
        "<!DOCTYPE html>\
         <html lang='es'><head><meta charset='UTF-8'><title>ORION — export</title>\
         <style>body{{margin:0;background:rgb({}, {}, {});color:rgb({}, {}, {});font-family:sans-serif;display:flex;flex-direction:column;align-items:center;justify-content:center;height:100vh;overflow:hidden;}}canvas{{background:rgb({}, {}, {});display:block;}}#info{{position:absolute;top:10px;left:10px;font-size:12px;opacity:0.7;pointer-events:none;}}</style>\
         </head><body><div id='info'>ORION · frames={} · {:.1} FPS · mover el ratón para interactuar</div><canvas id='c' width='{}' height='{}'></canvas>\
         <script>const frames={};\
         const cell={};\
         const fg=[{},{},{}];\
         const bg=[{},{},{}];\
         const canvas=document.getElementById('c');\
         const ctx=canvas.getContext('2d');\
         let mouse={{x:-9999,y:-9999}};\
         window.addEventListener('mousemove',e=>{{mouse.x=e.clientX;mouse.y=e.clientY;}});\
         function colorAt(l){{\
           l=Math.max(0,Math.min(1,l));\
           return 'rgb('+Math.round(fg[0]*l)+','+Math.round(fg[1]*l)+','+Math.round(fg[2]*l)+')';\
         }}\
         function draw(i){{\
           const f=frames[i];\
           ctx.fillStyle='rgb('+bg[0]+','+bg[1]+','+bg[2]+')';\
           ctx.fillRect(0,0,canvas.width,canvas.height);\
           for(const d of f.dots){{\
             const dx=mouse.x-(canvas.width/2+d.x*cell);\
             const dy=mouse.y-(canvas.height/2+d.y*cell);\
             const dist=Math.sqrt(dx*dx+dy*dy);\
             const repel=Math.max(0,1-dist/120);\
             const r=d.r*cell*0.5*(0.5+0.5*repel);\
             ctx.beginPath();\
             ctx.arc(d.x*cell,d.y*cell,r,0,Math.PI*2);\
             ctx.fillStyle=colorAt(d.level);\
             ctx.fill();\
           }}\
           for(const g of f.glyphs){{\
             const dx=mouse.x-(canvas.width/2+g.x*cell);\
             const dy=mouse.y-(canvas.height/2+g.y*cell);\
             const dist=Math.sqrt(dx*dx+dy*dy);\
             const alpha=Math.max(0.2,1-dist/200);\
             ctx.globalAlpha=alpha;\
             ctx.fillStyle=colorAt(g.level);\
             ctx.fillRect(g.x*cell-cell*0.35,g.y*cell-cell*0.35,cell*0.7,cell*0.7);\
             ctx.globalAlpha=1;\
           }}\
         }}\
         let idx=0,start=Date.now();\
         function tick(){{\
           draw(idx%frames.length);\
           idx++;\
           if(Date.now()-start<frames.length*1000/{:.0}*3)requestAnimationFrame(tick);\
         }}\
         tick();\
         </script></body></html>",
        bg[0], bg[1], bg[2],
        fg[0], fg[1], fg[2],
        bg[0], bg[1], bg[2],
        frames.len(),
        fps,
        w as u32,
        h as u32,
        frames_json,
        cell,
        fg[0], fg[1], fg[2],
        bg[0], bg[1], bg[2],
        fps as u32
    );
    Ok(html.into_bytes())
}

/// ANSI terminal
/// ANSI escape rendering of a single frame (truecolor).
pub fn export_ansi(frame: &Frame, cfg: &Config) -> Result<Vec<u8>> {
    let bg = cfg.bg_color;
    let mut out = String::new();
    out.push_str("\x1b[2J\x1b[?25l");
    out.push_str(&format!("\x1b[48;2;{};{};{}m", bg[0], bg[1], bg[2]));
    let rows = frame.rows as usize;
    let cols = frame.cols as usize;
    let mut grid: Vec<Vec<(char, [u8; 3])>> = vec![vec![(' ', bg); cols]; rows];
    for g in &frame.glyphs {
        let y = g.y.round() as usize;
        let x = g.x.round() as usize;
        if y < rows && x < cols {
            grid[y][x] = (g.ch, fg_at(g.level, cfg.fg_color));
        }
    }
    for d in &frame.dots {
        let y = d.y.round() as usize;
        let x = d.x.round() as usize;
        if y < rows && x < cols {
            grid[y][x] = ('●', fg_at(d.level, cfg.fg_color));
        }
    }
    for row in &grid {
        for (ch, c) in row {
            if *ch == ' ' {
                out.push(' ');
            } else {
                out.push_str(&format!("\x1b[38;2;{};{};{}m{}", c[0], c[1], c[2], *ch));
            }
        }
        out.push('\n');
    }
    out.push_str("\x1b[0m\x1b[?25h");
    Ok(out.into_bytes())
}

/// GIF (GIF89a + LZW)
/// Encode a sequence of frames into a GIF89a with LZW compression.
pub fn export_gif(frames: &[Frame], cfg: &Config) -> Result<Vec<u8>> {
    if frames.is_empty() {
        anyhow::bail!("no frames to encode as GIF");
    }
    let cell = 6u32;
    let rasters: Vec<RgbImage> = frames
        .iter()
        .map(|f| frame_to_rgb(f, cfg.fg_color, cfg.bg_color, cell))
        .collect();
    let width = rasters[0].width();
    let height = rasters[0].height();
    let palette = ramp_palette(cfg.fg_color, cfg.bg_color);

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"GIF89a");
    // Logical Screen Descriptor (width/height are u16)
    out.extend_from_slice(&(width as u16).to_le_bytes());
    out.extend_from_slice(&(height as u16).to_le_bytes());
    // packed: gct flag=1, color resolution=7, sort=0, gct size=63 (64 entries)
    out.push(0b1000_1111);
    out.push(0); // background color index
    out.push(0); // pixel aspect ratio
    // Global Color Table
    for &c in &palette {
        out.extend_from_slice(&c);
    }

    for raster in rasters.iter() {
        let indices: Vec<u8> = raster
            .enumerate_pixels()
            .map(|(_, _, p)| nearest_index([p[0], p[1], p[2]], &palette))
            .collect();
        // Image Descriptor
        out.push(0x2C);
        out.extend_from_slice(&0u16.to_le_bytes()); // left
        out.extend_from_slice(&0u16.to_le_bytes()); // top
        out.extend_from_slice(&(width as u16).to_le_bytes());
        out.extend_from_slice(&(height as u16).to_le_bytes());
        out.push(0); // packed: no LCT, not interlaced
        out.push(6u8); // LZW min code size (64-entry palette)
        lzw_encode(&indices, 6, &mut out);
        out.push(0); // block terminator
    }
    out.push(0x3B); // trailer
    Ok(out)
}

fn nearest_index(color: [u8; 3], palette: &[[u8; 3]; 64]) -> u8 {
    palette
        .iter()
        .enumerate()
        .min_by_key(|(_, &c)| {
            (color[0] as i32 - c[0] as i32).unsigned_abs()
                + (color[1] as i32 - c[1] as i32).unsigned_abs()
                + (color[2] as i32 - c[2] as i32).unsigned_abs()
        })
        .map(|(i, _)| i as u8)
        .unwrap_or(0)
}

fn lzw_encode(data: &[u8], min_code_size: u8, out: &mut Vec<u8>) {
    let clear: u32 = 1 << min_code_size;
    let end: u32 = clear + 1;
    let mut next_code: u32 = end + 1;
    let mut code_size: usize = min_code_size as usize + 1;
    let mut max_code: u32 = 1 << code_size;

    let mut dict: HashMap<(u32, u8), u32> = HashMap::new();
    for i in 0..=255u8 {
        dict.insert((0, i), i as u32);
    }

    let mut bit_acc: u32 = 0;
    let mut bit_count: u32 = 0;
    macro_rules! emit {
        ($code:expr) => {{
            let c = $code as u32;
            let n = code_size as u32;
            bit_acc |= c << bit_count;
            bit_count += n;
            while bit_count >= 8 {
                out.push((bit_acc & 0xFF) as u8);
                bit_acc >>= 8;
                bit_count -= 8;
            }
        }};
    }

    emit!(clear);
    let mut w: u32 = 0;
    let mut have_w = false;
    for &b in data {
        let wc_key = if have_w { Some((w, b)) } else { None };
        if let Some(key) = wc_key {
            if dict.contains_key(&key) {
                w = key.0;
                continue;
            }
        }
        if have_w {
            emit!(w);
        } else {
            emit!(b as u32);
        }
        if let Some(key) = wc_key {
            if next_code < 4096 {
                dict.insert(key, next_code);
                next_code += 1;
                if next_code == max_code && code_size < 12 {
                    code_size += 1;
                    max_code = 1 << code_size;
                }
            }
        }
        have_w = true;
        w = b as u32;
    }
    if have_w {
        emit!(w);
    } else if !data.is_empty() {
        emit!(data[0] as u32);
    }
    emit!(end);
    if bit_count > 0 {
        out.push((bit_acc & 0xFF) as u8);
    }
}

/// ffmpeg MP4 / WebM wrapper
/// Encode PNG frames (already written to `frame_dir` as `frame_%04d.png`) into
/// MP4 via ffmpeg. Returns the output path.
pub fn ffmpeg_mp4(frame_dir: &Path, output: &Path, fps: f32) -> Result<PathBuf> {
    let input_pattern = frame_dir.join("frame_%04d.png");
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-framerate",
            &fps.to_string(),
            "-i",
            input_pattern.to_str().context("invalid input pattern")?,
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            output.to_str().context("invalid output path")?,
        ])
        .status()
        .context("ffmpeg not found or failed to launch (install ffmpeg)")?;
    anyhow::ensure!(status.success(), "ffmpeg MP4 encode failed");
    Ok(output.to_path_buf())
}

/// Encode PNG frames into WebM via ffmpeg (libvpx-vp9).
pub fn ffmpeg_webm(frame_dir: &Path, output: &Path, fps: f32) -> Result<PathBuf> {
    let input_pattern = frame_dir.join("frame_%04d.png");
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-framerate",
            &fps.to_string(),
            "-i",
            input_pattern.to_str().context("invalid input pattern")?,
            "-c:v",
            "libvpx-vp9",
            "-b:v",
            "1M",
            output.to_str().context("invalid output path")?,
        ])
        .status()
        .context("ffmpeg not found or failed to launch (install ffmpeg)")?;
    anyhow::ensure!(status.success(), "ffmpeg WebM encode failed");
    Ok(output.to_path_buf())
}

/// Write every frame as a PNG into `dir` (named frame_%04d.png), returning the
/// written paths. Callers can then use `ffmpeg_mp4` / `ffmpeg_webm`.
pub fn write_frame_pngs(frames: &[Frame], cfg: &Config, dir: &Path) -> Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir).with_context(|| format!("create dir {:?}", dir))?;
    let cell = 6u32;
    let mut paths = Vec::new();
    for (i, f) in frames.iter().enumerate() {
        let img = frame_to_rgb(f, cfg.fg_color, cfg.bg_color, cell);
        let path = dir.join(format!("frame_{:04}.png", i));
        let dyn_img = image::DynamicImage::ImageRgb8(img);
        dyn_img.save(&path).with_context(|| format!("write {:?}", path))?;
        paths.push(path);
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        Frame {
            cols: 8, rows: 8, cell_w: 1.0, cell_h: 1.0,
            glyphs: vec![orion_core::Glyph { ch: '#', x: 1.0, y: 1.0, level: 1.0 }],
            dots: vec![orion_core::Dot { x: 4.0, y: 4.0, r: 1.0, level: 1.0 }],
        }
    }

    fn cfg() -> Config {
        Config {
            source: orion_core::Source::Procedural(orion_core::config::Procedural {
                kind: orion_core::config::ProceduralKind::Noise,
                width: 64, height: 64, seed: 1,
            }),
            style: Default::default(), cols: 8, rows: 8, invert: false,
            image: Default::default(), warp: Default::default(),
            animation: Default::default(),
            camera: Default::default(),
            post: Default::default(),
            char_set: Default::default(),
            fg_color: [0x9A, 0xD4, 0xFF],
            bg_color: [0x0A, 0x0A, 0x0C],
            filter: image::imageops::FilterType::Triangle,
        }
    }

    #[test]
    fn svg_static_well_formed() {
        let cfg = cfg();
        let f = frame();
        let svg = export_svg_static(&f, &cfg).unwrap();
        let s = String::from_utf8_lossy(&svg);
        assert!(s.contains("<svg"));
        assert!(s.contains("</svg>"));
        assert!(s.contains('#'));
    }

    #[test]
    fn svg_animated_well_formed() {
        let cfg = cfg();
        let frames = [frame(), frame()];
        let svg = export_svg_animated(&frames, &cfg).unwrap();
        let s = String::from_utf8_lossy(&svg);
        assert!(s.contains("repeatCount='indefinite'"));
    }

    #[test]
    fn html_contains_frames() {
        let cfg = cfg();
        let frames = [frame()];
        let html = export_html(&frames, &cfg).unwrap();
        let s = String::from_utf8_lossy(&html);
        assert!(s.contains("<canvas"));
        assert!(s.contains("frames=1"));
    }

    #[test]
    fn ansi_contains_escapes() {
        let cfg = cfg();
        let f = frame();
        let ansi = export_ansi(&f, &cfg).unwrap();
        let s = String::from_utf8_lossy(&ansi);
        assert!(s.contains('\x1b'));
        assert!(s.contains('#'));
    }

    #[test]
    fn gif_header_and_trailer() {
        let cfg = cfg();
        let frames = [frame(), frame()];
        let gif = export_gif(&frames, &cfg).unwrap();
        assert_eq!(&gif[0..6], b"GIF89a");
        assert_eq!(*gif.last().unwrap(), 0x3B);
    }

    #[test]
    fn frame_to_rgb_dimensions() {
        let cfg = cfg();
        let f = frame();
        let img = frame_to_rgb(&f, cfg.fg_color, cfg.bg_color, 4);
        assert_eq!((img.width(), img.height()), (32, 32));
    }

    #[test]
    fn ramp_palette_size() {
        let p = ramp_palette([0x9A, 0xD4, 0xFF], [0x0A, 0x0A, 0x0C]);
        assert_eq!(p.len(), 64);
        assert_eq!(p[0], [0x0A, 0x0A, 0x0C]);
    }
}
