use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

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
        .exact_size(214.0)
        .frame(
            egui::Frame::new()
                .fill(palette.bg_sidebar)
                .stroke(Stroke::new(1.0, palette.border_subtle))
                .inner_margin(Margin::symmetric(14, 16)),
        )
        .show(ui, |ui| {
            ui.label(
                RichText::new("ОБЗОР")
                    .color(palette.text_secondary)
                    .size(10.0)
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
                let prev_hover = ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>(row_id))
                    .unwrap_or(false);
                let anim = ui
                    .ctx()
                    .animate_bool_responsive(row_id, selected || prev_hover);

                let fill = Color32::from_rgba_unmultiplied(
                    palette.bg_card_selected.r(),
                    palette.bg_card_selected.g(),
                    palette.bg_card_selected.b(),
                    (anim * if selected { 215.0 } else { 110.0 }) as u8,
                );

                let frame_resp = egui::Frame::new()
                    .fill(fill)
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(10, 6))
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
                                    .color(text_color)
                                    .size(12.5),
                            );
                            ui.label(
                                RichText::new(category.label())
                                    .color(text_color)
                                    .size(12.5),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    egui::Frame::new()
                                        .fill(palette.track_bg)
                                        .corner_radius(CornerRadius::same(5))
                                        .inner_margin(Margin::symmetric(6, 1))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(count.to_string())
                                                    .color(if selected {
                                                        palette.accent
                                                    } else {
                                                        palette.text_secondary
                                                    })
                                                    .size(11.0),
                                            );
                                        });
                                },
                            );
                        });
                    });

                let interact = ui.interact(
                    frame_resp.response.rect,
                    ui.make_persistent_id(("sidebar_click", category.label())),
                    egui::Sense::click(),
                );
                ui.ctx()
                    .data_mut(|d| d.insert_temp(row_id, interact.hovered()));
                if interact.clicked() {
                    *active_filter = category;
                }
            }

            ui.add_space(18.0);
            ui.label(
                RichText::new("ПРОВОДНИК")
                    .color(palette.text_secondary)
                    .size(10.0)
                    .strong(),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("📂  Загрузки")
                                .color(palette.text_secondary)
                                .size(12.5),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                    )
                    .on_hover_text(config.download_dir.display().to_string())
                    .clicked()
                {
                    actions.push(UiAction::OpenFolder(config.download_dir.clone()));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("Изм.")
                        .on_hover_text("Выбрать папку сохранения по умолчанию")
                        .clicked()
                    {
                        actions.push(UiAction::PickDefaultDownloadDir);
                    }
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let (dot_color, status_text) = if snapshot.init_error.is_some() {
                    (palette.danger, "Ошибка движка")
                } else if !snapshot.ready {
                    (palette.warning, "Запуск сессии...")
                } else if snapshot.dht_enabled {
                    (palette.success, "DHT активен")
                } else {
                    (palette.success, "Трекеры активны")
                };
                ui.add_space(6.0);
                ui.label(RichText::new("●").color(dot_color).size(9.5));
                ui.label(
                    RichText::new(status_text)
                        .color(palette.text_secondary)
                        .size(11.5),
                );
            });

            // Bottom: faithful minimalist Settings & Switches (matching reference mockup)
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 9.0);

                // Dark theme toggle
                let mut dark_on = config.dark_mode;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("☾  Тёмная тема")
                            .color(palette.text_secondary)
                            .size(12.5),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if draw_toggle_switch(ui, palette, &mut dark_on).changed() {
                            actions.push(UiAction::SetDarkMode(dark_on));
                        }
                    });
                });

                // Opacity slider when glass is active
                if config.glass_effect {
                    let mut opacity = config.glass_opacity;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("    Плотность")
                                .color(palette.text_secondary)
                                .size(11.5),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let slider = egui::Slider::new(&mut opacity, 0.52..=0.96)
                                .show_value(false)
                                .step_by(0.02);
                            if ui.add_sized([86.0, 14.0], slider).changed() {
                                actions.push(UiAction::SetGlassOpacity(opacity));
                            }
                        });
                    });
                }

                // Glass transparency toggle
                let mut glass_on = config.glass_effect;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("◐  Прозрачность")
                            .color(palette.text_secondary)
                            .size(12.5),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if draw_toggle_switch(ui, palette, &mut glass_on).changed() {
                            actions.push(UiAction::SetGlassEffect(glass_on));
                        }
                    });
                });

                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("⚙  Настройки")
                                .color(palette.text_secondary)
                                .size(12.5),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                    )
                    .clicked()
                {
                    actions.push(UiAction::OpenSettings);
                }

                ui.label(
                    RichText::new("НАСТРОЙКИ")
                        .color(palette.text_secondary)
                        .size(10.0)
                        .strong(),
                );
            });
        });
}
