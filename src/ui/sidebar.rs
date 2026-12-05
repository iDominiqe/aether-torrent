use std::path::Path;

use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Stroke, Vec2};

use crate::{
    config::AppConfig,
    models::{EngineSnapshot, FilterCategory},
    theme::{ThemePalette, draw_toggle_switch},
    ui::UiAction,
};

pub fn render_sidebar(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    snapshot: &EngineSnapshot,
    active_filter: &mut FilterCategory,
    config: &AppConfig,
    actions: &mut Vec<UiAction>,
) {
    egui::Panel::left("sidebar")
        .resizable(false)
        .exact_size(236.0)
        .frame(
            egui::Frame::new()
                .fill(palette.bg_sidebar)
                .stroke(Stroke::new(1.0, palette.border_subtle))
                .inner_margin(Margin::same(14)),
        )
        .show(ui, |ui| {
            ui.label(
                RichText::new("ОБЗОР")
                    .color(palette.text_secondary)
                    .size(10.5)
                    .strong(),
            );
            ui.add_space(6.0);

            for category in FilterCategory::ALL_VARIANTS {
                let count = snapshot
                    .torrents
                    .iter()
                    .filter(|t| category.matches(t))
                    .count();
                let selected = *active_filter == category;

                let row_id = ui.make_persistent_id(("sidebar_cat", category.label()));
                let anim = ui.ctx().animate_bool_responsive(row_id, selected);

                let fill = Color32::from_rgba_unmultiplied(
                    palette.accent.r(),
                    palette.accent.g(),
                    palette.accent.b(),
                    (anim * 34.0) as u8,
                );
                let stroke = if selected {
                    Stroke::new(1.0, palette.accent.gamma_multiply(0.55))
                } else {
                    Stroke::NONE
                };

                let frame_resp = egui::Frame::new()
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let text_color = if selected {
                                palette.text_primary
                            } else {
                                palette.text_secondary
                            };
                            ui.label(
                                RichText::new(category.icon())
                                    .color(if selected {
                                        palette.accent
                                    } else {
                                        palette.text_secondary
                                    })
                                    .size(13.0),
                            );
                            ui.label(
                                RichText::new(category.label())
                                    .color(text_color)
                                    .strong()
                                    .size(13.0),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    egui::Frame::new()
                                        .fill(if selected {
                                            palette.accent.gamma_multiply(0.24)
                                        } else {
                                            palette.bg_input
                                        })
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(7, 2))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(count.to_string())
                                                    .color(if selected {
                                                        palette.accent
                                                    } else {
                                                        palette.text_secondary
                                                    })
                                                    .strong()
                                                    .size(11.0),
                                            );
                                        });
                                },
                            );
                        });
                    });

                // Glowing left accent indicator pill (like Image 1 / Image 3)
                if anim > 0.05 {
                    let r = frame_resp.response.rect;
                    let pill = Rect::from_min_max(
                        Pos2::new(r.left() + 1.0, r.top() + 7.0),
                        Pos2::new(r.left() + 4.0, r.bottom() - 7.0),
                    );
                    ui.painter().rect_filled(
                        pill,
                        CornerRadius::same(2),
                        palette.accent.gamma_multiply(anim),
                    );
                }

                if frame_resp.response.interact(egui::Sense::click()).clicked() {
                    *active_filter = category;
                }
            }

            ui.add_space(16.0);
            ui.label(
                RichText::new("ХРАНИЛИЩЕ")
                    .color(palette.text_secondary)
                    .size(10.5)
                    .strong(),
            );
            ui.add_space(6.0);

            render_storage_card(ui, palette, &config.download_dir, actions);

            // Bottom: Image-4 style Settings & Glass/Theme switches
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 8.0);

                // Network status indicator
                egui::Frame::new()
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(1.0, palette.border_subtle))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (dot_color, status_text) = if snapshot.init_error.is_some() {
                                (palette.danger, "Ошибка движка")
                            } else if !snapshot.ready {
                                (palette.warning, "Запуск сессии...")
                            } else if snapshot.dht_enabled {
                                (palette.success, "DHT и трекеры активны")
                            } else {
                                (palette.success, "Трекеры активны")
                            };
                            ui.label(RichText::new("●").color(dot_color).size(11.0));
                            ui.label(
                                RichText::new(status_text)
                                    .color(palette.text_secondary)
                                    .size(11.5),
                            );
                        });
                    });

                // Opacity slider when glass is active
                if config.glass_effect {
                    let mut opacity = config.glass_opacity;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Прозрачность")
                                .color(palette.text_secondary)
                                .size(11.5),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let slider = egui::Slider::new(&mut opacity, 0.52..=0.96)
                                .show_value(false)
                                .step_by(0.02);
                            if ui.add_sized([98.0, 16.0], slider).changed() {
                                actions.push(UiAction::SetGlassOpacity(opacity));
                            }
                        });
                    });
                }

                // Glass transparency toggle
                let mut glass_on = config.glass_effect;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Эффект стекла")
                            .color(palette.text_primary)
                            .size(12.5),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if draw_toggle_switch(ui, palette, &mut glass_on).changed() {
                            actions.push(UiAction::SetGlassEffect(glass_on));
                        }
                    });
                });

                // Dark theme toggle
                let mut dark_on = config.dark_mode;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Тёмная тема")
                            .color(palette.text_primary)
                            .size(12.5),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if draw_toggle_switch(ui, palette, &mut dark_on).changed() {
                            actions.push(UiAction::SetDarkMode(dark_on));
                        }
                    });
                });

                if ui
                    .button(RichText::new("⚙ Настройки...").color(palette.text_primary).size(12.5))
                    .clicked()
                {
                    actions.push(UiAction::OpenSettings);
                }

                ui.label(
                    RichText::new("ИНТЕРФЕЙС")
                        .color(palette.text_secondary)
                        .size(10.5)
                        .strong(),
                );
            });
        });
}

fn render_storage_card(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    download_dir: &Path,
    actions: &mut Vec<UiAction>,
) {
    egui::Frame::new()
        .fill(palette.bg_card)
        .stroke(Stroke::new(1.0, palette.border_subtle))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let dir_text = download_dir.display().to_string();
            ui.add(
                egui::Label::new(
                    RichText::new(&dir_text)
                        .color(palette.text_primary)
                        .size(12.0),
                )
                .truncate(),
            )
            .on_hover_text(dir_text);

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.small_button("Изменить...").clicked() {
                    actions.push(UiAction::PickDefaultDownloadDir);
                }
                if ui.small_button("Открыть").clicked() {
                    actions.push(UiAction::OpenFolder(download_dir.to_path_buf()));
                }
            });
        });
}
