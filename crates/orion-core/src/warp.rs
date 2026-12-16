//! Warp / procedural distortion math used by the styles and 3D pipelines.

use crate::config::Warp;

/// Simple 2D hash -> [0,1] for warp jitter. Deterministic.
pub fn hash2(x: u32, y: u32, seed: u64) -> f32 {
    let mut v = x
        .wrapping_mul(31_415)
        .wrapping_add(y.wrapping_mul(27_183))
        .wrapping_add(seed as u32);
    v = v.wrapping_mul(1_099_087_573).wrapping_shr(8);
    v ^= v >> 11;
    v = v.wrapping_mul(1_103_515_245);
    (v as f32) / (u32::MAX as f32)
}

/// Warp displacement field for a grid point `(cx, cy)` of a `cols x rows` grid.
/// Returns offset `(dx, dy)` in grid-cell units.
pub fn warp_offset(cx: u32, cy: u32, cols: u32, rows: u32, t: f32, warp: &Warp) -> (f32, f32) {
    let nx = cx as f32 / cols as f32;
    let ny = cy as f32 / rows as f32;
    let mut dx = 0.0f32;
    let mut dy = 0.0f32;

    if warp.noise_amount > 0.0 {
        let h = hash2(cx, cy, warp.seed);
        let h2 = hash2(
            cy.wrapping_add(1),
            cx.wrapping_add(1),
            warp.seed.wrapping_add(1),
        );
        dx += (h * 2.0 - 1.0) * warp.noise_amount * 0.5;
        dy += (h2 * 2.0 - 1.0) * warp.noise_amount * 0.5;
    }
    if warp.wave_amount > 0.0 {
        let freq = 4.0;
        dx += (nx * freq * std::f32::consts::PI * 2.0 + t).sin() * warp.wave_amount * 0.25;
        dy += (ny * freq * std::f32::consts::PI * 2.0 - t).cos() * warp.wave_amount * 0.25;
    }
    if warp.displacement > 0.0 {
        dx += hash2(cx, cy.wrapping_mul(3), warp.seed) * warp.displacement * 0.4
            - 0.2 * warp.displacement;
        dy += hash2(cx.wrapping_add(7), cy, warp.seed.wrapping_add(2)) * warp.displacement * 0.4
            - 0.2 * warp.displacement;
    }
    if warp.lens > 0.0 {
        let cx_ = cols as f32 * 0.5;
        let cy_ = rows as f32 * 0.5;
        let mx = cx as f32 - cx_;
        let my = cy as f32 - cy_;
        let d = (mx * mx + my * my).sqrt().max(0.01) / (cx_.max(cy_));
        let factor = (1.0 - d).clamp(0.0, 1.0) * warp.lens;
        dx += mx * factor * 0.3;
        dy += my * factor * 0.3;
    }
    if warp.swirl > 0.0 {
        let cx_ = cols as f32 * 0.5;
        let cy_ = rows as f32 * 0.5;
        let mx = cx as f32 - cx_;
        let my = cy as f32 - cy_;
        let d = ((mx * mx + my * my).sqrt() / (cx_.max(cy_))).clamp(0.0, 1.0);
        let ang = warp.swirl * 2.0 * (1.0 - d);
        let s = ang.sin();
        let c = ang.cos();
        dx += mx * c - my * s - mx;
        dy += mx * s + my * c - my;
    }
    (dx, dy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Warp;

    #[test]
    fn hash2_range() {
        for x in 0..16 {
            for y in 0..16 {
                let v = hash2(x, y, 0);
                assert!((0.0..=1.0).contains(&v));
            }
        }
    }

    #[test]
    fn hash2_deterministic() {
        assert_eq!(hash2(1, 2, 3), hash2(1, 2, 3));
        assert_ne!(hash2(1, 2, 3), hash2(1, 2, 4));
    }

    #[test]
    fn warp_offset_clamped() {
        let warp = Warp {
            noise_amount: 1.0,
            wave_amount: 1.0,
            displacement: 1.0,
            lens: 1.0,
            swirl: 1.0,
            seed: 42,
        };
        let (dx, dy) = warp_offset(10, 10, 20, 20, 0.5, &warp);
        assert!(dx.is_finite() && dy.is_finite());
    }

    #[test]
    fn warp_zero_is_identity() {
        let warp = Warp::default();
        let (dx, dy) = warp_offset(5, 5, 10, 10, 0.0, &warp);
        assert_eq!((dx, dy), (0.0, 0.0));
    }
}
