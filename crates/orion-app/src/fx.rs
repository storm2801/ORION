//! Small painting effects used by the studio UI: ambient radial glows,
//! dot-grid backdrop, dashed drop zone and the rotating border beam.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

/// HSV (all components 0..=1) to sRGB.
pub fn hsv(h: f32, s: f32, v: f32) -> Color32 {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (r, g, b) = match i.rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
}

/// Linear blend between two colors.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

/// Soft radial glow built from additive-looking stacked translucent discs.
/// `alpha` is the peak opacity at the center (0..=1).
pub fn paint_glow(painter: &Painter, center: Pos2, radius: f32, color: Color32, alpha: f32) {
    if radius <= 0.5 || alpha <= 0.0 {
        return;
    }
    // Many thin steps keep the falloff smooth (no visible banding).
    const STEPS: usize = 44;
    for i in 0..STEPS {
        let t = (i + 1) as f32 / STEPS as f32;
        let r = radius * t;
        let a = (alpha * 2.0 * t / STEPS as f32 * 255.0).min(255.0).round() as u8;
        if a == 0 {
            continue;
        }
        painter.circle_filled(
            center,
            r,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a),
        );
    }
}

/// Slow, drifting multi-color wash plus a faint dot grid, painted inside
/// `rect` (already clipped by the caller). Mirrors the libraries.dev hero wash.
pub fn paint_ambient(painter: &Painter, rect: Rect, time: f32, strength: f32) {
    if strength <= 0.0 {
        return;
    }
    let w = rect.width();
    let h = rect.height();
    let center = rect.center();

    // Three drifting blobs (blue, violet, pink), each on its own slow orbit.
    let blobs: [(Color32, Vec2, f32, f32); 3] = [
        (
            Color32::from_rgb(0x3B, 0x82, 0xF6),
            Vec2::new(
                (time * 0.11).sin() * w * 0.24 - w * 0.20,
                (time * 0.17).cos() * h * 0.16 - h * 0.12,
            ),
            w * 0.42,
            0.09,
        ),
        (
            Color32::from_rgb(0x8B, 0x5C, 0xF6),
            Vec2::new(
                (time * 0.09 + 2.1).cos() * w * 0.22 + w * 0.16,
                (time * 0.13 + 1.2).sin() * h * 0.18 + h * 0.10,
            ),
            w * 0.38,
            0.08,
        ),
        (
            Color32::from_rgb(0xEC, 0x48, 0x99),
            Vec2::new(
                (time * 0.08 + 4.0).sin() * w * 0.26 + w * 0.04,
                (time * 0.12 + 3.0).cos() * h * 0.22 - h * 0.04,
            ),
            w * 0.30,
            0.055,
        ),
    ];
    for (col, off, radius, alpha) in blobs {
        paint_glow(painter, center + off, radius, col, alpha * strength);
    }

    // Faint dot grid.
    let spacing = 26.0;
    let dot = Color32::from_rgba_unmultiplied(255, 255, 255, 12);
    let nx = (w / spacing).ceil() as i32 + 1;
    let ny = (h / spacing).ceil() as i32 + 1;
    let ox = rect.left() + ((w - (nx - 1) as f32 * spacing) * 0.5);
    let oy = rect.top() + ((h - (ny - 1) as f32 * spacing) * 0.5);
    for iy in 0..ny {
        for ix in 0..nx {
            painter.circle_filled(
                egui::pos2(ox + ix as f32 * spacing, oy + iy as f32 * spacing),
                0.9,
                dot,
            );
        }
    }
}

/// Sample points clockwise around a rounded rectangle perimeter.
pub fn rounded_rect_points(
    rect: Rect,
    radius: f32,
    edge_step: f32,
    corner_steps: usize,
) -> Vec<Pos2> {
    let r = radius
        .max(0.0)
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5);
    let mut pts = Vec::new();
    let edge = |a: Pos2, b: Pos2, pts: &mut Vec<Pos2>| {
        let len = a.distance(b);
        let n = ((len / edge_step).ceil() as usize).max(1);
        for i in 0..n {
            let t = i as f32 / n as f32;
            pts.push(a + (b - a) * t);
        }
    };
    let arc = |c: Pos2, a0: f32, pts: &mut Vec<Pos2>| {
        for i in 0..corner_steps {
            let a = a0 + (i as f32 / corner_steps as f32) * std::f32::consts::FRAC_PI_2;
            pts.push(egui::pos2(c.x + r * a.cos(), c.y + r * a.sin()));
        }
    };

    // top edge
    edge(
        egui::pos2(rect.left() + r, rect.top()),
        egui::pos2(rect.right() - r, rect.top()),
        &mut pts,
    );
    // top-right corner
    arc(
        egui::pos2(rect.right() - r, rect.top() + r),
        -std::f32::consts::FRAC_PI_2,
        &mut pts,
    );
    // right edge
    edge(
        egui::pos2(rect.right(), rect.top() + r),
        egui::pos2(rect.right(), rect.bottom() - r),
        &mut pts,
    );
    // bottom-right corner
    arc(
        egui::pos2(rect.right() - r, rect.bottom() - r),
        0.0,
        &mut pts,
    );
    // bottom edge
    edge(
        egui::pos2(rect.right() - r, rect.bottom()),
        egui::pos2(rect.left() + r, rect.bottom()),
        &mut pts,
    );
    // bottom-left corner
    arc(
        egui::pos2(rect.left() + r, rect.bottom() - r),
        std::f32::consts::FRAC_PI_2,
        &mut pts,
    );
    // left edge
    edge(
        egui::pos2(rect.left(), rect.bottom() - r),
        egui::pos2(rect.left(), rect.top() + r),
        &mut pts,
    );
    // top-left corner
    arc(
        egui::pos2(rect.left() + r, rect.top() + r),
        std::f32::consts::PI,
        &mut pts,
    );
    pts
}

/// Rotating conic-gradient border beam with glow + white-hot comet head.
pub fn paint_beam(painter: &Painter, rect: Rect, rounding: f32, time: f32, strength: f32) {
    if strength <= 0.0 || rect.width() < 8.0 || rect.height() < 8.0 {
        return;
    }
    let pts = rounded_rect_points(rect, rounding, 12.0, 8);
    let n = pts.len();
    if n < 4 {
        return;
    }
    let comet = (time * 0.16).rem_euclid(1.0);
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let t = i as f32 / n as f32;
        let hue = (t * 1.7 - time * 0.11).rem_euclid(1.0);
        let base = hsv(hue, 0.78, 1.0);
        let d = (t - comet).abs();
        let d = d.min(1.0 - d);
        let boost = (1.0 - (d / 0.07).min(1.0)).powi(2);
        let col = mix(base, Color32::from_rgb(255, 255, 255), boost * 0.85);
        let pulse =
            0.55 + 0.45 * (0.5 + 0.5 * (t * std::f32::consts::TAU * 2.0 + time * 1.4).sin());

        // Wide soft glow underneath.
        let glow_a = ((20.0 + 90.0 * boost) * strength) as u8;
        painter.line_segment(
            [a, b],
            Stroke::new(
                9.0 + 3.0 * boost,
                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), glow_a),
            ),
        );
        // Crisp core stroke.
        let core_a = ((170.0 * (0.55 + 0.45 * pulse) + 85.0 * boost).min(255.0) * strength) as u8;
        painter.line_segment(
            [a, b],
            Stroke::new(
                1.9 + 0.9 * boost,
                Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), core_a),
            ),
        );
    }
}

/// Dashed rounded outline, used for the empty drop zone.
pub fn paint_dashed_outline(
    painter: &Painter,
    rect: Rect,
    rounding: f32,
    color: Color32,
    dash: usize,
    width: f32,
) {
    let pts = rounded_rect_points(rect, rounding, 12.0, 8);
    let n = pts.len();
    let period = (dash * 2).max(2);
    let mut i = 0;
    while i < n {
        let end = (i + dash).min(n);
        if end > i + 1 {
            let seg: Vec<Pos2> = (i..=end).map(|k| pts[k % n]).collect();
            painter.add(Shape::line(seg, Stroke::new(width, color)));
        }
        i += period;
    }
}
