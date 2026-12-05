use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Margin, Pos2, RichText, Stroke, Vec2};

use crate::{theme::ThemePalette, ui::UiAction};

pub fn render_header(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    search_query: &mut String,
    actions: &mut Vec<UiAction>,
) {
    let ctx = ui.ctx().clone();
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    egui::Panel::top("header_bar")
        .exact_size(40.0)
        .frame(
            egui::Frame::new()
                .fill(palette.bg_sidebar)
                .stroke(Stroke::new(1.0, palette.border_subtle))
                .inner_margin(Margin::symmetric(14, 7)),
        )
        .show(ui, |ui| {
            let total_w = ui.available_width().max(520.0);
            let left_w = 336.0;
            let right_w = 104.0;
            let center_w = (total_w - left_w - right_w - 16.0).max(120.0);
            let row_h = 26.0;

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                // Left: Brand emblem + crisp ghost action buttons (fixed width prevents jump on maximize)
                ui.allocate_ui_with_layout(
                    Vec2::new(left_w, row_h),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                        let (icon_rect, _) =
                            ui.allocate_exact_size(Vec2::new(18.0, 18.0), egui::Sense::hover());
                        let c = icon_rect.center();
                        let painter = ui.painter();
                        painter.circle_filled(Pos2::new(c.x - 3.5, c.y - 3.2), 2.1, palette.accent);
                        painter.circle_filled(
                            Pos2::new(c.x + 3.5, c.y - 3.2),
                            1.8,
                            palette.accent.gamma_multiply(0.75),
                        );
                        painter.circle_filled(
                            Pos2::new(c.x - 3.5, c.y + 3.2),
                            1.8,
                            palette.accent.gamma_multiply(0.75),
                        );
                        painter.circle_filled(Pos2::new(c.x + 3.5, c.y + 3.2), 2.1, palette.accent);

                        ui.label(
                            RichText::new("FERRITE")
                                .color(palette.text_primary)
                                .strong()
                                .size(12.5),
                        );

                        ui.add_space(10.0);

                        for (label, hint, action_kind) in [
                            ("+ Файл", "Открыть .torrent файл", 0u8),
                            ("+ Magnet", "Добавить magnet-ссылку или URL", 1u8),
                            ("Буфер", "Вставить magnet-ссылку из буфера (Ctrl+V)", 2u8),
                        ] {
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .color(palette.text_secondary)
                                    .size(12.0),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, palette.border_subtle))
                            .corner_radius(CornerRadius::same(6))
                            .min_size(Vec2::new(0.0, 23.0));
                            if ui.add(btn).on_hover_text(hint).clicked() {
                                match action_kind {
                                    0 => actions.push(UiAction::PickTorrentFile),
                                    1 => actions.push(UiAction::OpenAddMagnetModal),
                                    _ => actions.push(UiAction::PasteMagnetFromClipboard),
                                }
                            }
                        }
                    },
                );

                // Center: Draggable titlebar region + centered compact search bar
                ui.allocate_ui_with_layout(
                    Vec2::new(center_w, row_h),
                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        let drag_rect = ui.max_rect();
                        let drag_resp = ui.interact(
                            drag_rect,
                            egui::Id::unique("titlebar_drag_area"),
                            egui::Sense::click_and_drag(),
                        );
                        if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                        }
                        if drag_resp.double_clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
                        }

                        let search_w = (center_w - 20.0).clamp(110.0, 220.0);
                        ui.add_sized(
                            [search_w, 22.0],
                            egui::TextEdit::singleline(search_query)
                                .hint_text("Поиск торрентов..."),
                        );
                    },
                );

                // Right: Fixed-size Windows control buttons
                ui.allocate_ui_with_layout(
                    Vec2::new(right_w, row_h),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);

                        let close_btn = egui::Button::new(
                            RichText::new("✕").color(palette.text_secondary).size(12.0),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(30.0, 24.0));
                        let close_resp = ui.add(close_btn).on_hover_text("Закрыть");
                        if close_resp.hovered() {
                            ui.painter().rect_filled(
                                close_resp.rect,
                                CornerRadius::same(5),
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
                                .size(12.0),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(30.0, 24.0));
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
                            RichText::new("—").color(palette.text_secondary).size(12.0),
                        )
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(30.0, 24.0));
                        if ui.add(min_btn).on_hover_text("Свернуть").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    },
                );
            });
        });
}
