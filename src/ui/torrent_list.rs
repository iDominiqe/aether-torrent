use std::path::PathBuf;

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, RichText, Stroke, Vec2};

use crate::{
    models::{
        EngineSnapshot, FilterCategory, TorrentItemView, TorrentStatusKind, format_bytes,
        format_eta,
    },
    theme::{ThemePalette, draw_glow_bar},
    ui::{DetailsTab, UiAction},
};

struct TableCols {
    name: f32,
    progress: f32,
    size: f32,
    eta: f32,
    seeds: f32,
    peers: f32,
}

impl TableCols {
    fn from_width(total: f32) -> Self {
        let w = (total - 24.0).max(460.0);
        let name = (w * 0.38).max(170.0);
        let progress = (w * 0.22).max(104.0);
        let size = (w * 0.11).max(66.0);
        let eta = (w * 0.13).max(74.0);
        let seeds = (w * 0.08).max(44.0);
        let peers = (w - name - progress - size - eta - seeds).max(44.0);
        Self {
            name,
            progress,
            size,
            eta,
            seeds,
            peers,
        }
    }
}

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
                .inner_margin(Margin::symmetric(20, 14)),
        )
        .show(ui, |ui| {
            if let Some(err) = &snapshot.init_error {
                egui::Frame::new()
                    .fill(palette.danger.gamma_multiply(0.14))
                    .stroke(Stroke::new(1.0, palette.danger))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("Ошибка движка BitTorrent: {err}"))
                                .color(palette.danger)
                                .size(12.5),
                        );
                    });
                ui.add_space(8.0);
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
                            .size(13.5),
                    );
                });
                return;
            }

            let cols = TableCols::from_width(ui.available_width());

            // Minimalist column headers matching reference mockup
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.add_space(12.0);
                draw_col_header(ui, palette, "НАЗВАНИЕ", cols.name, Align::LEFT);
                draw_col_header(ui, palette, "ПРОГРЕСС", cols.progress, Align::LEFT);
                draw_col_header(ui, palette, "РАЗМЕР", cols.size, Align::RIGHT);
                draw_col_header(ui, palette, "ОСТАЛОСЬ", cols.eta, Align::RIGHT);
                draw_col_header(ui, palette, "СИДЫ", cols.seeds, Align::RIGHT);
                draw_col_header(ui, palette, "ПИРЫ", cols.peers, Align::RIGHT);
            });
            ui.add_space(6.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
                    for torrent in filtered {
                        let is_selected = selected_torrent_id == Some(torrent.id);
                        render_torrent_row(ui, palette, &cols, torrent, is_selected, actions);
                    }
                });
        });
}

fn draw_col_header(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    title: &str,
    width: f32,
    align: Align,
) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 18.0),
        if align == Align::RIGHT {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        },
        |ui| {
            ui.label(
                RichText::new(title)
                    .color(palette.text_secondary)
                    .size(10.0)
                    .strong(),
            );
        },
    );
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
            .stroke(Stroke::new(1.0, palette.border_subtle))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(26))
            .show(ui, |ui| {
                ui.set_max_width(460.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if ready {
                            "Нет активных загрузок"
                        } else {
                            "Запуск BitTorrent-сессии..."
                        })
                        .color(palette.text_primary)
                        .strong()
                        .size(17.0),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Перетащите .torrent файл в окно, откройте через кнопку сверху или вставьте magnet-ссылку (Ctrl+V).",
                        )
                        .color(palette.text_secondary)
                        .size(12.5),
                    );
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        let btn = egui::Button::new(
                            RichText::new("Открыть .torrent")
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(palette.accent)
                        .corner_radius(CornerRadius::same(7));
                        if ui.add(btn).clicked() {
                            actions.push(UiAction::PickTorrentFile);
                        }
                        if ui.button("Добавить Magnet").clicked() {
                            actions.push(UiAction::OpenAddMagnetModal);
                        }
                    });
                });
            });
    });
}

fn render_torrent_row(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    cols: &TableCols,
    torrent: &TorrentItemView,
    is_selected: bool,
    actions: &mut Vec<UiAction>,
) {
    let row_id = ui.make_persistent_id(("torrent_row_hover", torrent.id));
    let prev_hovered = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(row_id))
        .unwrap_or(false);
    let anim = ui
        .ctx()
        .animate_bool_responsive(row_id, is_selected || prev_hovered);

    let fill = if is_selected {
        palette.bg_card_selected
    } else {
        lerp_rgba(palette.bg_card.gamma_multiply(0.55), palette.bg_card_hover, anim)
    };

    let (status_glyph, status_color, bar_color) = match torrent.status {
        TorrentStatusKind::Initializing => ("◌", palette.warning, palette.warning),
        TorrentStatusKind::Downloading => ("↓", palette.accent, palette.accent),
        TorrentStatusKind::Seeding => ("↑", palette.success, palette.success),
        TorrentStatusKind::Paused => ("⏸", palette.text_secondary, palette.text_secondary),
        TorrentStatusKind::Error => ("!", palette.danger, palette.danger),
    };

    let row_frame = egui::Frame::new()
        .fill(fill)
        .stroke(if is_selected {
            Stroke::new(1.0, palette.border_bright)
        } else {
            Stroke::NONE
        })
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                // Col 1: Status icon + name
                ui.allocate_ui_with_layout(
                    Vec2::new(cols.name, 20.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);
                        ui.label(
                            RichText::new(status_glyph)
                                .color(status_color)
                                .size(12.5),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(&torrent.name)
                                    .color(if torrent.status == TorrentStatusKind::Paused {
                                        palette.text_secondary
                                    } else {
                                        palette.text_primary
                                    })
                                    .size(12.5),
                            )
                            .truncate(),
                        );
                    },
                );

                // Col 2: Clean animated neon bar
                ui.allocate_ui_with_layout(
                    Vec2::new(cols.progress, 20.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        let bar_w = (cols.progress - 18.0).max(54.0);
                        draw_glow_bar(
                            ui,
                            palette,
                            egui::Id::unique(("torrent_progress_glow", torrent.id)),
                            bar_w,
                            4.5,
                            torrent.progress_fraction,
                            bar_color,
                        );
                    },
                );

                // Col 3: Size
                let size_text = if torrent.total_bytes > 0 {
                    format_bytes(torrent.total_bytes)
                } else {
                    "—".to_string()
                };
                draw_cell_text(
                    ui,
                    cols.size,
                    &size_text,
                    palette.text_primary,
                    Align::RIGHT,
                );

                // Col 4: ETA / Status
                let eta_text = if torrent.error_message.is_some() {
                    "Ошибка".to_string()
                } else {
                    format_eta(torrent.eta_seconds, torrent.status, torrent.finished)
                };
                let eta_color = if torrent.error_message.is_some() {
                    palette.danger
                } else {
                    palette.text_secondary
                };
                draw_cell_text(ui, cols.eta, &eta_text, eta_color, Align::RIGHT);

                // Col 5: Seeds
                draw_cell_text(
                    ui,
                    cols.seeds,
                    &torrent.peers_seeders.to_string(),
                    palette.text_secondary,
                    Align::RIGHT,
                );

                // Col 6: Peers
                draw_cell_text(
                    ui,
                    cols.peers,
                    &torrent.peers_live.to_string(),
                    palette.text_secondary,
                    Align::RIGHT,
                );
            });
        });

    let interact = ui.interact(
        row_frame.response.rect,
        ui.make_persistent_id(("torrent_row_interact", torrent.id)),
        egui::Sense::click(),
    );
    ui.ctx()
        .data_mut(|d| d.insert_temp(row_id, interact.hovered()));

    if let Some(err) = &torrent.error_message {
        interact.clone().on_hover_text(format!("Ошибка: {err}"));
    }

    if interact.clicked() {
        let next = if is_selected { None } else { Some(torrent.id) };
        actions.push(UiAction::SelectTorrent(next));
    }

    let primary_target = resolve_primary_target(torrent);
    if interact.double_clicked() {
        actions.push(UiAction::OpenFile(primary_target.clone()));
    }

    // Full Windows-native style right-click context menu
    interact.context_menu(|ui| {
        ui.set_min_width(220.0);
        match torrent.status {
            TorrentStatusKind::Paused | TorrentStatusKind::Error => {
                if ui.button("▶  Возобновить загрузку").clicked() {
                    actions.push(UiAction::ResumeTorrent(torrent.id));
                    ui.close();
                }
            }
            TorrentStatusKind::Initializing
            | TorrentStatusKind::Downloading
            | TorrentStatusKind::Seeding => {
                if ui.button("⏸  Приостановить загрузку").clicked() {
                    actions.push(UiAction::PauseTorrent(torrent.id));
                    ui.close();
                }
            }
        }

        ui.separator();

        if ui.button("📄  Открыть файл / папку").clicked() {
            actions.push(UiAction::OpenFile(primary_target.clone()));
            ui.close();
        }
        if ui.button("📂  Показать в Проводнике").clicked() {
            actions.push(UiAction::RevealInExplorer(primary_target.clone()));
            ui.close();
        }

        ui.separator();

        if ui.button("🌍  Страны и IP пиров").clicked() {
            actions.push(UiAction::InspectTorrentTab {
                id: torrent.id,
                tab: DetailsTab::Peers,
            });
            ui.close();
        }
        if ui.button("📁  Файлы торрента").clicked() {
            actions.push(UiAction::InspectTorrentTab {
                id: torrent.id,
                tab: DetailsTab::Files,
            });
            ui.close();
        }

        ui.separator();

        if ui.button("📋  Копировать Magnet-ссылку").clicked() {
            actions.push(UiAction::CopyText {
                label: "Magnet-ссылка",
                text: format!("magnet:?xt=urn:btih:{}", torrent.info_hash),
            });
            ui.close();
        }
        if ui.button("📋  Копировать InfoHash").clicked() {
            actions.push(UiAction::CopyText {
                label: "InfoHash",
                text: torrent.info_hash.clone(),
            });
            ui.close();
        }

        ui.separator();

        if ui.button("🗑  Удалить из списка").clicked() {
            actions.push(UiAction::RequestDeleteTorrent {
                id: torrent.id,
                name: torrent.name.clone(),
            });
            ui.close();
        }
        if ui
            .button(RichText::new("✕  Удалить вместе с файлами...").color(palette.danger))
            .clicked()
        {
            actions.push(UiAction::DeleteWithFilesPrompt {
                id: torrent.id,
                name: torrent.name.clone(),
            });
            ui.close();
        }
    });
}

fn draw_cell_text(
    ui: &mut egui::Ui,
    width: f32,
    text: &str,
    color: Color32,
    align: Align,
) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 20.0),
        if align == Align::RIGHT {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        },
        |ui| {
            ui.label(RichText::new(text).color(color).size(12.0));
        },
    );
}

fn resolve_primary_target(torrent: &TorrentItemView) -> PathBuf {
    let base = PathBuf::from(&torrent.output_folder);
    if torrent.files.len() == 1
        && let Some(first) = torrent.files.first()
    {
        let candidate = base.join(&first.name);
        if candidate.exists() {
            return candidate;
        }
    }
    base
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
