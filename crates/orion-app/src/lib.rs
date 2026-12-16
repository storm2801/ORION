//! ORION desktop application — eframe/egui studio UI.
//! Dark editorial studio with real-time preview, worker-thread rendering,
//! cancel tokens, slider debounce, drag & drop, split view, presets, splash
//! screen, and wired exporters (SVG / HTML / GIF / ANSI / MP4 / WebM).

#![warn(clippy::all)]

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

use crate::theme::{apply_theme, ACCENT, BG, BORDER, TEXT_SEC, WHITE};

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

        let mut app = Self {
            config: Config::default(),
            source_image: None,
            source_color: None,
            source_path_display: String::new(),
            preview: None,
            split_view: false,
            zoom: 1.0,
            pan: egui::vec2(0.0, 0.0),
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
            splash: true,
            splash_start: Instant::now(),
        };
        app.request_render();
        app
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
                    "Render: {} ms | glifos={} puntos={}",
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
        self.set_dirty();
    }

    fn color_from_fg(&self, level: f32) -> egui::Color32 {
        let c = self.config.fg_color;
        let f = egui::Color32::from_rgb(c[0], c[1], c[2]);
        f.linear_multiply(level.clamp(0.0, 1.0))
    }

    /// Paint the source image as colored blocks on `rect` (no texture management).
    fn paint_source_blocks(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        color: &egui::ColorImage,
    ) {
        let cols = 40u32;
        let rows = 30u32;
        let sw = color.width() as f32;
        let sh = color.height() as f32;
        let cw = rect.width() / cols as f32;
        let ch = rect.height() / rows as f32;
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
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        rect.min + egui::vec2(cx as f32 * cw, cy as f32 * ch),
                        rect.min + egui::vec2((cx + 1) as f32 * cw, (cy + 1) as f32 * ch),
                    ),
                    0.0,
                    col,
                );
            }
        }
    }

    /// Splash screen: dot-matrix ORION logo on the brand background, fading in
    /// and out over ~2 seconds, then revealing the studio.
    fn splash(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let elapsed = self.splash_start.elapsed().as_secs_f32();
        // fade in 0.4s, hold 1.2s, fade out 0.4s
        let alpha = if elapsed < 0.4 {
            elapsed / 0.4
        } else if elapsed < 1.6 {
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
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, BG);

        // Dot-matrix ORION logo (matches header glyph).
        let patterns: &[&[u32; 5]] = &[
            &[0b11110, 0b10001, 0b10001, 0b10001, 0b11110], // O
            &[0b11110, 0b10000, 0b11110, 0b10000, 0b11110], // R
            &[0b10001, 0b10001, 0b10001, 0b10001, 0b11111], // I
            &[0b11110, 0b10001, 0b10001, 0b10001, 0b11110], // O
            &[0b11110, 0b10010, 0b10100, 0b11000, 0b11111], // N
        ];
        let dot: f32 = 12.0;
        let gap: f32 = 3.0;
        let row_h = dot + gap;
        let total_w = 5.0 * (5.0 * dot + 4.0 * gap + 20.0);
        let total_h = 5.0 * row_h;
        let cx = rect.center().x - total_w / 2.0;
        let cy = rect.center().y - total_h / 2.0 - 20.0;

        for (ci, pat) in patterns.iter().enumerate() {
            let ox = cx + ci as f32 * (5.0 * dot + 4.0 * gap + 20.0);
            for row in 0..5 {
                let bits = pat[row];
                for col in 0..5 {
                    if bits & (1 << (4 - col)) != 0 {
                        let pos =
                            egui::pos2(ox + col as f32 * (dot + gap), cy + row as f32 * row_h);
                        let colr = ACCENT.linear_multiply(alpha.clamp(0.0, 1.0));
                        painter.circle_filled(pos, dot / 2.0 * alpha, colr);
                    }
                }
            }
        }

        let title_color = WHITE.linear_multiply(alpha.clamp(0.0, 1.0));
        painter.text(
            egui::pos2(rect.center().x, cy + total_h + 40.0),
            egui::Align2::CENTER_CENTER,
            "ORION",
            egui::FontId::new(40.0, egui::FontFamily::Proportional),
            title_color,
        );

        let hint = "offline · dark editorial · generative art";
        let hint_col = TEXT_SEC.linear_multiply(alpha.clamp(0.0, 1.0));
        painter.text(
            egui::pos2(rect.center().x, rect.bottom() - 40.0),
            egui::Align2::CENTER_CENTER,
            hint,
            egui::FontId::new(14.0, egui::FontFamily::Monospace),
            hint_col,
        );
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
        let bottom_h = 34.0;
        let sidebar_w = 280.0;

        // ---- top bar ----
        egui::TopBottomPanel::top("top_bar")
            .min_height(top_h)
            .show(ctx, |ui| {
                self.top_bar(ui);
            });

        // ---- bottom bar ----
        egui::TopBottomPanel::bottom("bottom_bar")
            .min_height(bottom_h)
            .show(ctx, |ui| {
                self.bottom_bar(ui);
            });

        // ---- side + center ----
        egui::SidePanel::left("sidebar")
            .default_width(sidebar_w)
            .min_width(sidebar_w)
            .show(ctx, |ui| {
                self.sidebar(ui);
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            self.viewport(ui, ctx);
        });

        // prune toasts
        self.toasts.retain(|t| t.expires_at > Instant::now());
    }
}

impl OrionApp {
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.style_mut().spacing.item_spacing = egui::vec2(16.0, 0.0);
            self.logo(ui);
            ui.separator();

            ui.style_mut().spacing.button_padding = egui::vec2(10.0, 6.0);
            if ui.button("Import").clicked() {
                self.pick_and_load();
            }
            if ui.button("Presets").clicked() {
                self.preset_open = !self.preset_open;
            }
            if ui.button("Export").clicked() {
                self.export_current(ui.ctx());
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(format!("{:.0} FPS", self.fps));
                let ms = if self.fps > 0.0 {
                    1000.0 / self.fps
                } else {
                    0.0
                };
                ui.label(format!("{:.1} ms/frame", ms));
                ui.separator();
                ui.label(egui::RichText::new("ORION").color(WHITE).strong());
            });
        });
    }

    /// Dot-matrix ORION logo in the header.
    fn logo(&self, ui: &mut egui::Ui) {
        let patterns: &[&[u32; 5]] = &[
            &[0b11110, 0b10001, 0b10001, 0b10001, 0b11110], // O
            &[0b11110, 0b10000, 0b11110, 0b10000, 0b11110], // R
            &[0b10001, 0b10001, 0b10001, 0b10001, 0b11111], // I
            &[0b11110, 0b10001, 0b10001, 0b10001, 0b11110], // O
            &[0b11110, 0b10010, 0b10100, 0b11000, 0b11111], // N
        ];
        let dot: f32 = 5.0;
        let gap: f32 = 2.0;
        let row_h = dot + gap;
        let x = ui.cursor().min.x;
        let y = ui.cursor().min.y;
        for (ci, pat) in patterns.iter().enumerate() {
            let cx = x + ci as f32 * (5.0 * dot + 4.0 * gap + 10.0);
            for row in 0..5 {
                let bits = pat[row];
                for col in 0..5 {
                    if bits & (1 << (4 - col)) != 0 {
                        let pos = egui::pos2(cx + col as f32 * (dot + gap), y + row as f32 * row_h);
                        ui.painter().circle_filled(pos, dot / 2.0, ACCENT);
                    }
                }
            }
        }
        let total_w = 5.0 * (5.0 * dot + 4.0 * gap + 10.0);
        ui.advance_cursor_after_rect(egui::Rect::from_min_size(
            egui::pos2(x, y),
            egui::vec2(total_w, 5.0 * row_h),
        ));
        ui.label(
            egui::RichText::new("ORION")
                .color(WHITE)
                .strong()
                .size(18.0),
        );
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.heading("ORION");
            ui.separator();

            // 1. Source
            egui::CollapsingHeader::new("1. Source")
                .default_open(true)
                .show(ui, |ui| {
                    ui.label("Drop an image on the viewport or use Import.");
                    ui.horizontal(|ui| {
                        ui.label("Path:");
                        ui.text_edit_singleline(&mut self.source_path_display);
                        if ui.button("Open").clicked() && !self.source_path_display.is_empty() {
                            self.load_path(std::path::PathBuf::from(&self.source_path_display));
                        }
                    });
                    if self.source_image.is_some() {
                        ui.label("Procedural source is disabled while an image is loaded.");
                    }
                });

            // 2. Style
            egui::CollapsingHeader::new("2. Style")
                .default_open(true)
                .show(ui, |ui| {
                    let style_text = format!("{:?}", self.config.style);
                    egui::ComboBox::from_label("Style")
                        .selected_text(style_text)
                        .show_ui(ui, |ui| {
                            ui.set_min_width(120.0);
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
                            ui.selectable_value(&mut self.config.style, Style::Dither, "Dither");
                            ui.selectable_value(
                                &mut self.config.style,
                                Style::DotGridWarp,
                                "Dot-Grid Warp",
                            );
                            ui.selectable_value(&mut self.config.style, Style::Braille, "Braille");
                            ui.selectable_value(&mut self.config.style, Style::LineArt, "Line Art");
                            ui.selectable_value(
                                &mut self.config.style,
                                Style::DotMatrixText,
                                "Dot-Matrix Text",
                            );
                        });
                    ui.label("Grid:");
                    if ui
                        .add(egui::Slider::new(&mut self.config.cols, 10..=200).text("cols"))
                        .changed()
                    {
                        self.set_dirty();
                    }
                    if ui
                        .add(egui::Slider::new(&mut self.config.rows, 10..=120).text("rows"))
                        .changed()
                    {
                        self.set_dirty();
                    }
                });

            // 3. Image adjustments
            egui::CollapsingHeader::new("3. Image Adjustments")
                .default_open(true)
                .show(ui, |ui| {
                    self.image_adjusts(ui);
                });

            // 4. Warp / procedural
            egui::CollapsingHeader::new("4. Warp / Procedural")
                .default_open(true)
                .show(ui, |ui| {
                    self.warp_ui(ui);
                });

            // 5. Animation
            egui::CollapsingHeader::new("5. Animation")
                .default_open(true)
                .show(ui, |ui| {
                    self.animation_ui(ui);
                });

            // 6. 3D
            egui::CollapsingHeader::new("6. 3D")
                .default_open(true)
                .show(ui, |ui| {
                    self.camera_ui(ui);
                    ui.separator();
                    ui.label("Note: Path → 3D render (sphere). Image → 2D styles.");
                });

            // 7. Post-FX
            egui::CollapsingHeader::new("7. Post-FX")
                .default_open(true)
                .show(ui, |ui| {
                    self.post_ui(ui);
                });

            // 8. Export
            egui::CollapsingHeader::new("8. Export")
                .default_open(true)
                .show(ui, |ui| {
                    self.export_ui(ui);
                });

            // 9. Presets
            egui::CollapsingHeader::new("9. Presets")
                .default_open(self.preset_open)
                .show(ui, |ui| {
                    self.presets_ui(ui);
                });

            ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                ui.separator();
                ui.label(
                    egui::RichText::new("ORION · offline · dark editorial")
                        .size(10.0)
                        .color(TEXT_SEC),
                );
            });
        });
    }

    fn presets_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(format!("{} presets in assets/presets/", self.presets.len()));
        ui.separator();
        for preset in self.presets.clone() {
            ui.horizontal(|ui| {
                if ui.button(&preset.name).clicked() {
                    self.apply_preset(&preset);
                }
                ui.label(egui::RichText::new("apply").small().color(TEXT_SEC));
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Save current as:");
            let mut new_name = String::new();
            if ui.text_edit_singleline(&mut new_name).lost_focus() && !new_name.trim().is_empty() {
                self.save_current_as_preset(new_name.trim().to_string());
            }
            if ui.button("save").clicked() && !new_name.trim().is_empty() {
                self.save_current_as_preset(new_name.trim().to_string());
            }
        });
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
        ui.label("Format:");
        if ui.button("SVG static").clicked() {
            self.export_format = "svg".to_string();
            self.export_current(ui.ctx());
        }
        if ui.button("SVG animated").clicked() {
            self.export_format = "svg-animated".to_string();
            self.export_current(ui.ctx());
        }
        if ui.button("Interactive HTML").clicked() {
            self.export_format = "html".to_string();
            self.export_current(ui.ctx());
        }
        if ui.button("GIF").clicked() {
            self.export_format = "gif".to_string();
            self.export_current(ui.ctx());
        }
        if ui.button("ANSI terminal").clicked() {
            self.export_format = "ansi".to_string();
            self.export_current(ui.ctx());
        }
        if ui.button("MP4 (ffmpeg)").clicked() {
            self.export_format = "mp4".to_string();
            self.export_current(ui.ctx());
        }
        if ui.button("WebM (ffmpeg)").clicked() {
            self.export_format = "webm".to_string();
            self.export_current(ui.ctx());
        }
        if !self.export_status.is_empty() {
            ui.label(
                egui::RichText::new(&self.export_status)
                    .color(ACCENT)
                    .small(),
            );
        }
        if let Some((done, total)) = self.export_progress {
            ui.add(
                egui::ProgressBar::new(done as f32 / total.max(1) as f32)
                    .text(format!("{} / {}", done, total)),
            );
        }
    }

    /// Viewport: zoom/pan, split view, drag & drop, preview paint + overlay.
    fn viewport(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let rect = ui.available_rect_before_wrap();
        let response = ui.interact(
            rect,
            ui.id().with("viewport"),
            egui::Sense::click_and_drag(),
        );

        if response.drag_started() {
            self.drag_start = Some(response.hover_pos().unwrap_or(rect.center()));
            self.drag_start_pan = self.pan;
        }
        let drag = response.drag_delta();
        if drag != egui::Vec2::ZERO {
            self.pan = self.drag_start_pan + drag;
        }

        // zoom via wheel
        if response.hovered() {
            let scroll = ctx.input(|i| {
                let mut s = 0.0f32;
                for ev in &i.events {
                    if let egui::Event::MouseWheel { delta, .. } = ev {
                        s = delta.y;
                    }
                }
                s
            });
            if scroll != 0.0 {
                let factor = (-scroll * 0.002).exp();
                self.zoom = (self.zoom * factor).clamp(0.25, 8.0);
                self.set_dirty();
            }
        }

        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, BG);
        painter.rect_stroke(rect, 0.0, egui::Stroke::new(1.0_f32, BORDER));

        // split view: original image on left half
        if self.split_view {
            if let Some(color) = &self.source_color {
                let mid = rect.center().x;
                let left = egui::Rect::from_min_max(rect.min, egui::pos2(mid, rect.max.y));
                self.paint_source_blocks(painter, left, color);
                painter.line_segment(
                    [egui::pos2(mid, rect.top()), egui::pos2(mid, rect.bottom())],
                    egui::Stroke::new(1.0_f32, ACCENT),
                );
            }
        }

        // paint preview frame
        if let Some(out) = &self.preview {
            let frame = &out.frame;
            let draw_rect = if self.split_view {
                egui::Rect::from_min_max(egui::pos2(rect.center().x, rect.top()), rect.max)
            } else {
                rect
            };
            let cell_w = draw_rect.width() / frame.cols as f32;
            let cell_h = draw_rect.height() / frame.rows as f32;
            let origin = draw_rect.min + self.pan;

            for g in &frame.glyphs {
                let pos = origin + egui::vec2(g.x * cell_w, g.y * cell_h) * self.zoom;
                if !draw_rect.contains(pos) {
                    continue;
                }
                let mono = egui::FontId::new(12.0, egui::FontFamily::Monospace);
                let color = self.color_from_fg(g.level);
                painter.text(
                    pos,
                    egui::Align2::CENTER_CENTER,
                    g.ch.to_string(),
                    mono,
                    color,
                );
            }
            for d in &frame.dots {
                let pos = origin + egui::vec2(d.x * cell_w, d.y * cell_h) * self.zoom;
                if !draw_rect.contains(pos) {
                    continue;
                }
                let r = (d.r * cell_w.min(cell_h) * self.zoom).max(1.0);
                painter.circle_filled(pos, r, self.color_from_fg(d.level));
            }
        }

        // overlay: grid info
        if let Some(out) = &self.preview {
            let f = &out.frame;
            let txt = format!(
                "grid {}x{} · {} glyphs · {} dots · {:.1} ms",
                f.cols, f.rows, out.chars, out.dots, out.render_ms
            );
            let mono = egui::FontId::new(12.0, egui::FontFamily::Monospace);
            painter.text(
                egui::pos2(rect.left() + 8.0, rect.top() + 14.0),
                egui::Align2::LEFT_TOP,
                txt,
                mono,
                TEXT_SEC,
            );
        }

        // drop hint
        if self.source_image.is_none() && self.preview.is_none() {
            let center = rect.center();
            let body = egui::FontId::new(13.0, egui::FontFamily::Proportional);
            painter.text(
                center,
                egui::Align2::CENTER_CENTER,
                "Drop an image here\nor use Import",
                body,
                TEXT_SEC,
            );
        }
    }

    fn bottom_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&self.status).color(TEXT_SEC));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for toast in self.toasts.iter() {
                    ui.label(egui::RichText::new(&toast.text).color(ACCENT).small());
                }
                if self.exporting {
                    ui.label(egui::RichText::new("exporting…").color(ACCENT).small());
                }
                ui.label(
                    egui::RichText::new(concat!("ORION v", env!("CARGO_PKG_VERSION")))
                        .color(TEXT_SEC)
                        .small(),
                );
            });
        });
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
