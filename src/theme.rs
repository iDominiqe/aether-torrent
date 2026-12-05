use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2};

/// Semantic color tokens for the current light or dark theme.
#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg_window: Color32,
    pub bg_sidebar: Color32,
    pub bg_card: Color32,
    pub bg_card_selected: Color32,
    pub bg_input: Color32,
    pub border_subtle: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

impl ThemePalette {
    pub fn for_mode(dark_mode: bool) -> Self {
        if dark_mode {
            Self {
                bg_window: Color32::from_rgb(15, 20, 28),
                bg_sidebar: Color32::from_rgb(20, 26, 36),
                bg_card: Color32::from_rgb(24, 31, 44),
                bg_card_selected: Color32::from_rgb(31, 42, 60),
                bg_input: Color32::from_rgb(18, 24, 34),
                border_subtle: Color32::from_rgb(44, 54, 72),
                text_primary: Color32::from_rgb(232, 238, 246),
                text_secondary: Color32::from_rgb(142, 155, 174),
                accent: Color32::from_rgb(59, 130, 246),
                accent_soft: Color32::from_rgba_premultiplied(30, 58, 108, 140),
                success: Color32::from_rgb(16, 185, 129),
                warning: Color32::from_rgb(245, 158, 11),
                danger: Color32::from_rgb(239, 68, 68),
            }
        } else {
            Self {
                bg_window: Color32::from_rgb(244, 246, 250),
                bg_sidebar: Color32::from_rgb(236, 240, 247),
                bg_card: Color32::from_rgb(255, 255, 255),
                bg_card_selected: Color32::from_rgb(235, 243, 255),
                bg_input: Color32::from_rgb(248, 250, 252),
                border_subtle: Color32::from_rgb(214, 222, 234),
                text_primary: Color32::from_rgb(24, 33, 47),
                text_secondary: Color32::from_rgb(94, 108, 130),
                accent: Color32::from_rgb(37, 99, 235),
                accent_soft: Color32::from_rgb(219, 234, 254),
                success: Color32::from_rgb(5, 150, 105),
                warning: Color32::from_rgb(217, 119, 6),
                danger: Color32::from_rgb(220, 38, 38),
            }
        }
    }
}

/// Applies modern spacing, typography, and color styling to `egui::Context`.
pub fn apply_theme(ctx: &egui::Context, dark_mode: bool) {
    let palette = ThemePalette::for_mode(dark_mode);
    let mut visuals = if dark_mode {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.window_fill = palette.bg_card;
    visuals.panel_fill = palette.bg_window;
    visuals.faint_bg_color = palette.bg_sidebar;
    visuals.extreme_bg_color = palette.bg_input;
    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.window_stroke = Stroke::new(1.0, palette.border_subtle);

    visuals.widgets.noninteractive.bg_fill = palette.bg_card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    visuals.widgets.inactive.bg_fill = if dark_mode {
        Color32::from_rgb(33, 42, 58)
    } else {
        Color32::from_rgb(234, 239, 247)
    };
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = if dark_mode {
        Color32::from_rgb(45, 57, 78)
    } else {
        Color32::from_rgb(221, 229, 242)
    };
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = palette.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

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
        style.spacing.window_margin = Margin::same(14);
        style.spacing.scroll.bar_width = 8.0;
    });
}

/// Procedurally generates a crisp 64x64 RGBA window/taskbar icon for Windows.
pub fn build_app_icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 / (size - 1) as f32;
            let fy = y as f32 / (size - 1) as f32;

            // Rounded square SDF
            let cx = (fx - 0.5).abs();
            let cy = (fy - 0.5).abs();
            let half = 0.44;
            let radius = 0.14;
            let dx = (cx - (half - radius)).max(0.0);
            let dy = (cy - (half - radius)).max(0.0);
            let dist = (dx * dx + dy * dy).sqrt() - radius;

            if dist <= 0.0 {
                // Smooth diagonal blue-to-cyan gradient
                let t = (fx * 0.6 + fy * 0.4).clamp(0.0, 1.0);
                let mut r = (28.0 + t * 22.0) as u8;
                let mut g = (92.0 + t * 88.0) as u8;
                let mut b = (232.0 + t * 20.0) as u8;

                // Crisp white download arrow glyph inside
                let in_stem = (fx - 0.5).abs() <= 0.085 && (0.24..=0.56).contains(&fy);
                let in_head = (0.48..=0.72).contains(&fy) && (fx - 0.5).abs() <= (0.72 - fy) * 0.95;
                let in_bar = (fx - 0.5).abs() <= 0.24 && (0.76..=0.82).contains(&fy);

                if in_stem || in_head || in_bar {
                    r = 248;
                    g = 251;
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
