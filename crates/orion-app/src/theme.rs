//! ORION dark studio theme (inspired by libraries.dev).

use eframe::egui;

use crate::fx;

/// ORION brand blue (render accent).
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(0x9A, 0xD4, 0xFF);
/// Page background.
pub const BG: egui::Color32 = egui::Color32::from_rgb(0x12, 0x12, 0x12);
/// Stage backdrop.
pub const STAGE: egui::Color32 = egui::Color32::from_rgb(0x17, 0x17, 0x17);
/// Control panel surface.
pub const PANEL: egui::Color32 = egui::Color32::from_rgb(0x1B, 0x1B, 0x1B);
/// Hairline borders.
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(0x27, 0x27, 0x27);
/// Title ink.
pub const WHITE: egui::Color32 = egui::Color32::from_rgb(0xFB, 0xFB, 0xFB);
/// Secondary text.
pub const TEXT_SEC: egui::Color32 = egui::Color32::from_rgb(0x97, 0x97, 0x97);
/// Tertiary / hint text.
pub const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(0x76, 0x76, 0x76);

/// Apply the ORION studio theme to an egui context.
pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    style.visuals.dark_mode = true;
    style.visuals.override_text_color = Some(egui::Color32::from_rgb(0xE6, 0xE6, 0xE6));
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = PANEL;
    style.visuals.window_stroke = egui::Stroke::new(1.0_f32, BORDER);
    style.visuals.window_rounding = egui::Rounding::same(16.0);
    style.visuals.menu_rounding = egui::Rounding::same(12.0);
    style.visuals.extreme_bg_color = egui::Color32::from_rgb(0x0E, 0x0E, 0x0E);
    style.visuals.faint_bg_color = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 6);
    style.visuals.selection.bg_fill = ACCENT;
    style.visuals.selection.stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x12, 0x12, 0x12));
    style.visuals.hyperlink_color = fx::hsv(0.58, 0.35, 1.0);
    style.visuals.slider_trailing_fill = true;
    style.visuals.handle_shape = egui::style::HandleShape::Circle;

    // Non-interactive base.
    style.visuals.widgets.noninteractive.bg_fill = PANEL;
    style.visuals.widgets.noninteractive.weak_bg_fill = PANEL;
    style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_SEC);
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.noninteractive.rounding = egui::Rounding::same(10.0);

    // Resting controls: subtle translucent fill, pill rounding.
    style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(0x2A, 0x2A, 0x2A);
    style.visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(0x20, 0x20, 0x20);
    style.visuals.widgets.inactive.fg_stroke =
        egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(0xD0, 0xD0, 0xD0));
    style.visuals.widgets.inactive.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x2C, 0x2C, 0x2C));
    style.visuals.widgets.inactive.rounding = egui::Rounding::same(10.0);

    // Hovered controls.
    style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(0x36, 0x3A, 0x42);
    style.visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(0x2A, 0x2A, 0x2A);
    style.visuals.widgets.hovered.fg_stroke =
        egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(0xF2, 0xF2, 0xF2));
    style.visuals.widgets.hovered.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x3A, 0x3A, 0x3A));
    style.visuals.widgets.hovered.rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.hovered.expansion = 0.0;

    // Pressed controls.
    style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(0x4A, 0x4E, 0x58);
    style.visuals.widgets.active.weak_bg_fill = egui::Color32::from_rgb(0x2E, 0x2E, 0x2E);
    style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5_f32, egui::Color32::WHITE);
    style.visuals.widgets.active.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x44, 0x44, 0x44));
    style.visuals.widgets.active.rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.active.expansion = 0.0;

    // Open menus / combo boxes.
    style.visuals.widgets.open.bg_fill = egui::Color32::from_rgb(0x2A, 0x2A, 0x2A);
    style.visuals.widgets.open.weak_bg_fill = egui::Color32::from_rgb(0x26, 0x26, 0x26);
    style.visuals.widgets.open.fg_stroke = egui::Stroke::new(1.5_f32, WHITE);
    style.visuals.widgets.open.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x3A, 0x3A, 0x3A));
    style.visuals.widgets.open.rounding = egui::Rounding::same(10.0);

    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.window_margin = egui::Margin::same(12.0);
    style.spacing.menu_margin = egui::Margin::same(8.0);
    style.spacing.indent = 0.0;
    style.spacing.interact_size.y = 28.0;
    style.spacing.slider_width = 132.0;
    style.spacing.slider_rail_height = 5.0;
    style.spacing.icon_width = 14.0;

    if let Some(f) = style.text_styles.get_mut(&egui::TextStyle::Heading) {
        f.size = 18.0;
    }
    if let Some(f) = style.text_styles.get_mut(&egui::TextStyle::Body) {
        f.size = 13.0;
    }
    if let Some(f) = style.text_styles.get_mut(&egui::TextStyle::Button) {
        f.size = 13.0;
    }
    if let Some(f) = style.text_styles.get_mut(&egui::TextStyle::Small) {
        f.size = 11.0;
    }
    if let Some(f) = style.text_styles.get_mut(&egui::TextStyle::Monospace) {
        f.size = 11.0;
        f.family = egui::FontFamily::Monospace;
    }

    ctx.set_style(style);
    ctx.request_repaint_after(std::time::Duration::from_millis(16));
}
