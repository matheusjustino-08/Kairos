use std::path::Path;

use egui::Color32;

/// Authorial Kinetic Poster palette tokens ("Precision Arena Instrument").
pub const BG_VOID: Color32 = Color32::from_rgba_premultiplied(9, 10, 12, 244);
pub const BG_SCRIM: Color32 = Color32::from_rgba_premultiplied(9, 10, 12, 188);
pub const BG_PANEL: Color32 = Color32::from_rgba_premultiplied(17, 19, 24, 236);
pub const BG_PANEL_ELEVATED: Color32 = Color32::from_rgba_premultiplied(23, 26, 33, 244);
pub const BG_BAR_TRACK: Color32 = Color32::from_rgba_premultiplied(18, 21, 27, 228);

pub const HAIRLINE: Color32 = Color32::from_rgb(36, 40, 50);
pub const HAIRLINE_BRIGHT: Color32 = Color32::from_rgb(66, 74, 90);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(244, 243, 239);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(138, 145, 158);
pub const TEXT_DARK: Color32 = Color32::from_rgb(9, 10, 12);

pub const SIGNAL_ACCENT: Color32 = Color32::from_rgb(255, 79, 23);
pub const P1_DEFAULT_ACCENT: Color32 = Color32::from_rgb(255, 79, 23);
pub const P2_DEFAULT_ACCENT: Color32 = Color32::from_rgb(239, 68, 68);

pub const HP_GOLD: Color32 = Color32::from_rgb(245, 196, 48);
pub const HP_CRITICAL: Color32 = Color32::from_rgb(235, 64, 72);
pub const HP_TRAIL: Color32 = Color32::from_rgba_premultiplied(255, 188, 92, 215);
pub const STAMINA_CYAN: Color32 = Color32::from_rgb(200, 210, 224);
pub const GUARD_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const DANGER_RED: Color32 = Color32::from_rgb(239, 68, 68);

const DISPLAY_FAMILY_NAME: &str = "kairos_display";
const BODY_FAMILY_NAME: &str = "kairos_body";
const MONO_FAMILY_NAME: &str = "kairos_mono";

const EMBEDDED_DISPLAY_TTF: &[u8] =
    include_bytes!("../../../assets/fonts/BigShouldersDisplay-Black.ttf");
const EMBEDDED_BODY_TTF: &[u8] = include_bytes!("../../../assets/fonts/ChakraPetch-SemiBold.ttf");
const EMBEDDED_MONO_TTF: &[u8] = include_bytes!("../../../assets/fonts/JetBrainsMono-Medium.ttf");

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

/// Frame-rate independent exponential smoothing toward `target` (`1.0 - (-k * dt).exp()`).
#[inline]
pub fn approach_exp(current: f32, target: f32, speed: f32, dt: f32) -> f32 {
    let alpha = (1.0 - (-speed * dt.max(0.0)).exp()).clamp(0.0, 1.0);
    current + (target - current) * alpha
}

#[inline]
pub fn mix_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |u: u8, v: u8| -> u8 { ((u as f32) + ((v as f32) - (u as f32)) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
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

/// Registers KAIROS custom typography (`Big Shoulders Display` Black, `Chakra Petch` SemiBold,
/// and `JetBrains Mono` Medium) from `assets/fonts/` with guaranteed embedded TTF bytes so the
/// game never falls back to `egui`'s default Ubuntu/Hack fonts.
pub fn configure_theme_and_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let display_bytes = read_optional_font(&[
        "assets/fonts/BigShouldersDisplay-Black.ttf",
        "assets/fonts/Display.ttf",
    ])
    .unwrap_or_else(|| EMBEDDED_DISPLAY_TTF.to_vec());

    let body_bytes = read_optional_font(&[
        "assets/fonts/ChakraPetch-SemiBold.ttf",
        "assets/fonts/Body.ttf",
    ])
    .unwrap_or_else(|| EMBEDDED_BODY_TTF.to_vec());

    let mono_bytes = read_optional_font(&[
        "assets/fonts/JetBrainsMono-Medium.ttf",
        "assets/fonts/Mono.ttf",
    ])
    .unwrap_or_else(|| EMBEDDED_MONO_TTF.to_vec());

    fonts.font_data.insert(
        DISPLAY_FAMILY_NAME.to_owned(),
        egui::FontData::from_owned(display_bytes).into(),
    );
    fonts.font_data.insert(
        BODY_FAMILY_NAME.to_owned(),
        egui::FontData::from_owned(body_bytes).into(),
    );
    fonts.font_data.insert(
        MONO_FAMILY_NAME.to_owned(),
        egui::FontData::from_owned(mono_bytes).into(),
    );

    let mut prop_chain = vec![BODY_FAMILY_NAME.to_owned()];
    if let Some(existing) = fonts.families.get(&egui::FontFamily::Proportional) {
        prop_chain.extend(existing.iter().cloned());
    }
    fonts
        .families
        .insert(egui::FontFamily::Proportional, prop_chain.clone());

    let mut display_chain = vec![DISPLAY_FAMILY_NAME.to_owned(), BODY_FAMILY_NAME.to_owned()];
    display_chain.extend(prop_chain);
    fonts.families.insert(
        egui::FontFamily::Name(DISPLAY_FAMILY_NAME.into()),
        display_chain,
    );

    let mut mono_chain = vec![MONO_FAMILY_NAME.to_owned()];
    if let Some(existing) = fonts.families.get(&egui::FontFamily::Monospace) {
        mono_chain.extend(existing.iter().cloned());
    }
    fonts
        .families
        .insert(egui::FontFamily::Monospace, mono_chain.clone());
    fonts.families.insert(
        egui::FontFamily::Name(MONO_FAMILY_NAME.into()),
        mono_chain,
    );

    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.window_corner_radius = egui::CornerRadius::ZERO;
    visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.active.corner_radius = egui::CornerRadius::ZERO;
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_PANEL;
    visuals.window_stroke = egui::Stroke::new(1.0, HAIRLINE);
    visuals.selection.bg_fill = SIGNAL_ACCENT;
    visuals.selection.stroke = egui::Stroke::new(1.0, TEXT_DARK);
    ctx.set_visuals(visuals);
}

fn read_optional_font(candidate_paths: &[&str]) -> Option<Vec<u8>> {
    for rel in candidate_paths {
        let p = Path::new(rel);
        if p.is_file()
            && let Ok(bytes) = std::fs::read(p)
            && bytes.len() > 1024
        {
            return Some(bytes);
        }
    }
    None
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
        assert_eq!(color_from_rgb([255, 79, 23]), SIGNAL_ACCENT);
    }

    #[test]
    fn configure_theme_and_fonts_succeeds_without_assets_dir() {
        assert!(EMBEDDED_DISPLAY_TTF.len() > 40_000);
        assert!(EMBEDDED_BODY_TTF.len() > 40_000);
        assert!(EMBEDDED_MONO_TTF.len() > 40_000);
        let ctx = egui::Context::default();
        configure_theme_and_fonts(&ctx);
        let mut out = ctx.run_pass(egui::RawInput::default(), |ctx| {
            egui::Area::new(egui::Id::unique("theme_smoke")).show(ctx, |ui| {
                ui.painter().text(
                    egui::pos2(0.0, 0.0),
                    egui::Align2::LEFT_TOP,
                    "KAIROS // ÇÃÕÑ",
                    font_display(48.0),
                    TEXT_PRIMARY,
                );
                ui.painter().text(
                    egui::pos2(0.0, 56.0),
                    egui::Align2::LEFT_TOP,
                    "Chakra Petch Body + Áudio",
                    font_body(16.0),
                    TEXT_PRIMARY,
                );
                ui.painter().text(
                    egui::pos2(0.0, 80.0),
                    egui::Align2::LEFT_TOP,
                    "BLAKE3: 5d04c4d6",
                    font_mono(12.0),
                    SIGNAL_ACCENT,
                );
            });
        });
        assert!(
            !out.textures_delta.set.is_empty(),
            "custom TTF glyphs must rasterize into egui font atlas"
        );
        out.textures_delta.clear();
    }
}
