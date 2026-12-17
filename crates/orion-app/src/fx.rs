//! Low-cost, static painting effects used by the studio UI: a rare radial
//! glow for the empty drop zone and dashed outline strokes.
//!
//! A radial glow is one vertex-coloured triangle fan, so even the first paint
//! is a single draw call. Nothing here animates or requests repaints.

use eframe::egui::{
    self,
    epaint::{Mesh, Vertex, WHITE_UV},
    Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2,
};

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
