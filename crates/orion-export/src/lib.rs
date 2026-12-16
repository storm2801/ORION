//! ORION exporters — SVG, HTML/JS, GIF, ANSI, ffmpeg MP4/WebM wrapper.
//! Minimal skeleton.

#![warn(clippy::all)]

use anyhow::Result;

pub fn export_svg(_frames: &[orion_core::Frame]) -> Result<Vec<u8>> {
    Ok(b"<svg xmlns='http://www.w3.org/2000/svg'></svg>".to_vec())
}
