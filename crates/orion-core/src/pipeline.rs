//! Render pipeline: orchestrates style rendering with timing and a cancel token.
//! Heavy work is meant to run off the UI thread; this crate is UI-agnostic.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::Config;
use crate::error::Result;
use crate::styles::{render_frame, Frame};

/// Cancel token shared between the UI and a worker thread.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    inner: std::sync::Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self {
            inner: std::sync::Arc::new(AtomicBool::new(false)),
        }
    }
    /// Wrap an existing `Arc<AtomicBool>` so UI and worker share cancel state.
    pub fn from_arc(inner: std::sync::Arc<AtomicBool>) -> Self {
        Self { inner }
    }
    pub fn cancel(&self) {
        self.inner.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.inner.load(Ordering::SeqCst)
    }
}

/// Result of a single render pass.
#[derive(Debug, Clone)]
pub struct RenderOutput {
    pub frame: Frame,
    pub render_ms: f32,
    pub chars: usize,
    pub dots: usize,
}

/// Render a frame, checking the cancel token before and after the work.
pub fn render(cfg: &Config, t: f32, cancel: &CancelToken) -> Result<RenderOutput> {
    if cancel.is_cancelled() {
        return Err(crate::error::OrionError::Cancelled);
    }
    let start = std::time::Instant::now();
    let frame = render_frame(cfg, t);
    let elapsed = start.elapsed().as_secs_f32() * 1000.0;
    if cancel.is_cancelled() {
        return Err(crate::error::OrionError::Cancelled);
    }
    let chars = frame.glyphs.len();
    let dots = frame.dots.len();
    Ok(RenderOutput {
        frame,
        render_ms: elapsed,
        chars,
        dots,
    })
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
    fn render_basic() {
        let cancel = CancelToken::new();
        let out = render(&cfg(), 0.0, &cancel).unwrap();
        assert!(out.render_ms >= 0.0);
        assert!(out.chars > 0 || out.dots > 0);
    }

    #[test]
    fn cancel_before() {
        let cancel = CancelToken::new();
        cancel.cancel();
        let err = render(&cfg(), 0.0, &cancel).unwrap_err();
        assert!(matches!(err, crate::error::OrionError::Cancelled));
    }
}
