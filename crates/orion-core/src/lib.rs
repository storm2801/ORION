//! ORION core engine — pure render engine, no UI.
//!
//! Generative-art styles (ASCII, halftone, dither, dot-grid warp, Braille,
//! line-art, dot-matrix text), dithering, image adjustments, a small 3D math
//! + model pipeline, and a cancel-token-aware render pipeline.
//!
//! All heavy work is UI-agnostic and meant to run off the UI thread.

#![warn(clippy::all)]

pub mod config;
pub mod dither;
pub mod error;
pub mod image;
pub mod pipeline;
pub mod styles;
pub mod three;
pub mod warp;

pub use config::{
    Animation, Camera3d, CharSet, Config, ImageAdjust, PostFx, Procedural, ProceduralKind, Source,
    Style, Warp,
};
pub use error::{OrionError, Result};
pub use pipeline::{render, CancelToken, RenderOutput};
pub use styles::{render_frame, Dot, Frame, Glyph};
pub use three::{project, render_3d, render_scene, Mat4, Model3d, Vec3};
pub use warp::{hash2, warp_offset};
