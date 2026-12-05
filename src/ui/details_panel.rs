use std::path::PathBuf;

use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};

use crate::{
    models::{TorrentItemView, format_bytes},
    theme::ThemePalette,
    ui::{DetailsTab, UiAction, torrent_list::draw_progress_bar},
};

pub fn render_details_panel(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    torrent: &TorrentItemView,
    active_tab: &mut DetailsTab,
    actions: &mut Vec<UiAction>,
) {
    egui::Panel::bottom("details_panel")
        .resizable(true)
        .default_size(220.0)
        .min_size(150.0)
        .max_size(380.0)
        .frame(
            egui::Frame::new()
                .fill(palette.bg_sidebar)
                .stroke(Stroke::new(1.0, palette.border_subtle))
                .inner_margin(Margin::symmetric(16, 10)),
        )
        .show(ui, |ui| {
            // Header + tabs
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&torrent.name)
                        .color(palette.text_primary)
                        .strong()
                        .size(14.0),
                );
                ui.add_space(10.0);

                let files_label = format!("Файлы ({})", torrent.files.len());
                if ui
                    .selectable_label(*active_tab == DetailsTab::Files, files_label)
                    .clicked()
                {
                    *active_tab = DetailsTab::Files;
                }
                if ui
                    .selectable_label(*active_tab == DetailsTab::Info, "Сведения")
                    .clicked()
                {
                    *active_tab = DetailsTab::Info;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("✕ Закрыть")
                        .on_hover_text("Скрыть панель подробностей")
                        .clicked()
                    {
                        actions.push(UiAction::SelectTorrent(None));
                    }
                });
            });

            ui.separator();

            match *active_tab {
                DetailsTab::Files => render_files_tab(ui, palette, torrent, actions),
                DetailsTab::Info => render_info_tab(ui, palette, torrent, actions),
            }
        });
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
                    .corner_radius(CornerRadius::same(6))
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
                                            .size(12.0),
                                    );
                                    draw_progress_bar(
                                        ui,
                                        palette,
                                        72.0,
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
                                            .size(12.0),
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

                    if let Some(err) = &torrent.error_message {
                        ui.label(RichText::new("Ошибка:").color(palette.danger));
                        ui.label(RichText::new(err).color(palette.danger));
                        ui.end_row();
                    }
                });
        });
}
