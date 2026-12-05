use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke, Vec2};

use crate::{
    models::{EngineSnapshot, format_speed},
    theme::ThemePalette,
    ui::UiAction,
};

#[allow(clippy::too_many_arguments)]
pub fn render_header(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    dark_mode: bool,
    snapshot: &EngineSnapshot,
    search_query: &mut String,
    actions: &mut Vec<UiAction>,
) {
    egui::Panel::top("header_bar")
        .frame(
            egui::Frame::new()
                .fill(palette.bg_sidebar)
                .stroke(Stroke::new(1.0, palette.border_subtle))
                .inner_margin(Margin::symmetric(16, 10)),
        )
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

                // Brand badge
                egui::Frame::new()
                    .fill(palette.accent)
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("FT")
                                .color(egui::Color32::WHITE)
                                .strong()
                                .size(13.0),
                        );
                    });

                ui.label(
                    RichText::new("Ferrite Torrent")
                        .color(palette.text_primary)
                        .strong()
                        .size(16.0),
                );

                ui.add_space(6.0);

                let add_file_btn = egui::Button::new(
                    RichText::new("+ .torrent файл")
                        .color(egui::Color32::WHITE)
                        .strong(),
                )
                .fill(palette.accent)
                .corner_radius(CornerRadius::same(8));
                if ui.add(add_file_btn).clicked() {
                    actions.push(UiAction::PickTorrentFile);
                }

                if ui
                    .button(RichText::new("+ Magnet-ссылка").color(palette.text_primary))
                    .clicked()
                {
                    actions.push(UiAction::OpenAddMagnetModal);
                }

                if ui
                    .button(RichText::new("Вставить Magnet").color(palette.text_primary))
                    .on_hover_text("Прочитать magnet-ссылку из буфера обмена (Ctrl+V)")
                    .clicked()
                {
                    actions.push(UiAction::PasteMagnetFromClipboard);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let theme_label = if dark_mode { "Светлая" } else { "Тёмная" };
                    if ui
                        .button(theme_label)
                        .on_hover_text("Переключить тему оформления")
                        .clicked()
                    {
                        actions.push(UiAction::ToggleTheme);
                    }

                    if ui.button("Настройки").clicked() {
                        actions.push(UiAction::OpenSettings);
                    }

                    // Global upload/download speed pills
                    draw_speed_pill(
                        ui,
                        palette,
                        &format!("↑ {}", format_speed(snapshot.total_upload_bps)),
                        palette.accent,
                    );
                    draw_speed_pill(
                        ui,
                        palette,
                        &format!("↓ {}", format_speed(snapshot.total_download_bps)),
                        palette.success,
                    );

                    ui.add_space(4.0);

                    let search = egui::TextEdit::singleline(search_query)
                        .hint_text("Поиск торрентов...")
                        .desired_width(180.0);
                    ui.add(search);
                });
            });
        });
}

fn draw_speed_pill(ui: &mut egui::Ui, palette: &ThemePalette, text: &str, color: egui::Color32) {
    egui::Frame::new()
        .fill(palette.bg_card)
        .stroke(Stroke::new(1.0, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).strong().size(12.5));
        });
}
