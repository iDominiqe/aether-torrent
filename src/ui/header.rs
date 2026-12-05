use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, RichText, Stroke, Vec2};

use crate::{
    models::{EngineSnapshot, format_speed},
    theme::ThemePalette,
    ui::UiAction,
};

#[allow(clippy::too_many_arguments)]
pub fn render_header(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    snapshot: &EngineSnapshot,
    search_query: &mut String,
    actions: &mut Vec<UiAction>,
) {
    let ctx = ui.ctx().clone();
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    egui::Panel::top("header_bar")
        .frame(
            egui::Frame::new()
                .fill(palette.bg_sidebar)
                .stroke(Stroke::new(1.0, palette.border_subtle))
                .inner_margin(Margin::symmetric(16, 9)),
        )
        .show(ui, |ui| {
            // Enable dragging the frameless window from empty titlebar space
            let header_rect = ui.max_rect();
            let drag_resp = ui.interact(
                header_rect,
                egui::Id::unique("titlebar_drag_area"),
                egui::Sense::click_and_drag(),
            );
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if drag_resp.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
            }

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

                // Glowing dot-cluster brand emblem (inspired by Image 4)
                let (icon_rect, _) =
                    ui.allocate_exact_size(Vec2::new(22.0, 22.0), egui::Sense::hover());
                let c = icon_rect.center();
                let painter = ui.painter();
                painter.circle_filled(c, 10.5, palette.accent.gamma_multiply(0.16));
                painter.circle_filled(Pos2::new(c.x - 4.0, c.y - 3.5), 2.3, palette.accent);
                painter.circle_filled(Pos2::new(c.x + 3.5, c.y - 3.5), 2.0, palette.accent_violet);
                painter.circle_filled(Pos2::new(c.x - 4.0, c.y + 3.8), 2.0, palette.success);
                painter.circle_filled(Pos2::new(c.x + 3.5, c.y + 3.8), 2.3, palette.accent);

                ui.label(
                    RichText::new("FERRITE")
                        .color(palette.text_primary)
                        .strong()
                        .size(14.5),
                );
                ui.label(
                    RichText::new("TORRENT")
                        .color(palette.text_secondary)
                        .size(11.5),
                );

                ui.add_space(10.0);

                let add_file_btn = egui::Button::new(
                    RichText::new("+ .torrent")
                        .color(Color32::WHITE)
                        .strong()
                        .size(12.5),
                )
                .fill(palette.accent)
                .corner_radius(CornerRadius::same(8));
                if ui.add(add_file_btn).clicked() {
                    actions.push(UiAction::PickTorrentFile);
                }

                if ui
                    .button(RichText::new("+ Magnet").color(palette.text_primary).size(12.5))
                    .clicked()
                {
                    actions.push(UiAction::OpenAddMagnetModal);
                }

                if ui
                    .button(RichText::new("Вставить").color(palette.text_primary).size(12.5))
                    .on_hover_text("Вставить magnet-ссылку из буфера обмена (Ctrl+V)")
                    .clicked()
                {
                    actions.push(UiAction::PasteMagnetFromClipboard);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Frameless Windows controls: Close, Maximize, Minimize
                    let close_btn = egui::Button::new(
                        RichText::new("✕").color(palette.text_secondary).size(12.5),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(28.0, 24.0));
                    let close_resp = ui.add(close_btn).on_hover_text("Закрыть");
                    if close_resp.hovered() {
                        ui.painter().rect_filled(
                            close_resp.rect,
                            CornerRadius::same(6),
                            palette.danger.gamma_multiply(0.28),
                        );
                    }
                    if close_resp.clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }

                    let max_symbol = if is_maximized { "❐" } else { "▢" };
                    let max_btn = egui::Button::new(
                        RichText::new(max_symbol)
                            .color(palette.text_secondary)
                            .size(12.5),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(28.0, 24.0));
                    if ui
                        .add(max_btn)
                        .on_hover_text(if is_maximized {
                            "Восстановить"
                        } else {
                            "Развернуть"
                        })
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                    }

                    let min_btn = egui::Button::new(
                        RichText::new("—").color(palette.text_secondary).size(12.5),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(28.0, 24.0));
                    if ui.add(min_btn).on_hover_text("Свернуть").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }

                    ui.add_space(6.0);

                    draw_speed_pill(
                        ui,
                        palette,
                        &format!("↑ {}", format_speed(snapshot.total_upload_bps)),
                        palette.accent_violet,
                    );
                    draw_speed_pill(
                        ui,
                        palette,
                        &format!("↓ {}", format_speed(snapshot.total_download_bps)),
                        palette.accent,
                    );

                    ui.add_space(4.0);

                    let search = egui::TextEdit::singleline(search_query)
                        .hint_text("Поиск торрентов...")
                        .desired_width(170.0);
                    ui.add(search);
                });
            });
        });
}

fn draw_speed_pill(ui: &mut egui::Ui, palette: &ThemePalette, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(palette.bg_card)
        .stroke(Stroke::new(1.0, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).strong().size(12.0));
        });
}
