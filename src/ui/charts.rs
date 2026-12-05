use std::time::Duration;

use eframe::egui::{self, Color32, CornerRadius, Margin, Mesh, Pos2, Rect, RichText, Stroke, Vec2};

use crate::{
    models::{
        CountryTrafficView, EngineSnapshot, PeerFlowMode, PeerItemView, SpeedPoint,
        TorrentItemView, format_bytes, format_eta, format_speed,
    },
    theme::{ThemePalette, draw_dot_matrix_bg, draw_glow_bar},
    ui::UiAction,
};

/// State for interactive chart filter toggles.
#[derive(Debug, Clone)]
pub struct ChartViewState {
    pub show_download_curve: bool,
    pub show_upload_curve: bool,
    pub peer_flow_mode: PeerFlowMode,
}

impl Default for ChartViewState {
    fn default() -> Self {
        Self {
            show_download_curve: true,
            show_upload_curve: true,
            peer_flow_mode: PeerFlowMode::ByCountry,
        }
    }
}

/// Renders the real-time spline transfer speed chart + 2x3 KPI grid (Image 4 style).
pub fn render_speed_overview(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    snapshot: &EngineSnapshot,
    selected: Option<&TorrentItemView>,
    chart_state: &mut ChartViewState,
) {
    let (history, down_bps, up_bps, downloaded, uploaded, seeders, peers_live, eta_label) =
        if let Some(t) = selected {
            (
                t.speed_history.as_slice(),
                t.download_speed_bps,
                t.upload_speed_bps,
                t.progress_bytes,
                t.uploaded_bytes,
                t.peers_seeders,
                t.peers_live,
                format_eta(t.eta_seconds, t.status, t.finished),
            )
        } else {
            let total_dl: u64 = snapshot
                .torrents
                .iter()
                .fold(0u64, |acc, t| acc.saturating_add(t.progress_bytes));
            let total_ul: u64 = snapshot
                .torrents
                .iter()
                .fold(0u64, |acc, t| acc.saturating_add(t.uploaded_bytes));
            let total_seeds: u32 = snapshot
                .torrents
                .iter()
                .fold(0u32, |acc, t| acc.saturating_add(t.peers_seeders));
            let total_peers: u32 = snapshot
                .torrents
                .iter()
                .fold(0u32, |acc, t| acc.saturating_add(t.peers_live));
            (
                snapshot.speed_history.as_slice(),
                snapshot.total_download_bps,
                snapshot.total_upload_bps,
                total_dl,
                total_ul,
                total_seeds,
                total_peers,
                if snapshot.torrents.is_empty() {
                    "—".to_string()
                } else {
                    format!("{} торрентов", snapshot.torrents.len())
                },
            )
        };

    let avail = ui.available_size();
    let left_width = (avail.x * 0.61).max(320.0);
    let chart_height = (avail.y - 8.0).max(120.0);

    ui.horizontal_top(|ui| {
        // Left: Smooth neon spline speed graph
        egui::Frame::new()
            .fill(palette.bg_card)
            .stroke(Stroke::new(1.0, palette.border_subtle))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(left_width - 24.0);
                ui.set_height((chart_height - 24.0).max(100.0));

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("СКОРОСТЬ ПЕРЕДАЧИ")
                            .color(palette.text_secondary)
                            .strong()
                            .size(11.0),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        draw_filter_chip(
                            ui,
                            palette,
                            "ОТДАЧА",
                            palette.accent_violet,
                            &mut chart_state.show_upload_curve,
                        );
                        draw_filter_chip(
                            ui,
                            palette,
                            "СКАЧИВАНИЕ",
                            palette.accent,
                            &mut chart_state.show_download_curve,
                        );
                    });
                });

                ui.add_space(6.0);
                let plot_size = ui.available_size();
                let (plot_rect, _) = ui.allocate_exact_size(plot_size, egui::Sense::hover());
                paint_speed_spline_canvas(
                    ui,
                    palette,
                    plot_rect,
                    history,
                    chart_state.show_download_curve,
                    chart_state.show_upload_curve,
                );
            });

        ui.add_space(10.0);

        // Right: Clean 2x3 KPI grid
        egui::Frame::new()
            .fill(palette.bg_card)
            .stroke(Stroke::new(1.0, palette.border_subtle))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((chart_height - 28.0).max(100.0));

                let ratio = if downloaded > 0 {
                    format!("{:.2}", uploaded as f64 / downloaded as f64)
                } else {
                    "0.00".to_string()
                };

                ui.columns(2, |cols| {
                    draw_kpi_block(
                        &mut cols[0],
                        palette,
                        "СКАЧИВАНИЕ / С",
                        &format!("↓ {}", format_speed(down_bps)),
                        palette.accent,
                    );
                    cols[0].add_space(10.0);
                    draw_kpi_block(
                        &mut cols[0],
                        palette,
                        "СИДЫ / ПИРЫ",
                        &format!("{seeders} / {peers_live}"),
                        palette.text_primary,
                    );
                    cols[0].add_space(10.0);
                    draw_kpi_block(
                        &mut cols[0],
                        palette,
                        "СКАЧАНО",
                        &format_bytes(downloaded),
                        palette.text_primary,
                    );

                    draw_kpi_block(
                        &mut cols[1],
                        palette,
                        "ОТДАЧА / С",
                        &format!("↑ {}", format_speed(up_bps)),
                        palette.accent_violet,
                    );
                    cols[1].add_space(10.0);
                    draw_kpi_block(
                        &mut cols[1],
                        palette,
                        "РЕЙТИНГ",
                        &ratio,
                        palette.success,
                    );
                    cols[1].add_space(10.0);
                    draw_kpi_block(
                        &mut cols[1],
                        palette,
                        if selected.is_some() {
                            "ОСТАЛОСЬ"
                        } else {
                            "АКТИВНО"
                        },
                        &eta_label,
                        palette.text_primary,
                    );
                });
            });
    });
}

/// Renders the interactive Sankey Flow Graph (by Country or by IP) + live Peer IP list.
pub fn render_peer_flow_chart(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    snapshot: &EngineSnapshot,
    selected: Option<&TorrentItemView>,
    chart_state: &mut ChartViewState,
    actions: &mut Vec<UiAction>,
) {
    let (peers, countries, target_title, target_speed_bps) = if let Some(t) = selected {
        (
            t.peers.as_slice(),
            t.countries.as_slice(),
            t.name.as_str(),
            t.download_speed_bps,
        )
    } else {
        (
            snapshot.all_peers.as_slice(),
            snapshot.all_countries.as_slice(),
            "Ваш клиент",
            snapshot.total_download_bps,
        )
    };

    // Sub-toolbar: Country vs IP segmented toggle + live counts
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("ПОТОКИ ТРАФИКА ОТ ПИРОВ")
                .color(palette.text_secondary)
                .strong()
                .size(11.0),
        );
        ui.add_space(10.0);

        for mode in [PeerFlowMode::ByCountry, PeerFlowMode::ByIp] {
            let active = chart_state.peer_flow_mode == mode;
            let btn = egui::Button::new(
                RichText::new(mode.label())
                    .color(if active {
                        Color32::WHITE
                    } else {
                        palette.text_secondary
                    })
                    .size(11.5)
                    .strong(),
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
            .corner_radius(CornerRadius::same(7));
            if ui.add(btn).clicked() {
                chart_state.peer_flow_mode = mode;
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!(
                    "Подключено: {}  •  Стран: {}",
                    peers.len(),
                    countries.len()
                ))
                .color(palette.text_secondary)
                .size(12.0),
            );
        });
    });

    ui.add_space(6.0);

    if peers.is_empty() {
        egui::Frame::new()
            .fill(palette.bg_card)
            .stroke(Stroke::new(1.0, palette.border_subtle))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((ui.available_height() - 12.0).max(90.0));
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new(
                            "Нет активных подключений к пирам — Sankey-график стран и IP-адресов появится автоматически во время скачивания или раздачи.",
                        )
                        .color(palette.text_secondary)
                        .size(13.0),
                    );
                });
            });
        return;
    }

    // Request smooth 60 FPS particle animation while peers are actively flowing
    if target_speed_bps > 0 || peers.iter().any(|p| p.download_speed_bps > 0) {
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }

    let avail = ui.available_size();
    let left_w = (avail.x * 0.59).max(320.0);
    let panel_h = (avail.y - 6.0).max(115.0);

    ui.horizontal_top(|ui| {
        // Left: Sankey Ribbon Flow Canvas
        egui::Frame::new()
            .fill(palette.bg_card)
            .stroke(Stroke::new(1.0, palette.border_subtle))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(left_w - 20.0);
                ui.set_height((panel_h - 20.0).max(95.0));
                let plot_size = ui.available_size();
                let (rect, response) = ui.allocate_exact_size(plot_size, egui::Sense::hover());

                let nodes = build_sankey_nodes(chart_state.peer_flow_mode, countries, peers);
                paint_sankey_flow(
                    ui,
                    palette,
                    rect,
                    &response,
                    &nodes,
                    target_title,
                    target_speed_bps,
                );
            });

        ui.add_space(10.0);

        // Right: Live Peer IP & Country Cards (Image 3 right-hand inspector)
        egui::Frame::new()
            .fill(palette.bg_card)
            .stroke(Stroke::new(1.0, palette.border_subtle))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_height((panel_h - 20.0).max(95.0));

                let max_peer_speed = peers
                    .iter()
                    .map(|p| p.download_speed_bps)
                    .max()
                    .unwrap_or(1)
                    .max(1);

                egui::ScrollArea::vertical()
                    .id_salt(("peer_cards_scroll", selected.map(|t| t.id)))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        for (idx, peer) in peers.iter().take(60).enumerate() {
                            let color = palette.chart_palette[idx % palette.chart_palette.len()];
                            render_peer_card(ui, palette, peer, max_peer_speed, color, actions);
                        }
                    });
            });
    });
}

struct SankeySourceNode {
    badge: String,
    title: String,
    subtitle: String,
    share: f32,
    speed_bps: u64,
    downloaded_bytes: u64,
    tooltip: String,
}

fn build_sankey_nodes(
    mode: PeerFlowMode,
    countries: &[CountryTrafficView],
    peers: &[PeerItemView],
) -> Vec<SankeySourceNode> {
    match mode {
        PeerFlowMode::ByCountry => {
            let mut nodes = Vec::new();
            let take_count = if countries.len() > 7 { 6 } else { countries.len() };
            for c in countries.iter().take(take_count) {
                let ips_preview = if c.sample_ips.is_empty() {
                    String::new()
                } else {
                    format!("\nIP: {}", c.sample_ips.join(", "))
                };
                nodes.push(SankeySourceNode {
                    badge: c.country_code.clone(),
                    title: c.country_name.clone(),
                    subtitle: format!(
                        "{:.0}% · {}",
                        c.share_fraction * 100.0,
                        if c.download_speed_bps > 0 {
                            format_speed(c.download_speed_bps)
                        } else {
                            format_bytes(c.downloaded_bytes)
                        }
                    ),
                    share: c.share_fraction,
                    speed_bps: c.download_speed_bps,
                    downloaded_bytes: c.downloaded_bytes,
                    tooltip: format!(
                        "{} [{}]\nПиров: {}\nСкорость: ↓ {}\nСкачано: {}{}",
                        c.country_name,
                        c.country_code,
                        c.peer_count,
                        format_speed(c.download_speed_bps),
                        format_bytes(c.downloaded_bytes),
                        ips_preview
                    ),
                });
            }
            if countries.len() > take_count {
                let rest = &countries[take_count..];
                let rest_share: f32 = rest.iter().map(|c| c.share_fraction).sum();
                let rest_speed: u64 = rest.iter().fold(0, |a, c| a.saturating_add(c.download_speed_bps));
                let rest_bytes: u64 = rest.iter().fold(0, |a, c| a.saturating_add(c.downloaded_bytes));
                let rest_peers: usize = rest.iter().map(|c| c.peer_count).sum();
                nodes.push(SankeySourceNode {
                    badge: "+".to_string(),
                    title: format!("Другие ({})", rest.len()),
                    subtitle: format!("{:.0}% · {} пиров", rest_share * 100.0, rest_peers),
                    share: rest_share,
                    speed_bps: rest_speed,
                    downloaded_bytes: rest_bytes,
                    tooltip: format!(
                        "Ещё {} стран\nПиров: {}\nСкорость: ↓ {}\nСкачано: {}",
                        rest.len(),
                        rest_peers,
                        format_speed(rest_speed),
                        format_bytes(rest_bytes)
                    ),
                });
            }
            nodes
        }
        PeerFlowMode::ByIp => {
            let total_speed: u64 = peers
                .iter()
                .fold(0, |acc, p| acc.saturating_add(p.download_speed_bps));
            let total_bytes: u64 = peers
                .iter()
                .fold(0, |acc, p| acc.saturating_add(p.fetched_bytes));
            let total_count = peers.len().max(1);

            peers
                .iter()
                .take(7)
                .map(|p| {
                    let share = if total_speed > 0 {
                        p.download_speed_bps as f32 / total_speed as f32
                    } else if total_bytes > 0 {
                        p.fetched_bytes as f32 / total_bytes as f32
                    } else {
                        1.0 / total_count as f32
                    };
                    SankeySourceNode {
                        badge: p.country_code.clone(),
                        title: p.ip.clone(),
                        subtitle: format!(
                            "{:.0}% · {}",
                            share * 100.0,
                            if p.download_speed_bps > 0 {
                                format_speed(p.download_speed_bps)
                            } else {
                                format_bytes(p.fetched_bytes)
                            }
                        ),
                        share: share.clamp(0.0, 1.0),
                        speed_bps: p.download_speed_bps,
                        downloaded_bytes: p.fetched_bytes,
                        tooltip: format!(
                            "{} ({}, {})\nПровайдер: {}\nКлиент: {}\nСкорость: ↓ {} / ↑ {}\nСкачано: {}",
                            p.addr,
                            p.country_name,
                            if p.city.is_empty() { "-" } else { &p.city },
                            if p.isp.is_empty() { "-" } else { &p.isp },
                            if p.client_name.is_empty() { "-" } else { &p.client_name },
                            format_speed(p.download_speed_bps),
                            format_speed(p.upload_speed_bps),
                            format_bytes(p.fetched_bytes)
                        ),
                    }
                })
                .collect()
        }
    }
}

fn paint_sankey_flow(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    rect: Rect,
    response: &egui::Response,
    nodes: &[SankeySourceNode],
    target_title: &str,
    target_speed_bps: u64,
) {
    let painter = ui.painter().with_clip_rect(rect);
    draw_dot_matrix_bg(&painter, rect, palette.dot_matrix, 22.0);

    if nodes.is_empty() {
        return;
    }

    let pad_y = 12.0;
    let src_bar_x = rect.left() + 148.0;
    let dst_bar_x = rect.right() - 122.0;
    if dst_bar_x <= src_bar_x + 40.0 {
        return;
    }

    let usable_h = (rect.height() - pad_y * 2.0).max(40.0);
    let n = nodes.len();
    let gap = 7.0;
    let total_gaps = gap * (n.saturating_sub(1) as f32);
    let min_node_h = 10.0;
    let flex_h = (usable_h - total_gaps - min_node_h * n as f32).max(0.0);

    let sum_shares: f32 = nodes.iter().map(|node| node.share.max(0.01)).sum::<f32>().max(0.01);
    let pointer_pos = response.hover_pos();
    let time = ui.ctx().input(|i| i.time);

    // Precompute source spans and proportional destination slices
    let dst_top = rect.top() + pad_y + 4.0;
    let dst_h = (usable_h - 8.0).max(20.0);

    // Draw target destination bar on the right
    let dst_bar_rect = Rect::from_min_size(Pos2::new(dst_bar_x, dst_top), Vec2::new(7.0, dst_h));
    painter.rect_filled(
        dst_bar_rect.expand(3.0),
        CornerRadius::same(6),
        palette.accent.gamma_multiply(0.18),
    );
    painter.rect_filled(dst_bar_rect, CornerRadius::same(4), palette.accent);

    // Target label on right side of destination bar
    let label_x = dst_bar_x + 14.0;
    painter.text(
        Pos2::new(label_x, rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        truncate_chars(target_title, 15),
        egui::FontId::proportional(12.0),
        palette.text_primary,
    );
    painter.text(
        Pos2::new(label_x, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        format!("↓ {}", format_speed(target_speed_bps)),
        egui::FontId::proportional(11.5),
        palette.accent,
    );

    let mut cur_src_y = rect.top() + pad_y;
    let mut cur_dst_y = dst_top;
    let mut hovered_tooltip: Option<String> = None;

    for (idx, node) in nodes.iter().enumerate() {
        let weight = node.share.max(0.01) / sum_shares;
        let src_h = min_node_h + flex_h * weight;
        let dst_slice_h = (dst_h * weight).max(4.0);

        let src_y0 = cur_src_y;
        let src_y1 = src_y0 + src_h;
        let dst_y0 = cur_dst_y;
        let dst_y1 = dst_y0 + dst_slice_h;

        cur_src_y = src_y1 + gap;
        cur_dst_y = dst_y1;

        let color = palette.chart_palette[idx % palette.chart_palette.len()];
        let label_band = Rect::from_min_max(
            Pos2::new(rect.left() + 4.0, src_y0 - 2.0),
            Pos2::new(dst_bar_x, src_y1 + 2.0),
        );
        let is_hovered = pointer_pos.is_some_and(|p| label_band.contains(p));
        if is_hovered {
            hovered_tooltip = Some(node.tooltip.clone());
        }

        // Tessellate smooth cubic Bezier ribbon between (src_bar_x + 6, src_y0..src_y1) and (dst_bar_x, dst_y0..dst_y1)
        let ribbon_alpha = if is_hovered { 0.56 } else { 0.30 };
        paint_sankey_ribbon(
            &painter,
            src_bar_x + 6.0,
            src_y0,
            src_y1,
            dst_bar_x,
            dst_y0,
            dst_y1,
            color.gamma_multiply(ribbon_alpha),
            palette.accent.gamma_multiply(ribbon_alpha * 0.85),
        );

        // Flowing animated glowing data particles along the ribbon centerline
        if node.speed_bps > 0 || node.downloaded_bytes > 0 {
            let particle_count = if node.speed_bps > 0 { 3 } else { 1 };
            let speed_hz = if node.speed_bps > 0 { 0.55 } else { 0.18 };
            for p_idx in 0..particle_count {
                let offset = p_idx as f64 / particle_count as f64;
                let phase = ((time * speed_hz + offset + idx as f64 * 0.13) % 1.0) as f32;
                let pos = eval_sankey_center(
                    src_bar_x + 6.0,
                    (src_y0 + src_y1) * 0.5,
                    dst_bar_x,
                    (dst_y0 + dst_y1) * 0.5,
                    phase,
                );
                let alpha = (1.0 - (phase - 0.5).abs() * 1.4).clamp(0.25, 1.0);
                painter.circle_filled(pos, 4.2, color.gamma_multiply(0.25 * alpha));
                painter.circle_filled(pos, 2.0, Color32::WHITE.gamma_multiply(0.9 * alpha));
            }
        }

        // Source vertical glowing node bar
        let src_rect = Rect::from_min_max(
            Pos2::new(src_bar_x, src_y0),
            Pos2::new(src_bar_x + 6.0, src_y1),
        );
        if is_hovered {
            painter.rect_filled(
                src_rect.expand(3.0),
                CornerRadius::same(5),
                color.gamma_multiply(0.28),
            );
        }
        painter.rect_filled(src_rect, CornerRadius::same(3), color);

        // Source label + country badge on the left
        let mid_y = (src_y0 + src_y1) * 0.5;
        let badge_rect = Rect::from_center_size(Pos2::new(rect.left() + 18.0, mid_y), Vec2::new(28.0, 16.0));
        painter.rect_filled(badge_rect, CornerRadius::same(4), color.gamma_multiply(0.20));
        painter.rect_stroke(
            badge_rect,
            CornerRadius::same(4),
            Stroke::new(0.8, color.gamma_multiply(0.65)),
            egui::StrokeKind::Inside,
        );
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            &node.badge,
            egui::FontId::proportional(9.5),
            color,
        );

        let title_str = truncate_chars(&node.title, 15);
        if src_h >= 24.0 {
            painter.text(
                Pos2::new(rect.left() + 38.0, mid_y - 6.0),
                egui::Align2::LEFT_CENTER,
                title_str,
                egui::FontId::proportional(11.5),
                palette.text_primary,
            );
            painter.text(
                Pos2::new(rect.left() + 38.0, mid_y + 7.0),
                egui::Align2::LEFT_CENTER,
                &node.subtitle,
                egui::FontId::proportional(10.0),
                palette.text_secondary,
            );
        } else {
            painter.text(
                Pos2::new(rect.left() + 38.0, mid_y),
                egui::Align2::LEFT_CENTER,
                format!("{title_str} · {}", node.subtitle),
                egui::FontId::proportional(10.5),
                palette.text_primary,
            );
        }
    }

    if let Some(tip) = hovered_tooltip {
        egui::Tooltip::always_open(
            ui.ctx().clone(),
            ui.layer_id(),
            egui::Id::unique("sankey_hover_tooltip"),
            egui::PopupAnchor::Pointer,
        )
        .show(|ui| {
            ui.label(RichText::new(tip).size(12.0));
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_sankey_ribbon(
    painter: &egui::Painter,
    x0: f32,
    y0_top: f32,
    y0_bot: f32,
    x1: f32,
    y1_top: f32,
    y1_bot: f32,
    left_color: Color32,
    right_color: Color32,
) {
    const STEPS: usize = 28;
    let dx = (x1 - x0) * 0.48;
    let mut mesh = Mesh::default();

    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let x = cubic_bezier_1d(x0, x0 + dx, x1 - dx, x1, t);
        let top = cubic_bezier_1d(y0_top, y0_top, y1_top, y1_top, t);
        let bot = cubic_bezier_1d(y0_bot, y0_bot, y1_bot, y1_bot, t);
        let c = lerp_color(left_color, right_color, t);
        mesh.colored_vertex(Pos2::new(x, top), c);
        mesh.colored_vertex(Pos2::new(x, bot), c);
    }

    for i in 0..STEPS {
        let base = (i * 2) as u32;
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base + 1, base + 3, base + 2);
    }

    painter.add(egui::Shape::mesh(mesh));
}

fn eval_sankey_center(x0: f32, y0: f32, x1: f32, y1: f32, t: f32) -> Pos2 {
    let dx = (x1 - x0) * 0.48;
    Pos2::new(
        cubic_bezier_1d(x0, x0 + dx, x1 - dx, x1, t),
        cubic_bezier_1d(y0, y0, y1, y1, t),
    )
}

fn cubic_bezier_1d(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let u = 1.0 - t;
    u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied(
        egui::lerp(a.r() as f32..=b.r() as f32, t) as u8,
        egui::lerp(a.g() as f32..=b.g() as f32, t) as u8,
        egui::lerp(a.b() as f32..=b.b() as f32, t) as u8,
        egui::lerp(a.a() as f32..=b.a() as f32, t) as u8,
    )
}

fn paint_speed_spline_canvas(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    rect: Rect,
    history: &[SpeedPoint],
    show_down: bool,
    show_up: bool,
) {
    let painter = ui.painter().with_clip_rect(rect);
    draw_dot_matrix_bg(&painter, rect, palette.dot_matrix, 24.0);

    // Horizontal subtle reference lines
    for frac in [0.25_f32, 0.5, 0.75] {
        let y = rect.bottom() - rect.height() * frac;
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(0.6, palette.border_subtle),
        );
    }

    if history.len() < 2 {
        return;
    }

    let max_val = history
        .iter()
        .map(|p| {
            let d = if show_down { p.down_bps } else { 0 };
            let u = if show_up { p.up_bps } else { 0 };
            d.max(u)
        })
        .max()
        .unwrap_or(0)
        .max(64 * 1024);

    let y_scale_max = (max_val as f64 * 1.18).max(1024.0);
    painter.text(
        Pos2::new(rect.left() + 6.0, rect.top() + 8.0),
        egui::Align2::LEFT_TOP,
        format!("Пик: {}", format_speed(max_val)),
        egui::FontId::proportional(10.5),
        palette.text_secondary,
    );

    if show_up {
        let pts = build_curve_points(rect, history, y_scale_max, |p| p.up_bps);
        draw_glow_spline(&painter, rect.bottom(), &pts, palette.accent_violet);
    }
    if show_down {
        let pts = build_curve_points(rect, history, y_scale_max, |p| p.down_bps);
        draw_glow_spline(&painter, rect.bottom(), &pts, palette.accent);
    }
}

fn build_curve_points(
    rect: Rect,
    history: &[SpeedPoint],
    y_scale_max: f64,
    extract: fn(&SpeedPoint) -> u64,
) -> Vec<Pos2> {
    let n = history.len();
    let pad_top = 14.0;
    let pad_bot = 6.0;
    let h = (rect.height() - pad_top - pad_bot).max(10.0);

    let raw: Vec<Pos2> = history
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let tx = if n > 1 {
                i as f32 / (n - 1) as f32
            } else {
                0.0
            };
            let norm_y = (extract(p) as f64 / y_scale_max).clamp(0.0, 1.0) as f32;
            Pos2::new(
                rect.left() + rect.width() * tx,
                rect.bottom() - pad_bot - h * norm_y,
            )
        })
        .collect();

    // Catmull-Rom spline subdivision for silky smooth curves
    let mut smooth = Vec::with_capacity(raw.len() * 4);
    for i in 0..raw.len().saturating_sub(1) {
        let p0 = if i == 0 { raw[0] } else { raw[i - 1] };
        let p1 = raw[i];
        let p2 = raw[i + 1];
        let p3 = if i + 2 < raw.len() {
            raw[i + 2]
        } else {
            raw[raw.len() - 1]
        };

        for step in 0..4 {
            let t = step as f32 / 4.0;
            smooth.push(catmull_rom(p0, p1, p2, p3, t, rect.top() + 4.0, rect.bottom() - pad_bot));
        }
    }
    if let Some(&last) = raw.last() {
        smooth.push(last);
    }
    smooth
}

fn catmull_rom(
    p0: Pos2,
    p1: Pos2,
    p2: Pos2,
    p3: Pos2,
    t: f32,
    min_y: f32,
    max_y: f32,
) -> Pos2 {
    let t2 = t * t;
    let t3 = t2 * t;
    let x = 0.5
        * ((2.0 * p1.x)
            + (-p0.x + p2.x) * t
            + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
            + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
    let y = 0.5
        * ((2.0 * p1.y)
            + (-p0.y + p2.y) * t
            + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
            + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
    Pos2::new(x, y.clamp(min_y, max_y))
}

fn draw_glow_spline(painter: &egui::Painter, baseline_y: f32, pts: &[Pos2], color: Color32) {
    if pts.len() < 2 {
        return;
    }

    // GPU-interpolated vertical gradient fill under the spline
    let mut mesh = Mesh::default();
    let top_fill = color.gamma_multiply(0.32);
    let bot_fill = Color32::TRANSPARENT;

    for &pt in pts {
        mesh.colored_vertex(pt, top_fill);
        mesh.colored_vertex(Pos2::new(pt.x, baseline_y), bot_fill);
    }
    for i in 0..pts.len().saturating_sub(1) {
        let base = (i * 2) as u32;
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base + 1, base + 3, base + 2);
    }
    painter.add(egui::Shape::mesh(mesh));

    // Soft bloom stroke + sharp main curve
    painter.add(egui::Shape::line(
        pts.to_vec(),
        Stroke::new(5.0, color.gamma_multiply(0.18)),
    ));
    painter.add(egui::Shape::line(pts.to_vec(), Stroke::new(2.0, color)));

    // Live glowing endpoint orb
    if let Some(&last) = pts.last() {
        painter.circle_filled(last, 7.0, color.gamma_multiply(0.22));
        painter.circle_filled(last, 4.0, color);
        painter.circle_filled(last, 2.0, Color32::WHITE);
    }
}

fn draw_filter_chip(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    label: &str,
    color: Color32,
    active: &mut bool,
) {
    let btn = egui::Button::new(
        RichText::new(format!("● {label}"))
            .color(if *active { color } else { palette.text_secondary })
            .size(10.5)
            .strong(),
    )
    .fill(if *active {
        color.gamma_multiply(0.14)
    } else {
        palette.bg_input
    })
    .stroke(Stroke::new(
        1.0,
        if *active {
            color.gamma_multiply(0.55)
        } else {
            palette.border_subtle
        },
    ))
    .corner_radius(CornerRadius::same(6));
    if ui.add(btn).clicked() {
        *active = !*active;
    }
}

fn draw_kpi_block(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    title: &str,
    value: &str,
    value_color: Color32,
) {
    ui.label(
        RichText::new(title)
            .color(palette.text_secondary)
            .size(10.0)
            .strong(),
    );
    ui.label(
        RichText::new(value)
            .color(value_color)
            .strong()
            .size(15.5),
    );
}

fn render_peer_card(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    peer: &PeerItemView,
    max_speed: u64,
    accent: Color32,
    actions: &mut Vec<UiAction>,
) {
    let card_resp = egui::Frame::new()
        .fill(palette.bg_input)
        .stroke(Stroke::new(1.0, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                // Country badge
                egui::Frame::new()
                    .fill(accent.gamma_multiply(0.18))
                    .stroke(Stroke::new(0.8, accent.gamma_multiply(0.55)))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&peer.country_code)
                                .color(accent)
                                .strong()
                                .size(10.5),
                        );
                    });

                let place = if peer.city.is_empty() {
                    peer.country_name.clone()
                } else {
                    format!("{}, {}", peer.country_name, peer.city)
                };
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 1.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&peer.ip)
                                .color(palette.text_primary)
                                .strong()
                                .size(12.0),
                        );
                        if !peer.protocol.is_empty() {
                            ui.label(
                                RichText::new(peer.protocol)
                                    .color(palette.text_secondary)
                                    .size(10.0),
                            );
                        }
                    });
                    ui.add(
                        egui::Label::new(
                            RichText::new(if peer.isp.is_empty() {
                                place
                            } else {
                                format!("{place} · {}", peer.isp)
                            })
                            .color(palette.text_secondary)
                            .size(10.5),
                        )
                        .truncate(),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button("Копир.")
                        .on_hover_text("Скопировать IP-адрес пира")
                        .clicked()
                    {
                        actions.push(UiAction::CopyText {
                            label: "IP-адрес пира",
                            text: peer.addr.clone(),
                        });
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                        ui.label(
                            RichText::new(format!("↓ {}", format_speed(peer.download_speed_bps)))
                                .color(if peer.download_speed_bps > 0 {
                                    palette.success
                                } else {
                                    palette.text_secondary
                                })
                                .strong()
                                .size(11.5),
                        );
                        let frac = if peer.download_speed_bps > 0 {
                            (peer.download_speed_bps as f32 / max_speed as f32).clamp(0.05, 1.0)
                        } else {
                            0.0
                        };
                        draw_glow_bar(
                            ui,
                            palette,
                            egui::Id::unique(("peer_bar", &peer.addr)),
                            64.0,
                            4.0,
                            frac,
                            accent,
                        );
                    });
                });
            });
        });

    if !peer.client_name.is_empty() {
        card_resp.response.on_hover_text(format!(
            "Адрес: {}\nКлиент: {}\nПолучено: {} · Отдано: {}",
            peer.addr,
            peer.client_name,
            format_bytes(peer.fetched_bytes),
            format_bytes(peer.uploaded_bytes)
        ));
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}
