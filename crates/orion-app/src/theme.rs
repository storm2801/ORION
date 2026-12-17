//! ORION studio theme, ported from libraries.dev design tokens.
//!
//! Surfaces: `#121212` page, `#181818` cards, `#131313` stage. Controls are
//! translucent white pills (4% resting, 8% hover, 14% selected) with a single
//! blue CTA (`#0071fc`). Typography is Inter (regular/medium/semibold) plus
//! Roboto Mono for labels and stats.

use eframe::egui;
use std::sync::Arc;

/// Primary blue CTA (libraries.dev `--skill-btn secondary`).
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(0x00, 0x71, 0xFC);
/// Lighter blue used for small highlights / dark-theme accent.
pub const ACCENT_SOFT: egui::Color32 = egui::Color32::from_rgb(0x55, 0xCF, 0xFF);
/// Page background.
pub const BG: egui::Color32 = egui::Color32::from_rgb(0x12, 0x12, 0x12);
/// Card surface (gallery cards, panels).
pub const CARD: egui::Color32 = egui::Color32::from_rgb(0x18, 0x18, 0x18);
/// Inner stage behind the preview.
pub const STAGE: egui::Color32 = egui::Color32::from_rgb(0x13, 0x13, 0x13);
/// Raised / neutral button surface.
pub const RAISED: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x2A, 0x2A);
/// Titles.
pub const WHITE: egui::Color32 = egui::Color32::from_rgb(0xFB, 0xFB, 0xFB);
/// Secondary text.
pub const TEXT_SEC: egui::Color32 = egui::Color32::from_rgb(0xA3, 0xA3, 0xA3);
/// Subtle / hint text (`#767676` on libraries.dev).
pub const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(0x76, 0x76, 0x76);
/// Soft white hairline (`rgba(255,255,255,0.08)` over `#121212`).
pub const HAIRLINE: egui::Color32 = egui::Color32::from_rgba_premultiplied(20, 20, 20, 20);

/// Inter regular.
pub fn inter(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Proportional)
}

/// Inter medium (500), used for buttons, labels and brand wordmark.
pub fn inter_medium(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(Arc::from("InterMedium")))
}

/// Inter semibold (600), used for display headings.
pub fn inter_semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(Arc::from("InterSemiBold")))
}

/// Roboto Mono regular.
pub fn mono(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Monospace)
}

/// Install bundled fonts and the libraries.dev-style widget theme once.
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let faces: [(&str, &[u8]); 5] = [
        (
            "inter-regular",
            include_bytes!("../../../assets/fonts/Inter-Regular.ttf"),
        ),
        (
            "inter-medium",
            include_bytes!("../../../assets/fonts/Inter-Medium.ttf"),
        ),
        (
            "inter-semibold",
            include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"),
        ),
        (
            "roboto-mono",
            include_bytes!("../../../assets/fonts/RobotoMono-Regular.ttf"),
        ),
        (
            "roboto-mono-medium",
            include_bytes!("../../../assets/fonts/RobotoMono-Medium.ttf"),
        ),
    ];
    for (name, bytes) in faces {
        fonts
            .font_data
            .insert(name.to_owned(), egui::FontData::from_static(bytes));
    }
    // Keep the built-in fonts behind ours as glyph fallbacks.
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "inter-regular".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "roboto-mono".to_owned());
    fonts.families.insert(
        egui::FontFamily::Name(Arc::from("InterMedium")),
        vec!["inter-medium".to_owned(), "inter-regular".to_owned()],
    );
    fonts.families.insert(
        egui::FontFamily::Name(Arc::from("InterSemiBold")),
        vec![
            "inter-semibold".to_owned(),
            "inter-medium".to_owned(),
            "inter-regular".to_owned(),
        ],
    );
    fonts.families.insert(
        egui::FontFamily::Name(Arc::from("MonoMedium")),
        vec!["roboto-mono-medium".to_owned(), "roboto-mono".to_owned()],
    );
    ctx.set_fonts(fonts);

    apply_theme(ctx);
}

fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    style.visuals.dark_mode = true;
    style.visuals.override_text_color = Some(egui::Color32::from_rgb(0xD4, 0xD4, 0xD4));
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = CARD;
    style.visuals.window_stroke = egui::Stroke::new(1.0_f32, HAIRLINE);
    style.visuals.window_rounding = egui::Rounding::same(24.0);
    style.visuals.menu_rounding = egui::Rounding::same(14.0);
    style.visuals.extreme_bg_color = egui::Color32::from_rgb(0x0E, 0x0E, 0x0E);
    style.visuals.faint_bg_color = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 6);
    style.visuals.selection.bg_fill = ACCENT;
    style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
    style.visuals.hyperlink_color = ACCENT_SOFT;
    style.visuals.slider_trailing_fill = true;
    style.visuals.handle_shape = egui::style::HandleShape::Circle;
    style.visuals.popup_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 8.0),
        blur: 28.0,
        spread: 0.0,
        color: egui::Color32::from_black_alpha(120),
    };
    style.visuals.window_shadow = egui::epaint::Shadow {
        offset: egui::vec2(0.0, 12.0),
        blur: 36.0,
        spread: 0.0,
        color: egui::Color32::from_black_alpha(90),
    };

    // Non-interactive base.
    style.visuals.widgets.noninteractive.bg_fill = CARD;
    style.visuals.widgets.noninteractive.weak_bg_fill = CARD;
    style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, TEXT_SEC);
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, HAIRLINE);
    style.visuals.widgets.noninteractive.rounding = egui::Rounding::same(10.0);

    // Resting controls: 4% white translucent fill with a hairline ring.
    style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(0x26, 0x26, 0x26);
    style.visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(0x24, 0x24, 0x24);
    style.visuals.widgets.inactive.fg_stroke =
        egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(0xE6, 0xE6, 0xE6));
    style.visuals.widgets.inactive.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x2C, 0x2C, 0x2C));
    style.visuals.widgets.inactive.rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.inactive.expansion = 0.0;

    // Hovered controls.
    style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(0x30, 0x30, 0x30);
    style.visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(0x2E, 0x2E, 0x2E);
    style.visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.5_f32, WHITE);
    style.visuals.widgets.hovered.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x3A, 0x3A, 0x3A));
    style.visuals.widgets.hovered.rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.hovered.expansion = 0.0;

    // Pressed controls.
    style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(0x3C, 0x3C, 0x3C);
    style.visuals.widgets.active.weak_bg_fill = egui::Color32::from_rgb(0x3A, 0x3A, 0x3A);
    style.visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5_f32, WHITE);
    style.visuals.widgets.active.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x4A, 0x4A, 0x4A));
    style.visuals.widgets.active.rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.active.expansion = 0.0;

    // Open menus / combo boxes.
    style.visuals.widgets.open.bg_fill = egui::Color32::from_rgb(0x22, 0x22, 0x22);
    style.visuals.widgets.open.weak_bg_fill = egui::Color32::from_rgb(0x22, 0x22, 0x22);
    style.visuals.widgets.open.fg_stroke = egui::Stroke::new(1.5_f32, WHITE);
    style.visuals.widgets.open.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x3A, 0x3A, 0x3A));
    style.visuals.widgets.open.rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.open.expansion = 0.0;

    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(16.0);
    style.spacing.menu_margin = egui::Margin::same(8.0);
    style.spacing.indent = 0.0;
    style.spacing.interact_size.y = 28.0;
    style.spacing.slider_width = 138.0;
    style.spacing.slider_rail_height = 4.0;
    style.spacing.icon_width = 14.0;

    if let Some(f) = style.text_styles.get_mut(&egui::TextStyle::Heading) {
        f.size = 20.0;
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
}
