use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::{
    models::{EngineSnapshot, TorrentItemView, format_bytes},
    theme::{ThemePalette, draw_glow_bar},
    ui::{
        DetailsTab, UiAction,
        charts::{ChartViewState, render_peer_flow_chart, render_speed_overview},
    },
};

#[allow(clippy::too_many_arguments)]
pub fn render_details_panel(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    snapshot: &EngineSnapshot,
    selected: Option<&TorrentItemView>,
    active_tab: &mut DetailsTab,
    collapsed: &mut bool,
    chart_state: &mut ChartViewState,
    actions: &mut Vec<UiAction>,
) {
    let panel = egui::Panel::bottom("details_panel")
        .frame(
            egui::Frame::new()
                .fill(palette.bg_sidebar)
                .stroke(Stroke::new(1.0, palette.border_subtle))
                .inner_margin(Margin::symmetric(16, 10)),
        );

    let panel = if *collapsed {
        panel.resizable(false).exact_size(44.0)
    } else {
        panel.resizable(true).default_size(275.0).min_size(190.0).max_size(430.0)
    };

    panel.show(ui, |ui| {
        let peer_count = selected
            .map(|t| t.peers.len())
            .unwrap_or_else(|| snapshot.all_peers.len());
        let file_count = selected.map(|t| t.files.len()).unwrap_or(0);

        ui.horizontal(|ui| {
            let scope_title = if let Some(t) = selected {
                t.name.as_str()
            } else {
                "Аналитика сессии"
            };
            ui.label(
                RichText::new(scope_title)
                    .color(palette.text_primary)
                    .strong()
                    .size(13.5),
            );
            ui.add_space(10.0);

            draw_tab_pill(
                ui,
                palette,
                "Скорость",
                *active_tab == DetailsTab::Speed,
                || {
                    *active_tab = DetailsTab::Speed;
                    *collapsed = false;
                },
            );

            draw_tab_pill(
                ui,
                palette,
                &format!("Страны и IP ({peer_count})"),
                *active_tab == DetailsTab::Peers,
                || {
                    *active_tab = DetailsTab::Peers;
                    *collapsed = false;
                },
            );

            if selected.is_some() {
                draw_tab_pill(
                    ui,
                    palette,
                    &format!("Файлы ({file_count})"),
                    *active_tab == DetailsTab::Files,
                    || {
                        *active_tab = DetailsTab::Files;
                        *collapsed = false;
                    },
                );
                draw_tab_pill(
                    ui,
                    palette,
                    "Сведения",
                    *active_tab == DetailsTab::Info,
                    || {
                        *active_tab = DetailsTab::Info;
                        *collapsed = false;
                    },
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let toggle_text = if *collapsed { "▲ Развернуть" } else { "▼ Свернуть" };
                if ui.small_button(toggle_text).clicked() {
                    *collapsed = !*collapsed;
                }
                if selected.is_some()
                    && ui
                        .small_button("Ко всем торрентам")
                        .on_hover_text("Сбросить выделение и показать общую статистику")
                        .clicked()
                {
                    actions.push(UiAction::SelectTorrent(None));
                    if matches!(*active_tab, DetailsTab::Files | DetailsTab::Info) {
                        *active_tab = DetailsTab::Speed;
                    }
                }
            });
        });

        if *collapsed {
            return;
        }

        ui.add_space(6.0);

        match *active_tab {
            DetailsTab::Speed => {
                render_speed_overview(ui, palette, snapshot, selected, chart_state);
            }
            DetailsTab::Peers => {
                render_peer_flow_chart(ui, palette, snapshot, selected, chart_state, actions);
            }
            DetailsTab::Files => {
                if let Some(torrent) = selected {
                    render_files_tab(ui, palette, torrent, actions);
                } else {
                    render_speed_overview(ui, palette, snapshot, None, chart_state);
                }
            }
            DetailsTab::Info => {
                if let Some(torrent) = selected {
                    render_info_tab(ui, palette, torrent, actions);
                } else {
                    render_speed_overview(ui, palette, snapshot, None, chart_state);
                }
            }
        }
    });
}

fn draw_tab_pill(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    label: &str,
    active: bool,
    on_click: impl FnOnce(),
) {
    let btn = egui::Button::new(
        RichText::new(label)
            .color(if active {
                Color32::WHITE
            } else {
                palette.text_secondary
            })
            .strong()
            .size(12.0),
    )
    .fill(if active {
        palette.accent.gamma_multiply(0.85)
    } else {
        palette.bg_card
    })
    .stroke(Stroke::new(
        1.0,
        if active {
            palette.accent
        } else {
            palette.border_subtle
        },
    ))
    .corner_radius(CornerRadius::same(8));

    if ui.add(btn).clicked() {
        on_click();
    }
}

fn render_files_tab(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    torrent: &TorrentItemView,
    actions: &mut Vec<UiAction>,
) {
    if torrent.files.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(
                RichText::new(
                    "Ожидание получения списка файлов от пиров через DHT / трекеры...",
                )
                .color(palette.text_secondary)
                .size(13.0),
            );
        });
        return;
    }

    ui.horizontal(|ui| {
        if ui.small_button("Выбрать все").clicked() {
            actions.push(UiAction::SetAllFilesIncluded {
                torrent_id: torrent.id,
                included: true,
            });
        }
        if ui.small_button("Снять все").clicked() {
            actions.push(UiAction::SetAllFilesIncluded {
                torrent_id: torrent.id,
                included: false,
            });
        }
        let selected_count = torrent.files.iter().filter(|f| f.included).count();
        ui.label(
            RichText::new(format!(
                "Выбрано файлов: {} из {}",
                selected_count,
                torrent.files.len()
            ))
            .color(palette.text_secondary)
            .size(12.0),
        );
    });

    ui.add_space(4.0);

    egui::ScrollArea::vertical()
        .id_salt(("torrent_files_scroll", torrent.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for file in &torrent.files {
                let mut included = file.included;
                egui::Frame::new()
                    .fill(palette.bg_card)
                    .stroke(Stroke::new(0.8, palette.border_subtle))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut included, "").changed() {
                                actions.push(UiAction::SetFileIncluded {
                                    torrent_id: torrent.id,
                                    file_index: file.index,
                                    included,
                                });
                            }

                            ui.add(
                                egui::Label::new(
                                    RichText::new(&file.name)
                                        .color(if included {
                                            palette.text_primary
                                        } else {
                                            palette.text_secondary
                                        })
                                        .size(12.5),
                                )
                                .truncate(),
                            );

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let frac = file.progress_fraction();
                                    ui.label(
                                        RichText::new(format!("{:.0}%", frac * 100.0))
                                            .color(palette.text_secondary)
                                            .size(11.5),
                                    );
                                    draw_glow_bar(
                                        ui,
                                        palette,
                                        egui::Id::unique(("file_bar", torrent.id, file.index)),
                                        76.0,
                                        6.0,
                                        frac,
                                        if frac >= 0.999 {
                                            palette.success
                                        } else {
                                            palette.accent
                                        },
                                    );
                                    ui.label(
                                        RichText::new(format_bytes(file.length))
                                            .color(palette.text_secondary)
                                            .size(11.5),
                                    );
                                },
                            );
                        });
                    });
            }
        });
}

fn render_info_tab(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    torrent: &TorrentItemView,
    actions: &mut Vec<UiAction>,
) {
    egui::ScrollArea::vertical()
        .id_salt(("torrent_info_scroll", torrent.id))
        .show(ui, |ui| {
            egui::Grid::new("torrent_info_grid")
                .num_columns(2)
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Папка сохранения:").color(palette.text_secondary));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&torrent.output_folder).color(palette.text_primary));
                        if ui.small_button("Открыть").clicked() {
                            actions.push(UiAction::OpenFolder(PathBuf::from(
                                &torrent.output_folder,
                            )));
                        }
                    });
                    ui.end_row();

                    ui.label(RichText::new("InfoHash:").color(palette.text_secondary));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&torrent.info_hash).color(palette.text_primary));
                        if ui.small_button("Копировать хеш").clicked() {
                            actions.push(UiAction::CopyText {
                                label: "InfoHash",
                                text: torrent.info_hash.clone(),
                            });
                        }
                        if ui.small_button("Копировать Magnet").clicked() {
                            actions.push(UiAction::CopyText {
                                label: "Magnet-ссылка",
                                text: format!("magnet:?xt=urn:btih:{}", torrent.info_hash),
                            });
                        }
                    });
                    ui.end_row();

                    ui.label(RichText::new("Скачано / Отдано:").color(palette.text_secondary));
                    ui.label(
                        RichText::new(format!(
                            "{} / {}",
                            format_bytes(torrent.progress_bytes),
                            format_bytes(torrent.uploaded_bytes)
                        ))
                        .color(palette.text_primary),
                    );
                    ui.end_row();

                    ui.label(RichText::new("Количество частей:").color(palette.text_secondary));
                    ui.label(
                        RichText::new(torrent.total_pieces.to_string()).color(palette.text_primary),
                    );
                    ui.end_row();

                    ui.label(RichText::new("Найдено пиров:").color(palette.text_secondary));
                    ui.label(
                        RichText::new(format!(
                            "{} подключено / {} сидов / {} всего",
                            torrent.peers_live, torrent.peers_seeders, torrent.peers_seen
                        ))
                        .color(palette.text_primary),
                    );
                    ui.end_row();

                    if let Some(err) = &torrent.error_message {
                        ui.label(RichText::new("Ошибка:").color(palette.danger));
                        ui.label(RichText::new(err).color(palette.danger));
                        ui.end_row();
                    }
                });
        });
}
