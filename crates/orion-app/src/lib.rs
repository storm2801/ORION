//! ORION desktop application — eframe/egui studio UI.
//! Dark editorial studio with real-time preview, worker-thread rendering,
//! cancel tokens, slider debounce, drag & drop, split view, presets, splash
//! screen, and wired exporters (SVG / HTML / GIF / ANSI / MP4 / WebM).

#![warn(clippy::all)]

mod fx;
mod theme;

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use crossbeam_channel::{bounded, Receiver, Sender};
use eframe::egui;
use image::RgbImage;
use orion_core::three::{render_scene, Model3d};
use orion_core::{render, render_frame, CancelToken, Config, RenderOutput, Source, Style};
use orion_export::{
    export_ansi, export_gif_scaled, export_html, export_svg_animated, export_svg_static,
    ffmpeg_mp4, ffmpeg_webm, write_frame_pngs,
};
use rfd::FileDialog;
use serde::{Deserialize, Serialize};

use crate::fx::{paint_ambient, paint_beam, paint_dashed_outline, paint_glow};
use crate::theme::{apply_theme, ACCENT, BG, BORDER, PANEL, STAGE, TEXT_MUTED, TEXT_SEC, WHITE};

/// User-serializable preset: a name + a full render config.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub config: Config,
}

/// Message from UI to the render worker.
struct RenderJob {
    id: u64,
    config: Config,
    t: f32,
    cancel: Arc<AtomicBool>,
}

/// Message from the worker back to the UI.
struct RenderResult {
    id: u64,
    output: RenderOutput,
}

/// A transient status toast shown in the bottom bar.
struct Toast {
    text: String,
    expires_at: Instant,
}

pub struct OrionApp {
    // --- sources / config ---
    config: Config,
    source_image: Option<RgbImage>,
    source_color: Option<egui::ColorImage>,
    source_path_display: String,

    // --- preview state ---
    preview: Option<RenderOutput>,
    split_view: bool,
    zoom: f32,
    pan: egui::Vec2,
    fit_image: bool,
    drag_start: Option<egui::Pos2>,
    drag_start_pan: egui::Vec2,

    // --- worker ---
    job_tx: Sender<RenderJob>,
    result_rx: Receiver<RenderResult>,
    cancel: Arc<AtomicBool>,
    request_id: u64,
    dirty: bool,
    dirty_at: Instant,

    // --- ui state ---
    fps: f32,
    last_time: Option<f64>,
    status: String,
    toasts: Vec<Toast>,
    export_progress: Option<(u64, u64)>,
    export_status: String,
    exporting: bool,
    export_format: String,

    // --- presets ---
    presets: Vec<Preset>,
    preset_open: bool,
    preset_name: String,

    // --- splash screen ---
    splash: bool,
    splash_start: Instant,
}

impl OrionApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let (job_tx, job_rx) = bounded::<RenderJob>(4);
        let (result_tx, result_rx) = bounded::<RenderResult>(4);

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_ui = cancel.clone();

        std::thread::spawn(move || {
            while let Ok(job) = job_rx.recv() {
                let cancel = CancelToken::from_arc(job.cancel);
                if cancel.is_cancelled() {
                    continue;
                }
                let output = if matches!(job.config.source, Source::Path(_)) {
                    render_scene(&job.config, &Model3d::sphere(24), job.t, &cancel).map(|frame| {
                        let chars = frame.glyphs.len();
                        let dots = frame.dots.len();
                        RenderOutput {
                            frame,
                            render_ms: 0.0,
                            chars,
                            dots,
                        }
                    })
                } else {
                    render(&job.config, job.t, &cancel)
                };
                let output = match output {
                    Ok(o) => o,
                    Err(_) => continue,
                };
                if cancel.is_cancelled() {
                    continue;
                }
                let _ = result_tx.send(RenderResult { id: job.id, output });
            }
        });

        let presets = Self::load_presets();

        let mut config = Config::default();
        config.source = Source::Procedural(orion_core::config::Procedural {
            kind: orion_core::config::ProceduralKind::Circles,
            width: 640,
            height: 480,
            seed: 3,
        });
        let mut app = Self {
            config,
            source_image: None,
            source_color: None,
            source_path_display: String::new(),
            preview: None,
            split_view: false,
            zoom: 1.0,
            pan: egui::vec2(0.0, 0.0),
            fit_image: true,
            drag_start: None,
            drag_start_pan: egui::vec2(0.0, 0.0),
            job_tx,
            result_rx,
            cancel: cancel_ui,
            request_id: 0,
            dirty: true,
            dirty_at: Instant::now(),
            fps: 0.0,
            last_time: None,
            status: "Ready. Import an image or drop a file on the viewport.".to_string(),
            toasts: Vec::new(),
            export_progress: None,
            export_status: String::new(),
            exporting: false,
            export_format: String::new(),
            presets,
            preset_open: false,
            preset_name: String::new(),
            splash: true,
            splash_start: Instant::now(),
        };
        app.sync_rows_to_aspect();
        // Optional CLI argument: `orion <image>` opens that image directly.
        if let Some(arg) = std::env::args_os().nth(1) {
            let path = PathBuf::from(arg);
            if path.is_file() {
                app.load_path(path);
            }
        }
        app.request_render();
        app
    }

    /// Width / height of the current source (image or procedural canvas).
    fn source_aspect(&self) -> f32 {
        match &self.config.source {
            Source::Image(img) => {
                let (w, h) = img.dimensions();
                w.max(1) as f32 / h.max(1) as f32
            }
            Source::Procedural(p) => p.width.max(1) as f32 / p.height.max(1) as f32,
            Source::Path(_) => self.config.cols.max(1) as f32 / self.config.rows.max(1) as f32,
        }
    }

    /// Keep the preview grid in the source's aspect ratio: derive `rows`
    /// from `cols` so cells stay square and the image is never stretched.
    fn sync_rows_to_aspect(&mut self) {
        let aspect = self.source_aspect();
        if !aspect.is_finite() || aspect <= 0.0 {
            return;
        }
        let rows = (self.config.cols as f32 / aspect).round() as i64;
        self.config.rows = rows.clamp(4, 800) as u32;
    }

    /// Whether the app runs from a bundled `.app` (Contents/MacOS/orion).
    fn is_bundled() -> bool {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|m| m.ends_with("MacOS")))
            .unwrap_or(false)
    }

    /// Directory where user-saved presets are written. Dev runs save next to
    /// the repo (`assets/presets/`); bundled runs use Application Support.
    fn presets_dir() -> PathBuf {
        if Self::is_bundled() {
            if let Some(home) = std::env::var_os("HOME") {
                return PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join("ORION")
                    .join("presets");
            }
        }
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/presets")
    }

    /// Directories scanned for `*.json` presets, lowest priority first:
    /// bundled `Contents/Resources/presets`, repo `assets/presets/`, user dir.
    fn preset_search_dirs() -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(resources) = exe.parent().and_then(|macos| macos.parent()) {
                let bundled = resources.join("Resources").join("presets");
                if bundled.is_dir() {
                    dirs.push(bundled);
                }
            }
        }
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/presets");
        if dev.is_dir() && !dirs.contains(&dev) {
            dirs.push(dev);
        }
        let user = Self::presets_dir();
        if user.is_dir() && !dirs.contains(&user) {
            dirs.push(user);
        }
        dirs
    }

    /// Load every `*.json` preset from the search dirs; later dirs override
    /// earlier ones by name.
    fn load_presets() -> Vec<Preset> {
        let mut by_name: std::collections::BTreeMap<String, Preset> =
            std::collections::BTreeMap::new();
        for dir in Self::preset_search_dirs() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.extension().is_some_and(|e| e == "json") {
                    continue;
                }
                let Ok(data) = fs::read_to_string(&path) else {
                    continue;
                };
                let Ok(mut p) = serde_json::from_str::<Preset>(&data) else {
                    continue;
                };
                if p.name.is_empty() {
                    p.name = path
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into();
                }
                by_name.insert(p.name.clone(), p);
            }
        }
        by_name.into_values().collect()
    }

    /// Mark config dirty and cancel the in-flight render (debounced by caller).
    fn set_dirty(&mut self) {
        self.dirty = true;
        self.dirty_at = Instant::now();
        self.cancel.store(true, Ordering::SeqCst);
        self.cancel = Arc::new(AtomicBool::new(false));
        self.status = "Rendering...".to_string();
    }

    fn request_render(&mut self) {
        self.request_id += 1;
        let id = self.request_id;
        let config = self.config.clone();
        let t = 0.0f32;
        let cancel = self.cancel.clone();
        let _ = self.job_tx.send(RenderJob {
            id,
            config,
            t,
            cancel,
        });
        self.dirty = false;
    }

    fn try_consume_result(&mut self) {
        while let Ok(result) = self.result_rx.try_recv() {
            if result.id != self.request_id {
                continue; // stale
            }
            self.preview = Some(result.output);
            if let Some(o) = &self.preview {
                self.status = format!(
                    "Rendered in {} ms · {} glyphs · {} dots",
                    o.render_ms as i32, o.chars, o.dots
                );
            }
        }
    }

    fn push_toast(&mut self, text: impl Into<String>) {
        self.toasts.push(Toast {
            text: text.into(),
            expires_at: Instant::now() + std::time::Duration::from_secs(4),
        });
    }

    /// Open a file dialog and load the chosen image as the source.
    fn pick_and_load(&mut self) {
        if let Some(path) = FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
            .pick_file()
        {
            self.load_path(path);
        }
    }

    /// Load an image file into the app as the source.
    fn load_path(&mut self, path: std::path::PathBuf) {
        let img = match orion_core::image::load_image(&path) {
            Ok(img) => img,
            Err(e) => {
                self.status = format!("Could not load {}: {}", path.display(), e);
                self.push_toast(format!("Import failed: {}", e));
                return;
            }
        };
        let (w, h) = img.dimensions();
        let color = egui::ColorImage::from_rgb([w as usize, h as usize], &img);
        self.source_image = Some(img.clone());
        self.source_color = Some(color);
        self.config.source = Source::Image(img);
        self.source_path_display = path.display().to_string();
        self.status = format!("Loaded: {} ({}x{})", path.display(), w, h);
        self.push_toast(format!("Imported: {}", path.display()));
        if self.fit_image {
            self.sync_rows_to_aspect();
        }
        self.set_dirty();
    }

    fn color_from_fg(&self, level: f32) -> egui::Color32 {
        let c = self.config.fg_color;
        let f = egui::Color32::from_rgb(c[0], c[1], c[2]);
        f.linear_multiply(level.clamp(0.0, 1.0))
    }

    /// Paint the source image as average-color blocks fitted to `rect`.
    fn paint_source_blocks(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        color: &egui::ColorImage,
    ) {
        let sw = color.width() as f32;
        let sh = color.height() as f32;
        if sw <= 0.0 || sh <= 0.0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let cols = 64u32;
        let rows = ((cols as f32 * sh / sw).round() as u32).clamp(4, 240);
        let cw = rect.width() / cols as f32;
        let ch = rect.height() / rows as f32;
        let clipped = painter.with_clip_rect(rect);
        for cy in 0..rows {
            for cx in 0..cols {
                let x0 = (cx as f32 / cols as f32 * sw) as usize;
                let x1 = ((cx + 1) as f32 / cols as f32 * sw).ceil() as usize;
                let y0 = (cy as f32 / rows as f32 * sh) as usize;
                let y1 = ((cy + 1) as f32 / rows as f32 * sh).ceil() as usize;
                let x1 = x1.max(x0 + 1).min(color.width());
                let y1 = y1.max(y0 + 1).min(color.height());
                let mut r = 0u32;
                let mut g = 0u32;
                let mut b = 0u32;
                let mut n = 0u32;
                for yy in y0..y1 {
                    for xx in x0..x1 {
                        let p = color.pixels[yy * color.width() + xx];
                        r += p[0] as u32;
                        g += p[1] as u32;
                        b += p[2] as u32;
                        n += 1;
                    }
                }
                if n == 0 {
                    continue;
                }
                let col = egui::Color32::from_rgb((r / n) as u8, (g / n) as u8, (b / n) as u8);
                clipped.rect_filled(
                    egui::Rect::from_min_size(
                        rect.min + egui::vec2(cx as f32 * cw, cy as f32 * ch),
                        egui::vec2(cw + 0.5, ch + 0.5),
                    ),
                    0.0,
                    col,
                );
            }
        }
    }

    /// Splash screen: clean ORION wordmark on an ambient glow, fading in
    /// and out over ~2 seconds, then revealing the studio.
    fn splash(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let elapsed = self.splash_start.elapsed().as_secs_f32();
        // fade in 0.35s, hold 1.25s, fade out 0.4s
        let alpha = if elapsed < 0.35 {
            elapsed / 0.35
        } else if elapsed < 1.60 {
            1.0
        } else if elapsed < 2.0 {
            (2.0 - elapsed) / 0.4
        } else {
            0.0
        };
        if alpha <= 0.0 {
            self.splash = false;
            self.status = "ORION ready.".to_string();
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        let rect = ui.available_rect_before_wrap();
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, BG);

        let a = alpha.clamp(0.0, 1.0);
        let center = rect.center();

        // Ambient wash + central glow.
        paint_ambient(&painter, rect, elapsed, 0.55 * a);
        paint_glow(
            &painter,
            center,
            rect.width().min(rect.height()) * 0.55,
            ACCENT,
            0.07 * a,
        );

        // Animated orbit ring around the wordmark.
        let spin = elapsed * 0.9;
        let ring_r = 96.0 + 4.0 * (elapsed * 2.4).sin();
        let ring_pts: Vec<egui::Pos2> = (0..=72)
            .map(|i| {
                let ang = i as f32 / 72.0 * std::f32::consts::TAU;
                center + egui::vec2(ang.cos() * ring_r * 1.9, ang.sin() * ring_r * 0.62)
            })
            .collect();
        for (i, pair) in ring_pts.windows(2).enumerate() {
            let t = i as f32 / 72.0;
            let hue = (t * 1.5 - spin * 0.2).rem_euclid(1.0);
            let col = fx::hsv(hue, 0.7, 1.0);
            let fade = (0.5 + 0.5 * (t * std::f32::consts::TAU * 3.0 - spin * 2.2).sin())
                * (t * std::f32::consts::PI).sin();
            let ca = (90.0 * fade * a) as u8;
            painter.line_segment(
                [pair[0], pair[1]],
                egui::Stroke::new(
                    1.6_f32,
                    egui::Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), ca),
                ),
            );
        }

        // Wordmark, with a slight glow behind it.
        paint_glow(&painter, center, 150.0, ACCENT, 0.07 * a);
        let ink = WHITE.linear_multiply(a);
        let word_size = 58.0;
        let word = "ORION";
        let font = egui::FontId::proportional(word_size);
        let galley = ctx.fonts(|f| f.layout_no_wrap(word.to_string(), font.clone(), ink));
        let word_pos = center - egui::vec2(galley.size().x * 0.5, galley.size().y * 0.5 + 6.0);
        // soft double-paint for weight
        painter.galley(word_pos + egui::vec2(0.7, 0.0), galley.clone(), ink);
        painter.galley(word_pos, galley.clone(), ink);
        // accent dot after the wordmark
        let dot_center = word_pos + egui::vec2(galley.size().x + 10.0, galley.size().y * 0.68);
        paint_glow(&painter, dot_center, 22.0, ACCENT, 0.35 * a);
        painter.circle_filled(dot_center, 5.0 * a, ACCENT.linear_multiply(a));

        let tag = "G E N E R A T I V E   A R T   S T U D I O";
        painter.text(
            egui::pos2(center.x, center.y + 74.0),
            egui::Align2::CENTER_CENTER,
            tag,
            egui::FontId::monospace(11.0),
            TEXT_SEC.linear_multiply(a),
        );

        // Loading hairline at the bottom.
        let bar_w = 180.0;
        let bar_rect = egui::Rect::from_center_size(
            egui::pos2(center.x, rect.bottom() - 54.0),
            egui::vec2(bar_w, 2.0),
        );
        painter.rect_filled(
            bar_rect,
            1.0,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        );
        let progress = (elapsed / 2.0).clamp(0.0, 1.0);
        let mut fill = bar_rect;
        fill.max.x = bar_rect.left() + bar_w * progress;
        painter.rect_filled(fill, 1.0, ACCENT.linear_multiply(a));
    }

    /// Export the current preview to the format chosen by the user's file
    /// dialog selection. Animated formats (GIF / SVG-animated / MP4 / WebM)
    /// render a short frame sequence; static formats export one frame.
    fn export_current(&mut self, ctx: &egui::Context) {
        let Some(out) = &self.preview else {
            self.push_toast("No preview to export.");
            return;
        };
        let cfg = self.config.clone();
        let frame = out.frame.clone();

        let pick = |label: &str, ext: &str| -> Option<PathBuf> {
            FileDialog::new()
                .add_filter(label, &[ext])
                .set_file_name(format!("orion-export.{}", ext))
                .save_file()
        };

        let path = match self.export_format.as_str() {
            "svg" => pick("SVG", "svg"),
            "svg-animated" => pick("Animated SVG", "svg"),
            "html" => pick("HTML", "html"),
            "gif" => pick("GIF", "gif"),
            "ansi" => pick("ANSI text", "txt"),
            "mp4" => pick("MP4 video", "mp4"),
            "webm" => pick("WebM video", "webm"),
            _ => return,
        };

        let Some(path) = path else { return };

        let path_for_msg = path.clone();
        let fmt = self.export_format.clone();
        self.exporting = true;
        self.export_status = format!("Exporting to {}…", path_for_msg.display());
        ctx.request_repaint();

        let result = (move || -> anyhow::Result<()> {
            match fmt.as_str() {
                "svg" => {
                    let bytes = export_svg_static(&frame, &cfg)?;
                    fs::write(&path, bytes)?;
                }
                "svg-animated" => {
                    let frames = Self::anim_frames_static(&cfg, 24)?;
                    let bytes = export_svg_animated(&frames, &cfg)?;
                    fs::write(&path, bytes)?;
                }
                "html" => {
                    let bytes = export_html(std::slice::from_ref(&frame), &cfg)?;
                    fs::write(&path, bytes)?;
                }
                "gif" => {
                    let frames = Self::anim_frames_static(&cfg, 24)?;
                    let bytes = export_gif_scaled(&frames, &cfg, 8)?;
                    fs::write(&path, bytes)?;
                }
                "ansi" => {
                    let bytes = export_ansi(&frame, &cfg)?;
                    fs::write(&path, bytes)?;
                }
                "mp4" | "webm" => {
                    let frames = Self::anim_frames_static(&cfg, 72)?;
                    let tmp = std::env::temp_dir().join("orion-export-frames");
                    let _ = fs::remove_dir_all(&tmp);
                    let _paths = write_frame_pngs(&frames, &cfg, &tmp)?;
                    let fps = cfg.animation.fps.max(1.0);
                    if fmt.as_str() == "mp4" {
                        ffmpeg_mp4(&tmp, &path, fps)?;
                    } else {
                        ffmpeg_webm(&tmp, &path, fps)?;
                    }
                    let _ = fs::remove_dir_all(&tmp);
                }
                _ => anyhow::bail!("unknown export format"),
            }
            Ok(())
        })();

        self.exporting = false;
        match result {
            Ok(()) => {
                self.status = format!("Exported: {}", path_for_msg.display());
                self.push_toast(format!(
                    "Exported: {}",
                    path_for_msg
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                ));
            }
            Err(e) => {
                self.status = format!("Export failed: {e}");
                self.push_toast(format!("Export failed: {e}"));
            }
        }
    }

    /// Render `n` frames stepping `t` through one animation cycle (static
    /// helper so the export closure doesn't borrow `self`).
    fn anim_frames_static(cfg: &Config, n: usize) -> anyhow::Result<Vec<orion_core::Frame>> {
        let mut frames = Vec::with_capacity(n);
        let model = Model3d::sphere(24);
        let cancel = CancelToken::new();
        for i in 0..n {
            let t = i as f32 / n.max(1) as f32 * std::f32::consts::TAU;
            let frame = if matches!(cfg.source, Source::Path(_)) {
                render_scene(cfg, &model, t, &cancel)?
            } else {
                render_frame(cfg, t)
            };
            frames.push(frame);
        }
        Ok(frames)
    }

    fn apply_preset(&mut self, preset: &Preset) {
        self.config = preset.config.clone();
        if self.fit_image {
            self.sync_rows_to_aspect();
        }
        self.status = format!("Preset applied: {}", preset.name);
        self.push_toast(format!("Preset: {}", preset.name));
        self.set_dirty();
    }

    fn save_current_as_preset(&mut self, name: String) {
        let dir = Self::presets_dir();
        let _ = fs::create_dir_all(&dir);
        let safe = name.replace(|c: char| !c.is_alphanumeric() && c != ' ', "_");
        let path = dir.join(format!("{safe}.json"));
        let preset = Preset {
            name,
            config: self.config.clone(),
        };
        let data = match serde_json::to_string_pretty(&preset) {
            Ok(data) => data,
            Err(e) => {
                self.push_toast(format!("Could not save preset: {e}"));
                return;
            }
        };
        if fs::write(&path, data).is_ok() {
            self.presets = Self::load_presets();
            self.status = format!("Preset saved: {}", path.display());
            self.push_toast("Preset saved.");
        } else {
            self.push_toast("Could not save preset.");
        }
    }
}

impl eframe::App for OrionApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        apply_theme(ctx);

        // Splash screen first.
        if self.splash {
            egui::CentralPanel::default().show(ctx, |ui| {
                self.splash(ui, ctx);
            });
            ctx.request_repaint();
            return;
        }

        // FPS
        let now = ctx.input(|i| i.time);
        if let Some(last) = self.last_time {
            let dt = (now - last) as f32;
            if dt > 0.0 {
                self.fps = 1.0 / dt;
            }
        }
        self.last_time = Some(now);

        // debounce: render after ~50 ms of slider stillness
        if self.dirty && self.dirty_at.elapsed() >= std::time::Duration::from_millis(50) {
            self.request_render();
        }
        self.try_consume_result();

        // drag & drop
        for file in ctx.input(|i| i.raw.dropped_files.clone()) {
            if let Some(path) = &file.path {
                self.load_path(path.clone());
            }
        }

        // keyboard shortcuts: Cmd+O import, Cmd+E export, Cmd+P presets
        let (short_import, short_export, short_presets) = ctx.input(|i| {
            (
                i.modifiers.command && i.key_pressed(egui::Key::O),
                i.modifiers.command && i.key_pressed(egui::Key::E),
                i.modifiers.command && i.key_pressed(egui::Key::P),
            )
        });
        if short_import {
            self.pick_and_load();
        }
        if short_export {
            self.export_current(ctx);
        }
        if short_presets {
            self.preset_open = !self.preset_open;
        }

        let top_h = 56.0;
        let bottom_h = 30.0;
        let sidebar_w = 304.0;
        let hair = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10);

        // ---- top bar ----
        egui::TopBottomPanel::top("top_bar")
            .exact_height(top_h)
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(18.0, 0.0)),
            )
            .show(ctx, |ui| {
                self.top_bar(ui);
                let r = ui.max_rect();
                ui.painter().line_segment(
                    [
                        egui::pos2(r.left() - 18.0, r.bottom() + 1.0),
                        egui::pos2(r.right() + 18.0, r.bottom() + 1.0),
                    ],
                    egui::Stroke::new(1.0_f32, hair),
                );
            });

        // ---- bottom bar ----
        egui::TopBottomPanel::bottom("bottom_bar")
            .exact_height(bottom_h)
            .frame(
                egui::Frame::none()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(18.0, 0.0)),
            )
            .show(ctx, |ui| {
                self.bottom_bar(ui);
            });

        // ---- side + center ----
        egui::SidePanel::left("sidebar")
            .exact_width(sidebar_w)
            .resizable(false)
            .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin {
                left: 14.0,
                right: 10.0,
                top: 10.0,
                bottom: 10.0,
            }))
            .show(ctx, |ui| {
                self.sidebar(ui);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin {
                left: 4.0,
                right: 14.0,
                top: 0.0,
                bottom: 10.0,
            }))
            .show(ctx, |ui| {
                self.viewport(ui, ctx);
            });

        // floating presets window
        if self.preset_open {
            let mut open = self.preset_open;
            egui::Window::new("Presets")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::RIGHT_TOP, [-18.0, 64.0])
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(egui::Color32::from_rgb(0x1C, 0x1C, 0x1C))
                        .rounding(egui::Rounding::same(16.0))
                        .inner_margin(egui::Margin::same(14.0))
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            egui::Color32::from_rgb(0x30, 0x30, 0x30),
                        )),
                )
                .show(ctx, |ui| {
                    ui.set_width(248.0);
                    self.presets_ui(ui);
                });
            self.preset_open = open;
        }

        // floating toasts
        self.paint_toasts(ctx);

        // prune toasts
        self.toasts.retain(|t| t.expires_at > Instant::now());
    }
}

impl OrionApp {
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 0.0);
            self.brand(ui);
            ui.add_space(12.0);
            let (sep, _) = ui.allocate_exact_size(egui::vec2(1.0, 22.0), egui::Sense::hover());
            ui.painter().rect_filled(sep, 0.0, BORDER);
            ui.add_space(10.0);

            if pill_button(ui, "Import", false, false)
                .on_hover_text("Import an image  ⌘O")
                .clicked()
            {
                self.pick_and_load();
            }
            if pill_button(ui, "Presets", self.preset_open, false)
                .on_hover_text("Browse and save presets  ⌘P")
                .clicked()
            {
                self.preset_open = !self.preset_open;
            }
            if pill_button(ui, "Export", false, true)
                .on_hover_text("Export the preview  ⌘E")
                .clicked()
            {
                self.export_current(ui.ctx());
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 0.0);
                chip(ui, concat!("v", env!("CARGO_PKG_VERSION")));
                chip(ui, &format!("{:.0} FPS", self.fps));
                let ms = if self.fps > 0.0 {
                    1000.0 / self.fps
                } else {
                    0.0
                };
                chip(ui, &format!("{:.1} ms/frame", ms));

                // live status dot
                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                let c = dot_rect.center();
                let now = ui.ctx().input(|i| i.time) as f32;
                let pulse = 0.6 + 0.4 * (now * 3.0).sin();
                paint_glow(ui.painter(), c, 8.0, ACCENT, 0.20 * pulse);
                ui.painter().circle_filled(c, 2.6, ACCENT);
                let label = if self.dirty { "rendering" } else { "ready" };
                ui.label(egui::RichText::new(label).size(12.0).color(TEXT_SEC));
            });
        });
    }

    /// Clean ORION wordmark with an accent dot (replaces the old dot logo).
    fn brand(&self, ui: &mut egui::Ui) {
        let font = egui::FontId::proportional(19.0);
        let galley = ui
            .painter()
            .layout_no_wrap("ORION".to_string(), font, WHITE);
        let w = galley.size().x + 30.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 40.0), egui::Sense::hover());
        let origin = egui::pos2(rect.left(), rect.center().y - galley.size().y * 0.5 - 1.0);
        let p = ui.painter();
        // double stamp for a heavier weight
        p.galley(origin + egui::vec2(0.6, 0.0), galley.clone(), WHITE);
        p.galley(origin, galley.clone(), WHITE);
        let dot = egui::pos2(
            origin.x + galley.size().x + 13.0,
            origin.y + galley.size().y * 0.72,
        );
        paint_glow(p, dot, 9.0, ACCENT, 0.32);
        p.circle_filled(dot, 2.4, ACCENT);
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        // hairline on the panel's right edge
        let panel_rect = ui.max_rect();
        ui.painter().line_segment(
            [
                egui::pos2(panel_rect.right() + 10.0, panel_rect.top() - 10.0),
                egui::pos2(panel_rect.right() + 10.0, panel_rect.bottom() + 10.0),
            ],
            egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10),
            ),
        );

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Controls")
                    .size(15.0)
                    .strong()
                    .color(WHITE),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(46.0, 20.0), egui::Sense::hover());
                let p = ui.painter();
                p.rect(
                    rect,
                    egui::Rounding::same(10.0),
                    egui::Color32::from_rgba_unmultiplied(154, 212, 255, 20),
                    egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(154, 212, 255, 64),
                    ),
                );
                p.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "LIVE",
                    egui::FontId::monospace(9.0),
                    ACCENT,
                );
            });
        });
        ui.label(
            egui::RichText::new("Offline generative-art studio")
                .size(11.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(8.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::none()
                    .fill(PANEL)
                    .rounding(egui::Rounding::same(16.0))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                    ))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 7.0;

                        // 01. Source
                        section(ui, "sec-source", "01", "Source", true, |ui| {
                            let loaded = self.source_image.is_some();
                            ui.label(
                                egui::RichText::new(if loaded {
                                    "Image loaded. Drop another file on the stage to replace it."
                                } else {
                                    "Drop an image on the stage or import a file."
                                })
                                .size(11.5)
                                .color(TEXT_SEC),
                            );
                            ui.horizontal(|ui| {
                                if pill_button(ui, "Import image…", false, false).clicked() {
                                    self.pick_and_load();
                                }
                                if loaded && pill_button(ui, "Procedural", false, false).clicked() {
                                    self.config.source = Source::Procedural(
                                        orion_core::config::Procedural::default(),
                                    );
                                    self.source_image = None;
                                    self.source_color = None;
                                    self.source_path_display.clear();
                                    if self.fit_image {
                                        self.sync_rows_to_aspect();
                                    }
                                    self.set_dirty();
                                }
                            });
                        });

                        // 02. Style
                        section(ui, "sec-style", "02", "Style", true, |ui| {
                            let style_text = style_label(self.config.style);
                            egui::ComboBox::from_id_salt("style_combo")
                                .width(ui.available_width())
                                .selected_text(
                                    egui::RichText::new(style_text).size(12.5).color(WHITE),
                                )
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.config.style,
                                        Style::Ascii,
                                        "Classic ASCII",
                                    );
                                    ui.selectable_value(
                                        &mut self.config.style,
                                        Style::Halftone,
                                        "Halftone",
                                    );
                                    ui.selectable_value(
                                        &mut self.config.style,
                                        Style::Dither,
                                        "Dither",
                                    );
                                    ui.selectable_value(
                                        &mut self.config.style,
                                        Style::DotGridWarp,
                                        "Dot-Grid Warp",
                                    );
                                    ui.selectable_value(
                                        &mut self.config.style,
                                        Style::Braille,
                                        "Braille",
                                    );
                                    ui.selectable_value(
                                        &mut self.config.style,
                                        Style::LineArt,
                                        "Line Art",
                                    );
                                    ui.selectable_value(
                                        &mut self.config.style,
                                        Style::DotMatrixText,
                                        "Dot-Matrix Text",
                                    );
                                });

                            let mut cols_changed = false;
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.config.cols, 10..=240).text("cols"),
                                )
                                .changed()
                            {
                                cols_changed = true;
                            }
                            let rows_changed = ui
                                .add(egui::Slider::new(&mut self.config.rows, 8..=320).text("rows"))
                                .changed();
                            if rows_changed {
                                self.fit_image = false;
                            }
                            if self.fit_image && cols_changed {
                                self.sync_rows_to_aspect();
                            }
                            let mut fit = self.fit_image;
                            if ui
                                .checkbox(
                                    &mut fit,
                                    egui::RichText::new("Fit grid to image aspect").size(12.0),
                                )
                                .changed()
                            {
                                self.fit_image = fit;
                                if fit {
                                    self.sync_rows_to_aspect();
                                }
                            }
                            if cols_changed || rows_changed {
                                self.set_dirty();
                            }

                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Ink").size(11.5).color(TEXT_MUTED));
                                if ui
                                    .color_edit_button_srgb(&mut self.config.fg_color)
                                    .changed()
                                {
                                    self.set_dirty();
                                }
                                ui.label(
                                    egui::RichText::new("Canvas").size(11.5).color(TEXT_MUTED),
                                );
                                if ui
                                    .color_edit_button_srgb(&mut self.config.bg_color)
                                    .changed()
                                {
                                    self.set_dirty();
                                }
                            });
                            ui.horizontal(|ui| {
                                let mut cs = self.config.char_set;
                                egui::ComboBox::from_id_salt("charset_combo")
                                    .width(112.0)
                                    .selected_text(
                                        egui::RichText::new(charset_label(cs)).size(12.0),
                                    )
                                    .show_ui(ui, |ui| {
                                        for c in [
                                            orion_core::config::CharSet::Standard,
                                            orion_core::config::CharSet::Dense,
                                            orion_core::config::CharSet::Braille,
                                            orion_core::config::CharSet::DotMatrix,
                                        ] {
                                            ui.selectable_value(&mut cs, c, charset_label(c));
                                        }
                                    });
                                if cs != self.config.char_set {
                                    self.config.char_set = cs;
                                    self.set_dirty();
                                }
                                if ui
                                    .checkbox(
                                        &mut self.config.invert,
                                        egui::RichText::new("Invert").size(12.0),
                                    )
                                    .changed()
                                {
                                    self.set_dirty();
                                }
                            });
                        });

                        // 03. Image adjustments
                        section(ui, "sec-image", "03", "Image Adjustments", true, |ui| {
                            self.image_adjusts(ui);
                        });

                        // 04. Warp / procedural
                        section(ui, "sec-warp", "04", "Warp / Procedural", false, |ui| {
                            self.warp_ui(ui);
                        });

                        // 05. Animation
                        section(ui, "sec-anim", "05", "Animation", false, |ui| {
                            self.animation_ui(ui);
                        });

                        // 06. 3D
                        section(ui, "sec-3d", "06", "3D", false, |ui| {
                            self.camera_ui(ui);
                            ui.add_space(2.0);
                            ui.label(
                                egui::RichText::new(
                                    "Note: Path → 3D render (sphere). Image → 2D styles.",
                                )
                                .size(11.0)
                                .color(TEXT_MUTED),
                            );
                        });

                        // 07. Post-FX
                        section(ui, "sec-post", "07", "Post-FX", false, |ui| {
                            self.post_ui(ui);
                        });

                        // 08. Export
                        section(ui, "sec-export", "08", "Export", true, |ui| {
                            self.export_ui(ui);
                        });

                        // 09. Presets
                        section(ui, "sec-presets", "09", "Presets", true, |ui| {
                            self.presets_ui(ui);
                        });
                    });

                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("ORION · offline · generative art")
                            .size(10.0)
                            .color(TEXT_MUTED),
                    );
                });
            });
    }

    fn presets_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new(format!("{} presets available", self.presets.len()))
                .size(11.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(2.0);
        for preset in self.presets.clone() {
            let (rect, resp) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 30.0), egui::Sense::click());
            let hovered = resp.hovered();
            let p = ui.painter();
            p.rect(
                rect,
                egui::Rounding::same(9.0),
                if hovered {
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                } else {
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 7)
                },
                egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 12),
                ),
            );
            p.text(
                rect.left_center() + egui::vec2(10.0, 0.0),
                egui::Align2::LEFT_CENTER,
                &preset.name,
                egui::FontId::proportional(12.5),
                if hovered {
                    WHITE
                } else {
                    egui::Color32::from_rgb(0xD8, 0xD8, 0xD8)
                },
            );
            p.text(
                rect.right_center() - egui::vec2(10.0, 0.0),
                egui::Align2::RIGHT_CENTER,
                "apply",
                egui::FontId::monospace(10.0),
                TEXT_MUTED,
            );
            if resp.clicked() {
                self.apply_preset(&preset);
            }
            ui.add_space(2.0);
        }
        ui.add_space(4.0);
        let edit = egui::TextEdit::singleline(&mut self.preset_name)
            .hint_text("Save current as…")
            .desired_width(f32::INFINITY);
        let resp = ui.add(edit);
        let entered = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (entered || pill_button(ui, "Save preset", false, true).clicked())
            && !self.preset_name.trim().is_empty()
        {
            let name = self.preset_name.trim().to_string();
            self.preset_name.clear();
            self.save_current_as_preset(name);
        }
    }

    fn image_adjusts(&mut self, ui: &mut egui::Ui) {
        if ui
            .add(egui::Slider::new(&mut self.config.image.brightness, 0.0..=2.0).text("Brightness"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.image.contrast, 0.0..=2.0).text("Contrast"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.image.gamma, 0.1..=3.0).text("Gamma"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.image.sharpen, 0.0..=2.0).text("Sharpen"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.image.saturate, 0.0..=2.0).text("Saturation"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .checkbox(&mut self.config.image.invert, "Invert")
            .changed()
        {
            self.set_dirty();
        }
        if ui.button("Threshold: enable").clicked() {
            self.config.image.threshold = Some(0.5);
            self.set_dirty();
        }
        if ui.button("Threshold: disable").clicked() {
            self.config.image.threshold = None;
            self.set_dirty();
        }
    }

    fn warp_ui(&mut self, ui: &mut egui::Ui) {
        if ui
            .add(egui::Slider::new(&mut self.config.warp.noise_amount, 0.0..=1.0).text("Noise"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.warp.wave_amount, 0.0..=1.0).text("Waves"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(
                egui::Slider::new(&mut self.config.warp.displacement, 0.0..=1.0)
                    .text("Displacement"),
            )
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.warp.lens, 0.0..=1.0).text("Lens"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.warp.swirl, 0.0..=1.0).text("Swirl"))
            .changed()
        {
            self.set_dirty();
        }
        if ui.button("Random seed").clicked() {
            self.config.warp.seed = fastrand_u64();
            self.set_dirty();
        }
    }

    fn animation_ui(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        let kind_text = format!("{:?}", self.config.animation.kind);
        egui::ComboBox::from_label("Type")
            .selected_text(kind_text)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.config.animation.kind,
                    orion_core::config::AnimationKind::None,
                    "None",
                );
                ui.selectable_value(
                    &mut self.config.animation.kind,
                    orion_core::config::AnimationKind::Pulse,
                    "Pulse",
                );
                ui.selectable_value(
                    &mut self.config.animation.kind,
                    orion_core::config::AnimationKind::Wave,
                    "Wave",
                );
                ui.selectable_value(
                    &mut self.config.animation.kind,
                    orion_core::config::AnimationKind::Scan,
                    "Scan",
                );
            });
        if ui
            .add(
                egui::Slider::new(&mut self.config.animation.duration_secs, 0.1..=10.0)
                    .text("Duration (s)"),
            )
            .changed()
        {
            changed = true;
        }
        if ui
            .add(egui::Slider::new(&mut self.config.animation.fps, 1.0..=60.0).text("FPS"))
            .changed()
        {
            changed = true;
        }
        if ui
            .checkbox(&mut self.config.animation.loop_, "Loop")
            .changed()
        {
            changed = true;
        }
        if changed {
            self.set_dirty();
        }
    }

    fn camera_ui(&mut self, ui: &mut egui::Ui) {
        let pi = std::f32::consts::PI;
        if ui
            .add(egui::Slider::new(&mut self.config.camera.yaw, -pi..=pi).text("Yaw"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(
                egui::Slider::new(
                    &mut self.config.camera.pitch,
                    -std::f32::consts::FRAC_PI_2..=std::f32::consts::FRAC_PI_2,
                )
                .text("Pitch"),
            )
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.camera.zoom, 0.1..=4.0).text("Zoom"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.camera.rotation, -pi..=pi).text("Rotation"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.camera.bobbing, 0.0..=1.0).text("Bobbing"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .checkbox(&mut self.config.camera.follow_mouse, "Follow mouse")
            .changed()
        {
            self.set_dirty();
        }
    }

    fn post_ui(&mut self, ui: &mut egui::Ui) {
        if ui.checkbox(&mut self.config.post.crt, "CRT").changed() {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.post.scanlines, 0.0..=1.0).text("Scanlines"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.post.glow, 0.0..=1.0).text("Glow"))
            .changed()
        {
            self.set_dirty();
        }
        if ui
            .add(egui::Slider::new(&mut self.config.post.grain, 0.0..=1.0).text("Grain"))
            .changed()
        {
            self.set_dirty();
        }
    }

    fn export_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Format").size(11.0).color(TEXT_MUTED));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            let formats = [
                ("SVG", "svg"),
                ("Animated SVG", "svg-animated"),
                ("HTML", "html"),
                ("GIF", "gif"),
                ("ANSI", "ansi"),
                ("MP4", "mp4"),
                ("WebM", "webm"),
            ];
            for (label, fmt) in formats {
                if pill_button(ui, label, self.export_format == fmt, false).clicked() {
                    self.export_format = fmt.to_string();
                    self.export_current(ui.ctx());
                }
            }
        });
        ui.label(
            egui::RichText::new("MP4 / WebM require ffmpeg on PATH.")
                .size(10.5)
                .color(TEXT_MUTED),
        );
        if !self.export_status.is_empty() {
            ui.label(
                egui::RichText::new(&self.export_status)
                    .color(ACCENT)
                    .size(11.0),
            );
        }
        if let Some((done, total)) = self.export_progress {
            ui.add(
                egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                    .text(format!("{} / {}", done, total)),
            );
        }
    }

    /// Viewport: ambient studio stage with an aspect-correct, beam-framed
    /// preview card. Supports zoom (wheel), pan (drag), split view and drop.
    fn viewport(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let stage = ui.available_rect_before_wrap();
        let time = ctx.input(|i| i.time) as f32;
        let painter = ui.painter().with_clip_rect(stage);

        // Stage surface + ambient wash.
        painter.rect(
            stage,
            egui::Rounding::same(18.0),
            STAGE,
            egui::Stroke::new(1.0_f32, BORDER),
        );
        paint_ambient(&painter, stage.shrink(1.0), time, 1.0);

        // ---- stage toolbar (top-left info chip, top-right controls) ----
        let chip_fill = egui::Color32::from_rgba_unmultiplied(18, 18, 18, 200);
        let chip_stroke = egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        );
        let active_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 34);

        let by = stage.top() + 14.0;
        let mut bx = stage.right() - 14.0;
        let gap = 6.0;
        let (split_w, fit_w, zoom_w) = (58.0, 46.0, 52.0);

        bx -= split_w;
        let split_rect = egui::Rect::from_min_size(egui::pos2(bx, by), egui::vec2(split_w, 28.0));
        bx -= gap + fit_w;
        let fit_btn_rect = egui::Rect::from_min_size(egui::pos2(bx, by), egui::vec2(fit_w, 28.0));
        bx -= gap + zoom_w;
        let zoom_rect = egui::Rect::from_min_size(egui::pos2(bx, by), egui::vec2(zoom_w, 28.0));

        painter.rect(
            zoom_rect,
            egui::Rounding::same(14.0),
            chip_fill,
            chip_stroke,
        );
        painter.text(
            zoom_rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{:.0}%", self.zoom * 100.0),
            egui::FontId::monospace(10.5),
            TEXT_SEC,
        );

        let split_resp = ui
            .put(
                split_rect,
                egui::Button::new(
                    egui::RichText::new("Split")
                        .size(12.0)
                        .color(if self.split_view { WHITE } else { TEXT_SEC }),
                )
                .fill(if self.split_view {
                    active_fill
                } else {
                    chip_fill
                })
                .stroke(if self.split_view {
                    egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 44),
                    )
                } else {
                    chip_stroke
                })
                .rounding(egui::Rounding::same(14.0))
                .min_size(split_rect.size()),
            )
            .on_hover_text("Compare source and render");
        if split_resp.clicked() {
            self.split_view = !self.split_view;
        }

        let fit_resp = ui
            .put(
                fit_btn_rect,
                egui::Button::new(egui::RichText::new("Fit").size(12.0).color(TEXT_SEC))
                    .fill(chip_fill)
                    .stroke(chip_stroke)
                    .rounding(egui::Rounding::same(14.0))
                    .min_size(fit_btn_rect.size()),
            )
            .on_hover_text("Reset zoom and pan");
        if fit_resp.clicked() {
            self.zoom = 1.0;
            self.pan = egui::Vec2::ZERO;
        }

        // ---- stage interactions ----
        let bg = ui.interact(
            stage,
            ui.id().with("viewport"),
            egui::Sense::click_and_drag(),
        );
        let pointer = ctx.pointer_interact_pos();
        let over_controls = pointer.is_some_and(|p| {
            split_rect.contains(p) || fit_btn_rect.contains(p) || zoom_rect.contains(p)
        });
        if !over_controls {
            if bg.drag_started() {
                self.drag_start = Some(pointer.unwrap_or_else(|| stage.center()));
                self.drag_start_pan = self.pan;
            }
            let delta = bg.drag_delta();
            if delta != egui::Vec2::ZERO {
                self.pan = self.drag_start_pan + delta;
            }
            if pointer.is_some_and(|p| stage.contains(p)) && self.preview.is_some() {
                let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
                if scroll != 0.0 {
                    self.zoom = (self.zoom * (scroll * 0.0035).exp()).clamp(0.25, 8.0);
                }
                if bg.dragged() {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                } else if bg.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::Grab);
                }
            }
        }

        let content = egui::Rect::from_min_max(
            egui::pos2(stage.left() + 32.0, stage.top() + 58.0),
            egui::pos2(stage.right() - 32.0, stage.bottom() - 30.0),
        );

        // ---- preview card ----
        if let Some(out) = &self.preview {
            let frame = &out.frame;
            let aspect = if matches!(self.config.source, Source::Image(_)) {
                self.source_aspect()
            } else {
                frame.cols.max(1) as f32 / frame.rows.max(1) as f32
            };
            let base = fit_rect(content, aspect);
            let card =
                egui::Rect::from_center_size(base.center() + self.pan, base.size() * self.zoom);

            // Soft shadow under the card.
            painter.rect_filled(
                card.translate(egui::vec2(0.0, 10.0)).expand(3.0),
                egui::Rounding::same(20.0),
                egui::Color32::from_black_alpha(60),
            );
            painter.rect_filled(
                card,
                egui::Rounding::same(14.0),
                egui::Color32::from_rgb(0x0B, 0x0B, 0x0D),
            );

            let split = self.split_view && self.source_color.is_some();
            let draw_rect = if split {
                let mid = card.center().x;
                let lcard = egui::Rect::from_min_max(card.min, egui::pos2(mid - 1.0, card.max.y));
                let rcard = egui::Rect::from_min_max(egui::pos2(mid + 1.0, card.top()), card.max);
                let clipped_l = painter.with_clip_rect(lcard);
                clipped_l.rect_filled(
                    lcard,
                    egui::Rounding::same(14.0),
                    egui::Color32::from_rgb(0x0B, 0x0B, 0x0D),
                );
                painter.with_clip_rect(rcard).rect_filled(
                    rcard,
                    egui::Rounding::same(0.0),
                    egui::Color32::from_rgb(0x0B, 0x0B, 0x0D),
                );
                if let Some(color) = &self.source_color {
                    let src = fit_rect(lcard, self.source_aspect());
                    self.paint_source_blocks(&clipped_l, src, color);
                    draw_tag(
                        &clipped_l,
                        lcard.left_top() + egui::vec2(10.0, 10.0),
                        false,
                        "SOURCE",
                        TEXT_SEC,
                    );
                }
                let right_fit = fit_rect(rcard, aspect);
                // animated divider
                let mut yy = card.top() + 14.0;
                let mut i = 0;
                while yy < card.bottom() - 14.0 {
                    let t = i as f32 / 26.0;
                    let col = fx::hsv((t * 0.8 - time * 0.14).rem_euclid(1.0), 0.7, 1.0);
                    painter.line_segment(
                        [
                            egui::pos2(mid, yy),
                            egui::pos2(mid, (yy + 9.0).min(card.bottom() - 14.0)),
                        ],
                        egui::Stroke::new(2.0_f32, col),
                    );
                    yy += 16.0;
                    i += 1;
                }
                let handle = egui::Rect::from_center_size(card.center(), egui::vec2(34.0, 20.0));
                painter.rect(
                    handle,
                    egui::Rounding::same(10.0),
                    egui::Color32::from_rgb(0x1C, 0x1C, 0x20),
                    egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 46),
                    ),
                );
                painter.text(
                    handle.center(),
                    egui::Align2::CENTER_CENTER,
                    "◂ ▸",
                    egui::FontId::proportional(9.0),
                    WHITE,
                );
                right_fit
            } else {
                card
            };

            let canvas_col = egui::Color32::from_rgb(
                self.config.bg_color[0],
                self.config.bg_color[1],
                self.config.bg_color[2],
            );
            if split {
                painter.rect_filled(draw_rect, egui::Rounding::same(8.0), canvas_col);
                draw_tag(
                    &painter.with_clip_rect(draw_rect),
                    draw_rect.right_top() + egui::vec2(-10.0, 10.0),
                    true,
                    "ORION",
                    ACCENT,
                );
            } else {
                painter.rect_filled(card, egui::Rounding::same(14.0), canvas_col);
            }

            let clip = draw_rect.shrink(1.0);
            let cw = clip.width() / frame.cols.max(1) as f32;
            let ch = clip.height() / frame.rows.max(1) as f32;
            if cw > 0.0 && ch > 0.0 {
                let cell = cw.min(ch);
                let clipped = painter.with_clip_rect(clip);
                let font_size = (ch * 1.08).min(cw * 1.7).clamp(2.5, 64.0);
                let mono = egui::FontId::new(font_size, egui::FontFamily::Monospace);
                for g in &frame.glyphs {
                    if g.ch == ' ' {
                        continue;
                    }
                    let pos = clip.min + egui::vec2(g.x * cw, g.y * ch);
                    if !clip.expand(cell).contains(pos) {
                        continue;
                    }
                    clipped.text(
                        pos,
                        egui::Align2::CENTER_CENTER,
                        g.ch.to_string(),
                        mono.clone(),
                        self.color_from_fg(g.level),
                    );
                }
                for d in &frame.dots {
                    let pos = clip.min + egui::vec2(d.x * cw, d.y * ch);
                    if !clip.expand(cell).contains(pos) {
                        continue;
                    }
                    let r = (d.r * cell).max(0.4);
                    clipped.circle_filled(pos, r, self.color_from_fg(d.level));
                }
            }

            // Rotating border beam around the whole card.
            paint_beam(
                &painter,
                card,
                14.0,
                time,
                if self.dirty { 1.0 } else { 0.82 },
            );

            // Overlay: grid info chip (top-left of the stage).
            let info = format!(
                "grid {}x{} · {} glyphs · {} dots · {:.1} ms",
                frame.cols, frame.rows, out.chars, out.dots, out.render_ms
            );
            let galley =
                ctx.fonts(|f| f.layout_no_wrap(info, egui::FontId::monospace(10.5), TEXT_SEC));
            let info_rect = egui::Rect::from_min_size(
                egui::pos2(stage.left() + 14.0, stage.top() + 14.0),
                galley.size() + egui::vec2(20.0, 11.0),
            );
            painter.rect(
                info_rect,
                egui::Rounding::same(10.0),
                chip_fill,
                chip_stroke,
            );
            painter.galley(info_rect.min + egui::vec2(10.0, 5.5), galley, TEXT_SEC);
        }

        // ---- empty drop zone ----
        if self.preview.is_none() {
            let zone = content.shrink(20.0);
            paint_dashed_outline(
                &painter,
                zone,
                16.0,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 34),
                6,
                1.5,
            );
            let c = zone.center();
            let orb = c - egui::vec2(0.0, 82.0);
            paint_glow(&painter, orb, 70.0, ACCENT, 0.26);
            painter.circle_stroke(orb, 26.0, egui::Stroke::new(1.5_f32, ACCENT));
            painter.circle_filled(orb, 4.5, ACCENT);
            painter.text(
                c - egui::vec2(0.0, 6.0),
                egui::Align2::CENTER_CENTER,
                "Drop an image to begin",
                egui::FontId::proportional(21.0),
                WHITE,
            );
            painter.text(
                c + egui::vec2(0.0, 22.0),
                egui::Align2::CENTER_CENTER,
                "PNG · JPG · WebP · BMP · GIF   —   or press ⌘O to import",
                egui::FontId::proportional(12.5),
                TEXT_SEC,
            );
            let btn_rect =
                egui::Rect::from_center_size(c + egui::vec2(0.0, 72.0), egui::vec2(150.0, 36.0));
            let resp = ui.put(
                btn_rect,
                egui::Button::new(
                    egui::RichText::new("Import image")
                        .size(13.0)
                        .color(egui::Color32::from_rgb(0x12, 0x12, 0x12)),
                )
                .fill(egui::Color32::from_rgb(0xF2, 0xF2, 0xF2))
                .stroke(egui::Stroke::NONE)
                .rounding(egui::Rounding::same(18.0))
                .min_size(btn_rect.size()),
            );
            if resp.clicked() {
                self.pick_and_load();
            }
        }

        // ---- drag-over overlay ----
        let hovering_files = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if hovering_files {
            let overlay = stage.shrink(10.0);
            painter.rect_filled(
                overlay,
                egui::Rounding::same(14.0),
                egui::Color32::from_rgba_unmultiplied(0x3B, 0x82, 0xF6, 26),
            );
            paint_dashed_outline(&painter, overlay, 14.0, ACCENT, 5, 2.0);
            painter.text(
                stage.center(),
                egui::Align2::CENTER_CENTER,
                "Release to import",
                egui::FontId::proportional(22.0),
                WHITE,
            );
        }
    }

    /// Draw floating toast cards in the top-right of the window.
    fn paint_toasts(&self, ctx: &egui::Context) {
        if self.toasts.is_empty() {
            return;
        }
        let screen = ctx.screen_rect();
        let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("orion-toasts"));
        let painter = ctx.layer_painter(layer);
        let mut y = 56.0 + 66.0;
        for toast in self.toasts.iter().rev().take(4) {
            let remaining = toast
                .expires_at
                .saturating_duration_since(Instant::now())
                .as_secs_f32();
            let alpha = (remaining / 0.35).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let font = egui::FontId::proportional(12.5);
            let text_color = WHITE.linear_multiply(alpha);
            let galley = ctx.fonts(|f| f.layout_no_wrap(toast.text.clone(), font, text_color));
            let pad = egui::vec2(14.0, 9.0);
            let size = galley.size() + pad * 2.0;
            let rect =
                egui::Rect::from_min_size(egui::pos2(screen.right() - size.x - 20.0, y), size);
            let fill =
                egui::Color32::from_rgba_unmultiplied(0x1F, 0x1F, 0x1F, (245.0 * alpha) as u8);
            let stroke = egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, (38.0 * alpha) as u8),
            );
            painter.rect(rect, egui::Rounding::same(12.0), fill, stroke);
            // accent bullet
            painter.circle_filled(
                egui::pos2(rect.left() + 10.0, rect.center().y),
                2.4,
                ACCENT.linear_multiply(alpha),
            );
            painter.galley(
                egui::pos2(rect.left() + 18.0, rect.top() + pad.y),
                galley,
                text_color,
            );
            y += size.y + 8.0;
        }
    }

    fn bottom_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
            let dot_col = if self.dirty {
                ACCENT
            } else {
                egui::Color32::from_rgb(0x6E, 0xD6, 0x8C)
            };
            ui.painter().circle_filled(dot_rect.center(), 2.2, dot_col);
            ui.label(egui::RichText::new(&self.status).size(11.5).color(TEXT_SEC));
            if self.exporting {
                ui.label(egui::RichText::new("exporting…").size(11.0).color(ACCENT));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(concat!("ORION v", env!("CARGO_PKG_VERSION")))
                        .size(10.5)
                        .color(TEXT_MUTED),
                );
                let src = if self.source_image.is_some() {
                    "image source"
                } else {
                    "procedural source"
                };
                ui.label(egui::RichText::new(src).size(10.5).color(TEXT_MUTED));
            });
        });
    }
}

/// Pill-shaped button used in the top bar, panels and preset list.
fn pill_button(ui: &mut egui::Ui, label: &str, active: bool, primary: bool) -> egui::Response {
    let font = egui::FontId::proportional(13.0);
    let probe = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), WHITE);
    let size = egui::vec2((probe.size().x + 26.0).max(44.0), 32.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = response.hovered();
    let p = ui.painter();
    if primary {
        let fill = if hovered {
            egui::Color32::from_rgb(0xFF, 0xFF, 0xFF)
        } else {
            egui::Color32::from_rgb(0xF0, 0xF0, 0xF0)
        };
        p.rect_filled(rect, egui::Rounding::same(16.0), fill);
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font,
            egui::Color32::from_rgb(0x12, 0x12, 0x12),
        );
    } else {
        let fill = if active {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 28)
        } else if hovered {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 16)
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 6)
        };
        let stroke = if active {
            egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 32),
            )
        } else {
            egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10),
            )
        };
        p.rect(rect, egui::Rounding::same(16.0), fill, stroke);
        let col = if active || hovered {
            WHITE
        } else {
            egui::Color32::from_rgb(0xD2, 0xD2, 0xD2)
        };
        p.text(rect.center(), egui::Align2::CENTER_CENTER, label, font, col);
    }
    response
}

/// Small monospace stat pill.
fn chip(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let font = egui::FontId::monospace(10.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font, TEXT_SEC);
    let size = galley.size() + egui::vec2(18.0, 9.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(
        rect,
        egui::Rounding::same(20.0),
        egui::Color32::from_rgba_unmultiplied(255, 255, 255, 7),
        egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10),
        ),
    );
    ui.painter()
        .galley(rect.min + egui::vec2(9.0, 4.5), galley, TEXT_SEC);
    resp
}

/// Studio accordion section: custom header (chevron, title, index) + body.
fn section(
    ui: &mut egui::Ui,
    id_salt: &str,
    index: &str,
    title: &str,
    default_open: bool,
    add_body: impl FnOnce(&mut egui::Ui),
) {
    let id = ui.make_persistent_id(id_salt);
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        id,
        default_open,
    );
    let open = state.is_open();
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 30.0), egui::Sense::click());
    let hovered = resp.hovered();
    let p = ui.painter();
    if hovered {
        p.rect_filled(
            rect,
            egui::Rounding::same(8.0),
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 7),
        );
    }
    // chevron
    let c = egui::pos2(rect.left() + 10.0, rect.center().y);
    let col = if open || hovered { WHITE } else { TEXT_SEC };
    let s = 3.6;
    if open {
        p.line_segment(
            [c + egui::vec2(-s, -s * 0.5), c + egui::vec2(0.0, s * 0.6)],
            egui::Stroke::new(1.5_f32, col),
        );
        p.line_segment(
            [c + egui::vec2(0.0, s * 0.6), c + egui::vec2(s, -s * 0.5)],
            egui::Stroke::new(1.5_f32, col),
        );
    } else {
        p.line_segment(
            [c + egui::vec2(-s * 0.5, -s), c + egui::vec2(s * 0.6, 0.0)],
            egui::Stroke::new(1.5_f32, col),
        );
        p.line_segment(
            [c + egui::vec2(s * 0.6, 0.0), c + egui::vec2(-s * 0.5, s)],
            egui::Stroke::new(1.5_f32, col),
        );
    }
    p.text(
        rect.left_center() + egui::vec2(24.0, 0.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(13.0),
        col,
    );
    p.text(
        rect.right_center() - egui::vec2(6.0, 0.0),
        egui::Align2::RIGHT_CENTER,
        index,
        egui::FontId::monospace(9.5),
        TEXT_MUTED,
    );
    if resp.clicked() {
        state.toggle(ui);
    }
    state.show_body_unindented(ui, |ui| {
        ui.add_space(6.0);
        ui.spacing_mut().item_spacing.y = 7.0;
        add_body(ui);
        ui.add_space(8.0);
    });
    // hairline separator
    let r = ui.available_rect_before_wrap();
    ui.painter().line_segment(
        [r.left_top(), egui::pos2(r.right(), r.top())],
        egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 8),
        ),
    );
    ui.add_space(5.0);
}

/// Fit a rectangle of the given aspect ratio inside `area`, centered.
fn fit_rect(area: egui::Rect, aspect: f32) -> egui::Rect {
    if !aspect.is_finite() || aspect <= 0.0 || area.width() <= 0.0 || area.height() <= 0.0 {
        return area;
    }
    let area_aspect = area.width() / area.height();
    let size = if area_aspect > aspect {
        egui::vec2(area.height() * aspect, area.height())
    } else {
        egui::vec2(area.width(), area.width() / aspect)
    };
    egui::Rect::from_center_size(area.center(), size)
}

/// Tiny floating label tag drawn inside the preview card.
fn draw_tag(
    painter: &egui::Painter,
    corner: egui::Pos2,
    right_aligned: bool,
    text: &str,
    color: egui::Color32,
) {
    let galley = painter.layout_no_wrap(text.to_string(), egui::FontId::monospace(9.5), color);
    let size = galley.size() + egui::vec2(14.0, 8.0);
    let rect = if right_aligned {
        egui::Rect::from_min_size(egui::pos2(corner.x - size.x, corner.y), size)
    } else {
        egui::Rect::from_min_size(corner, size)
    };
    painter.rect(
        rect,
        egui::Rounding::same(8.0),
        egui::Color32::from_rgba_unmultiplied(10, 10, 12, 175),
        egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22),
        ),
    );
    painter.galley(rect.min + egui::vec2(7.0, 4.0), galley, color);
}

fn style_label(style: Style) -> &'static str {
    match style {
        Style::Ascii => "Classic ASCII",
        Style::Halftone => "Halftone",
        Style::Dither => "Dither",
        Style::DotGridWarp => "Dot-Grid Warp",
        Style::Braille => "Braille",
        Style::LineArt => "Line Art",
        Style::DotMatrixText => "Dot-Matrix Text",
    }
}

fn charset_label(cs: orion_core::config::CharSet) -> &'static str {
    match cs {
        orion_core::config::CharSet::Standard => "Standard",
        orion_core::config::CharSet::Dense => "Dense",
        orion_core::config::CharSet::Braille => "Braille",
        orion_core::config::CharSet::DotMatrix => "Dot-Matrix",
    }
}

/// Tiny xorshift64 for random seeds.
fn fastrand_u64() -> u64 {
    static SEED: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let mut s = SEED.fetch_add(1, Ordering::Relaxed);
    s ^= s << 13;
    s ^= s >> 7;
    s ^= s << 17;
    s.wrapping_add(0x6A09_7E33_6735_9631)
}
