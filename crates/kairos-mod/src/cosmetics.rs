use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

fn default_scale_one() -> f32 {
    1.0
}

/// Client-only soundtrack configuration (`audio/soundtrack.toml`).
/// Excluded from `kairos-net` BLAKE3 logic mod verification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundtrackConfig {
    pub menu: Option<String>,
    pub fighter_select: Option<String>,
    pub battle: Option<String>,
    pub battle_playlist: Vec<String>,
    pub victory: Option<String>,
    pub arena_overrides: BTreeMap<String, String>,
    pub fighter_themes: BTreeMap<String, String>,
    #[serde(default = "default_scale_one")]
    pub volume_scale: f32,
}

impl Default for SoundtrackConfig {
    fn default() -> Self {
        Self {
            menu: None,
            fighter_select: None,
            battle: None,
            battle_playlist: Vec::new(),
            victory: None,
            arena_overrides: BTreeMap::new(),
            fighter_themes: BTreeMap::new(),
            volume_scale: 1.0,
        }
    }
}

impl SoundtrackConfig {
    pub fn clamped(mut self) -> Self {
        self.volume_scale = if self.volume_scale.is_finite() {
            self.volume_scale.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self
    }

    /// Merges non-empty fields from an overriding layer on top of `self`.
    pub fn overlay(&mut self, patch: Self) {
        if patch.menu.is_some() {
            self.menu = patch.menu;
        }
        if patch.fighter_select.is_some() {
            self.fighter_select = patch.fighter_select;
        }
        if patch.battle.is_some() {
            self.battle = patch.battle;
        }
        if !patch.battle_playlist.is_empty() {
            self.battle_playlist = patch.battle_playlist;
        }
        if patch.victory.is_some() {
            self.victory = patch.victory;
        }
        for (k, v) in patch.arena_overrides {
            self.arena_overrides.insert(k, v);
        }
        for (k, v) in patch.fighter_themes {
            self.fighter_themes.insert(k, v);
        }
        self.volume_scale = patch.volume_scale;
    }
}

/// Single SFX override entry in `sfx.toml` (`path` relative to mod root / VFS).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SfxEntry {
    pub path: String,
    #[serde(default = "default_scale_one")]
    pub gain: f32,
    #[serde(default = "default_scale_one")]
    pub pitch: f32,
}

impl Default for SfxEntry {
    fn default() -> Self {
        Self {
            path: String::new(),
            gain: 1.0,
            pitch: 1.0,
        }
    }
}

impl SfxEntry {
    pub fn clamped(mut self) -> Self {
        self.gain = if self.gain.is_finite() {
            self.gain.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self.pitch = if self.pitch.is_finite() {
            self.pitch.clamp(0.5, 2.0)
        } else {
            1.0
        };
        self
    }
}

/// Client-only SFX override map (`sfx.toml` or `fighters/<id>/sfx.toml`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SfxConfig {
    /// Keyed by event slug: `whoosh`, `hit_light`, `hit_medium`, `hit_heavy`,
    /// `block`, `perfect_parry`, `guard_break`, `snap_step`, `kairos_cancel`,
    /// `round_announce`, `fight_slash`, `ko_boom`, `ui_hover`, `ui_confirm`.
    pub entries: BTreeMap<String, SfxEntry>,
}

impl SfxConfig {
    pub fn clamped(mut self) -> Self {
        for v in self.entries.values_mut() {
            *v = std::mem::take(v).clamped();
        }
        self
    }

    pub fn overlay(&mut self, patch: Self) {
        for (k, v) in patch.entries {
            self.entries.insert(k, v.clamped());
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VfxShape {
    #[default]
    Ring,
    Diamond,
    Cross,
    Starburst,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VfxBurstStyle {
    pub primary_color: String,
    pub secondary_color: String,
    pub shape: VfxShape,
    #[serde(default = "default_scale_one")]
    pub scale: f32,
    #[serde(default = "default_scale_one")]
    pub duration_scale: f32,
    #[serde(default = "default_scale_one")]
    pub impact_frame_intensity: f32,
}

impl Default for VfxBurstStyle {
    fn default() -> Self {
        Self {
            primary_color: "#FF4F17".to_owned(),
            secondary_color: "#F4F5F6".to_owned(),
            shape: VfxShape::Ring,
            scale: 1.0,
            duration_scale: 1.0,
            impact_frame_intensity: 1.0,
        }
    }
}

impl VfxBurstStyle {
    pub fn clamped(mut self) -> Self {
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(0.25, 3.0)
        } else {
            1.0
        };
        self.duration_scale = if self.duration_scale.is_finite() {
            self.duration_scale.clamp(0.25, 3.0)
        } else {
            1.0
        };
        self.impact_frame_intensity = if self.impact_frame_intensity.is_finite() {
            self.impact_frame_intensity.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self
    }

    pub fn primary_rgb_f32(&self) -> [f32; 3] {
        parse_hex_rgb_f32(&self.primary_color, [1.0, 0.31, 0.09])
    }

    pub fn secondary_rgb_f32(&self) -> [f32; 3] {
        parse_hex_rgb_f32(&self.secondary_color, [0.96, 0.96, 0.96])
    }
}

/// Client-only geometric VFX & Impact Frame overrides (`vfx.toml` or `fighters/<id>/vfx.toml`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VfxConfig {
    #[serde(default = "default_scale_one")]
    pub impact_frame_intensity: f32,
    /// Keyed by VFX kind (`whiff`, `clean_hit`, `heavy_hit`, `blocked`, `perfect_parry`,
    /// `guard_break`, `kairos_cancel`, `proj_clash`).
    pub styles: BTreeMap<String, VfxBurstStyle>,
}

impl VfxConfig {
    pub fn clamped(mut self) -> Self {
        self.impact_frame_intensity = if self.impact_frame_intensity.is_finite() {
            self.impact_frame_intensity.clamp(0.0, 2.0)
        } else {
            1.0
        };
        for v in self.styles.values_mut() {
            *v = std::mem::take(v).clamped();
        }
        self
    }

    pub fn overlay(&mut self, patch: Self) {
        self.impact_frame_intensity = patch.impact_frame_intensity;
        for (k, v) in patch.styles {
            self.styles.insert(k, v.clamped());
        }
    }

    pub fn style_for(&self, key: &str) -> Option<&VfxBurstStyle> {
        self.styles.get(key)
    }
}

pub fn parse_hex_rgb_f32(hex: &str, fallback: [f32; 3]) -> [f32; 3] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
    }
    fallback
}
