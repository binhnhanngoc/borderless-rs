//! Reusable modern UI components and crisp vector icon painting.

use crate::ui::theme::ThemePalette;
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Sense, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    Apps,
    Star,
    StarFilled,
    Monitors,
    Activity,
    Settings,
    Borderless,
    Restore,
    Plus,
    Trash,
    Refresh,
    Sun,
    Moon,
    Play,
    Pause,
    Mute,
    Pin,
    Upload,
    Download,
    Check,
    Close,
    Search,
    Folder,
    More,
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, kind: IconKind, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.42;
    let stroke = Stroke::new(1.6, color);

    match kind {
        IconKind::Apps => {
            let g = s * 0.72;
            let gap = s * 0.18;
            let r = 1.5;
            painter.rect_stroke(
                Rect::from_min_max(Pos2::new(c.x - g - gap, c.y - g - gap), Pos2::new(c.x - gap * 0.2, c.y - gap * 0.2)),
                CornerRadius::same(r as u8),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(Pos2::new(c.x + gap * 0.2, c.y - g - gap), Pos2::new(c.x + g + gap, c.y - gap * 0.2)),
                CornerRadius::same(r as u8),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(Pos2::new(c.x - g - gap, c.y + gap * 0.2), Pos2::new(c.x - gap * 0.2, c.y + g + gap)),
                CornerRadius::same(r as u8),
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(Pos2::new(c.x + gap * 0.2, c.y + gap * 0.2), Pos2::new(c.x + g + gap, c.y + g + gap)),
                CornerRadius::same(r as u8),
                stroke,
                egui::StrokeKind::Middle,
            );
        }
        IconKind::Star | IconKind::StarFilled => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
                let rad = if i % 2 == 0 { s } else { s * 0.44 };
                pts.push(Pos2::new(c.x + rad * angle.cos(), c.y + rad * angle.sin()));
            }
            if matches!(kind, IconKind::StarFilled) {
                painter.add(egui::Shape::convex_polygon(pts.clone(), color, Stroke::NONE));
                // Paint inner star triangles smoothly using closed path stroke as well
                pts.push(pts[0]);
                painter.line(pts, Stroke::new(1.2, color));
            } else {
                pts.push(pts[0]);
                painter.line(pts, stroke);
            }
        }
        IconKind::Monitors => {
            let screen = Rect::from_center_size(Pos2::new(c.x, c.y - s * 0.14), Vec2::new(s * 1.9, s * 1.25));
            painter.rect_stroke(screen, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [Pos2::new(c.x, screen.bottom()), Pos2::new(c.x, c.y + s * 0.85)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.55, c.y + s * 0.85), Pos2::new(c.x + s * 0.55, c.y + s * 0.85)],
                stroke,
            );
        }
        IconKind::Activity => {
            let pts = vec![
                Pos2::new(c.x - s, c.y),
                Pos2::new(c.x - s * 0.45, c.y),
                Pos2::new(c.x - s * 0.15, c.y - s * 0.72),
                Pos2::new(c.x + s * 0.2, c.y + s * 0.68),
                Pos2::new(c.x + s * 0.5, c.y),
                Pos2::new(c.x + s, c.y),
            ];
            painter.line(pts, stroke);
        }
        IconKind::Settings => {
            for (i, y_off) in [-0.55_f32, 0.0, 0.55].iter().enumerate() {
                let y = c.y + s * y_off;
                painter.line_segment([Pos2::new(c.x - s, y), Pos2::new(c.x + s, y)], stroke);
                let knob_x = match i {
                    0 => c.x - s * 0.35,
                    1 => c.x + s * 0.35,
                    _ => c.x - s * 0.15,
                };
                painter.circle_filled(Pos2::new(knob_x, y), 2.3, color);
            }
        }
        IconKind::Borderless => {
            let d = s * 0.85;
            let arm = s * 0.45;
            // Four outward corners
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = Pos2::new(c.x + dx * d, c.y + dy * d);
                painter.line_segment([corner, Pos2::new(corner.x - dx * arm, corner.y)], stroke);
                painter.line_segment([corner, Pos2::new(corner.x, corner.y - dy * arm)], stroke);
            }
        }
        IconKind::Restore => {
            let r1 = Rect::from_center_size(Pos2::new(c.x - s * 0.15, c.y + s * 0.15), Vec2::splat(s * 1.15));
            painter.rect_stroke(r1, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            let r2 = Rect::from_center_size(Pos2::new(c.x + s * 0.22, c.y - s * 0.22), Vec2::splat(s * 1.15));
            painter.line_segment([r2.left_top(), r2.right_top()], stroke);
            painter.line_segment([r2.right_top(), r2.right_bottom()], stroke);
        }
        IconKind::Plus => {
            painter.line_segment([Pos2::new(c.x - s * 0.85, c.y), Pos2::new(c.x + s * 0.85, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.85), Pos2::new(c.x, c.y + s * 0.85)], stroke);
        }
        IconKind::Close => {
            let d = s * 0.72;
            painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], stroke);
            painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], stroke);
        }
        IconKind::Trash => {
            painter.line_segment([Pos2::new(c.x - s * 0.8, c.y - s * 0.55), Pos2::new(c.x + s * 0.8, c.y - s * 0.55)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.3, c.y - s * 0.82), Pos2::new(c.x + s * 0.3, c.y - s * 0.82)], stroke);
            let body = Rect::from_min_max(Pos2::new(c.x - s * 0.58, c.y - s * 0.55), Pos2::new(c.x + s * 0.58, c.y + s * 0.82));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
        }
        IconKind::Refresh => {
            let mut pts = Vec::new();
            for i in 0..=14 {
                let a = -0.3 + (i as f32 / 14.0) * (std::f32::consts::TAU * 0.78);
                pts.push(Pos2::new(c.x + s * 0.78 * a.cos(), c.y + s * 0.78 * a.sin()));
            }
            painter.line(pts, stroke);
            let tip = Pos2::new(c.x + s * 0.78, c.y - s * 0.25);
            painter.line_segment([tip, Pos2::new(tip.x - s * 0.42, tip.y - s * 0.08)], stroke);
            painter.line_segment([tip, Pos2::new(tip.x + s * 0.02, tip.y - s * 0.45)], stroke);
        }
        IconKind::Sun => {
            painter.circle_stroke(c, s * 0.45, stroke);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                painter.line_segment(
                    [
                        Pos2::new(c.x + s * 0.68 * a.cos(), c.y + s * 0.68 * a.sin()),
                        Pos2::new(c.x + s * 0.95 * a.cos(), c.y + s * 0.95 * a.sin()),
                    ],
                    stroke,
                );
            }
        }
        IconKind::Moon => {
            let mut pts = Vec::new();
            for i in 0..=12 {
                let a = 0.6 + (i as f32 / 12.0) * (std::f32::consts::PI * 1.35);
                pts.push(Pos2::new(c.x + s * 0.78 * a.cos(), c.y + s * 0.78 * a.sin()));
            }
            painter.line(pts, stroke);
        }
        IconKind::Play => {
            let pts = vec![
                Pos2::new(c.x - s * 0.5, c.y - s * 0.72),
                Pos2::new(c.x + s * 0.75, c.y),
                Pos2::new(c.x - s * 0.5, c.y + s * 0.72),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Pause => {
            let w = s * 0.34;
            let h = s * 1.35;
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x - s * 0.38, c.y), Vec2::new(w, h)), CornerRadius::same(1), color);
            painter.rect_filled(Rect::from_center_size(Pos2::new(c.x + s * 0.38, c.y), Vec2::new(w, h)), CornerRadius::same(1), color);
        }
        IconKind::Mute => {
            let body = vec![
                Pos2::new(c.x - s * 0.85, c.y - s * 0.32),
                Pos2::new(c.x - s * 0.35, c.y - s * 0.32),
                Pos2::new(c.x + s * 0.1, c.y - s * 0.75),
                Pos2::new(c.x + s * 0.1, c.y + s * 0.75),
                Pos2::new(c.x - s * 0.35, c.y + s * 0.32),
                Pos2::new(c.x - s * 0.85, c.y + s * 0.32),
            ];
            painter.line(body, stroke);
            painter.line_segment([Pos2::new(c.x + s * 0.38, c.y - s * 0.38), Pos2::new(c.x + s * 0.92, c.y + s * 0.38)], stroke);
            painter.line_segment([Pos2::new(c.x + s * 0.92, c.y - s * 0.38), Pos2::new(c.x + s * 0.38, c.y + s * 0.38)], stroke);
        }
        IconKind::Pin => {
            painter.circle_stroke(Pos2::new(c.x, c.y - s * 0.32), s * 0.42, stroke);
            painter.line_segment([Pos2::new(c.x, c.y + s * 0.1), Pos2::new(c.x, c.y + s * 0.92)], stroke);
        }
        IconKind::Upload => {
            painter.line_segment([Pos2::new(c.x, c.y + s * 0.45), Pos2::new(c.x, c.y - s * 0.72)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.72), Pos2::new(c.x - s * 0.45, c.y - s * 0.25)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.72), Pos2::new(c.x + s * 0.45, c.y - s * 0.25)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.78, c.y + s * 0.78), Pos2::new(c.x + s * 0.78, c.y + s * 0.78)], stroke);
        }
        IconKind::Download => {
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.72), Pos2::new(c.x, c.y + s * 0.45)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y + s * 0.45), Pos2::new(c.x - s * 0.45, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y + s * 0.45), Pos2::new(c.x + s * 0.45, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.78, c.y + s * 0.78), Pos2::new(c.x + s * 0.78, c.y + s * 0.78)], stroke);
        }
        IconKind::Check => {
            painter.line(
                vec![
                    Pos2::new(c.x - s * 0.72, c.y + s * 0.05),
                    Pos2::new(c.x - s * 0.15, c.y + s * 0.6),
                    Pos2::new(c.x + s * 0.82, c.y - s * 0.55),
                ],
                stroke,
            );
        }
        IconKind::Search => {
            let center = Pos2::new(c.x - s * 0.18, c.y - s * 0.18);
            painter.circle_stroke(center, s * 0.56, stroke);
            painter.line_segment(
                [Pos2::new(center.x + s * 0.4, center.y + s * 0.4), Pos2::new(c.x + s * 0.85, c.y + s * 0.85)],
                stroke,
            );
        }
        IconKind::Folder => {
            let r = Rect::from_min_max(Pos2::new(c.x - s * 0.85, c.y - s * 0.45), Pos2::new(c.x + s * 0.85, c.y + s * 0.68));
            painter.rect_stroke(r, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            painter.line_segment([Pos2::new(c.x - s * 0.85, c.y - s * 0.72), Pos2::new(c.x - s * 0.15, c.y - s * 0.72)], stroke);
        }
        IconKind::More => {
            for dx in [-0.55_f32, 0.0, 0.55] {
                painter.circle_filled(Pos2::new(c.x + s * dx, c.y), 1.6, color);
            }
        }
    }
}

pub fn toggle_switch(ui: &mut egui::Ui, on: &mut bool, palette: &ThemePalette) -> egui::Response {
    let desired = egui::vec2(38.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(response.id, *on);
        let bg = if *on {
            if response.hovered() {
                palette.accent_hover
            } else {
                palette.accent
            }
        } else if response.hovered() {
            palette.border_strong
        } else {
            palette.border_subtle
        };

        let radius = rect.height() * 0.5;
        ui.painter()
            .rect_filled(rect, CornerRadius::same(radius as u8), bg);
        let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how_on);
        let knob_color = if *on { palette.accent_text } else { palette.text_primary };
        ui.painter()
            .circle_filled(Pos2::new(knob_x, rect.center().y), radius - 3.0, knob_color);
    }

    response
}

pub fn pill_badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.0).strong().color(fg));
        });
}

pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    items: &[(T, &str)],
    palette: &ThemePalette,
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(palette.bg_input)
        .stroke(Stroke::new(1.0, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (val, label) in items {
                    let active = *current == *val;
                    let fill = if active {
                        palette.accent_soft
                    } else {
                        Color32::TRANSPARENT
                    };
                    let stroke = if active {
                        Stroke::new(1.0, palette.accent)
                    } else {
                        Stroke::NONE
                    };
                    let text_color = if active {
                        if palette.is_dark {
                            palette.accent_hover
                        } else {
                            palette.accent
                        }
                    } else {
                        palette.text_secondary
                    };
                    let btn = egui::Button::new(
                        egui::RichText::new(*label).size(12.0).strong().color(text_color),
                    )
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(6))
                    .min_size(Vec2::new(0.0, 24.0));
                    if ui.add(btn).clicked() && !active {
                        *current = *val;
                        changed = true;
                    }
                }
            });
        });
    changed
}

pub fn card_frame(palette: &ThemePalette, selected: bool) -> egui::Frame {
    let border = if selected {
        Stroke::new(1.4, palette.accent)
    } else {
        Stroke::new(1.0, palette.border_subtle)
    };
    let fill = if selected && palette.is_dark {
        Color32::from_rgb(24, 34, 50)
    } else {
        palette.bg_card
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(border)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
}

pub fn primary_button(ui: &mut egui::Ui, text: &str, palette: &ThemePalette) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(text)
                .size(12.5)
                .strong()
                .color(palette.accent_text),
        )
        .fill(palette.accent)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 28.0)),
    )
}

pub fn secondary_button(ui: &mut egui::Ui, text: &str, palette: &ThemePalette) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(text)
                .size(12.5)
                .color(palette.text_primary),
        )
        .fill(palette.bg_elevated)
        .stroke(Stroke::new(1.0, palette.border_strong))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 28.0)),
    )
}

pub fn danger_button(ui: &mut egui::Ui, text: &str, palette: &ThemePalette) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).size(12.5).strong().color(palette.danger))
            .fill(palette.danger_soft)
            .stroke(Stroke::new(1.0, palette.danger))
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 28.0)),
    )
}

pub fn icon_button(
    ui: &mut egui::Ui,
    kind: IconKind,
    tooltip: &str,
    active: bool,
    danger: bool,
    palette: &ThemePalette,
) -> egui::Response {
    let size = Vec2::splat(28.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let (bg, border, fg) = if danger {
            (
                if hovered { palette.danger_soft } else { Color32::TRANSPARENT },
                if hovered { Stroke::new(1.0, palette.danger) } else { Stroke::new(1.0, palette.border_subtle) },
                palette.danger,
            )
        } else if active {
            (
                palette.accent_soft,
                Stroke::new(1.0, palette.accent),
                if palette.is_dark { palette.accent_hover } else { palette.accent },
            )
        } else {
            (
                if hovered { palette.bg_card_hover } else { palette.bg_elevated },
                Stroke::new(1.0, if hovered { palette.border_strong } else { palette.border_subtle }),
                if hovered { palette.text_primary } else { palette.text_secondary },
            )
        };
        ui.painter()
            .rect(rect, CornerRadius::same(7), bg, border, egui::StrokeKind::Middle);
        paint_icon(ui.painter(), rect.shrink(5.0), kind, fg);
    }
    if tooltip.is_empty() {
        response
    } else {
        response.on_hover_text(tooltip)
    }
}

pub fn app_avatar(
    ui: &mut egui::Ui,
    texture: Option<&egui::TextureHandle>,
    fallback_name: &str,
    size: f32,
    palette: &ThemePalette,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    if let Some(tex) = texture {
        ui.painter().rect(
            rect,
            CornerRadius::same(8),
            palette.bg_input,
            Stroke::new(1.0, palette.border_subtle),
            egui::StrokeKind::Middle,
        );
        let img_rect = rect.shrink(3.0);
        ui.painter().image(
            tex.id(),
            img_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let hash = fallback_name
            .bytes()
            .fold(5381_u32, |acc, b| acc.wrapping_mul(33).wrapping_add(b as u32));
        let hues = [
            Color32::from_rgb(14, 116, 144),
            Color32::from_rgb(109, 40, 217),
            Color32::from_rgb(4, 120, 87),
            Color32::from_rgb(180, 83, 9),
            Color32::from_rgb(190, 18, 60),
            Color32::from_rgb(29, 78, 216),
        ];
        let tile_bg = hues[(hash as usize) % hues.len()];
        ui.painter().rect_filled(rect, CornerRadius::same(8), tile_bg);

        let initials: String = fallback_name
            .split(|c: char| !c.is_alphanumeric())
            .filter(|p| !p.is_empty())
            .take(2)
            .filter_map(|p| p.chars().next())
            .collect::<String>()
            .to_uppercase();
        let label = if initials.is_empty() {
            "?".to_string()
        } else {
            initials
        };
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional((size * 0.42).max(11.0)),
            Color32::WHITE,
        );
    }
}

pub fn keycap(ui: &mut egui::Ui, text: &str, palette: &ThemePalette) {
    egui::Frame::new()
        .fill(palette.bg_input)
        .stroke(Stroke::new(1.0, palette.border_strong))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text)
                    .size(11.0)
                    .monospace()
                    .strong()
                    .color(palette.text_primary),
            );
        });
}

pub fn status_dot(ui: &mut egui::Ui, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().circle_filled(rect.center(), size * 0.5, color);
    }
}
