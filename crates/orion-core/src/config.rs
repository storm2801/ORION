//! Public render configuration shared by core, app and export crates.

use image::imageops::FilterType;
use serde::{Deserialize, Serialize};

/// Source of the render input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// In-memory RGB8 image (not serialized: pixel data is too large).
    Image(image::RgbImage),
    /// Path on disk (image, video frame or 3D model).
    Path(std::path::PathBuf),
    /// Procedural noise source.
    Procedural(Procedural),
}

/// Generative art style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Style {
    #[default]
    #[serde(rename = "Ascii")]
    Ascii,
    #[serde(rename = "Halftone")]
    Halftone,
    #[serde(rename = "Dither")]
    Dither,
    #[serde(rename = "DotGridWarp")]
    DotGridWarp,
    #[serde(rename = "Braille")]
    Braille,
    #[serde(rename = "LineArt")]
    LineArt,
    #[serde(rename = "DotMatrixText")]
    DotMatrixText,
}

/// Image adjustments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageAdjust {
    pub brightness: f32,        // 0..=2, default 1
    pub contrast: f32,          // 0..=2, default 1
    pub gamma: f32,             // 0.1..=3, default 1
    pub threshold: Option<f32>, // None = disabled
    pub sharpen: f32,           // 0..=2, default 0
    pub saturate: f32,          // 0..=2, default 1
    pub invert: bool,
}

impl Default for ImageAdjust {
    fn default() -> Self {
        Self {
            brightness: 1.0,
            contrast: 1.0,
            gamma: 1.0,
            threshold: None,
            sharpen: 0.0,
            saturate: 1.0,
            invert: false,
        }
    }
}

/// Warp / procedural distortion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Warp {
    pub noise_amount: f32, // 0..=1
    pub wave_amount: f32,  // 0..=1
    pub displacement: f32, // 0..=1
    pub lens: f32,         // 0..=1
    pub swirl: f32,        // 0..=1
    pub seed: u64,
}

impl Default for Warp {
    fn default() -> Self {
        Self {
            noise_amount: 0.0,
            wave_amount: 0.0,
            displacement: 0.0,
            lens: 0.0,
            swirl: 0.0,
            seed: 0,
        }
    }
}

/// Procedural source parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Procedural {
    pub kind: ProceduralKind,
    pub width: u32,
    pub height: u32,
    pub seed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProceduralKind {
    #[serde(rename = "Noise")]
    Noise,
    #[serde(rename = "Grid")]
    Grid,
    #[serde(rename = "Circles")]
    Circles,
}

impl Default for Procedural {
    fn default() -> Self {
        Self {
            kind: ProceduralKind::Noise,
            width: 640,
            height: 480,
            seed: 0,
        }
    }
}

/// Animation parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Animation {
    pub kind: AnimationKind,
    pub duration_secs: f32,
    pub delay_secs: f32,
    pub loop_: bool,
    pub fps: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnimationKind {
    #[serde(rename = "None")]
    None,
    #[serde(rename = "Pulse")]
    Pulse,
    #[serde(rename = "Wave")]
    Wave,
    #[serde(rename = "Scan")]
    Scan,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            kind: AnimationKind::None,
            duration_secs: 1.0,
            delay_secs: 0.0,
            loop_: true,
            fps: 30.0,
        }
    }
}

/// 3D camera parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Camera3d {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub rotation: f32,
    pub bobbing: f32,
    pub follow_mouse: bool,
}

impl Default for Camera3d {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            zoom: 1.0,
            rotation: 0.0,
            bobbing: 0.0,
            follow_mouse: false,
        }
    }
}

/// Post-processing effects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PostFx {
    pub crt: bool,
    pub scanlines: f32, // 0..=1
    pub glow: f32,      // 0..=1
    pub grain: f32,     // 0..=1
}

impl Default for PostFx {
    fn default() -> Self {
        Self {
            crt: false,
            scanlines: 0.0,
            glow: 0.0,
            grain: 0.0,
        }
    }
}

/// Full render configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    #[serde(skip_serializing, skip_deserializing, default = "default_source")]
    pub source: Source,
    pub style: Style,
    pub cols: u32,
    pub rows: u32,
    pub invert: bool,
    pub image: ImageAdjust,
    pub warp: Warp,
    pub animation: Animation,
    pub camera: Camera3d,
    pub post: PostFx,
    pub char_set: CharSet,
    pub fg_color: [u8; 3],
    pub bg_color: [u8; 3],
    #[serde(skip_serializing, skip_deserializing, default = "default_filter")]
    pub filter: FilterType,
}

fn default_source() -> Source {
    Source::Procedural(Procedural::default())
}

fn default_filter() -> FilterType {
    FilterType::Triangle
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CharSet {
    #[default]
    #[serde(rename = "Standard")]
    Standard,
    #[serde(rename = "Dense")]
    Dense,
    #[serde(rename = "Braille")]
    Braille,
    #[serde(rename = "DotMatrix")]
    DotMatrix,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            source: Source::Procedural(Procedural::default()),
            style: Style::default(),
            cols: 80,
            rows: 40,
            invert: false,
            image: ImageAdjust::default(),
            warp: Warp::default(),
            animation: Animation::default(),
            camera: Camera3d::default(),
            post: PostFx::default(),
            char_set: CharSet::Standard,
            fg_color: [0x9A, 0xD4, 0xFF], // ORION blue
            bg_color: [0x0A, 0x0A, 0x0C], // dark editorial bg
            filter: FilterType::Triangle,
        }
    }
}
