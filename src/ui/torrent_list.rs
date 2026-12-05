use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

use crate::{
    models::{
        EngineSnapshot, FilterCategory, TorrentItemView, TorrentStatusKind, format_bytes,
        format_eta, format_speed,
    },
    theme::{ThemePalette, draw_dot_matrix_bg, draw_glow_bar},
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
            // Subtle dot-matrix canvas backdrop
            let panel_rect = ui.max_rect();
            draw_dot_matrix_bg(ui.painter(), panel_rect, palette.dot_matrix, 26.0);

            if let Some(err) = &snapshot.init_error {
                egui::Frame::new()
                    .fill(palette.danger.gamma_multiply(0.14))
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
                            .size(14.0),
                    );
                });
                return;
            }

            // Minimalist column header row (Image 4 style)
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(
                    RichText::new("НАЗВАНИЕ И ПРОГРЕСС")
                        .color(palette.text_secondary)
                        .size(10.5)
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("ДЕЙСТВИЯ")
                            .color(palette.text_secondary)
                            .size(10.5)
                            .strong(),
                    );
                    ui.add_space(68.0);
                    ui.label(
                        RichText::new("ПИРЫ / ОСТАЛОСЬ / СКОРОСТЬ")
                            .color(palette.text_secondary)
                            .size(10.5)
                            .strong(),
                    );
                });
            });
            ui.add_space(6.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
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
        ui.add_space((ui.available_height() * 0.18).max(20.0));
        egui::Frame::new()
            .fill(palette.bg_card)
            .stroke(Stroke::new(1.0, palette.border_bright))
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(28))
            .show(ui, |ui| {
                ui.set_max_width(480.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if ready {
                            "Готов к загрузке"
                        } else {
                            "Запуск BitTorrent-сессии..."
                        })
                        .color(palette.text_primary)
                        .strong()
                        .size(18.0),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Перетащите .torrent файл прямо в окно, выберите его кнопкой ниже или вставьте magnet-ссылку (Ctrl+V).",
                        )
                        .color(palette.text_secondary)
                        .size(13.0),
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
    let row_id = ui.make_persistent_id(("torrent_row_hover", torrent.id));
    let prev_hovered = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(row_id))
        .unwrap_or(false);
    let hover_t = ui.ctx().animate_bool_responsive(row_id, prev_hovered || is_selected);

    let base_fill = if is_selected {
        palette.bg_card_selected
    } else {
        palette.bg_card
    };
    let fill = lerp_rgba(base_fill, palette.bg_card_hover, hover_t * 0.65);

    let status_color = match torrent.status {
        TorrentStatusKind::Initializing => palette.warning,
        TorrentStatusKind::Downloading => palette.accent,
        TorrentStatusKind::Seeding => palette.success,
        TorrentStatusKind::Paused => palette.text_secondary,
        TorrentStatusKind::Error => palette.danger,
    };

    let border = if is_selected {
        Stroke::new(1.3, palette.accent.gamma_multiply(0.8))
    } else if prev_hovered {
        Stroke::new(1.0, palette.border_bright)
    } else {
        Stroke::new(1.0, palette.border_subtle)
    };

    let card = egui::Frame::new()
        .fill(fill)
        .stroke(border)
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.horizontal(|ui| {
                // Status glyph with glow dot
                let glyph = match torrent.status {
                    TorrentStatusKind::Initializing => "◌",
                    TorrentStatusKind::Downloading => "↓",
                    TorrentStatusKind::Seeding => "↑",
                    TorrentStatusKind::Paused => "⏸",
                    TorrentStatusKind::Error => "!",
                };
                ui.label(RichText::new(glyph).color(status_color).strong().size(14.0));

                ui.add(
                    egui::Label::new(
                        RichText::new(&torrent.name)
                            .color(palette.text_primary)
                            .strong()
                            .size(13.5),
                    )
                    .truncate(),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("✕")
                        .on_hover_text("Удалить торрент")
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

                    egui::Frame::new()
                        .fill(status_color.gamma_multiply(0.15))
                        .stroke(Stroke::new(0.8, status_color.gamma_multiply(0.5)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(7, 2))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(torrent.status.label())
                                    .color(status_color)
                                    .strong()
                                    .size(11.0),
                            );
                        });
                });
            });

            ui.add_space(6.0);

            ui.horizontal(|ui| {
                let pct_text = format!("{:.1}%", torrent.progress_fraction * 100.0);
                let bar_width = (ui.available_width() - 56.0).max(60.0);
                draw_glow_bar(
                    ui,
                    palette,
                    egui::Id::unique(("torrent_progress_glow", torrent.id)),
                    bar_width,
                    7.0,
                    torrent.progress_fraction,
                    status_color,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(pct_text)
                            .color(palette.text_primary)
                            .strong()
                            .size(12.0),
                    );
                });
            });

            ui.add_space(5.0);

            if let Some(err) = &torrent.error_message {
                ui.label(
                    RichText::new(format!("Причина: {err}"))
                        .color(palette.danger)
                        .size(11.5),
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
                            .size(11.5),
                    );

                    ui.label(RichText::new("•").color(palette.text_secondary).size(11.5));
                    ui.label(
                        RichText::new(format!("↓ {}", format_speed(torrent.download_speed_bps)))
                            .color(if torrent.download_speed_bps > 0 {
                                palette.accent
                            } else {
                                palette.text_secondary
                            })
                            .size(11.5),
                    );

                    ui.label(
                        RichText::new(format!("↑ {}", format_speed(torrent.upload_speed_bps)))
                            .color(if torrent.upload_speed_bps > 0 {
                                palette.accent_violet
                            } else {
                                palette.text_secondary
                            })
                            .size(11.5),
                    );

                    ui.label(RichText::new("•").color(palette.text_secondary).size(11.5));
                    let eta = format_eta(torrent.eta_seconds, torrent.status, torrent.finished);
                    ui.label(
                        RichText::new(format!("Осталось: {eta}"))
                            .color(palette.text_secondary)
                            .size(11.5),
                    );

                    ui.label(RichText::new("•").color(palette.text_secondary).size(11.5));
                    ui.label(
                        RichText::new(format!(
                            "Пиры: {} · Сиды: {} · Стран: {}",
                            torrent.peers_live,
                            torrent.peers_seeders,
                            torrent.countries.len()
                        ))
                        .color(palette.text_secondary)
                        .size(11.5),
                    );
                });
            }
        });

    let interact = card.response.interact(egui::Sense::click());
    ui.ctx()
        .data_mut(|d| d.insert_temp(row_id, interact.hovered()));
    if interact.clicked() {
        let next = if is_selected { None } else { Some(torrent.id) };
        actions.push(UiAction::SelectTorrent(next));
    }
}

fn lerp_rgba(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        egui::lerp(a.r() as f32..=b.r() as f32, t) as u8,
        egui::lerp(a.g() as f32..=b.g() as f32, t) as u8,
        egui::lerp(a.b() as f32..=b.b() as f32, t) as u8,
        egui::lerp(a.a() as f32..=b.a() as f32, t) as u8,
    )
}
