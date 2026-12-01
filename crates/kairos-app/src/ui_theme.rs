use std::path::Path;

use egui::Color32;

/// Neo-Tactical Kinetic palette tokens for KAIROS commercial menus and HUD.
pub const BG_VOID: Color32 = Color32::from_rgba_premultiplied(11, 12, 14, 238);
pub const BG_SCRIM: Color32 = Color32::from_rgba_premultiplied(11, 12, 14, 212);
pub const BG_PANEL: Color32 = Color32::from_rgba_premultiplied(18, 20, 24, 236);
pub const BG_PANEL_ELEVATED: Color32 = Color32::from_rgba_premultiplied(24, 27, 33, 242);
pub const BG_BAR_TRACK: Color32 = Color32::from_rgba_premultiplied(22, 25, 32, 224);

pub const HAIRLINE: Color32 = Color32::from_rgb(37, 41, 50);
pub const HAIRLINE_BRIGHT: Color32 = Color32::from_rgb(62, 69, 84);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(244, 245, 246);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(140, 147, 161);
pub const TEXT_DARK: Color32 = Color32::from_rgb(11, 12, 14);

pub const SIGNAL_ACCENT: Color32 = Color32::from_rgb(255, 79, 23);
pub const P1_DEFAULT_ACCENT: Color32 = Color32::from_rgb(255, 79, 23);
pub const P2_DEFAULT_ACCENT: Color32 = Color32::from_rgb(239, 68, 68);

pub const HP_GOLD: Color32 = Color32::from_rgb(245, 196, 48);
pub const HP_CRITICAL: Color32 = Color32::from_rgb(235, 64, 72);
pub const HP_TRAIL: Color32 = Color32::from_rgba_premultiplied(244, 245, 246, 200);
pub const STAMINA_CYAN: Color32 = Color32::from_rgb(186, 202, 224);
pub const GUARD_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const DANGER_RED: Color32 = Color32::from_rgb(239, 68, 68);

const DISPLAY_FAMILY_NAME: &str = "kairos_display";
const MONO_FAMILY_NAME: &str = "kairos_mono";

#[inline]
pub fn color_from_rgb(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

#[inline]
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Fast-in / sharp-settle cubic ease-out (`0..=1` input).
#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Fighting-game exponential startup-to-active ease (`0..=1` input).
#[inline]
pub fn ease_out_expo(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        1.0
    } else {
        1.0 - 2.0_f32.powf(-10.0 * t)
    }
}

/// Frame-rate independent exponential smoothing toward `target`.
#[inline]
pub fn approach_exp(current: f32, target: f32, speed: f32, dt: f32) -> f32 {
    let alpha = (1.0 - (-speed * dt.max(0.0)).exp()).clamp(0.0, 1.0);
    current + (target - current) * alpha
}

#[inline]
pub fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |u: u8, v: u8| -> u8 { ((u as f32) + ((v as f32) - (u as f32)) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()), lerp(a.a(), b.a()))
}

#[inline]
pub fn font_display(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(DISPLAY_FAMILY_NAME.into()))
}

#[inline]
pub fn font_mono(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name(MONO_FAMILY_NAME.into()))
}

#[inline]
pub fn font_body(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Proportional)
}

/// Registers optional custom fonts from `assets/fonts/` with clean built-in fallbacks
/// and applies Swiss-Brutalist crisp visuals (used by menus while keeping F1 editor readable).
pub fn configure_theme_and_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let display_loaded = try_load_font_family(
        &mut fonts,
        DISPLAY_FAMILY_NAME,
        &[
            "assets/fonts/Display.ttf",
            "assets/fonts/BebasNeue-Regular.ttf",
            "assets/fonts/SpaceGrotesk-Bold.ttf",
            "assets/fonts/Oswald-Bold.ttf",
        ],
    );
    if !display_loaded {
        fonts.families.insert(
            egui::FontFamily::Name(DISPLAY_FAMILY_NAME.into()),
            fonts
                .families
                .get(&egui::FontFamily::Proportional)
                .cloned()
                .unwrap_or_default(),
        );
    }

    let mono_loaded = try_load_font_family(
        &mut fonts,
        MONO_FAMILY_NAME,
        &[
            "assets/fonts/Mono.ttf",
            "assets/fonts/JetBrainsMono-Medium.ttf",
            "assets/fonts/JetBrainsMono-Regular.ttf",
        ],
    );
    if !mono_loaded {
        fonts.families.insert(
            egui::FontFamily::Name(MONO_FAMILY_NAME.into()),
            fonts
                .families
                .get(&egui::FontFamily::Monospace)
                .cloned()
                .unwrap_or_default(),
        );
    }

    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.window_corner_radius = egui::CornerRadius::ZERO;
    visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.active.corner_radius = egui::CornerRadius::ZERO;
    visuals.panel_fill = Color32::from_rgba_premultiplied(15, 19, 27, 232);
    visuals.window_fill = Color32::from_rgba_premultiplied(15, 19, 27, 238);
    visuals.window_stroke = egui::Stroke::new(1.0, HAIRLINE_BRIGHT);
    ctx.set_visuals(visuals);
}

fn try_load_font_family(
    fonts: &mut egui::FontDefinitions,
    family_key: &str,
    candidate_paths: &[&str],
) -> bool {
    for rel in candidate_paths {
        let p = Path::new(rel);
        if p.is_file()
            && let Ok(bytes) = std::fs::read(p)
        {
            fonts.font_data.insert(
                family_key.to_owned(),
                egui::FontData::from_owned(bytes).into(),
            );
            fonts.families.insert(
                egui::FontFamily::Name(family_key.into()),
                vec![family_key.to_owned()],
            );
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_and_color_helpers_stay_bounded() {
        assert!((ease_out_cubic(0.0) - 0.0).abs() < 1e-6);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < 1e-6);
        assert!((ease_out_expo(-0.5) - 0.0).abs() < 1e-6);
        assert!((ease_out_expo(1.5) - 1.0).abs() < 1e-6);
        let mid = approach_exp(0.0, 1.0, 12.0, 1.0 / 60.0);
        assert!(mid > 0.0 && mid < 1.0);
        assert_eq!(color_from_rgb([230, 57, 70]), Color32::from_rgb(230, 57, 70));
    }

    #[test]
    fn configure_theme_and_fonts_succeeds_without_assets_dir() {
        let ctx = egui::Context::default();
        configure_theme_and_fonts(&ctx);
        let mut out = ctx.run_pass(egui::RawInput::default(), |ctx| {
            egui::Area::new(egui::Id::unique("theme_smoke")).show(ctx, |ui| {
                ui.painter().text(
                    egui::pos2(0.0, 0.0),
                    egui::Align2::LEFT_TOP,
                    "KAIROS",
                    font_display(24.0),
                    TEXT_PRIMARY,
                );
            });
        });
        out.textures_delta.clear();
    }
}
