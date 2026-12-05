use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

use crate::{
    models::{
        EngineSnapshot, FilterCategory, TorrentItemView, TorrentStatusKind, format_bytes,
        format_eta, format_speed,
    },
    theme::ThemePalette,
    ui::UiAction,
};

pub fn render_torrent_list(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    snapshot: &EngineSnapshot,
    active_filter: FilterCategory,
    search_query: &str,
    selected_torrent_id: Option<usize>,
    actions: &mut Vec<UiAction>,
) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(palette.bg_window)
                .inner_margin(Margin::same(16)),
        )
        .show(ui, |ui| {
            if let Some(err) = &snapshot.init_error {
                egui::Frame::new()
                    .fill(Color32::from_rgba_premultiplied(127, 29, 29, 70))
                    .stroke(Stroke::new(1.0, palette.danger))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("Ошибка движка BitTorrent: {err}"))
                                .color(palette.danger)
                                .strong(),
                        );
                    });
                ui.add_space(10.0);
            }

            let needle = search_query.trim().to_lowercase();
            let filtered: Vec<&TorrentItemView> = snapshot
                .torrents
                .iter()
                .filter(|t| active_filter.matches(t))
                .filter(|t| {
                    if needle.is_empty() {
                        true
                    } else {
                        t.name.to_lowercase().contains(&needle)
                            || t.info_hash.to_lowercase().contains(&needle)
                    }
                })
                .collect();

            if snapshot.torrents.is_empty() {
                render_empty_state(ui, palette, snapshot.ready, actions);
                return;
            }

            if filtered.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new("Нет торрентов, подходящих под выбранный фильтр или поиск.")
                            .color(palette.text_secondary)
                            .size(14.5),
                    );
                });
                return;
            }

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
                    for torrent in filtered {
                        let is_selected = selected_torrent_id == Some(torrent.id);
                        render_torrent_card(ui, palette, torrent, is_selected, actions);
                    }
                });
        });
}

fn render_empty_state(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    ready: bool,
    actions: &mut Vec<UiAction>,
) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.22).max(24.0));
        egui::Frame::new()
            .fill(palette.bg_card)
            .stroke(Stroke::new(1.0, palette.border_subtle))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(28))
            .show(ui, |ui| {
                ui.set_max_width(480.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if ready {
                            "Список загрузок пока пуст"
                        } else {
                            "Запускаем BitTorrent-сессию..."
                        })
                        .color(palette.text_primary)
                        .strong()
                        .size(18.0),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Перетащите .torrent файл прямо в это окно, выберите файл кнопкой ниже или вставьте magnet-ссылку (Ctrl+V).",
                        )
                        .color(palette.text_secondary)
                        .size(13.5),
                    );
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        let btn = egui::Button::new(
                            RichText::new("Открыть .torrent файл")
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(palette.accent)
                        .corner_radius(CornerRadius::same(8));
                        if ui.add(btn).clicked() {
                            actions.push(UiAction::PickTorrentFile);
                        }
                        if ui.button("Добавить Magnet-ссылку").clicked() {
                            actions.push(UiAction::OpenAddMagnetModal);
                        }
                    });
                });
            });
    });
}

fn render_torrent_card(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    torrent: &TorrentItemView,
    is_selected: bool,
    actions: &mut Vec<UiAction>,
) {
    let fill = if is_selected {
        palette.bg_card_selected
    } else {
        palette.bg_card
    };
    let border = if is_selected {
        Stroke::new(1.5, palette.accent)
    } else {
        Stroke::new(1.0, palette.border_subtle)
    };

    let status_color = match torrent.status {
        TorrentStatusKind::Initializing => palette.warning,
        TorrentStatusKind::Downloading => palette.accent,
        TorrentStatusKind::Seeding => palette.success,
        TorrentStatusKind::Paused => palette.text_secondary,
        TorrentStatusKind::Error => palette.danger,
    };

    let card = egui::Frame::new()
        .fill(fill)
        .stroke(border)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Row 1: Title, status pill, and quick actions
            ui.horizontal(|ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&torrent.name)
                            .color(palette.text_primary)
                            .strong()
                            .size(14.5),
                    )
                    .truncate(),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("Удалить")
                        .on_hover_text("Удалить торрент или файлы с диска")
                        .clicked()
                    {
                        actions.push(UiAction::RequestDeleteTorrent {
                            id: torrent.id,
                            name: torrent.name.clone(),
                        });
                    }

                    if ui
                        .small_button("Папка")
                        .on_hover_text("Открыть папку сохранения в Проводнике")
                        .clicked()
                    {
                        actions.push(UiAction::OpenFolder(PathBuf::from(&torrent.output_folder)));
                    }

                    match torrent.status {
                        TorrentStatusKind::Paused | TorrentStatusKind::Error => {
                            if ui.small_button("▶ Старт").clicked() {
                                actions.push(UiAction::ResumeTorrent(torrent.id));
                            }
                        }
                        TorrentStatusKind::Initializing
                        | TorrentStatusKind::Downloading
                        | TorrentStatusKind::Seeding => {
                            if ui.small_button("⏸ Пауза").clicked() {
                                actions.push(UiAction::PauseTorrent(torrent.id));
                            }
                        }
                    }

                    // Status pill
                    egui::Frame::new()
                        .fill(status_color.gamma_multiply(0.16))
                        .stroke(Stroke::new(1.0, status_color.gamma_multiply(0.55)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(torrent.status.label())
                                    .color(status_color)
                                    .strong()
                                    .size(11.5),
                            );
                        });
                });
            });

            ui.add_space(6.0);

            // Row 2: Custom rounded progress bar + percentage
            ui.horizontal(|ui| {
                let pct_text = format!("{:.1}%", torrent.progress_fraction * 100.0);
                let bar_width = (ui.available_width() - 56.0).max(60.0);
                draw_progress_bar(ui, palette, bar_width, 8.0, torrent.progress_fraction, status_color);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(pct_text)
                            .color(palette.text_primary)
                            .strong()
                            .size(12.5),
                    );
                });
            });

            ui.add_space(4.0);

            // Row 3: Size, speeds, ETA, peers (or error detail)
            if let Some(err) = &torrent.error_message {
                ui.label(
                    RichText::new(format!("Причина: {err}"))
                        .color(palette.danger)
                        .size(12.0),
                );
            } else {
                ui.horizontal_wrapped(|ui| {
                    let size_str = if torrent.total_bytes > 0 {
                        format!(
                            "{} / {}",
                            format_bytes(torrent.progress_bytes),
                            format_bytes(torrent.total_bytes)
                        )
                    } else {
                        "Размер определяется...".to_string()
                    };
                    ui.label(
                        RichText::new(size_str)
                            .color(palette.text_secondary)
                            .size(12.0),
                    );

                    ui.label(RichText::new("•").color(palette.text_secondary).size(12.0));
                    ui.label(
                        RichText::new(format!("↓ {}", format_speed(torrent.download_speed_bps)))
                            .color(if torrent.download_speed_bps > 0 {
                                palette.success
                            } else {
                                palette.text_secondary
                            })
                            .size(12.0),
                    );

                    ui.label(
                        RichText::new(format!("↑ {}", format_speed(torrent.upload_speed_bps)))
                            .color(if torrent.upload_speed_bps > 0 {
                                palette.accent
                            } else {
                                palette.text_secondary
                            })
                            .size(12.0),
                    );

                    ui.label(RichText::new("•").color(palette.text_secondary).size(12.0));
                    let eta = format_eta(torrent.eta_seconds, torrent.status, torrent.finished);
                    ui.label(
                        RichText::new(format!("Осталось: {eta}"))
                            .color(palette.text_secondary)
                            .size(12.0),
                    );

                    ui.label(RichText::new("•").color(palette.text_secondary).size(12.0));
                    ui.label(
                        RichText::new(format!(
                            "Пиры: {} (сидов: {}, всего: {})",
                            torrent.peers_live, torrent.peers_seeders, torrent.peers_seen
                        ))
                        .color(palette.text_secondary)
                        .size(12.0),
                    );
                });
            }
        });

    if card.response.interact(egui::Sense::click()).clicked() {
        let next = if is_selected {
            None
        } else {
            Some(torrent.id)
        };
        actions.push(UiAction::SelectTorrent(next));
    }
}

pub fn draw_progress_bar(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    width: f32,
    height: f32,
    fraction: f32,
    fill_color: Color32,
) {
    let clamped = fraction.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let rounding = CornerRadius::same((height / 2.0).round() as u8);
    let painter = ui.painter();

    painter.rect_filled(rect, rounding, palette.bg_input);
    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(0.5, palette.border_subtle),
        egui::StrokeKind::Inside,
    );

    if clamped > 0.0 {
        let fill_width = (rect.width() * clamped).max(height.min(rect.width()));
        let fill_rect = egui::Rect::from_min_size(rect.min, Vec2::new(fill_width, rect.height()));
        painter.rect_filled(fill_rect, rounding, fill_color);
    }
}
