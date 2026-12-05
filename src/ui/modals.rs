use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::{
    theme::ThemePalette,
    ui::{AddMagnetModalState, DeleteModalState, SettingsModalState, UiAction},
};

pub fn render_add_magnet_modal(
    ctx: &egui::Context,
    palette: &ThemePalette,
    state: &mut AddMagnetModalState,
    actions: &mut Vec<UiAction>,
) {
    if !state.open {
        return;
    }

    let mut still_open = state.open;
    egui::Window::new("Добавить по Magnet-ссылке или URL")
        .open(&mut still_open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .fixed_size(egui::Vec2::new(500.0, 260.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(
                    "Magnet-ссылка, HTTP(S)-ссылка на .torrent или 40-символьный hex InfoHash:",
                )
                .color(palette.text_secondary)
                .size(12.5),
            );
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                let edit = egui::TextEdit::singleline(&mut state.input)
                    .hint_text("magnet:?xt=urn:btih:...")
                    .desired_width(365.0);
                let resp = ui.add(edit);
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    actions.push(UiAction::SubmitAddMagnet);
                }

                if ui.button("Вставить").clicked() {
                    actions.push(UiAction::PasteIntoMagnetModal);
                }
            });

            ui.add_space(10.0);

            ui.label(
                RichText::new("Папка сохранения:")
                    .color(palette.text_secondary)
                    .size(12.5),
            );
            ui.horizontal(|ui| {
                egui::Frame::new()
                    .fill(palette.bg_input)
                    .stroke(Stroke::new(1.0, palette.border_subtle))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.set_width(370.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(state.custom_folder.display().to_string())
                                    .color(palette.text_primary)
                                    .size(12.5),
                            )
                            .truncate(),
                        );
                    });
                if ui.button("Обзор...").clicked() {
                    actions.push(UiAction::PickModalDownloadDir);
                }
            });

            ui.add_space(8.0);
            ui.checkbox(
                &mut state.start_paused,
                "Добавить на паузе (не начинать загрузку сразу)",
            );

            if let Some(err) = &state.validation_error {
                ui.add_space(6.0);
                ui.label(RichText::new(err).color(palette.danger).size(12.5));
            }

            ui.add_space(14.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let submit = egui::Button::new(
                    RichText::new("Добавить").color(Color32::WHITE).strong(),
                )
                .fill(palette.accent)
                .corner_radius(CornerRadius::same(8));
                if ui.add(submit).clicked() {
                    actions.push(UiAction::SubmitAddMagnet);
                }
                if ui.button("Отмена").clicked() {
                    state.open = false;
                }
            });
        });

    if !still_open {
        state.open = false;
    }
}

pub fn render_delete_modal(
    ctx: &egui::Context,
    palette: &ThemePalette,
    modal: &mut Option<DeleteModalState>,
    actions: &mut Vec<UiAction>,
) {
    let Some(state) = modal.as_mut() else {
        return;
    };

    let mut close = false;
    egui::Window::new("Удаление торрента")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .fixed_size(egui::Vec2::new(440.0, 175.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!(
                    "Удалить «{}» из списка загрузок?",
                    state.torrent_name
                ))
                .color(palette.text_primary)
                .strong(),
            );
            ui.add_space(10.0);

            ui.checkbox(
                &mut state.delete_files,
                "Также удалить скачанные файлы с диска",
            );

            if state.delete_files {
                ui.label(
                    RichText::new("Внимание: файлы на диске будут удалены безвозвратно.")
                        .color(palette.danger)
                        .size(12.0),
                );
            }

            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let confirm_btn = egui::Button::new(
                    RichText::new("Удалить").color(Color32::WHITE).strong(),
                )
                .fill(palette.danger)
                .corner_radius(CornerRadius::same(8));

                if ui.add(confirm_btn).clicked() {
                    actions.push(UiAction::ConfirmDeleteTorrent {
                        id: state.torrent_id,
                        delete_files: state.delete_files,
                    });
                    close = true;
                }
                if ui.button("Отмена").clicked() {
                    close = true;
                }
            });
        });

    if close {
        *modal = None;
    }
}

pub fn render_settings_modal(
    ctx: &egui::Context,
    palette: &ThemePalette,
    state: &mut SettingsModalState,
    actions: &mut Vec<UiAction>,
) {
    if !state.open {
        return;
    }

    let mut still_open = state.open;
    egui::Window::new("Настройки Ferrite Torrent")
        .open(&mut still_open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .fixed_size(egui::Vec2::new(490.0, 360.0))
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Папка загрузки по умолчанию:")
                    .color(palette.text_secondary)
                    .size(12.5),
            );
            ui.horizontal(|ui| {
                egui::Frame::new()
                    .fill(palette.bg_input)
                    .stroke(Stroke::new(1.0, palette.border_subtle))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.set_width(360.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(state.draft.download_dir.display().to_string())
                                    .color(palette.text_primary)
                                    .size(12.5),
                            )
                            .truncate(),
                        );
                    });
                if ui.button("Обзор...").clicked() {
                    actions.push(UiAction::PickDefaultDownloadDir);
                }
            });

            ui.add_space(10.0);
            ui.label(
                RichText::new("Оформление и прозрачность:")
                    .color(palette.text_secondary)
                    .size(12.5),
            );
            ui.horizontal(|ui| {
                ui.radio_value(&mut state.draft.dark_mode, true, "Тёмная тема");
                ui.radio_value(&mut state.draft.dark_mode, false, "Светлая тема");
            });

            ui.checkbox(
                &mut state.draft.glass_effect,
                "Эффект матового стекла Windows (Acrylic / Mica)",
            );
            if state.draft.glass_effect {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Непрозрачность фона:")
                            .color(palette.text_secondary)
                            .size(12.0),
                    );
                    ui.add(
                        egui::Slider::new(&mut state.draft.glass_opacity, 0.52..=0.96)
                            .step_by(0.02),
                    );
                });
            }

            ui.add_space(8.0);
            ui.checkbox(
                &mut state.draft.confirm_delete,
                "Спрашивать подтверждение перед удалением торрента",
            );
            ui.checkbox(
                &mut state.draft.enable_dht,
                "Включить DHT (поиск пиров без трекеров)",
            );
            ui.checkbox(&mut state.draft.enable_upnp, "Включить проброс портов UPnP");

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Порт входящих подключений (пусто = авто):")
                        .color(palette.text_secondary)
                        .size(12.5),
                );
                ui.add(egui::TextEdit::singleline(&mut state.port_text).desired_width(80.0));
            });

            ui.label(
                RichText::new(
                    "Примечание: изменения сетевых параметров (DHT, UPnP, порт) применяются после перезапуска программы.",
                )
                .color(palette.text_secondary)
                .size(11.5),
            );

            if let Some(err) = &state.validation_error {
                ui.label(RichText::new(err).color(palette.danger).size(12.0));
            }

            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let save_btn = egui::Button::new(
                    RichText::new("Сохранить").color(Color32::WHITE).strong(),
                )
                .fill(palette.accent)
                .corner_radius(CornerRadius::same(8));
                if ui.add(save_btn).clicked() {
                    actions.push(UiAction::SaveSettings);
                }
                if ui.button("Отмена").clicked() {
                    state.open = false;
                }
            });
        });

    if !still_open {
        state.open = false;
    }
}
