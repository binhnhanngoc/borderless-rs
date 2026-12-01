//! Interactive Visual Multi-Monitor Map & Quick Resolution Presets.

use crate::core::ProcessWatcher;
use crate::models::{Favorite, FavoriteSize, ProcessDetails, Rect};
use crate::ui::theme::ThemePalette;
use crate::ui::widgets::{card_frame, pill_badge, primary_button, secondary_button};
use crate::win32::enumerate::get_window_rect;
use crate::win32::monitors::{super_size_rect, MonitorInfo};
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Sense, Stroke, Vec2};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitorSelection {
    Auto,
    SuperSize,
    Screen(Rect),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionPreset {
    pub label: String,
    pub rect: Rect,
}

fn centered_rect(bounds: Rect, width: i32, height: i32) -> Rect {
    let w = width.min(bounds.width).max(320);
    let h = height.min(bounds.height).max(200);
    let x = bounds.x + (bounds.width - w) / 2;
    let y = bounds.y + (bounds.height - h) / 2;
    Rect::new(x, y, w, h)
}

pub fn presets_for_monitor(bounds: Rect) -> Vec<ResolutionPreset> {
    let mut presets = Vec::new();

    for (w, h, tag) in [
        (1920, 1080, "1080p"),
        (2560, 1440, "1440p"),
        (2560, 1080, "21:9"),
        (3440, 1440, "21:9"),
        (1280, 720, "720p"),
    ] {
        if bounds.width >= w && bounds.height >= h {
            presets.push(ResolutionPreset {
                label: format!("{w}×{h} ({tag})"),
                rect: centered_rect(bounds, w, h),
            });
        }
    }

    let w85 = (bounds.width as f32 * 0.85).round() as i32;
    let h85 = (bounds.height as f32 * 0.85).round() as i32;
    presets.push(ResolutionPreset {
        label: format!("Centered 85% ({w85}×{h85})"),
        rect: centered_rect(bounds, w85, h85),
    });

    let half_w = bounds.width / 2;
    presets.push(ResolutionPreset {
        label: "Left Half".to_string(),
        rect: Rect::new(bounds.x, bounds.y, half_w, bounds.height),
    });
    presets.push(ResolutionPreset {
        label: "Right Half".to_string(),
        rect: Rect::new(bounds.x + half_w, bounds.y, bounds.width - half_w, bounds.height),
    });

    presets
}

pub fn render_monitor_canvas(
    ui: &mut egui::Ui,
    monitors: &[MonitorInfo],
    selected: &MonitorSelection,
    processes: &[ProcessDetails],
    palette: &ThemePalette,
    canvas_height: f32,
    show_auto_option: bool,
) -> Option<MonitorSelection> {
    let mut clicked_selection: Option<MonitorSelection> = None;

    let avail_w = ui.available_width().max(240.0);
    let (canvas_rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, canvas_height), Sense::hover());

    if ui.is_rect_visible(canvas_rect) {
        let painter = ui.painter_at(canvas_rect);
        painter.rect(
            canvas_rect,
            CornerRadius::same(10),
            palette.bg_input,
            Stroke::new(1.0, palette.border_subtle),
            egui::StrokeKind::Middle,
        );

        // Subtle grid dots/lines
        let step = 28.0;
        let grid_color = Color32::from_rgba_unmultiplied(
            palette.border_subtle.r(),
            palette.border_subtle.g(),
            palette.border_subtle.b(),
            90,
        );
        let mut gx = canvas_rect.left() + step;
        while gx < canvas_rect.right() {
            painter.line_segment(
                [Pos2::new(gx, canvas_rect.top()), Pos2::new(gx, canvas_rect.bottom())],
                Stroke::new(0.5, grid_color),
            );
            gx += step;
        }
        let mut gy = canvas_rect.top() + step;
        while gy < canvas_rect.bottom() {
            painter.line_segment(
                [Pos2::new(canvas_rect.left(), gy), Pos2::new(canvas_rect.right(), gy)],
                Stroke::new(0.5, grid_color),
            );
            gy += step;
        }

        let total_bounds = super_size_rect();
        if !total_bounds.is_empty() && !monitors.is_empty() {
            let inner = canvas_rect.shrink(14.0);
            let scale_x = inner.width() / total_bounds.width as f32;
            let scale_y = inner.height() / total_bounds.height as f32;
            let scale = scale_x.min(scale_y).max(0.01);

            let total_scaled_w = total_bounds.width as f32 * scale;
            let total_scaled_h = total_bounds.height as f32 * scale;
            let offset_x = inner.left() + (inner.width() - total_scaled_w) * 0.5;
            let offset_y = inner.top() + (inner.height() - total_scaled_h) * 0.5;

            let borderless_rects: Vec<Rect> = processes
                .iter()
                .filter(|p| p.made_borderless)
                .filter_map(|p| get_window_rect(p.hwnd))
                .collect();

            for (idx, m) in monitors.iter().enumerate() {
                let rx = offset_x + (m.bounds.x - total_bounds.x) as f32 * scale;
                let ry = offset_y + (m.bounds.y - total_bounds.y) as f32 * scale;
                let rw = (m.bounds.width as f32 * scale).max(32.0);
                let rh = (m.bounds.height as f32 * scale).max(24.0);
                let mrect = egui::Rect::from_min_size(Pos2::new(rx, ry), Vec2::new(rw, rh)).shrink(3.0);

                let resp = ui.interact(
                    mrect,
                    ui.id().with(("mon_tile", idx)),
                    Sense::click(),
                );
                let is_selected = matches!(selected, MonitorSelection::Screen(r) if *r == m.bounds)
                    || matches!(selected, MonitorSelection::SuperSize);

                if resp.clicked() {
                    clicked_selection = Some(MonitorSelection::Screen(m.bounds));
                }

                let fill = if is_selected {
                    palette.accent_soft
                } else if resp.hovered() {
                    palette.bg_card_hover
                } else {
                    palette.bg_card
                };
                let stroke = if is_selected {
                    Stroke::new(1.8, palette.accent)
                } else if resp.hovered() {
                    Stroke::new(1.2, palette.border_strong)
                } else {
                    Stroke::new(1.0, palette.border_subtle)
                };

                painter.rect(mrect, CornerRadius::same(7), fill, stroke, egui::StrokeKind::Middle);

                // Count borderless windows whose center falls inside this display
                let active_count = borderless_rects
                    .iter()
                    .filter(|wr| {
                        let cx = wr.x + wr.width / 2;
                        let cy = wr.y + wr.height / 2;
                        cx >= m.bounds.x
                            && cx < m.bounds.right()
                            && cy >= m.bounds.y
                            && cy < m.bounds.bottom()
                    })
                    .count();

                let label = format!("Display {}", idx + 1);
                let res_label = format!("{}×{}", m.bounds.width, m.bounds.height);
                painter.text(
                    Pos2::new(mrect.center().x, mrect.center().y - 8.0),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(12.5),
                    palette.text_primary,
                );
                painter.text(
                    Pos2::new(mrect.center().x, mrect.center().y + 8.0),
                    egui::Align2::CENTER_CENTER,
                    res_label,
                    egui::FontId::proportional(11.0),
                    palette.text_secondary,
                );

                if m.is_primary && mrect.width() > 60.0 {
                    painter.text(
                        Pos2::new(mrect.left() + 8.0, mrect.top() + 8.0),
                        egui::Align2::LEFT_TOP,
                        "PRIMARY",
                        egui::FontId::proportional(9.5),
                        if palette.is_dark { palette.accent_hover } else { palette.accent },
                    );
                }

                if active_count > 0 && mrect.width() > 60.0 {
                    painter.text(
                        Pos2::new(mrect.right() - 8.0, mrect.top() + 8.0),
                        egui::Align2::RIGHT_TOP,
                        format!("{active_count} active"),
                        egui::FontId::proportional(9.5),
                        palette.success,
                    );
                }
            }
        }
    }

    ui.add_space(6.0);
    let ss_rect = super_size_rect();
    ui.horizontal_wrapped(|ui| {
        if show_auto_option {
            let active = matches!(selected, MonitorSelection::Auto);
            let btn = egui::Button::new(
                egui::RichText::new("Auto (Current Window Monitor)")
                    .size(12.0)
                    .color(if active { palette.accent_text } else { palette.text_primary }),
            )
            .fill(if active { palette.accent } else { palette.bg_elevated })
            .stroke(Stroke::new(1.0, if active { palette.accent } else { palette.border_subtle }))
            .corner_radius(CornerRadius::same(7));
            if ui.add(btn).clicked() {
                clicked_selection = Some(MonitorSelection::Auto);
            }
        }

        let ss_active = matches!(selected, MonitorSelection::SuperSize);
        let ss_label = format!(
            "SuperSize! (Span All — {}×{})",
            ss_rect.width, ss_rect.height
        );
        let ss_btn = egui::Button::new(
            egui::RichText::new(ss_label)
                .size(12.0)
                .color(if ss_active { palette.accent_text } else { palette.text_primary }),
        )
        .fill(if ss_active { palette.accent } else { palette.bg_elevated })
        .stroke(Stroke::new(1.0, if ss_active { palette.accent } else { palette.border_subtle }))
        .corner_radius(CornerRadius::same(7));
        if ui.add(ss_btn).clicked() {
            clicked_selection = Some(MonitorSelection::SuperSize);
        }
    });

    clicked_selection
}

pub fn render_monitors_page(
    ui: &mut egui::Ui,
    monitors: &[MonitorInfo],
    processes: &[ProcessDetails],
    selected_target: &mut MonitorSelection,
    selected_hwnd: &mut Option<isize>,
    watcher: &Arc<ProcessWatcher>,
    palette: &ThemePalette,
) {
    // Normalize initial selection to primary monitor if Auto was passed to Monitors tab
    if matches!(selected_target, MonitorSelection::Auto) {
        if let Some(primary) = monitors.iter().find(|m| m.is_primary).or_else(|| monitors.first()) {
            *selected_target = MonitorSelection::Screen(primary.bounds);
        }
    }

    if selected_hwnd.is_none() || !processes.iter().any(|p| Some(p.hwnd) == *selected_hwnd) {
        *selected_hwnd = processes.first().map(|p| p.hwnd);
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        card_frame(palette, false).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Display Topology")
                        .size(14.5)
                        .strong()
                        .color(palette.text_primary),
                );
                pill_badge(
                    ui,
                    &format!("{} displays", monitors.len()),
                    palette.accent_soft,
                    if palette.is_dark { palette.accent_hover } else { palette.accent },
                );
            });
            ui.label(
                egui::RichText::new("Click any monitor or SuperSize! to target a display for borderless placement or resolution presets.")
                    .size(12.0)
                    .color(palette.text_secondary),
            );
            ui.add_space(6.0);

            if let Some(next) = render_monitor_canvas(
                ui,
                monitors,
                selected_target,
                processes,
                palette,
                190.0,
                false,
            ) {
                *selected_target = next;
            }
        });

        ui.add_space(10.0);

        let target_rect = match *selected_target {
            MonitorSelection::SuperSize => super_size_rect(),
            MonitorSelection::Screen(r) => r,
            MonitorSelection::Auto => monitors
                .first()
                .map(|m| m.bounds)
                .unwrap_or_else(|| Rect::new(0, 0, 1920, 1080)),
        };

        let selected_monitor = match *selected_target {
            MonitorSelection::Screen(r) => monitors.iter().find(|m| m.bounds == r),
            _ => None,
        };

        // Selected monitor info + target window quick apply
        card_frame(palette, false).show(ui, |ui| {
            ui.horizontal(|ui| {
                let title = if matches!(selected_target, MonitorSelection::SuperSize) {
                    "SuperSize! Combined Virtual Surface".to_string()
                } else if let Some(m) = selected_monitor {
                    m.display_label()
                } else {
                    "Selected Display".to_string()
                };
                ui.label(
                    egui::RichText::new(title)
                        .size(14.0)
                        .strong()
                        .color(palette.text_primary),
                );
                pill_badge(
                    ui,
                    &format!("{}×{} at ({}, {})", target_rect.width, target_rect.height, target_rect.x, target_rect.y),
                    palette.bg_input,
                    palette.text_secondary,
                );
            });

            if let Some(m) = selected_monitor {
                ui.label(
                    egui::RichText::new(format!(
                        "Work Area: {}×{} at ({}, {})",
                        m.work_area.width, m.work_area.height, m.work_area.x, m.work_area.y
                    ))
                    .size(12.0)
                    .color(palette.text_muted),
                );
            }

            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("Target Window:")
                        .size(12.5)
                        .color(palette.text_secondary),
                );
                let current_label = selected_hwnd
                    .and_then(|h| processes.iter().find(|p| p.hwnd == h))
                    .map(|p| p.display_string(false))
                    .unwrap_or_else(|| "No visible windows".to_string());

                egui::ComboBox::from_id_salt("monitor_target_window")
                    .selected_text(current_label)
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for p in processes {
                            ui.selectable_value(
                                selected_hwnd,
                                Some(p.hwnd),
                                p.display_string(false),
                            );
                        }
                    });

                let has_win = selected_hwnd.is_some();
                ui.add_enabled_ui(has_win, |ui| {
                    if primary_button(ui, "Send Borderless Here", palette).clicked() {
                        if let Some(hwnd) = *selected_hwnd {
                            watcher.remove_border_to_rect(hwnd, target_rect, None, true);
                        }
                    }
                    if secondary_button(ui, "Restore", palette).clicked() {
                        if let Some(hwnd) = *selected_hwnd {
                            watcher.restore_window_by_hwnd(hwnd);
                        }
                    }
                });
            });
        });

        ui.add_space(10.0);

        // Quick Resolution Presets card
        card_frame(palette, false).show(ui, |ui| {
            ui.label(
                egui::RichText::new("Quick Resolution Presets")
                    .size(14.0)
                    .strong()
                    .color(palette.text_primary),
            );
            ui.label(
                egui::RichText::new("Instantly apply a borderless centered or split-screen layout to the selected window on this display.")
                    .size(12.0)
                    .color(palette.text_secondary),
            );
            ui.add_space(8.0);

            let presets = presets_for_monitor(target_rect);
            let has_win = selected_hwnd.is_some();
            ui.add_enabled_ui(has_win, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for preset in presets {
                        let btn = egui::Button::new(
                            egui::RichText::new(&preset.label).size(12.0).color(palette.text_primary),
                        )
                        .fill(palette.bg_elevated)
                        .stroke(Stroke::new(1.0, palette.border_strong))
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(0.0, 28.0));

                        let resp = ui.add(btn).on_hover_text(format!(
                            "Pos ({}, {}), Size {}×{}",
                            preset.rect.x, preset.rect.y, preset.rect.width, preset.rect.height
                        ));
                        if resp.clicked() {
                            if let Some(hwnd) = *selected_hwnd {
                                let pd = processes.iter().find(|p| p.hwnd == hwnd);
                                let mut fav = Favorite::from_window(pd);
                                fav.size = FavoriteSize::SpecificSize;
                                fav.should_maximize = false;
                                fav.position_x = preset.rect.x;
                                fav.position_y = preset.rect.y;
                                fav.position_w = preset.rect.width;
                                fav.position_h = preset.rect.height;
                                watcher.remove_border_to_rect(hwnd, preset.rect, Some(fav), true);
                            }
                        }
                    }
                });
            });
        });

        // Subtle spacing at bottom
        ui.add_space(Margin::same(8).bottom as f32);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_fit_within_monitor_bounds_and_center_correctly() {
        let bounds = Rect::new(1920, 0, 2560, 1440);
        let presets = presets_for_monitor(bounds);
        assert!(presets.iter().any(|p| p.label.contains("1920×1080")));
        assert!(presets.iter().any(|p| p.label.contains("2560×1440")));
        assert!(presets.iter().any(|p| p.label == "Left Half"));
        assert!(presets.iter().any(|p| p.label == "Right Half"));

        let p1080 = presets
            .iter()
            .find(|p| p.label.contains("1920×1080"))
            .expect("1080p preset");
        assert_eq!(p1080.rect.x, 1920 + (2560 - 1920) / 2);
        assert_eq!(p1080.rect.y, (1440 - 1080) / 2);
        assert_eq!(p1080.rect.width, 1920);
        assert_eq!(p1080.rect.height, 1080);

        let left = presets.iter().find(|p| p.label == "Left Half").unwrap();
        let right = presets.iter().find(|p| p.label == "Right Half").unwrap();
        assert_eq!(left.rect.width + right.rect.width, bounds.width);
    }
}
