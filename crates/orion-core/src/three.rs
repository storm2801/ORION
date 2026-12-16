//! Minimal 3D math + model pipeline (no external lin-alg crate).
//! Produces projected points for a wireframe/solid model that styles can rasterize.

use crate::config::{Camera3d, Config};
use crate::error::Result;
use crate::styles::{render_frame, Frame};

/// A 3D vertex.
#[derive(Debug, Clone, Copy)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[allow(clippy::should_implement_trait)]
impl Vec3 {
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    pub fn zero() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }
    pub fn add(self, o: Self) -> Self {
        Self {
            x: self.x + o.x,
            y: self.y + o.y,
            z: self.z + o.z,
        }
    }
    pub fn sub(self, o: Self) -> Self {
        Self {
            x: self.x - o.x,
            y: self.y - o.y,
            z: self.z - o.z,
        }
    }
    pub fn mul(self, s: f32) -> Self {
        Self {
            x: self.x * s,
            y: self.y * s,
            z: self.z * s,
        }
    }
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Self) -> Self {
        Self {
            x: self.y * o.z - self.z * o.y,
            y: self.z * o.x - self.x * o.z,
            z: self.x * o.y - self.y * o.x,
        }
    }
    pub fn norm(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn normalized(self) -> Self {
        let n = self.norm();
        if n > 0.0 {
            self.mul(1.0 / n)
        } else {
            Self::zero()
        }
    }
}

/// A 4x4 column-major matrix.
#[derive(Debug, Clone, Copy)]
pub struct Mat4(pub [[f32; 4]; 4]);

#[allow(clippy::should_implement_trait)]
impl Mat4 {
    pub fn identity() -> Self {
        let mut m = [[0.0; 4]; 4];
        m[0][0] = 1.0;
        m[1][1] = 1.0;
        m[2][2] = 1.0;
        m[3][3] = 1.0;
        Self(m)
    }
    pub fn translate(x: f32, y: f32, z: f32) -> Self {
        let mut m = Self::identity();
        m.0[0][3] = x;
        m.0[1][3] = y;
        m.0[2][3] = z;
        m
    }
    pub fn rotate_x(a: f32) -> Self {
        let (s, c) = a.sin_cos();
        let mut m = Self::identity();
        m.0[1][1] = c;
        m.0[1][2] = -s;
        m.0[2][1] = s;
        m.0[2][2] = c;
        m
    }
    pub fn rotate_y(a: f32) -> Self {
        let (s, c) = a.sin_cos();
        let mut m = Self::identity();
        m.0[0][0] = c;
        m.0[0][2] = s;
        m.0[2][0] = -s;
        m.0[2][2] = c;
        m
    }
    pub fn rotate_z(a: f32) -> Self {
        let (s, c) = a.sin_cos();
        let mut m = Self::identity();
        m.0[0][0] = c;
        m.0[0][1] = -s;
        m.0[1][0] = s;
        m.0[1][1] = c;
        m
    }
    pub fn scale(s: f32) -> Self {
        let mut m = Self::identity();
        m.0[0][0] = s;
        m.0[1][1] = s;
        m.0[2][2] = s;
        m
    }
    pub fn mul(self, o: Self) -> Self {
        let mut r = [[0.0; 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                r[i][j] = (0..4).map(|k| self.0[i][k] * o.0[k][j]).sum();
            }
        }
        Self(r)
    }
    pub fn project_point(self, p: Vec3) -> Option<Vec3> {
        let w = p.x * self.0[0][3] + p.y * self.0[1][3] + p.z * self.0[2][3] + self.0[3][3];
        if w.abs() < 1e-6 {
            return None;
        }
        let x = (p.x * self.0[0][0] + p.y * self.0[1][0] + p.z * self.0[2][0] + self.0[3][0]) / w;
        let y = (p.x * self.0[0][1] + p.y * self.0[1][1] + p.z * self.0[2][1] + self.0[3][1]) / w;
        let z = (p.x * self.0[0][2] + p.y * self.0[1][2] + p.z * self.0[2][2] + self.0[3][2]) / w;
        Some(Vec3::new(x, y, z))
    }
}

/// A simple parametric 3D model (torus knot-ish surface) sampled into points.
pub struct Model3d {
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
}

impl Model3d {
    pub fn sphere(res: u32) -> Self {
        let mut points = Vec::new();
        let mut normals = Vec::new();
        for i in 0..res {
            for j in 0..res {
                let a = i as f32 / (res as f32 - 1.0).max(1.0) * std::f32::consts::PI;
                let b = j as f32 / (res as f32 - 1.0).max(1.0) * std::f32::consts::PI * 2.0;
                let x = a.sin() * b.cos();
                let y = a.cos();
                let z = a.sin() * b.sin();
                let p = Vec3::new(x, y, z).normalized();
                points.push(p);
                normals.push(p);
            }
        }
        Self { points, normals }
    }
}

/// Project model points to 2D screen space given camera params.
pub fn project(model: &Model3d, cam: &Camera3d, t: f32) -> Vec<(f32, f32, f32)> {
    let yaw = Mat4::rotate_y(cam.yaw + t * 0.5);
    let pitch = Mat4::rotate_x(cam.pitch);
    let roll = Mat4::rotate_z(cam.rotation);
    let view = Mat4::rotate_y(-cam.yaw * 0.25).mul(Mat4::rotate_x(-cam.pitch * 0.25));
    let proj = Mat4::identity();
    let mvp = proj.mul(view.mul(roll.mul(pitch.mul(yaw))));
    let scale = cam.zoom.max(0.1);
    let bob = cam.bobbing * t.sin();
    let mut out = Vec::with_capacity(model.points.len());
    for p in &model.points {
        let mut pp = *p;
        pp.y += bob;
        pp = pp.mul(scale);
        if let Some(sp) = mvp.project_point(pp) {
            out.push((sp.x, sp.y, sp.z));
        }
    }
    out
}

/// Render the 3D model into a `Frame` by projecting points into dots sized by depth.
pub fn render_3d(cfg: &Config, model: &Model3d, t: f32) -> Frame {
    let pts = project(model, &cfg.camera, t);
    let cols = cfg.cols.max(1);
    let rows = cfg.rows.max(1);
    let cell_w = 1.0;
    let cell_h = 1.0;
    let mut dots = Vec::with_capacity(pts.len());
    for (x, y, z) in pts {
        // Normalize to grid coords: screen x,y roughly in [-1,1] -> [0,cols]
        let gx = ((x + 1.0) * 0.5 * cols as f32).clamp(0.0, cols as f32 - 1.0);
        let gy = ((1.0 - (y + 1.0) * 0.5) * rows as f32).clamp(0.0, rows as f32 - 1.0);
        let depth = (z + 3.0).clamp(0.0, 1.0);
        let r = (0.6 + depth * 0.6) * 0.5;
        dots.push(Dot {
            x: gx,
            y: gy,
            r,
            level: depth,
        });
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

use crate::styles::Dot;

/// Render source according to config; if 3D model requested, use render_3d.
pub fn render_scene(
    cfg: &Config,
    model: &Model3d,
    t: f32,
    cancel: &crate::CancelToken,
) -> Result<Frame> {
    if cancel.is_cancelled() {
        return Err(crate::error::OrionError::Cancelled);
    }
    let frame = if matches!(cfg.source, crate::config::Source::Path(_)) {
        render_3d(cfg, model, t)
    } else {
        render_frame(cfg, t)
    };
    if cancel.is_cancelled() {
        return Err(crate::error::OrionError::Cancelled);
    }
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        Animation, Camera3d, ImageAdjust, PostFx, Procedural, ProceduralKind, Source, Warp,
    };

    fn cfg() -> Config {
        Config {
            source: Source::Procedural(Procedural {
                kind: ProceduralKind::Noise,
                width: 64,
                height: 64,
                seed: 1,
            }),
            style: Default::default(),
            cols: 8,
            rows: 8,
            invert: false,
            image: ImageAdjust::default(),
            warp: Warp::default(),
            animation: Animation::default(),
            camera: Camera3d::default(),
            post: PostFx::default(),
            char_set: Default::default(),
            fg_color: [0x9A, 0xD4, 0xFF],
            bg_color: [0x0A, 0x0A, 0x0C],
            filter: image::imageops::FilterType::Triangle,
        }
    }

    #[test]
    fn vec3_ops() {
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, 5.0, 6.0);
        assert!((a.add(b).x - 5.0).abs() < 1e-6);
        assert!((a.dot(b) - 32.0).abs() < 1e-6);
        let c = a.cross(b);
        assert!((c.dot(a)).abs() < 1e-6);
    }

    #[test]
    fn mat4_identity_projects() {
        let m = Mat4::identity();
        let p = Vec3::new(0.5, 0.5, 0.5);
        let sp = m.project_point(p).unwrap();
        assert!((sp.x - 0.5).abs() < 1e-6);
    }

    #[test]
    fn sphere_model() {
        let model = Model3d::sphere(8);
        assert!(!model.points.is_empty());
        assert_eq!(model.points.len(), model.normals.len());
    }

    #[test]
    fn project_range() {
        let model = Model3d::sphere(8);
        let cam = Camera3d::default();
        let pts = project(&model, &cam, 0.0);
        for (x, y, _z) in &pts {
            assert!(x.is_finite() && y.is_finite());
        }
    }

    #[test]
    fn render_3d_frame() {
        let mut cfg = cfg();
        cfg.style = Default::default();
        let model = Model3d::sphere(8);
        let frame = render_3d(&cfg, &model, 0.0);
        assert_eq!(frame.cols, 8);
        assert!(!frame.dots.is_empty());
    }

    #[test]
    fn render_scene_cancel() {
        let cancel = crate::CancelToken::new();
        cancel.cancel();
        let model = Model3d::sphere(8);
        let err = render_scene(&cfg(), &model, 0.0, &cancel).unwrap_err();
        assert!(matches!(err, crate::error::OrionError::Cancelled));
    }
}
