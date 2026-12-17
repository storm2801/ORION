//! Low-cost painting effects used by the studio UI: radial glows, the
//! rotating border beam and dashed drop-zone outlines.
//!
//! Everything expensive is drawn with vertex-coloured meshes: a radial glow
//! is one triangle fan and the border beam is two triangle strips. That keeps
//! per-frame GPU work tiny even while the beam is animating.

use crate::theme::{ACCENT, ACCENT_SOFT};
use eframe::egui::{
    self,
    epaint::{Mesh, Vertex, WHITE_UV},
    Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2,
};

/// Linear blend between two colors.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// Soft radial glow: one triangle fan with a vertex colour at the centre
/// fading to transparent at the rim. GPU interpolates the falloff, so there
/// are no stacked discs and no visible banding.
pub fn paint_glow(painter: &Painter, center: Pos2, radius: f32, color: Color32, alpha: f32) {
    if radius <= 0.5 || alpha <= 0.0 {
        return;
    }
    let core = with_alpha(color, alpha);
    let edge = with_alpha(color, 0.0);
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex {
        pos: center,
        uv: WHITE_UV,
        color: core,
    });
    const SEGMENTS: usize = 40;
    for i in 0..=SEGMENTS {
        let a = i as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
        mesh.vertices.push(Vertex {
            pos: center + Vec2::new(a.cos(), a.sin()) * radius,
            uv: WHITE_UV,
            color: edge,
        });
    }
    for i in 0..SEGMENTS as u32 {
        mesh.indices.extend_from_slice(&[0, i + 1, i + 2]);
    }
    painter.add(Shape::mesh(mesh));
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

    edge(
        egui::pos2(rect.left() + r, rect.top()),
        egui::pos2(rect.right() - r, rect.top()),
        &mut pts,
    );
    arc(
        egui::pos2(rect.right() - r, rect.top() + r),
        -std::f32::consts::FRAC_PI_2,
        &mut pts,
    );
    edge(
        egui::pos2(rect.right(), rect.top() + r),
        egui::pos2(rect.right(), rect.bottom() - r),
        &mut pts,
    );
    arc(
        egui::pos2(rect.right() - r, rect.bottom() - r),
        0.0,
        &mut pts,
    );
    edge(
        egui::pos2(rect.right() - r, rect.bottom()),
        egui::pos2(rect.left() + r, rect.bottom()),
        &mut pts,
    );
    arc(
        egui::pos2(rect.left() + r, rect.bottom() - r),
        std::f32::consts::FRAC_PI_2,
        &mut pts,
    );
    edge(
        egui::pos2(rect.left(), rect.bottom() - r),
        egui::pos2(rect.left(), rect.top() + r),
        &mut pts,
    );
    arc(
        egui::pos2(rect.left() + r, rect.top() + r),
        std::f32::consts::PI,
        &mut pts,
    );
    pts
}

/// Closed ribbon strip through `pts`, using per-point colours. Each point
/// expands to two vertices offset along the average normal.
fn ribbon_mesh(pts: &[Pos2], colors: &[Color32], half_width: f32) -> Mesh {
    let n = pts.len();
    let mut mesh = Mesh::default();
    if n < 3 {
        return mesh;
    }
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let next = pts[(i + 1) % n];
        let dir = next - prev;
        let len = dir.length();
        let normal = if len > 0.0001 {
            Vec2::new(-dir.y, dir.x) / len
        } else {
            Vec2::new(0.0, 1.0)
        };
        let col = colors[i];
        mesh.vertices.push(Vertex {
            pos: pts[i] + normal * half_width,
            uv: WHITE_UV,
            color: col,
        });
        mesh.vertices.push(Vertex {
            pos: pts[i] - normal * half_width,
            uv: WHITE_UV,
            color: col,
        });
    }
    for i in 0..n {
        let a = (i * 2) as u32;
        let b = a + 1;
        let c = (((i + 1) % n) * 2) as u32;
        let d = c + 1;
        mesh.indices.extend_from_slice(&[a, b, c, b, d, c]);
    }
    mesh
}

/// Rotating comet border beam in the libraries.dev accent range: a thin
/// blue-white core with a dim halo orbiting the stage. Two meshes total.
pub fn paint_beam(painter: &Painter, rect: Rect, rounding: f32, time: f32, strength: f32) {
    if strength <= 0.0 || rect.width() < 8.0 || rect.height() < 8.0 {
        return;
    }
    let r = rounding
        .max(0.0)
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5);
    let perimeter =
        2.0 * ((rect.width() - 2.0 * r) + (rect.height() - 2.0 * r)) + std::f32::consts::TAU * r;
    // ~160 samples keep the curve smooth without wasting vertices.
    let edge_step = (perimeter / 160.0).clamp(5.0, 14.0);
    let pts = rounded_rect_points(rect, r, edge_step, 6);
    let n = pts.len();
    if n < 8 {
        return;
    }

    let comet = (time * 0.12).rem_euclid(1.0);
    let mut core_colors = Vec::with_capacity(n);
    let mut bloom_colors = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / n as f32;
        let d = (t - comet).abs();
        let d = d.min(1.0 - d);
        let boost = (1.0 - (d / 0.05).min(1.0)).powi(3);
        let pulse = 0.86 + 0.14 * (t * std::f32::consts::TAU * 2.0 - time * 0.9).sin();
        let tint = 0.5 + 0.5 * (t * std::f32::consts::TAU - time * 0.55).sin();
        let base = mix(ACCENT, ACCENT_SOFT, tint * 0.55);
        let core = mix(base, Color32::WHITE, boost * 0.88);
        core_colors.push(with_alpha(core, (0.30 + 0.70 * boost) * pulse * strength));
        bloom_colors.push(with_alpha(base, (0.025 + 0.20 * boost) * strength));
    }

    let bloom = ribbon_mesh(&pts, &bloom_colors, 4.6);
    painter.add(Shape::mesh(bloom));
    let core = ribbon_mesh(&pts, &core_colors, 0.95);
    painter.add(Shape::mesh(core));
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
    if n < 2 {
        return;
    }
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
