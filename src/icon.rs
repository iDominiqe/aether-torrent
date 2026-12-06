use tao::window::Icon;

type Rgb = (f32, f32, f32);

/// Renders a crisp anti-aliased RGBA icon (row-major top-down) tailored to `theme`.
pub fn render_theme_rgba(theme: &str, size: u32) -> Vec<u8> {
    let s = size.max(8) as usize;
    let mut rgba = vec![0u8; s * s * 4];
    let inv = 1.0f32 / (s - 1) as f32;
    let themed_colors = crate::themes::theme(theme).map(|theme| {
        let as_float = |(r, g, b): crate::themes::Rgb| (f32::from(r), f32::from(g), f32::from(b));
        (
            as_float(theme.background),
            as_float(theme.accent),
            as_float(theme.secondary),
        )
    });

    for y in 0..s {
        for x in 0..s {
            let fx = x as f32 * inv;
            let fy = y as f32 * inv;
            let px = fx - 0.5;
            let py = fy - 0.5;

            // Rounded squircle SDF
            let half = 0.45f32;
            let radius = 0.16f32;
            let ax = px.abs();
            let ay = py.abs();
            let qx = (ax - (half - radius)).max(0.0);
            let qy = (ay - (half - radius)).max(0.0);
            let sdf = (qx * qx + qy * qy).sqrt() - radius;

            let aa = 1.35 * inv;
            let shape_alpha = ((-sdf + aa * 0.5) / aa).clamp(0.0, 1.0);
            if shape_alpha <= 0.0 {
                continue;
            }

            let t = (fx * 0.6 + fy * 0.4).clamp(0.0, 1.0);
            let border_mix = smoothstep(-0.042, -0.004, sdf);

            let (mut r, mut g, mut b) = match theme {
                "new_year" => {
                    let base = lerp_rgb((10.0, 54.0, 41.0), (88.0, 16.0, 40.0), t);
                    lerp_rgb(base, (250.0, 204.0, 92.0), border_mix * 0.65)
                }
                "flat_nord" => {
                    let base = lerp_rgb((46.0, 52.0, 64.0), (59.0, 66.0, 82.0), t);
                    lerp_rgb(base, (136.0, 192.0, 208.0), border_mix * 0.45)
                }
                "flat_mocha" => {
                    let base = lerp_rgb((30.0, 30.0, 46.0), (49.0, 50.0, 68.0), t);
                    lerp_rgb(base, (203.0, 166.0, 247.0), border_mix * 0.55)
                }
                "flat_solaris" => {
                    let base = lerp_rgb((22.0, 24.0, 28.0), (38.0, 30.0, 22.0), t);
                    lerp_rgb(base, (245.0, 158.0, 11.0), border_mix * 0.65)
                }
                "flat_light" => {
                    let base = lerp_rgb((37.0, 99.0, 235.0), (14.0, 165.0, 233.0), t);
                    lerp_rgb(base, (255.0, 255.0, 255.0), border_mix * 0.35)
                }
                _ => {
                    let (base, edge) = if let Some((background, accent, _)) = themed_colors {
                        (lerp_rgb(background, accent, t * 0.14), accent)
                    } else {
                        (lerp_rgb((11.0, 16.0, 38.0), (36.0, 20.0, 68.0), t), (56.0, 189.0, 248.0))
                    };
                    lerp_rgb(base, edge, border_mix * 0.55)
                }
            };

            let (fg_rgb, fg_alpha) = match theme {
                "new_year" => draw_snowflake_emblem(px, py, inv),
                "flat_nord" => draw_nord_diamond_emblem(px, py, inv),
                "flat_mocha" => {
                    draw_orbital_emblem(px, py, inv, (203.0, 166.0, 247.0), (245.0, 194.0, 231.0))
                }
                "flat_solaris" => draw_solaris_emblem(px, py, inv),
                "flat_light" => {
                    draw_orbital_emblem(px, py, inv, (255.0, 255.0, 255.0), (224.0, 242.0, 254.0))
                }
                _ => match themed_colors {
                    Some((_, accent, secondary)) => draw_orbital_emblem(px, py, inv, accent, secondary),
                    None => draw_orbital_emblem(
                        px * 0.84,
                        py * 0.84,
                        inv * 0.84,
                        (83.0, 225.0, 255.0),
                        (180.0, 151.0, 255.0),
                    ),
                },
            };

            if fg_alpha > 0.0 {
                (r, g, b) = lerp_rgb((r, g, b), fg_rgb, fg_alpha);
            }

            let idx = (y * s + x) * 4;
            rgba[idx] = r.clamp(0.0, 255.0) as u8;
            rgba[idx + 1] = g.clamp(0.0, 255.0) as u8;
            rgba[idx + 2] = b.clamp(0.0, 255.0) as u8;
            rgba[idx + 3] = (shape_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    rgba
}

/// Builds a 64x64 `tao::window::Icon` for the window / taskbar matching `theme`.
pub fn build_tao_icon(theme: &str) -> anyhow::Result<Icon> {
    let size = 64u32;
    let rgba = render_theme_rgba(theme, size);
    Ok(Icon::from_rgba(rgba, size, size)?)
}

/// Packs 32-bpp DIB images for Windows tray, shortcut, and large Explorer views.
#[allow(dead_code)]
pub fn build_multi_size_ico(theme: &str) -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64, 256];
    let dibs: Vec<(u32, Vec<u8>)> = sizes
        .iter()
        .map(|&sz| (sz, build_ico_dib_bytes(theme, sz)))
        .collect();

    let count = dibs.len() as u16;
    let total_payload: usize = dibs.iter().map(|d| d.1.len()).sum();
    let mut out = Vec::with_capacity(6 + dibs.len() * 16 + total_payload);

    // ICONDIR header
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type = ICO
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (dibs.len() as u32) * 16;
    for (sz, dib) in &dibs {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        out.push(dim);
        out.push(dim);
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += dib.len() as u32;
    }

    for (_, dib) in dibs {
        out.extend_from_slice(&dib);
    }
    out
}

/// Builds a native Win32 `HICON` handle from a 32-bpp DIB matching `theme`.
#[cfg(target_os = "windows")]
pub fn build_win32_hicon(
    theme: &str,
    size: u32,
) -> Option<windows_sys::Win32::UI::WindowsAndMessaging::HICON> {
    let dib = build_ico_dib_bytes(theme, size);
    // SAFETY: `dib` contains a valid 40-byte `BITMAPINFOHEADER` followed by `size * size` BGRA pixels
    // and the 1-bpp AND mask matching Win32 `CreateIconFromResourceEx`.
    let hicon = unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::CreateIconFromResourceEx(
            dib.as_ptr(),
            dib.len() as u32,
            1,
            0x0003_0000,
            size as i32,
            size as i32,
            0,
        )
    };
    if hicon.is_null() {
        None
    } else {
        Some(hicon)
    }
}

fn build_ico_dib_bytes(theme: &str, size: u32) -> Vec<u8> {
    let rgba = render_theme_rgba(theme, size);
    let s = size as usize;
    let and_row_bytes = (s.div_ceil(32)) * 4;
    let xor_bytes = s * s * 4;
    let and_bytes = and_row_bytes * s;
    let mut dib = Vec::with_capacity(40 + xor_bytes + and_bytes);

    // BITMAPINFOHEADER (40 bytes), biHeight = size * 2 (XOR + AND mask)
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&(size as i32).to_le_bytes());
    dib.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&(xor_bytes as u32).to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());

    // Bottom-up BGRA pixel rows
    for y in (0..s).rev() {
        for x in 0..s {
            let idx = (y * s + x) * 4;
            dib.push(rgba[idx + 2]);
            dib.push(rgba[idx + 1]);
            dib.push(rgba[idx]);
            dib.push(rgba[idx + 3]);
        }
    }

    dib.resize(dib.len() + and_bytes, 0u8);
    dib
}

fn lerp_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let u = t.clamp(0.0, 1.0);
    (
        a.0 + (b.0 - a.0) * u,
        a.1 + (b.1 - a.1) * u,
        a.2 + (b.2 - a.2) * u,
    )
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn aa_mask(dist: f32, inv: f32) -> f32 {
    let aa = (1.6 * inv).max(0.015);
    ((aa - dist) / (2.0 * aa)).clamp(0.0, 1.0)
}

fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let denom = vx * vx + vy * vy;
    let h = if denom > 1e-6 {
        ((wx * vx + wy * vy) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = wx - vx * h;
    let dy = wy - vy * h;
    (dx * dx + dy * dy).sqrt()
}

fn draw_orbital_emblem(px: f32, py: f32, inv: f32, c1: Rgb, c2: Rgb) -> (Rgb, f32) {
    let r = (px * px + py * py).sqrt();
    let core_glow = (-r * 5.2).exp() * 0.35;

    // Rotated orbital ellipse (~ -28 deg)
    let angle = -0.49f32;
    let (sa, ca) = angle.sin_cos();
    let rx = px * ca - py * sa;
    let ry = px * sa + py * ca;
    let e1 = ((rx / 0.30).powi(2) + (ry / 0.13).powi(2)).sqrt();
    let ring1_dist = ((e1 - 1.0).abs() * 0.15) - 0.016;
    let ring1 = aa_mask(ring1_dist, inv);

    // Secondary counter-tilted thin arc (~ +34 deg)
    let angle2 = 0.59f32;
    let (sa2, ca2) = angle2.sin_cos();
    let rx2 = px * ca2 - py * sa2;
    let ry2 = px * sa2 + py * ca2;
    let e2 = ((rx2 / 0.25).powi(2) + (ry2 / 0.16).powi(2)).sqrt();
    let ring2_dist = ((e2 - 1.0).abs() * 0.14) - 0.013;
    let ring2 = aa_mask(ring2_dist, inv) * 0.85;

    // Bright star core
    let core = aa_mask(r - 0.075, inv);

    let alpha = (core_glow + ring1 + ring2 + core).clamp(0.0, 1.0);
    let mix_t = (px + 0.35).clamp(0.0, 1.0);
    let ring_col = lerp_rgb(c1, c2, mix_t);
    let mut rgb = ring_col;
    if core > 0.05 {
        rgb = lerp_rgb(rgb, (250.0, 253.0, 255.0), core.min(1.0));
    }
    (rgb, alpha)
}

fn draw_snowflake_emblem(px: f32, py: f32, inv: f32) -> (Rgb, f32) {
    let r = (px * px + py * py).sqrt();
    let mut best = 1.0f32;
    for k in 0..3 {
        let ang = k as f32 * (std::f32::consts::PI / 3.0) + std::f32::consts::FRAC_PI_2;
        let dx = ang.cos() * 0.28;
        let dy = ang.sin() * 0.28;
        best = best.min(seg_dist(px, py, -dx, -dy, dx, dy) - 0.022);
    }
    let flake = aa_mask(best, inv);
    let center = aa_mask(r - 0.078, inv);
    let halo = (-r * 5.5).exp() * 0.28;
    let alpha = (flake + center + halo).clamp(0.0, 1.0);
    let rgb = lerp_rgb((254.0, 243.0, 199.0), (251.0, 191.0, 36.0), (r * 2.4).clamp(0.0, 1.0));
    (rgb, alpha)
}

fn draw_nord_diamond_emblem(px: f32, py: f32, inv: f32) -> (Rgb, f32) {
    let manhattan = px.abs() + py.abs();
    let outer = aa_mask((manhattan - 0.30).abs() - 0.026, inv);
    let inner = aa_mask(manhattan - 0.14, inv);
    let alpha = (outer + inner).clamp(0.0, 1.0);
    let rgb = lerp_rgb((136.0, 192.0, 208.0), (236.0, 239.0, 244.0), inner);
    (rgb, alpha)
}

fn draw_solaris_emblem(px: f32, py: f32, inv: f32) -> (Rgb, f32) {
    let r = (px * px + py * py).sqrt();
    let corona = aa_mask((r - 0.24).abs() - 0.024, inv);
    let core = aa_mask(r - 0.115, inv);
    let glow = (-r * 4.5).exp() * 0.35;
    let alpha = (corona + core + glow).clamp(0.0, 1.0);
    let rgb = lerp_rgb((245.0, 158.0, 11.0), (254.0, 243.0, 199.0), core);
    (rgb, alpha)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn generates_distinct_theme_icons_and_ico() {
        let themes = [
            "aether_dark",
            "new_year",
            "flat_nord",
            "flat_mocha",
            "flat_solaris",
            "flat_light",
            "aurora_drift",
            "copper_circuit",
            "glacier_glass",
            "yuki_matsuri",
            "midnight_respawn",
            "phantom_district",
            "orbital_relay",
            "emberkeep",
            "foxfire_grove",
            "sakura_ink",
            "graphite_studio",
            "manga_noir",
            "abyssal_sonar",
            "night_train",
        ];
        let mut distinct = std::collections::HashSet::new();
        for t in themes {
            let rgba = render_theme_rgba(t, 32);
            assert_eq!(rgba.len(), 32 * 32 * 4);
            assert!(rgba.iter().skip(3).step_by(4).any(|&a| a > 200));
            assert!(distinct.insert(rgba), "Duplicate icon for {t}");

            let ico = build_multi_size_ico(t);
            assert!(ico.len() > 256);
            assert_eq!(&ico[0..6], &[0, 0, 1, 0, 6, 0]);
        }
    }

    #[test]
    fn shipped_icon_matches_the_default_orbital_icon() {
        assert_eq!(
            include_bytes!("../installer/aether.ico").as_slice(),
            build_multi_size_ico("aether_dark"),
        );
    }

    #[test]
    #[ignore]
    fn export_app_icon() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("installer/aether.ico");
        std::fs::write(path, build_multi_size_ico("aether_dark")).unwrap();
    }

    #[test]
    #[ignore]
    fn export_installer_assets() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("installer");
        export_app_icon();

        let banner = build_wizard_banner_bmp(240, 459);
        std::fs::write(dir.join("wizard-banner.bmp"), banner).unwrap();

        let small = build_wizard_small_bmp(110, 110);
        std::fs::write(dir.join("wizard-small.bmp"), small).unwrap();
    }

    fn build_wizard_banner_bmp(width: usize, height: usize) -> Vec<u8> {
        build_bmp_24(width, height, |fx, fy| {
            let base = lerp_rgb((8.0, 11.0, 24.0), (22.0, 16.0, 46.0), (fx * 0.4 + fy * 0.6).clamp(0.0, 1.0));
            let glow_cx = fx - 0.5;
            let glow_cy = fy - 0.68;
            let r = (glow_cx * glow_cx + glow_cy * glow_cy).sqrt();
            let nebula = (-r * 4.5).exp() * 0.48;
            let mut col = lerp_rgb(base, (56.0, 189.0, 248.0), nebula);

            // Cosmic orbital rings
            let (fg, fa) = draw_orbital_emblem((fx - 0.5) * 0.72, (fy - 0.68) * 1.18, 0.004, (56.0, 189.0, 248.0), (167.0, 139.0, 250.0));
            if fa > 0.0 {
                col = lerp_rgb(col, fg, fa * 0.9);
            }

            // Crisp subtle stars
            let hx = ((fx * 97.0).sin() * 43_758.547).fract().abs();
            let hy = ((fy * 131.0).cos() * 24_634.635).fract().abs();
            if hx > 0.994 && hy > 0.96 {
                col = lerp_rgb(col, (240.0, 248.0, 255.0), 0.75);
            }
            col
        })
    }

    fn build_wizard_small_bmp(width: usize, height: usize) -> Vec<u8> {
        let rgba = render_theme_rgba("aether_dark", width as u32);
        build_bmp_24(width, height, |fx, fy| {
            let x = ((fx * (width - 1) as f32).round() as usize).min(width - 1);
            let y = ((fy * (height - 1) as f32).round() as usize).min(height - 1);
            let idx = (y * width + x) * 4;
            let a = rgba[idx + 3] as f32 / 255.0;
            let bg = (255.0, 255.0, 255.0);
            let fg = (rgba[idx] as f32, rgba[idx + 1] as f32, rgba[idx + 2] as f32);
            lerp_rgb(bg, fg, a)
        })
    }

    fn build_bmp_24<F>(width: usize, height: usize, pixel_fn: F) -> Vec<u8>
    where
        F: Fn(f32, f32) -> Rgb,
    {
        let row_bytes = (width * 3).div_ceil(4) * 4;
        let img_bytes = row_bytes * height;
        let total_bytes = 54 + img_bytes;
        let mut out = Vec::with_capacity(total_bytes);

        // BITMAPFILEHEADER (14 bytes)
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&(total_bytes as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&54u32.to_le_bytes());

        // BITMAPINFOHEADER (40 bytes)
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&(width as i32).to_le_bytes());
        out.extend_from_slice(&(height as i32).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&24u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(img_bytes as u32).to_le_bytes());
        out.extend_from_slice(&2835i32.to_le_bytes());
        out.extend_from_slice(&2835i32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());

        let inv_w = 1.0 / (width.saturating_sub(1).max(1) as f32);
        let inv_h = 1.0 / (height.saturating_sub(1).max(1) as f32);
        for y in (0..height).rev() {
            let fy = y as f32 * inv_h;
            for x in 0..width {
                let fx = x as f32 * inv_w;
                let (r, g, b) = pixel_fn(fx, fy);
                out.push(b.clamp(0.0, 255.0) as u8);
                out.push(g.clamp(0.0, 255.0) as u8);
                out.push(r.clamp(0.0, 255.0) as u8);
            }
            let pad = row_bytes.saturating_sub(width * 3);
            if pad > 0 {
                out.resize(out.len() + pad, 0);
            }
        }
        out
    }
}
