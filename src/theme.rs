use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Rect, Stroke, Vec2};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tracing::debug;

/// Semantic color tokens for the minimalist pitch-charcoal and frosted light themes.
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
    pub track_bg: Color32,
    pub chart_palette: [Color32; 8],
}

impl ThemePalette {
    pub fn for_mode(dark_mode: bool, glass_effect: bool, glass_opacity: f32) -> Self {
        let clamped = glass_opacity.clamp(0.50, 0.98);
        let alpha_main = if glass_effect {
            (clamped * 238.0) as u8
        } else {
            255
        };
        let alpha_side = if glass_effect {
            (clamped * 224.0) as u8
        } else {
            255
        };
        let alpha_card = if glass_effect {
            (clamped * 212.0).min(244.0) as u8
        } else {
            255
        };
        let alpha_hover = if glass_effect {
            (clamped * 236.0).min(250.0) as u8
        } else {
            255
        };

        if dark_mode {
            Self {
                bg_window: Color32::from_rgba_unmultiplied(6, 7, 10, alpha_main),
                bg_sidebar: Color32::from_rgba_unmultiplied(9, 10, 14, alpha_side),
                bg_card: Color32::from_rgba_unmultiplied(17, 19, 24, alpha_card),
                bg_card_hover: Color32::from_rgba_unmultiplied(27, 30, 38, alpha_hover),
                bg_card_selected: Color32::from_rgba_unmultiplied(32, 36, 46, alpha_hover),
                bg_input: Color32::from_rgba_unmultiplied(13, 15, 20, 225),
                border_subtle: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                border_bright: Color32::from_rgba_unmultiplied(255, 255, 255, 30),
                text_primary: Color32::from_rgb(236, 240, 244),
                text_secondary: Color32::from_rgb(112, 118, 130),
                accent: Color32::from_rgb(90, 200, 250),
                accent_violet: Color32::from_rgb(167, 139, 250),
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                track_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                chart_palette: [
                    Color32::from_rgb(90, 200, 250),
                    Color32::from_rgb(74, 222, 128),
                    Color32::from_rgb(167, 139, 250),
                    Color32::from_rgb(244, 114, 182),
                    Color32::from_rgb(251, 191, 36),
                    Color32::from_rgb(96, 165, 250),
                    Color32::from_rgb(251, 146, 60),
                    Color32::from_rgb(45, 212, 191),
                ],
            }
        } else {
            Self {
                bg_window: Color32::from_rgba_unmultiplied(243, 245, 249, alpha_main),
                bg_sidebar: Color32::from_rgba_unmultiplied(235, 238, 244, alpha_side),
                bg_card: Color32::from_rgba_unmultiplied(255, 255, 255, alpha_card),
                bg_card_hover: Color32::from_rgba_unmultiplied(246, 248, 252, alpha_hover),
                bg_card_selected: Color32::from_rgba_unmultiplied(228, 234, 244, alpha_hover),
                bg_input: Color32::from_rgba_unmultiplied(255, 255, 255, 238),
                border_subtle: Color32::from_rgba_unmultiplied(15, 23, 42, 18),
                border_bright: Color32::from_rgba_unmultiplied(15, 23, 42, 38),
                text_primary: Color32::from_rgb(17, 24, 39),
                text_secondary: Color32::from_rgb(100, 110, 128),
                accent: Color32::from_rgb(14, 165, 233),
                accent_violet: Color32::from_rgb(139, 92, 246),
                success: Color32::from_rgb(22, 163, 74),
                warning: Color32::from_rgb(217, 119, 6),
                danger: Color32::from_rgb(220, 38, 38),
                track_bg: Color32::from_rgba_unmultiplied(15, 23, 42, 16),
                chart_palette: [
                    Color32::from_rgb(14, 165, 233),
                    Color32::from_rgb(22, 163, 74),
                    Color32::from_rgb(139, 92, 246),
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

/// Applies minimalist dark/light styling and smooth animation timings to `egui::Context`.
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
        Color32::from_rgba_unmultiplied(14, 16, 21, 246)
    } else {
        Color32::from_rgba_unmultiplied(252, 253, 255, 248)
    };
    visuals.panel_fill = palette.bg_window;
    visuals.faint_bg_color = palette.bg_sidebar;
    visuals.extreme_bg_color = palette.bg_input;
    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.window_stroke = Stroke::new(1.0, palette.border_bright);
    visuals.menu_corner_radius = CornerRadius::same(8);

    visuals.widgets.noninteractive.bg_fill = palette.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(7);

    visuals.widgets.inactive.bg_fill = if dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 8)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 10)
    };
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);

    visuals.widgets.hovered.bg_fill = if dark_mode {
        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 18)
    };
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.border_bright);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);

    visuals.widgets.active.bg_fill = palette.bg_card_selected;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(7);

    let theme = if dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    ctx.set_theme(theme);
    ctx.style_mut_of(theme, |style| {
        style.visuals = visuals;
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(10.0, 5.0);
        style.spacing.window_margin = Margin::same(14);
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
                let a = (glass_opacity.clamp(0.50, 0.98) * 195.0) as u8;
                (6, 7, 10, a)
            } else {
                let a = (glass_opacity.clamp(0.50, 0.98) * 215.0) as u8;
                (243, 245, 249, a)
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

/// Draws a sleek, thin animated progress bar with subtle outer glow (matching the reference mockup).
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
        .animate_value_with_time(id, target, 0.20)
        .clamp(0.0, 1.0);

    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
    let rounding = CornerRadius::same((height * 0.5).round().max(2.0) as u8);
    let painter = ui.painter();

    painter.rect_filled(rect, rounding, palette.track_bg);

    if anim > 0.002 {
        let fill_w = (rect.width() * anim).max(height.min(rect.width()));
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));

        painter.rect_filled(
            fill_rect.expand(2.0),
            CornerRadius::same(((height * 0.5) + 1.5).round() as u8),
            color.gamma_multiply(0.15),
        );
        painter.rect_filled(fill_rect, rounding, color);
    }
}

/// Draws a sleek animated pill toggle switch matching the bottom-left toggles in the reference mockup.
pub fn draw_toggle_switch(
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    on: &mut bool,
) -> egui::Response {
    let desired_size = Vec2::new(32.0, 17.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let off_bg = palette.track_bg;
    let on_bg = palette.accent;
    let track_color = Color32::from_rgba_unmultiplied(
        egui::lerp(off_bg.r() as f32..=on_bg.r() as f32, t) as u8,
        egui::lerp(off_bg.g() as f32..=on_bg.g() as f32, t) as u8,
        egui::lerp(off_bg.b() as f32..=on_bg.b() as f32, t) as u8,
        egui::lerp(90.0..=235.0, t) as u8,
    );

    let painter = ui.painter();
    let radius = rect.height() * 0.5;
    painter.rect_filled(rect, CornerRadius::same(9), track_color);

    let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    let knob_center = Pos2::new(knob_x, rect.center().y);
    painter.circle_filled(knob_center, radius - 2.4, Color32::WHITE);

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
