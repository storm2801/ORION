//! Dithering algorithms: Floyd-Steinberg, ordered (Bayer 4x4), random.

use crate::error::Result;

/// Dithering algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dither {
    #[default]
    None,
    FloydSteinberg,
    OrderedBayer,
    Random,
}

/// 4x2 Bayer threshold matrix (scaled 0..255).
const BAYER: [[u8; 4]; 2] = [[0, 192, 48, 240], [128, 64, 176, 112]];

/// Apply dithering to luma in [0,1], returning binary [0,1] values.
pub fn dither(luma: &[f32], w: u32, h: u32, kind: Dither, seed: u64) -> Result<Vec<f32>> {
    match kind {
        Dither::None => Ok(luma.to_vec()),
        Dither::FloydSteinberg => floyd_steinberg(luma, w, h),
        Dither::OrderedBayer => Ok(ordered_bayer(luma, w, h)),
        Dither::Random => Ok(random_dither(luma, w, h, seed)),
    }
}

fn floyd_steinberg(luma: &[f32], w: u32, h: u32) -> Result<Vec<f32>> {
    let mut err: Vec<f32> = luma.to_vec();
    let mut out = vec![0.0; luma.len()];
    let idx = |x: i32, y: i32| -> usize { (y as u32 * w + x as u32) as usize };
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let i = idx(x, y);
            let old = err[i];
            let new = if old >= 0.5 { 1.0 } else { 0.0 };
            out[i] = new;
            let e = old - new;
            // distribute: right 7/16, bottom-left 3/16, bottom 5/16, bottom-right 1/16
            if x + 1 < w as i32 {
                err[idx(x + 1, y)] += e * 7.0 / 16.0;
            }
            if x > 0 && y + 1 < h as i32 {
                err[idx(x - 1, y + 1)] += e * 3.0 / 16.0;
            }
            if y + 1 < h as i32 {
                err[idx(x, y + 1)] += e * 5.0 / 16.0;
            }
            if x + 1 < w as i32 && y + 1 < h as i32 {
                err[idx(x + 1, y + 1)] += e * 1.0 / 16.0;
            }
        }
    }
    Ok(out)
}

fn ordered_bayer(luma: &[f32], w: u32, h: u32) -> Vec<f32> {
    let mut out = vec![0.0; luma.len()];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let t = BAYER[(y as usize) % 2][(x as usize) % 4] as f32 / 255.0;
            out[i] = if luma[i] > t { 1.0 } else { 0.0 };
        }
    }
    out
}

fn random_dither(luma: &[f32], w: u32, h: u32, seed: u64) -> Vec<f32> {
    let mut out = vec![0.0; luma.len()];
    let mut rng = simple_rng(seed);
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let t = (rng.next() as f32) / (u32::MAX as f32);
            out[i] = if luma[i] > t { 1.0 } else { 0.0 };
        }
    }
    out
}

/// Tiny xorshift32 RNG, deterministic.
struct SimpleRng(u32);
impl SimpleRng {
    fn new(seed: u64) -> Self {
        let mut s = seed as u32;
        if s == 0 {
            s = 0x9E37_79B9;
        }
        Self(s)
    }
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
}
fn simple_rng(seed: u64) -> SimpleRng {
    SimpleRng::new(seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_passthrough() {
        let luma = vec![0.1, 0.9];
        let out = dither(&luma, 2, 1, Dither::None, 0).unwrap();
        assert_eq!(out, luma);
    }

    #[test]
    fn floyd_binary() {
        let luma: Vec<f32> = vec![0.0, 1.0, 0.0, 1.0];
        let out = dither(&luma, 4, 1, Dither::FloydSteinberg, 0).unwrap();
        assert_eq!(out.len(), 4);
        for &v in &out {
            assert!(v == 0.0 || v == 1.0);
        }
    }

    #[test]
    fn bayer_binary() {
        let luma: Vec<f32> = vec![0.0, 1.0];
        let out = ordered_bayer(&luma, 2, 1);
        for &v in &out {
            assert!(v == 0.0 || v == 1.0);
        }
    }

    #[test]
    fn random_deterministic() {
        let luma: Vec<f32> = vec![0.5; 16];
        let a = random_dither(&luma, 4, 4, 42);
        let b = random_dither(&luma, 4, 4, 42);
        assert_eq!(a, b);
    }

    #[test]
    fn all_dithers_len() {
        let luma: Vec<f32> = vec![0.5; 64];
        for kind in [
            Dither::None,
            Dither::FloydSteinberg,
            Dither::OrderedBayer,
            Dither::Random,
        ] {
            let out = dither(&luma, 8, 8, kind, 7).unwrap();
            assert_eq!(out.len(), 64);
        }
    }
}
