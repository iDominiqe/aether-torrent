use std::path::Path;

use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke, Vec2};

use crate::{
    models::{EngineSnapshot, FilterCategory},
    theme::ThemePalette,
    ui::UiAction,
};

pub fn render_sidebar(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    snapshot: &EngineSnapshot,
    active_filter: &mut FilterCategory,
    download_dir: &Path,
    actions: &mut Vec<UiAction>,
) {
    egui::Panel::left("sidebar")
        .resizable(false)
        .exact_size(228.0)
        .frame(
            egui::Frame::new()
                .fill(palette.bg_sidebar)
                .stroke(Stroke::new(1.0, palette.border_subtle))
                .inner_margin(Margin::same(12)),
        )
        .show(ui, |ui| {
            ui.label(
                RichText::new("КАТЕГОРИИ")
                    .color(palette.text_secondary)
                    .size(11.0)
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

                let fill = if selected {
                    palette.accent_soft
                } else {
                    egui::Color32::TRANSPARENT
                };
                let stroke = if selected {
                    Stroke::new(1.0, palette.accent)
                } else {
                    Stroke::NONE
                };

                let resp = egui::Frame::new()
                    .fill(fill)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let text_color = if selected {
                                palette.accent
                            } else {
                                palette.text_primary
                            };
                            ui.label(
                                RichText::new(category.label())
                                    .color(text_color)
                                    .strong()
                                    .size(13.5),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(count.to_string())
                                            .color(palette.text_secondary)
                                            .size(12.0),
                                    );
                                },
                            );
                        });
                    })
                    .response
                    .interact(egui::Sense::click());

                if resp.clicked() {
                    *active_filter = category;
                }
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 8.0);

                // Session / DHT status indicator
                egui::Frame::new()
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(1.0, palette.border_subtle))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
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
                                (palette.success, "Трекеры активны (DHT выкл.)")
                            };
                            ui.label(RichText::new("●").color(dot_color).size(12.0));
                            ui.label(
                                RichText::new(status_text)
                                    .color(palette.text_secondary)
                                    .size(12.0),
                            );
                        });
                    });

                // Save directory box
                egui::Frame::new()
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(1.0, palette.border_subtle))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("ПАПКА СОХРАНЕНИЯ")
                                .color(palette.text_secondary)
                                .size(11.0)
                                .strong(),
                        );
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

                        ui.horizontal(|ui| {
                            if ui.small_button("Изменить...").clicked() {
                                actions.push(UiAction::PickDefaultDownloadDir);
                            }
                            if ui.small_button("Открыть").clicked() {
                                actions.push(UiAction::OpenFolder(download_dir.to_path_buf()));
                            }
                        });
                    });
            });
        });
}
