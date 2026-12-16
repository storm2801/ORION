//! ORION dark editorial theme.

use eframe::egui;

/// ORION brand blue (dot-matrix accent).
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(0x9A, 0xD4, 0xFF);
/// Dark editorial background.
pub const BG: egui::Color32 = egui::Color32::from_rgb(0x0A, 0x0A, 0x0C);
/// Panels.
pub const PANEL: egui::Color32 = egui::Color32::from_rgb(0x12, 0x12, 0x16);
/// Borders.
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(0x22, 0x22, 0x2A);
/// Secondary text.
pub const TEXT_SEC: egui::Color32 = egui::Color32::from_rgb(0x88, 0x88, 0x8F);
/// White for titles.
pub const WHITE: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xFF, 0xFF);

/// Apply the ORION dark editorial theme to an egui context.
pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    style.visuals.dark_mode = true;
    style.visuals.panel_fill = PANEL;
    style.visuals.window_fill = PANEL;
    style.visuals.window_stroke = egui::Stroke::new(1.0_f32, BORDER);
    style.visuals.selection.bg_fill = ACCENT;
    style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    style.visuals.faint_bg_color = PANEL;
    style.visuals.hyperlink_color = ACCENT;

    style.spacing.button_padding = egui::vec2(12.0, 8.0);
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.window_margin = egui::Margin::same(10.0);
    style.spacing.menu_margin = egui::Margin::same(8.0);
    style.spacing.indent = 20.0;

    style
        .text_styles
        .get_mut(&egui::TextStyle::Heading)
        .unwrap()
        .size = 22.0;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Body)
        .unwrap()
        .size = 13.0;
    style
        .text_styles
        .get_mut(&egui::TextStyle::Small)
        .unwrap()
        .size = 11.0;
    if let Some(f) = style.text_styles.get_mut(&egui::TextStyle::Monospace) {
        f.size = 12.0;
        f.family = egui::FontFamily::Monospace;
    }

    ctx.set_style(style);
    ctx.request_repaint_after(std::time::Duration::from_millis(16));
}
