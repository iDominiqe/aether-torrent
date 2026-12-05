use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Stroke, Vec2};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tracing::debug;

/// Semantic color tokens for the Obsidian Glassmorphic dark and frosted light themes.
#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg_window: Color32,
    pub bg_sidebar: Color32,
    pub bg_card: Color32,
    pub bg_card_hover: Color32,
    pub bg_card_selected: Color32,
    pub bg_input: Color32,
    pub border_subtle: Color32,
    pub border_bright: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_violet: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub dot_matrix: Color32,
    pub chart_palette: [Color32; 8],
}

impl ThemePalette {
    pub fn for_mode(dark_mode: bool, glass_effect: bool, glass_opacity: f32) -> Self {
        let clamped = glass_opacity.clamp(0.50, 0.98);
        let alpha_main = if glass_effect {
            (clamped * 228.0) as u8
        } else {
            255
        };
        let alpha_side = if glass_effect {
            (clamped * 212.0) as u8
        } else {
            255
        };
        let alpha_card = if glass_effect {
            (clamped * 204.0).min(242.0) as u8
        } else {
            255
        };
        let alpha_hover = if glass_effect {
            (clamped * 228.0).min(248.0) as u8
        } else {
            255
        };

        if dark_mode {
            Self {
                bg_window: Color32::from_rgba_unmultiplied(7, 9, 14, alpha_main),
                bg_sidebar: Color32::from_rgba_unmultiplied(11, 14, 21, alpha_side),
                bg_card: Color32::from_rgba_unmultiplied(17, 22, 33, alpha_card),
                bg_card_hover: Color32::from_rgba_unmultiplied(26, 33, 49, alpha_hover),
                bg_card_selected: Color32::from_rgba_unmultiplied(22, 37, 62, alpha_hover),
                bg_input: Color32::from_rgba_unmultiplied(12, 16, 24, 218),
                border_subtle: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                border_bright: Color32::from_rgba_unmultiplied(255, 255, 255, 42),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_secondary: Color32::from_rgb(138, 150, 170),
                accent: Color32::from_rgb(56, 189, 248),
                accent_violet: Color32::from_rgb(168, 85, 247),
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                dot_matrix: Color32::from_rgba_unmultiplied(148, 163, 184, 20),
                chart_palette: [
                    Color32::from_rgb(56, 189, 248),
                    Color32::from_rgb(52, 211, 153),
                    Color32::from_rgb(168, 85, 247),
                    Color32::from_rgb(244, 114, 182),
                    Color32::from_rgb(251, 191, 36),
                    Color32::from_rgb(96, 165, 250),
                    Color32::from_rgb(251, 146, 60),
                    Color32::from_rgb(45, 212, 191),
                ],
            }
        } else {
            Self {
                bg_window: Color32::from_rgba_unmultiplied(242, 245, 250, alpha_main),
                bg_sidebar: Color32::from_rgba_unmultiplied(233, 238, 247, alpha_side),
                bg_card: Color32::from_rgba_unmultiplied(255, 255, 255, alpha_card),
                bg_card_hover: Color32::from_rgba_unmultiplied(248, 250, 255, alpha_hover),
                bg_card_selected: Color32::from_rgba_unmultiplied(226, 238, 255, alpha_hover),
                bg_input: Color32::from_rgba_unmultiplied(255, 255, 255, 235),
                border_subtle: Color32::from_rgba_unmultiplied(15, 23, 42, 22),
                border_bright: Color32::from_rgba_unmultiplied(15, 23, 42, 46),
                text_primary: Color32::from_rgb(15, 23, 42),
                text_secondary: Color32::from_rgb(88, 102, 126),
                accent: Color32::from_rgb(2, 132, 199),
                accent_violet: Color32::from_rgb(126, 34, 206),
                success: Color32::from_rgb(5, 150, 105),
                warning: Color32::from_rgb(217, 119, 6),
                danger: Color32::from_rgb(220, 38, 38),
                dot_matrix: Color32::from_rgba_unmultiplied(15, 23, 42, 16),
                chart_palette: [
                    Color32::from_rgb(2, 132, 199),
                    Color32::from_rgb(5, 150, 105),
                    Color32::from_rgb(126, 34, 206),
                    Color32::from_rgb(219, 39, 119),
                    Color32::from_rgb(217, 119, 6),
                    Color32::from_rgb(37, 99, 235),
                    Color32::from_rgb(234, 88, 12),
                    Color32::from_rgb(13, 148, 136),
                ],
            }
        }
    }
}

/// Applies modern glassmorphic spacing, typography, and color styling to `egui::Context`.
pub fn apply_theme(
    ctx: &egui::Context,
    dark_mode: bool,
    glass_effect: bool,
    glass_opacity: f32,
) {
    let palette = ThemePalette::for_mode(dark_mode, glass_effect, glass_opacity);
    let mut visuals = if dark_mode {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.window_fill = if dark_mode {
        Color32::from_rgba_unmultiplied(13, 17, 26, 242)
    } else {
        Color32::from_rgba_unmultiplied(252, 253, 255, 245)
    };
    visuals.panel_fill = palette.bg_window;
    visuals.faint_bg_color = palette.bg_sidebar;
    visuals.extreme_bg_color = palette.bg_input;
    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.window_stroke = Stroke::new(1.0, palette.border_bright);

    visuals.widgets.noninteractive.bg_fill = palette.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(9);

    visuals.widgets.inactive.bg_fill = if dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 11)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 12)
    };
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(9);

    visuals.widgets.hovered.bg_fill = if dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 22)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 22)
    };
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.accent.gamma_multiply(0.7));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(9);

    visuals.widgets.active.bg_fill = palette.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(9);

    let theme = if dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(theme);
    ctx.style_mut_of(theme, |style| {
        style.visuals = visuals;
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.window_margin = Margin::same(16);
        style.spacing.scroll.bar_width = 6.0;
        style.animation_time = 0.16;
    });
}

/// Applies native Windows 11 rounded corners and Acrylic/Mica glass blur backdrop.
pub fn configure_window_effects<W: HasWindowHandle>(
    window: &W,
    dark_mode: bool,
    glass_effect: bool,
    glass_opacity: f32,
) {
    #[cfg(target_os = "windows")]
    {
        if let Ok(handle) = window.window_handle()
            && let RawWindowHandle::Win32(win32) = handle.as_raw()
        {
            const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
            let corner_pref: i32 = 2; // DWMWCP_ROUND
            let hwnd = win32.hwnd.get() as windows_sys::Win32::Foundation::HWND;
            // SAFETY: `hwnd` is a valid top-level Win32 window handle obtained from `winit` via `HasWindowHandle`.
            unsafe {
                windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&raw const corner_pref).cast(),
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }

        if glass_effect {
            let tint = if dark_mode {
                let a = (glass_opacity.clamp(0.50, 0.98) * 190.0) as u8;
                (8, 10, 16, a)
            } else {
                let a = (glass_opacity.clamp(0.50, 0.98) * 215.0) as u8;
                (242, 246, 252, a)
            };
            if let Err(err) = window_vibrancy::apply_acrylic(window, Some(tint)) {
                debug!(error = %err, "Acrylic unavailable, trying Mica");
                let _ = window_vibrancy::apply_mica(window, Some(dark_mode));
            }
        } else {
            let _ = window_vibrancy::clear_acrylic(window);
            let _ = window_vibrancy::clear_mica(window);
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (window, dark_mode, glass_effect, glass_opacity);
    }
}

/// Paints a subtle dot-matrix canvas background inspired by modern obsidian node editors.
pub fn draw_dot_matrix_bg(painter: &egui::Painter, rect: Rect, dot_color: Color32, spacing: f32) {
    if !rect.is_positive() || spacing < 8.0 {
        return;
    }
    let clipped = painter.with_clip_rect(rect);
    let mut y = rect.top() + spacing * 0.5;
    while y < rect.bottom() {
        let mut x = rect.left() + spacing * 0.5;
        while x < rect.right() {
            clipped.circle_filled(Pos2::new(x, y), 1.0, dot_color);
            x += spacing;
        }
        y += spacing;
    }
}

/// Draws a smooth, animated neon progress bar with subtle outer bloom.
pub fn draw_glow_bar(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    id: egui::Id,
    width: f32,
    height: f32,
    target_fraction: f32,
    color: Color32,
) {
    let target = target_fraction.clamp(0.0, 1.0);
    let anim = ui
        .ctx()
        .animate_value_with_time(id, target, 0.22)
        .clamp(0.0, 1.0);

    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let rounding = CornerRadius::same((height * 0.5).round() as u8);
    let painter = ui.painter();

    painter.rect_filled(rect, rounding, palette.bg_input);
    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(0.6, palette.border_subtle),
        egui::StrokeKind::Inside,
    );

    if anim > 0.002 {
        let fill_w = (rect.width() * anim).max(height.min(rect.width()));
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));

        // Soft outer bloom layers
        painter.rect_filled(
            fill_rect.expand(2.8),
            CornerRadius::same(((height * 0.5) + 2.0).round() as u8),
            color.gamma_multiply(0.14),
        );
        painter.rect_filled(
            fill_rect.expand(1.2),
            CornerRadius::same(((height * 0.5) + 1.0).round() as u8),
            color.gamma_multiply(0.28),
        );
        painter.rect_filled(fill_rect, rounding, color);

        // Bright leading edge highlight
        if fill_w > 6.0 {
            let tip_x = fill_rect.right() - height * 0.45;
            let tip_y = fill_rect.center().y;
            painter.circle_filled(
                Pos2::new(tip_x, tip_y),
                height * 0.36,
                Color32::WHITE.gamma_multiply(0.55),
            );
        }
    }
}

/// Draws a sleek animated pill toggle switch.
pub fn draw_toggle_switch(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    on: &mut bool,
) -> egui::Response {
    let desired_size = Vec2::new(36.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let track_color = Color32::from_rgba_unmultiplied(
        egui::lerp(palette.bg_input.r() as f32..=palette.accent.r() as f32, t) as u8,
        egui::lerp(palette.bg_input.g() as f32..=palette.accent.g() as f32, t) as u8,
        egui::lerp(palette.bg_input.b() as f32..=palette.accent.b() as f32, t) as u8,
        235,
    );

    let painter = ui.painter();
    let radius = rect.height() * 0.5;
    painter.rect_filled(rect, CornerRadius::same(10), track_color);
    painter.rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(
            1.0,
            if response.hovered() {
                palette.border_bright
            } else {
                palette.border_subtle
            },
        ),
        egui::StrokeKind::Inside,
    );

    if *on {
        painter.rect_filled(
            rect.expand(1.5),
            CornerRadius::same(11),
            palette.accent.gamma_multiply(0.14 * t),
        );
    }

    let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    let knob_center = Pos2::new(knob_x, rect.center().y);
    painter.circle_filled(knob_center, radius - 2.6, Color32::WHITE);

    response
}

/// Procedurally generates a crisp 64x64 RGBA window/taskbar icon for Windows.
pub fn build_app_icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 / (size - 1) as f32;
            let fy = y as f32 / (size - 1) as f32;

            let cx = (fx - 0.5).abs();
            let cy = (fy - 0.5).abs();
            let half = 0.44;
            let radius = 0.16;
            let dx = (cx - (half - radius)).max(0.0);
            let dy = (cy - (half - radius)).max(0.0);
            let dist = (dx * dx + dy * dy).sqrt() - radius;

            if dist <= 0.0 {
                let t = (fx * 0.55 + fy * 0.45).clamp(0.0, 1.0);
                let mut r = (14.0 + t * 42.0) as u8;
                let mut g = (116.0 + t * 76.0) as u8;
                let mut b = (224.0 + t * 28.0) as u8;

                let in_stem = (fx - 0.5).abs() <= 0.085 && (0.24..=0.56).contains(&fy);
                let in_head = (0.48..=0.72).contains(&fy) && (fx - 0.5).abs() <= (0.72 - fy) * 0.95;
                let in_bar = (fx - 0.5).abs() <= 0.24 && (0.76..=0.82).contains(&fy);

                if in_stem || in_head || in_bar {
                    r = 248;
                    g = 252;
                    b = 255;
                }

                let idx = (y * size + x) * 4;
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = 255;
            }
        }
    }

    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
