use std::path::Path;
use std::sync::OnceLock;

use egui::Color32;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct TokenColor {
    pub hex: String,
    pub rgb: [u8; 3],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenPalette {
    pub bg_void: TokenColor,
    pub bg_panel: TokenColor,
    pub bg_elevated: TokenColor,
    pub bg_bar_track: TokenColor,
    pub hairline: TokenColor,
    pub hairline_bright: TokenColor,
    pub text_primary: TokenColor,
    pub text_muted: TokenColor,
    pub text_dark: TokenColor,
    pub signal_accent: TokenColor,
    pub status_ok: TokenColor,
    pub status_warn: TokenColor,
    pub status_danger: TokenColor,
    pub hp_gold: TokenColor,
    pub stamina_cyan: TokenColor,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TokenTypography {
    pub display: String,
    pub body: String,
    pub mono: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenGeometry {
    pub chamfer_sm_px: u32,
    pub chamfer_md_px: u32,
    pub chamfer_lg_px: u32,
    pub hairline_px: u32,
    pub rail_width_px: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenMotion {
    pub ease_css: String,
    pub wipe_duration_ms: u32,
    pub reveal_duration_ms: u32,
    pub approach_speed: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenLinks {
    pub discord_url: String,
    pub itch_url: String,
    pub kofi_url: String,
    pub github_sponsors_url: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DesignTokens {
    pub name: String,
    pub version: String,
    pub palette: TokenPalette,
    pub typography: TokenTypography,
    pub geometry: TokenGeometry,
    pub motion: TokenMotion,
    pub links: TokenLinks,
}

const DESIGN_TOKENS_JSON: &str = include_str!("../../../design/tokens.json");
static DESIGN_TOKENS: OnceLock<DesignTokens> = OnceLock::new();

pub fn design_tokens() -> &'static DesignTokens {
    DESIGN_TOKENS.get_or_init(|| {
        serde_json::from_str(DESIGN_TOKENS_JSON).expect("valid design/tokens.json")
    })
}

pub fn discord_url() -> String {
    std::env::var("KAIROS_DISCORD_URL")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| design_tokens().links.discord_url.clone())
}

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
pub fn compute_ui_scale(screen: egui::Rect) -> f32 {
    (screen.height() / 900.0).clamp(0.72, 1.15)
}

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

    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| o.theme_preference = egui::ThemePreference::Dark);

    let mut visuals = egui::Visuals::dark();
    visuals.dark_mode = true;
    visuals.window_corner_radius = egui::CornerRadius::ZERO;
    visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.active.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.open.corner_radius = egui::CornerRadius::ZERO;

    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_PANEL;
    visuals.extreme_bg_color = BG_VOID;
    visuals.faint_bg_color = BG_PANEL_ELEVATED;
    visuals.code_bg_color = BG_VOID;
    visuals.window_stroke = egui::Stroke::new(1.0, HAIRLINE_BRIGHT);
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.hyperlink_color = SIGNAL_ACCENT;
    visuals.selection.bg_fill = SIGNAL_ACCENT;
    visuals.selection.stroke = egui::Stroke::new(1.0, TEXT_DARK);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = BG_PANEL_ELEVATED;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, HAIRLINE);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT_MUTED);

    visuals.widgets.inactive.bg_fill = BG_PANEL_ELEVATED;
    visuals.widgets.inactive.weak_bg_fill = BG_PANEL_ELEVATED;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, HAIRLINE);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(30, 34, 44);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(30, 34, 44);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, SIGNAL_ACCENT);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);

    visuals.widgets.active.bg_fill = SIGNAL_ACCENT;
    visuals.widgets.active.weak_bg_fill = SIGNAL_ACCENT;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0, TEXT_DARK);

    visuals.widgets.open.bg_fill = BG_PANEL_ELEVATED;
    visuals.widgets.open.weak_bg_fill = BG_PANEL_ELEVATED;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, HAIRLINE_BRIGHT);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0, TEXT_PRIMARY);

    ctx.set_visuals_of(egui::Theme::Dark, visuals.clone());
    ctx.set_visuals_of(egui::Theme::Light, visuals.clone());
    ctx.set_visuals(visuals);
}

/// Editorial dark frame used by compact floating tool panels and confirmation dialogs
/// so no `egui::Window` ever renders light-gray defaults.
pub fn kairos_window_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(BG_PANEL)
        .stroke(egui::Stroke::new(1.0, HAIRLINE_BRIGHT))
        .inner_margin(egui::Margin::same(12))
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
                    "BLAKE3: 5b72079c",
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

    #[test]
    fn design_tokens_json_matches_rust_theme_constants() {
        let t = design_tokens();
        assert_eq!(color_from_rgb(t.palette.signal_accent.rgb), SIGNAL_ACCENT);
        assert_eq!(color_from_rgb(t.palette.hairline.rgb), HAIRLINE);
        assert_eq!(color_from_rgb(t.palette.text_primary.rgb), TEXT_PRIMARY);
        assert_eq!(color_from_rgb(t.palette.text_muted.rgb), TEXT_MUTED);
        assert_eq!(color_from_rgb(t.palette.hp_gold.rgb), HP_GOLD);
        assert_eq!(color_from_rgb(t.palette.status_danger.rgb), DANGER_RED);
        assert_eq!(t.typography.display, "Big Shoulders Display");
        assert_eq!(t.typography.body, "Chakra Petch");
        assert_eq!(t.typography.mono, "JetBrains Mono");
        assert!(!discord_url().is_empty());
    }
}
