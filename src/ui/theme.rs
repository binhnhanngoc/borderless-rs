//! Modern dark/light gaming utility theme palette, egui visuals, and Windows font setup.

use crate::models::{AccentPreset, ThemeMode};
use eframe::egui::{self, Color32, CornerRadius, FontData, FontFamily, Stroke};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct ThemePalette {
    pub bg_base: Color32,
    pub bg_sidebar: Color32,
    pub bg_header: Color32,
    pub bg_card: Color32,
    pub bg_card_hover: Color32,
    pub bg_elevated: Color32,
    pub bg_input: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub accent_text: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub info: Color32,
    pub info_soft: Color32,
    pub is_dark: bool,
}

pub fn accent_swatch(preset: AccentPreset) -> Color32 {
    match preset {
        AccentPreset::Cyan => Color32::from_rgb(6, 182, 212),
        AccentPreset::Violet => Color32::from_rgb(139, 92, 246),
        AccentPreset::Emerald => Color32::from_rgb(16, 185, 129),
        AccentPreset::Amber => Color32::from_rgb(245, 158, 11),
        AccentPreset::Rose => Color32::from_rgb(244, 63, 94),
    }
}

impl ThemePalette {
    pub fn new(mode: ThemeMode, preset: AccentPreset) -> Self {
        let is_dark = matches!(mode, ThemeMode::Dark);
        let (accent, accent_hover, accent_text) = match (preset, is_dark) {
            (AccentPreset::Cyan, true) => (
                Color32::from_rgb(6, 182, 212),
                Color32::from_rgb(34, 211, 238),
                Color32::from_rgb(7, 16, 24),
            ),
            (AccentPreset::Cyan, false) => (
                Color32::from_rgb(8, 145, 178),
                Color32::from_rgb(6, 182, 212),
                Color32::WHITE,
            ),
            (AccentPreset::Violet, _) => (
                Color32::from_rgb(139, 92, 246),
                Color32::from_rgb(167, 139, 250),
                Color32::WHITE,
            ),
            (AccentPreset::Emerald, true) => (
                Color32::from_rgb(16, 185, 129),
                Color32::from_rgb(52, 211, 153),
                Color32::from_rgb(6, 24, 18),
            ),
            (AccentPreset::Emerald, false) => (
                Color32::from_rgb(5, 150, 105),
                Color32::from_rgb(16, 185, 129),
                Color32::WHITE,
            ),
            (AccentPreset::Amber, true) => (
                Color32::from_rgb(245, 158, 11),
                Color32::from_rgb(251, 191, 36),
                Color32::from_rgb(24, 15, 4),
            ),
            (AccentPreset::Amber, false) => (
                Color32::from_rgb(217, 119, 6),
                Color32::from_rgb(245, 158, 11),
                Color32::WHITE,
            ),
            (AccentPreset::Rose, _) => (
                Color32::from_rgb(244, 63, 94),
                Color32::from_rgb(251, 113, 133),
                Color32::WHITE,
            ),
        };

        let accent_soft = Color32::from_rgba_unmultiplied(
            accent.r(),
            accent.g(),
            accent.b(),
            if is_dark { 40 } else { 28 },
        );

        if is_dark {
            Self {
                bg_base: Color32::from_rgb(11, 14, 20),
                bg_sidebar: Color32::from_rgb(16, 21, 31),
                bg_header: Color32::from_rgb(14, 18, 27),
                bg_card: Color32::from_rgb(21, 27, 39),
                bg_card_hover: Color32::from_rgb(27, 35, 51),
                bg_elevated: Color32::from_rgb(24, 32, 48),
                bg_input: Color32::from_rgb(13, 18, 27),
                border_subtle: Color32::from_rgb(35, 46, 66),
                border_strong: Color32::from_rgb(54, 69, 96),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_secondary: Color32::from_rgb(148, 163, 184),
                text_muted: Color32::from_rgb(100, 116, 139),
                accent,
                accent_hover,
                accent_soft,
                accent_text,
                success: Color32::from_rgb(52, 211, 153),
                success_soft: Color32::from_rgba_unmultiplied(16, 185, 129, 36),
                warning: Color32::from_rgb(251, 191, 36),
                warning_soft: Color32::from_rgba_unmultiplied(245, 158, 11, 36),
                danger: Color32::from_rgb(251, 113, 133),
                danger_soft: Color32::from_rgba_unmultiplied(244, 63, 94, 36),
                info: Color32::from_rgb(96, 165, 250),
                info_soft: Color32::from_rgba_unmultiplied(59, 130, 246, 36),
                is_dark: true,
            }
        } else {
            Self {
                bg_base: Color32::from_rgb(242, 245, 250),
                bg_sidebar: Color32::from_rgb(231, 237, 245),
                bg_header: Color32::from_rgb(248, 250, 252),
                bg_card: Color32::WHITE,
                bg_card_hover: Color32::from_rgb(248, 250, 252),
                bg_elevated: Color32::WHITE,
                bg_input: Color32::from_rgb(238, 242, 247),
                border_subtle: Color32::from_rgb(213, 223, 236),
                border_strong: Color32::from_rgb(180, 195, 214),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_secondary: Color32::from_rgb(71, 85, 105),
                text_muted: Color32::from_rgb(148, 163, 184),
                accent,
                accent_hover,
                accent_soft,
                accent_text,
                success: Color32::from_rgb(5, 150, 105),
                success_soft: Color32::from_rgba_unmultiplied(16, 185, 129, 28),
                warning: Color32::from_rgb(217, 119, 6),
                warning_soft: Color32::from_rgba_unmultiplied(245, 158, 11, 28),
                danger: Color32::from_rgb(225, 29, 72),
                danger_soft: Color32::from_rgba_unmultiplied(244, 63, 94, 28),
                info: Color32::from_rgb(37, 99, 235),
                info_soft: Color32::from_rgba_unmultiplied(59, 130, 246, 26),
                is_dark: false,
            }
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, palette: &ThemePalette) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size = egui::vec2(32.0, 26.0);
    style.spacing.scroll.bar_width = 7.0;

    let mut visuals = if palette.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = palette.bg_base;
    visuals.window_fill = palette.bg_elevated;
    visuals.extreme_bg_color = palette.bg_input;
    visuals.faint_bg_color = palette.bg_card;
    visuals.code_bg_color = palette.bg_input;

    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.window_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.override_text_color = Some(palette.text_primary);

    visuals.selection.bg_fill = palette.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);

    visuals.widgets.noninteractive.bg_fill = palette.bg_card;
    visuals.widgets.noninteractive.weak_bg_fill = palette.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(7);

    visuals.widgets.inactive.bg_fill = palette.bg_elevated;
    visuals.widgets.inactive.weak_bg_fill = palette.bg_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = palette.bg_card_hover;
    visuals.widgets.hovered.weak_bg_fill = palette.bg_card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.2, palette.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = palette.accent_soft;
    visuals.widgets.active.weak_bg_fill = palette.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.2, palette.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, palette.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    visuals.widgets.open.bg_fill = palette.bg_card_hover;
    visuals.widgets.open.weak_bg_fill = palette.bg_card_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.open.corner_radius = CornerRadius::same(7);

    style.visuals = visuals;
    ctx.set_style(style);
}

pub fn install_fonts(ctx: &egui::Context) {
    #[cfg(windows)]
    {
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert("segoe_ui".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
                list.insert(0, "segoe_ui".to_owned());
            }
            ctx.set_fonts(fonts);
        }
    }
    #[cfg(not(windows))]
    let _ = ctx;
}
