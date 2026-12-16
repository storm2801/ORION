//! Image loading, grayscale conversion and per-pixel adjustments.

use crate::config::ImageAdjust;
use crate::error::Result;

/// Load an image from a path into RGB8.
pub fn load_image(path: &std::path::Path) -> Result<image::RgbImage> {
    let img = image::ImageReader::open(path)?.decode()?.into_rgb8();
    Ok(img)
}

/// Convert RGB8 to luminance (f32 in [0,1]) using Rec. 601 luma.
pub fn to_luma(img: &image::RgbImage) -> Vec<f32> {
    let (w, h) = img.dimensions();
    let mut luma = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel(x, y);
            let v = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
            luma.push(v.clamp(0.0, 1.0));
        }
    }
    luma
}

/// Apply brightness/contrast/gamma/threshold/sharpen/saturate/invert to luma.
/// `sharpen` uses a simple unsharp-mask via a 3x3 box blur difference.
pub fn adjust_luma(luma: &[f32], w: u32, h: u32, adj: &ImageAdjust) -> Vec<f32> {
    let mut out = Vec::with_capacity(luma.len());
    // brightness + contrast
    for &v in luma {
        let mut x = (v * adj.brightness).clamp(0.0, 1.0);
        x = 0.5 + (x - 0.5) * adj.contrast;
        x = x.clamp(0.0, 1.0);
        // gamma
        x = x.powf(1.0 / adj.gamma.max(0.01));
        out.push(x);
    }

    let mut out2 = out.clone();
    if adj.sharpen > 0.0 {
        let blur = box_blur(&out, w, h);
        for i in 0..out.len() {
            let s = out[i] + adj.sharpen * (out[i] - blur[i]);
            out2[i] = s.clamp(0.0, 1.0);
        }
    } else {
        out2 = out;
    }

    if let Some(t) = adj.threshold {
        for v in &mut out2 {
            *v = if *v >= t { 1.0 } else { 0.0 };
        }
    }

    if adj.invert {
        for v in &mut out2 {
            *v = 1.0 - *v;
        }
    }

    out2
}

fn box_blur(luma: &[f32], w: u32, h: u32) -> Vec<f32> {
    let mut out = vec![0.0; luma.len()];
    let kw: i32 = 1;
    let kh: i32 = 1;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut acc = 0.0;
            let mut n: f32 = 0.0;
            for dy in -kh..=kh {
                for dx in -kw..=kw {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0 && nx < w as i32 && ny >= 0 && ny < h as i32 {
                        acc += luma[(ny as u32 * w + nx as u32) as usize];
                        n += 1.0;
                    }
                }
            }
            out[(y as u32 * w + x as u32) as usize] = acc / n.max(1.0f32);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_range_and_len() {
        let w = 64u32;
        let h = 64u32;
        let img = image::RgbImage::from_pixel(w, h, image::Rgb([255, 128, 0]));
        let luma = to_luma(&img);
        assert_eq!(luma.len(), (w * h) as usize);
        for &v in &luma {
            assert!((0.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn adjust_clamped() {
        let w = 8u32;
        let h = 8u32;
        let luma: Vec<f32> = vec![0.5; (w * h) as usize];
        let adj = ImageAdjust {
            brightness: 2.0,
            contrast: 2.0,
            gamma: 0.5,
            ..Default::default()
        };
        let out = adjust_luma(&luma, w, h, &adj);
        assert_eq!(out.len(), luma.len());
        for &v in &out {
            assert!((0.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn threshold_binary() {
        let luma: Vec<f32> = vec![0.2, 0.8];
        let adj = ImageAdjust {
            threshold: Some(0.5),
            ..Default::default()
        };
        let out = adjust_luma(&luma, 2, 1, &adj);
        assert_eq!(out, vec![0.0, 1.0]);
    }

    #[test]
    fn invert_works() {
        let luma: Vec<f32> = vec![0.0, 1.0];
        let adj = ImageAdjust {
            invert: true,
            ..Default::default()
        };
        let out = adjust_luma(&luma, 2, 1, &adj);
        assert_eq!(out, vec![1.0, 0.0]);
    }
}
