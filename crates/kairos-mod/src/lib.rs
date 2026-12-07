#![forbid(unsafe_code)]
//! Mod loader, Asset Baker (`.glb` -> 60Hz `I48F16`), Resource Budgets, and hot-reload watcher for KAIROS.

pub mod anim_map;
pub mod baker;
pub mod cosmetics;
pub mod downloader;
pub mod glb_gen;
pub mod package;
pub mod profile;
pub mod uri;
pub mod vfs;
pub mod wasm;
pub mod watcher;

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use kairos_math::{Fix, Vec2Fix, Vec3Fix};
pub use kairos_sim::{EdgeProp, MoveKind, TriggerButton, TriggerContext};
use kairos_sim::{
    Arena2D, ArenaError, FighterMoveSet, FighterSimStats, MAX_MOVE_FRAMES, MatchRules, MoveTrigger,
    SimConfig, SimMoveData,
};
use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};

pub use anim_map::{
    AnimInventoryReport, AnimMapConfig, EXPECTED_KAIROS_ANIMS, canonicalize_anim_name,
    resolve_anim_inventory,
};
pub use baker::{
    BudgetConfig, BudgetReport, BudgetWarning, bake_glb_to_file, bake_glb_to_file_with_anim_map,
    bake_root_motion_60hz, bake_root_motion_60hz_with_anim_map, check_budgets,
    load_baked_motion_bin, save_baked_motion_bin,
};
pub use cosmetics::{
    SfxConfig, SfxEntry, SoundtrackConfig, VfxBurstStyle, VfxConfig, VfxShape, parse_hex_rgb_f32,
};
pub use downloader::{MAX_DOWNLOAD_BYTES, download_and_install_mod, extract_verified_mod_archive};
pub use glb_gen::{HumanoidStyle, generate_base_humanoid_glb, generate_styled_humanoid_glb};
pub use package::{
    FileClass, MAX_MOD_GLB_TRIANGLES, ModValidationReport, count_glb_triangles,
    is_logic_rel_path, is_safe_archive_path, validate_mod_archive_bytes, validate_mod_dir,
    validate_mod_path,
};
pub use profile::{
    ModProfile, ModProfileEntry, compute_profile_logic_blake3, default_profiles_dir,
    list_profiles, sanitize_profile_name,
};
pub use uri::KairosUri;
pub use vfs::{ModLayer, ModVfs};
pub use wasm::{
    CUSTOM_DATA_OFFSET, CompiledScript, DEFAULT_FUEL_PER_HOOK, ScriptFault, ScriptFaultReason,
    WasmScriptRuntime,
};
pub use watcher::{ModReloadKind, ModWatcher};

/// Current mod manifest API version supported by this engine build.
pub const CURRENT_MOD_API: u32 = 1;

/// Errors produced when locating, parsing, mounting, or baking a mod directory.
#[derive(Debug)]
pub enum ModError {
    NotFound(String),
    Io { path: PathBuf, source: std::io::Error },
    Toml { path: PathBuf, source: toml::de::Error },
    Validation(String),
    BoneBudgetExceeded { actual: u32, max: u32 },
    IncompatibleApi { mod_id: String, found: u32, expected: u32 },
    MissingDependency { mod_id: String, dependency: String },
    CyclicDependency { mod_id: String },
}

impl ModError {
    /// Returns an engine localization key and placeholder arguments for user-facing display.
    pub fn i18n_key_and_args(&self) -> (&'static str, Vec<(&'static str, String)>) {
        match self {
            Self::IncompatibleApi {
                mod_id,
                found,
                expected,
            } => (
                "errors.mod_api_incompatible",
                vec![
                    ("mod_id", mod_id.clone()),
                    ("found", found.to_string()),
                    ("expected", expected.to_string()),
                ],
            ),
            Self::MissingDependency { mod_id, dependency } => (
                "errors.mod_missing_dependency",
                vec![
                    ("mod_id", mod_id.clone()),
                    ("dependency", dependency.clone()),
                ],
            ),
            Self::CyclicDependency { mod_id } => (
                "errors.mod_cyclic_dependency",
                vec![("mod_id", mod_id.clone())],
            ),
            other => ("errors.mod_load", vec![("err", other.to_string())]),
        }
    }
}

impl fmt::Display for ModError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(msg) => write!(f, "mod not found: {msg}"),
            Self::Io { path, source } => {
                write!(f, "failed to read {}: {source}", path.display())
            }
            Self::Toml { path, source } => {
                write!(f, "failed to parse {}: {source}", path.display())
            }
            Self::Validation(msg) => write!(f, "mod validation error: {msg}"),
            Self::BoneBudgetExceeded { actual, max } => {
                write!(f, "bone budget exceeded: {actual} bones > max {max}")
            }
            Self::IncompatibleApi {
                mod_id,
                found,
                expected,
            } => {
                write!(
                    f,
                    "mod '{mod_id}' uses mod_api {found}, expected {expected}"
                )
            }
            Self::MissingDependency { mod_id, dependency } => {
                write!(
                    f,
                    "mod '{mod_id}' requires missing dependency '{dependency}'"
                )
            }
            Self::CyclicDependency { mod_id } => {
                write!(f, "circular mod dependency detected involving '{mod_id}'")
            }
        }
    }
}

impl std::error::Error for ModError {}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModType {
    Logic,
    Cosmetic,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub mod_api: u32,
    pub priority: i32,
    #[serde(rename = "type")]
    pub mod_type: ModType,
    #[serde(default)]
    pub dependencies: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FighterStats {
    pub fighter_id: String,
    pub display_name: String,
    pub max_hp: i32,
    pub max_stamina: i32,
    pub stamina_regen_per_frame: i32,
    pub max_guard_gauge: i32,
    pub guard_regen_per_frame: i32,
    pub guard_break_stun_frames: u16,
    #[serde(deserialize_with = "deserialize_fix")]
    pub run_speed: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub jump_velocity: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub gravity: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub air_drift_accel: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub max_air_horizontal_speed: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub dash_speed: Fix,
    pub dash_duration_frames: u16,
    pub dash_cancel_frame: u16,
    pub dash_stamina_cost: i32,
    pub dodge_duration_frames: u16,
    pub dodge_invuln_frames: u16,
    #[serde(deserialize_with = "deserialize_fix")]
    pub dodge_speed: Fix,
    pub dodge_stamina_cost: i32,
    pub substitution_stamina_cost: i32,
    #[serde(deserialize_with = "deserialize_fix")]
    pub pushbox_radius: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub pushbox_height: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub hurtbox_radius: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub hurtbox_bottom_y: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub hurtbox_top_y: Fix,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Vec3FixToml {
    #[serde(deserialize_with = "deserialize_fix")]
    x: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    y: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    z: Fix,
}

impl From<Vec3FixToml> for Vec3Fix {
    fn from(v: Vec3FixToml) -> Self {
        Self::new(v.x, v.y, v.z)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveDef {
    pub id: String,
    pub kind: MoveKind,
    pub air_ok: bool,
    pub tracking_frames: u16,
    pub cancel_into_dash_on_hit: bool,
    pub startup_frames: u16,
    pub active_frames: u16,
    pub recovery_frames: u16,
    pub damage: i32,
    pub chip_damage: i32,
    pub guard_damage: i32,
    pub stamina_cost: i32,
    pub hitstop_frames: u16,
    pub hitstun_frames: u16,
    pub blockstun_frames: u16,
    #[serde(deserialize_with = "deserialize_fix")]
    pub pushback_on_hit: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub pushback_on_block: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub launch_vel_y: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub hitbox_radius: Fix,
    #[serde(deserialize_with = "deserialize_vec3_fix")]
    pub hitbox_a: Vec3Fix,
    #[serde(deserialize_with = "deserialize_vec3_fix")]
    pub hitbox_b: Vec3Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub projectile_speed: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub projectile_radius: Fix,
    pub projectile_lifetime_frames: u16,
    #[serde(deserialize_with = "deserialize_vec3_fix")]
    pub projectile_spawn_offset: Vec3Fix,
    #[serde(default)]
    pub launcher: bool,
    #[serde(default)]
    pub anti_air: bool,
    #[serde(default)]
    pub ground_bounce: bool,
    #[serde(default)]
    pub kairos_cost: i32,
    #[serde(default)]
    pub super_flash_frames: u16,
    #[serde(default)]
    pub armor_hits: u8,
    #[serde(default)]
    pub wall_bounce: bool,
    #[serde(default)]
    pub dual_projectile: bool,
    #[serde(default)]
    pub anim_clip: Option<String>,
}

impl MoveDef {
    #[inline]
    pub const fn total_frames(&self) -> u16 {
        self.startup_frames + self.active_frames + self.recovery_frames
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveTriggerDef {
    pub button: TriggerButton,
    #[serde(default)]
    pub context: TriggerContext,
    pub move_id: String,
    #[serde(default)]
    pub from_move: Option<String>,
    #[serde(default = "default_trigger_priority")]
    pub priority: u8,
}

const fn default_trigger_priority() -> u8 {
    10
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggersFile {
    #[serde(default)]
    pub triggers: Vec<MoveTriggerDef>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaVertexDef {
    #[serde(deserialize_with = "deserialize_fix")]
    pub x: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub z: Fix,
    pub edge_prop: EdgeProp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArenaDef {
    pub id: String,
    pub name: String,
    #[serde(deserialize_with = "deserialize_fix")]
    pub p1_spawn_x: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub p1_spawn_z: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub p2_spawn_x: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub p2_spawn_z: Fix,
    pub vertices: Vec<ArenaVertexDef>,
}

/// Optional deterministic ruleset override loaded from `rules.toml` (`type = "logic"`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomRulesDef {
    pub rounds_to_win: Option<u8>,
    pub round_time_seconds: Option<u16>,
    pub one_hit_ko: bool,
    #[serde(deserialize_with = "deserialize_fix")]
    pub hp_scale: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub damage_scale: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub gravity_scale: Fix,
    pub infinite_kairos: bool,
}

impl Default for CustomRulesDef {
    fn default() -> Self {
        Self {
            rounds_to_win: None,
            round_time_seconds: None,
            one_hit_ko: false,
            hp_scale: Fix::ONE,
            damage_scale: Fix::ONE,
            gravity_scale: Fix::ONE,
            infinite_kairos: false,
        }
    }
}

impl CustomRulesDef {
    pub fn to_match_rules(&self) -> MatchRules {
        let mut r = MatchRules::standard_bo3();
        if let Some(rounds) = self.rounds_to_win {
            r.rounds_to_win = rounds.clamp(1, 5);
        }
        if let Some(secs) = self.round_time_seconds {
            if secs == 0 {
                r.infinite_time = true;
            } else {
                r.round_time_frames = secs.min(600).saturating_mul(60);
            }
        }
        r.one_hit_ko = self.one_hit_ko;
        r.hp_scale = self.hp_scale.clamp(Fix::lit("0.20"), Fix::lit("3.00"));
        r.damage_scale = self.damage_scale.clamp(Fix::lit("0.20"), Fix::lit("5.00"));
        r.gravity_scale = self.gravity_scale.clamp(Fix::lit("0.25"), Fix::lit("2.50"));
        r.infinite_kairos = self.infinite_kairos;
        r
    }
}

/// Localized display text entry inside a mod's optional `locales/<lang>.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalizedEntry {
    #[serde(default, alias = "display_name")]
    pub name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

/// Optional localization catalog loaded from `mods/<id>/locales/<lang>.toml`
/// or per-fighter `fighters/<id>/locales/<lang>.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModLocaleFile {
    #[serde(default, rename = "mod")]
    pub mod_info: Option<LocalizedEntry>,
    #[serde(default)]
    pub fighter: Option<LocalizedEntry>,
    #[serde(default)]
    pub fighters: BTreeMap<String, LocalizedEntry>,
    #[serde(default)]
    pub arenas: BTreeMap<String, LocalizedEntry>,
    #[serde(default)]
    pub moves: BTreeMap<String, LocalizedEntry>,
}

const fn default_rating() -> u8 {
    3
}

/// Character rating bars (1..=5) loaded from `profile.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FighterRatings {
    #[serde(default = "default_rating")]
    pub speed: u8,
    #[serde(default = "default_rating")]
    pub range: u8,
    #[serde(default = "default_rating")]
    pub damage: u8,
    #[serde(default = "default_rating")]
    pub defense: u8,
}

impl Default for FighterRatings {
    fn default() -> Self {
        Self {
            speed: 3,
            range: 3,
            damage: 3,
            defense: 3,
        }
    }
}

impl FighterRatings {
    /// Returns ratings clamped to the visual 1..=5 scale.
    pub fn clamped(&self) -> Self {
        Self {
            speed: self.speed.clamp(1, 5),
            range: self.range.clamp(1, 5),
            damage: self.damage.clamp(1, 5),
            defense: self.defense.clamp(1, 5),
        }
    }
}

fn default_archetype() -> String {
    "all_rounder".to_owned()
}

fn default_accent_color() -> String {
    "#00D4AA".to_owned()
}

/// Presentation-only character profile loaded from optional `profile.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FighterProfile {
    #[serde(default = "default_archetype")]
    pub archetype: String,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(default)]
    pub portrait: Option<String>,
    #[serde(default)]
    pub ratings: FighterRatings,
}

impl Default for FighterProfile {
    fn default() -> Self {
        Self {
            archetype: default_archetype(),
            accent_color: default_accent_color(),
            portrait: None,
            ratings: FighterRatings::default(),
        }
    }
}

impl FighterProfile {
    /// Parses `accent_color` (`#RRGGBB` or `RRGGBB`) with safe cyan-teal fallback.
    pub fn accent_rgb(&self) -> [u8; 3] {
        parse_hex_rgb(&self.accent_color, [0, 212, 170])
    }
}

fn parse_hex_rgb(raw: &str, fallback: [u8; 3]) -> [u8; 3] {
    let hex = raw.trim().trim_start_matches('#');
    if hex.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        )
    {
        return [r, g, b];
    }
    fallback
}

/// Screen-space post-process visual preset (strictly client-side cosmetic).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostFilterPreset {
    None,
    #[default]
    SwissBrutalist,
    AnimeCel,
    ComicHalftone,
}

impl PostFilterPreset {
    pub const ALL: [Self; 4] = [
        Self::None,
        Self::SwissBrutalist,
        Self::AnimeCel,
        Self::ComicHalftone,
    ];

    pub fn as_u32(self) -> u32 {
        match self {
            Self::None => 0,
            Self::SwissBrutalist => 1,
            Self::AnimeCel => 2,
            Self::ComicHalftone => 3,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_outline_thickness() -> f32 {
    0.022
}

fn default_outline_color() -> String {
    "#0A0D14".to_owned()
}

fn default_cel_bands() -> u32 {
    3
}

fn default_cel_smoothness() -> f32 {
    0.08
}

fn default_rim_strength() -> f32 {
    0.32
}

fn default_shadow_intensity() -> f32 {
    0.35
}

/// Client-only Toon outline, Cel-Shading, and post-process configuration (`visuals.toml`).
/// Excluded from `kairos-net` BLAKE3 logic mod verification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisualConfig {
    #[serde(default = "default_true")]
    pub outline_enabled: bool,
    #[serde(default = "default_outline_thickness")]
    pub outline_thickness: f32,
    #[serde(default = "default_outline_color")]
    pub outline_color: String,
    #[serde(default = "default_cel_bands")]
    pub cel_bands: u32,
    #[serde(default = "default_cel_smoothness")]
    pub cel_smoothness: f32,
    #[serde(default = "default_rim_strength")]
    pub rim_strength: f32,
    #[serde(default = "default_shadow_intensity")]
    pub shadow_intensity: f32,
    #[serde(default)]
    pub filter_preset: PostFilterPreset,
}

impl Default for VisualConfig {
    fn default() -> Self {
        Self {
            outline_enabled: true,
            outline_thickness: default_outline_thickness(),
            outline_color: default_outline_color(),
            cel_bands: default_cel_bands(),
            cel_smoothness: default_cel_smoothness(),
            rim_strength: default_rim_strength(),
            shadow_intensity: default_shadow_intensity(),
            filter_preset: PostFilterPreset::default(),
        }
    }
}

impl VisualConfig {
    /// Clamps shader parameters into safe GPU ranges.
    pub fn clamped(mut self) -> Self {
        self.outline_thickness = if self.outline_thickness.is_finite() {
            self.outline_thickness.clamp(0.0, 0.08)
        } else {
            default_outline_thickness()
        };
        self.cel_bands = self.cel_bands.clamp(2, 6);
        self.cel_smoothness = if self.cel_smoothness.is_finite() {
            self.cel_smoothness.clamp(0.0, 0.5)
        } else {
            default_cel_smoothness()
        };
        self.rim_strength = if self.rim_strength.is_finite() {
            self.rim_strength.clamp(0.0, 1.0)
        } else {
            default_rim_strength()
        };
        self.shadow_intensity = if self.shadow_intensity.is_finite() {
            self.shadow_intensity.clamp(0.0, 1.0)
        } else {
            default_shadow_intensity()
        };
        if self.outline_color.trim().is_empty() {
            self.outline_color = default_outline_color();
        }
        self
    }

    pub fn outline_rgb_u8(&self) -> [u8; 3] {
        parse_hex_rgb(&self.outline_color, [10, 13, 20])
    }

    pub fn set_outline_rgb_u8(&mut self, rgb: [u8; 3]) {
        self.outline_color = format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]);
    }

    pub fn outline_rgb_f32(&self) -> [f32; 3] {
        let [r, g, b] = self.outline_rgb_u8();
        [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
    }
}

/// Single playable fighter definition loaded from `fighters/<id>/` (or mod root).
#[derive(Clone, Debug, PartialEq)]
pub struct FighterPack {
    pub id: String,
    pub stats: FighterStats,
    pub profile: FighterProfile,
    pub locales: BTreeMap<String, ModLocaleFile>,
    pub moves: Vec<MoveDef>,
    pub triggers: Vec<MoveTriggerDef>,
    pub sfx: SfxConfig,
    pub vfx: VfxConfig,
    pub baked_motion: BTreeMap<String, Vec<Vec3Fix>>,
    pub model_glb_path: Option<PathBuf>,
    pub budget_report: Option<BudgetReport>,
}

impl FighterPack {
    fn to_sim_stats(&self) -> FighterSimStats {
        FighterSimStats {
            max_hp: self.stats.max_hp,
            max_stamina: self.stats.max_stamina,
            stamina_regen_per_frame: self.stats.stamina_regen_per_frame,
            max_guard_gauge: self.stats.max_guard_gauge,
            guard_regen_per_frame: self.stats.guard_regen_per_frame,
            guard_break_stun_frames: self.stats.guard_break_stun_frames,
            run_speed: self.stats.run_speed,
            jump_velocity: self.stats.jump_velocity,
            gravity: self.stats.gravity,
            air_drift_accel: self.stats.air_drift_accel,
            max_air_horizontal_speed: self.stats.max_air_horizontal_speed,
            dash_speed: self.stats.dash_speed,
            dash_duration_frames: self.stats.dash_duration_frames,
            dash_cancel_frame: self.stats.dash_cancel_frame,
            dash_stamina_cost: self.stats.dash_stamina_cost,
            dodge_duration_frames: self.stats.dodge_duration_frames,
            dodge_invuln_frames: self.stats.dodge_invuln_frames,
            dodge_speed: self.stats.dodge_speed,
            dodge_stamina_cost: self.stats.dodge_stamina_cost,
            substitution_stamina_cost: self.stats.substitution_stamina_cost,
            pushbox_radius: self.stats.pushbox_radius,
            pushbox_height: self.stats.pushbox_height,
            hurtbox_radius: self.stats.hurtbox_radius,
            hurtbox_bottom_y: self.stats.hurtbox_bottom_y,
            hurtbox_top_y: self.stats.hurtbox_top_y,
        }
    }

    fn to_moveset(&self) -> FighterMoveSet {
        let mut sim_moves = Vec::with_capacity(self.moves.len());
        let mut move_index_by_id = BTreeMap::<String, u16>::new();

        for (i, m) in self.moves.iter().enumerate() {
            let clip_key = m.anim_clip.as_deref().unwrap_or(&m.id);
            let mut root_motion = [Vec3Fix::ZERO; MAX_MOVE_FRAMES];
            let mut root_motion_len = 0u16;
            if let Some(deltas) = self
                .baked_motion
                .get(clip_key)
                .or_else(|| self.baked_motion.get(&m.id))
            {
                let count = deltas.len().min(MAX_MOVE_FRAMES);
                for (k, d) in deltas.iter().take(count).enumerate() {
                    root_motion[k] = *d;
                }
                root_motion_len = count as u16;
            }
            sim_moves.push(SimMoveData {
                kind: m.kind,
                air_ok: m.air_ok,
                tracking_frames: m.tracking_frames,
                cancel_into_dash_on_hit: m.cancel_into_dash_on_hit,
                launcher: m.launcher,
                anti_air: m.anti_air,
                ground_bounce: m.ground_bounce,
                wall_bounce: m.wall_bounce,
                dual_projectile: m.dual_projectile,
                armor_hits: m.armor_hits,
                startup_frames: m.startup_frames,
                active_frames: m.active_frames,
                recovery_frames: m.recovery_frames,
                damage: m.damage,
                chip_damage: m.chip_damage,
                guard_damage: m.guard_damage,
                stamina_cost: m.stamina_cost,
                kairos_cost: m.kairos_cost,
                super_flash_frames: m.super_flash_frames,
                hitstop_frames: m.hitstop_frames,
                hitstun_frames: m.hitstun_frames,
                blockstun_frames: m.blockstun_frames,
                pushback_on_hit: m.pushback_on_hit,
                pushback_on_block: m.pushback_on_block,
                launch_vel_y: m.launch_vel_y,
                hitbox_radius: m.hitbox_radius,
                hitbox_a: m.hitbox_a,
                hitbox_b: m.hitbox_b,
                projectile_speed: m.projectile_speed,
                projectile_radius: m.projectile_radius,
                projectile_lifetime_frames: m.projectile_lifetime_frames,
                projectile_spawn_offset: m.projectile_spawn_offset,
                root_motion,
                root_motion_len,
                anim_tag: SimMoveData::encode_anim_tag(clip_key),
            });
            move_index_by_id.insert(m.id.clone(), i as u16);
        }

        if self.triggers.is_empty() {
            FighterMoveSet::with_default_triggers(sim_moves)
        } else {
            let mut trig_vec = Vec::with_capacity(self.triggers.len());
            for t in &self.triggers {
                let Some(&move_idx) = move_index_by_id.get(&t.move_id) else {
                    continue;
                };
                let from_move_id = t
                    .from_move
                    .as_ref()
                    .and_then(|id| move_index_by_id.get(id).copied());
                trig_vec.push(MoveTrigger {
                    button: t.button,
                    context: t.context,
                    move_id: move_idx,
                    from_move_id,
                    priority: t.priority,
                });
            }
            FighterMoveSet::new(sim_moves, trig_vec)
        }
    }
}

/// Complete mod pack loaded from `/mods/base/` (supports 1..N fighters under `fighters/<id>/`
/// or single-fighter root layout).
#[derive(Clone, Debug, PartialEq)]
pub struct BaseModPack {
    pub root_dir: PathBuf,
    pub vfs: ModVfs,
    pub manifest: ModManifest,
    pub stats: FighterStats,
    pub arena: ArenaDef,
    pub arenas: BTreeMap<String, ArenaDef>,
    pub custom_rules: Option<CustomRulesDef>,
    pub moves: Vec<MoveDef>,
    pub triggers: Vec<MoveTriggerDef>,
    pub fighters: BTreeMap<String, FighterPack>,
    pub locales: BTreeMap<String, ModLocaleFile>,
    pub visuals: VisualConfig,
    pub soundtrack: SoundtrackConfig,
    pub sfx: SfxConfig,
    pub vfx: VfxConfig,
    pub baked_motion: BTreeMap<String, Vec<Vec3Fix>>,
    pub budget_report: Option<BudgetReport>,
}

impl BaseModPack {
    /// Loads `manifest.toml`, `arena.toml`, `fighters/<id>/` (or root `stats.toml`/`moves/`),
    /// optional `locales/*.toml`, and `baked_motion.bin` (auto-baking from `model.glb` if missing).
    pub fn load_from_dir(dir: &Path) -> Result<Self, ModError> {
        Self::load_from_dir_with_budget(dir, &BudgetConfig::default())
    }

    pub fn load_from_dir_with_budget(dir: &Path, budget: &BudgetConfig) -> Result<Self, ModError> {
        let vfs = ModVfs::from_mod_dirs(&[dir])?;
        Self::load_from_vfs(&vfs, budget)
    }

    /// Loads a modpack through a layered [`ModVfs`], supporting granular per-file and
    /// per-property TOML patching across priority layers.
    pub fn load_from_vfs(vfs: &ModVfs, budget: &BudgetConfig) -> Result<Self, ModError> {
        let base_layer = vfs.base_layer();
        let manifest = base_layer.manifest.clone();

        let mut arenas = BTreeMap::new();
        for rel in vfs.list_files_in_dir("arenas", "toml")? {
            let parsed: ArenaDef = vfs.read_merged_toml(&rel)?;
            if parsed.vertices.len() < 3 {
                return Err(ModError::Validation(format!(
                    "arena '{}' must have at least 3 vertices",
                    parsed.id
                )));
            }
            arenas.insert(parsed.id.clone(), parsed);
        }
        let arena = if vfs.resolve_path("arena.toml").is_some() {
            let root_arena: ArenaDef = vfs.read_merged_toml("arena.toml")?;
            if root_arena.vertices.len() < 3 {
                return Err(ModError::Validation(
                    "arena must have at least 3 vertices".into(),
                ));
            }
            arenas
                .entry(root_arena.id.clone())
                .or_insert_with(|| root_arena.clone());
            root_arena
        } else {
            arenas
                .get("octagon_dojo")
                .or_else(|| arenas.values().next())
                .cloned()
                .ok_or_else(|| {
                    ModError::Validation("mod must define arena.toml or arenas/*.toml".into())
                })?
        };
        let custom_rules = if vfs.resolve_path("rules.toml").is_some() {
            Some(vfs.read_merged_toml::<CustomRulesDef>("rules.toml")?)
        } else {
            None
        };

        let mut fighters = BTreeMap::new();
        let fighter_subdirs = vfs.list_subdirs("fighters")?;
        if !fighter_subdirs.is_empty() {
            for subdir in fighter_subdirs {
                let prefix = format!("fighters/{subdir}");
                let fp = load_fighter_pack_from_vfs(vfs, &base_layer.root_dir, &prefix, budget)?;
                fighters.insert(fp.id.clone(), fp);
            }
        } else {
            let fp = load_fighter_pack_from_vfs(vfs, &base_layer.root_dir, "", budget)?;
            fighters.insert(fp.id.clone(), fp);
        }

        if fighters.is_empty() {
            return Err(ModError::Validation(
                "mod must define at least one fighter".into(),
            ));
        }

        let primary = fighters
            .get("kuro")
            .or_else(|| fighters.values().next())
            .expect("at least one fighter exists")
            .clone();

        let mut locales = BTreeMap::new();
        for rel in vfs.list_files_in_dir("locales", "toml")? {
            if let Some(stem) = Path::new(&rel).file_stem().and_then(|s| s.to_str()) {
                let parsed: ModLocaleFile = vfs.read_merged_toml(&rel)?;
                locales.insert(stem.to_owned(), parsed);
            }
        }

        let visuals = if vfs.resolve_path("visuals.toml").is_some() {
            vfs.read_merged_toml::<VisualConfig>("visuals.toml")?.clamped()
        } else {
            VisualConfig::default()
        };

        let mut soundtrack = SoundtrackConfig::default();
        let mut sfx = SfxConfig::default();
        let mut vfx = VfxConfig::default();
        for layer in vfs.layers() {
            for rel in ["audio/soundtrack.toml", "soundtrack.toml"] {
                let p = layer.root_dir.join(rel);
                if p.is_file() {
                    let parsed: SoundtrackConfig = read_toml(&p)?;
                    soundtrack.overlay(parsed.clamped());
                }
            }
            let sfx_path = layer.root_dir.join("sfx.toml");
            if sfx_path.is_file() {
                let parsed: SfxConfig = read_toml(&sfx_path)?;
                sfx.overlay(parsed.clamped());
            }
            let vfx_path = layer.root_dir.join("vfx.toml");
            if vfx_path.is_file() {
                let parsed: VfxConfig = read_toml(&vfx_path)?;
                vfx.overlay(parsed.clamped());
            }
        }

        Ok(Self {
            root_dir: base_layer.root_dir.clone(),
            vfs: vfs.clone(),
            manifest,
            stats: primary.stats,
            arena,
            arenas,
            custom_rules,
            moves: primary.moves,
            triggers: primary.triggers,
            fighters,
            locales,
            visuals,
            soundtrack,
            sfx,
            vfx,
            baked_motion: primary.baked_motion,
            budget_report: primary.budget_report,
        })
    }

    /// Reads an audio file (`.ogg` / `.wav`) via [`ModVfs`], checking both `rel` and `audio/<rel>`.
    pub fn resolve_audio_bytes(&self, rel: &str) -> Option<(String, Vec<u8>)> {
        let clean = rel.trim().replace('\\', "/");
        if clean.is_empty() {
            return None;
        }
        for cand in [clean.clone(), format!("audio/{}", clean.trim_start_matches("./"))] {
            if let Ok(bytes) = self.vfs.read_bytes(&cand) {
                return Some((cand, bytes));
            }
        }
        None
    }

    /// Returns global `VfxConfig` merged with optional fighter override (`fighters/<id>/vfx.toml`).
    pub fn effective_vfx_for(&self, fighter_id: Option<&str>) -> VfxConfig {
        let mut out = self.vfx.clone();
        if let Some(fid) = fighter_id
            && let Some(fp) = self.fighters.get(fid)
        {
            out.overlay(fp.vfx.clone());
        }
        out
    }

    /// Returns global `SfxConfig` merged with optional fighter override (`fighters/<id>/sfx.toml`).
    pub fn effective_sfx_for(&self, fighter_id: Option<&str>) -> SfxConfig {
        let mut out = self.sfx.clone();
        if let Some(fid) = fighter_id
            && let Some(fp) = self.fighters.get(fid)
        {
            out.overlay(fp.sfx.clone());
        }
        out
    }

    pub fn jab(&self) -> &MoveDef {
        &self.moves[0]
    }

    pub fn fighter_ids(&self) -> Vec<&str> {
        self.fighters.keys().map(String::as_str).collect()
    }

    pub fn arena_ids(&self) -> Vec<&str> {
        self.arenas.keys().map(String::as_str).collect()
    }

    pub fn arena_def(&self, arena_id: &str) -> Option<&ArenaDef> {
        self.arenas.get(arena_id)
    }

    pub fn arena_display_name_for<'a>(&'a self, arena_id: &'a str, locale: &str) -> &'a str {
        let fallback = self
            .arenas
            .get(arena_id)
            .map(|a| a.name.as_str())
            .unwrap_or(arena_id);
        self.resolve_entry(locale, |f| f.arenas.get(arena_id))
            .and_then(|e| e.name.as_deref())
            .unwrap_or(fallback)
    }

    pub fn effective_match_rules(&self) -> MatchRules {
        self.custom_rules
            .as_ref()
            .map(CustomRulesDef::to_match_rules)
            .unwrap_or_else(MatchRules::standard_bo3)
    }

    pub fn fighter_pack(&self, fighter_id: &str) -> Option<&FighterPack> {
        self.fighters.get(fighter_id)
    }

    pub fn model_glb_path_for(&self, fighter_id: &str) -> Option<PathBuf> {
        self.fighters
            .get(fighter_id)
            .and_then(|f| f.model_glb_path.clone())
    }

    pub fn rebake_model(&mut self, budget: &BudgetConfig) -> Result<BudgetReport, ModError> {
        let fighter_dir = self.fighter_disk_dir(&self.stats.fighter_id);
        let glb_path = fighter_dir.join("model.glb");
        let bin_path = fighter_dir.join("baked_motion.bin");
        let anim_map = AnimMapConfig::load_optional(&fighter_dir.join("anim_map.toml"))?;
        let (report, tracks, _) =
            bake_glb_to_file_with_anim_map(&glb_path, &bin_path, budget, anim_map.as_ref())?;
        self.baked_motion = tracks.clone();
        self.budget_report = Some(report.clone());
        if let Some(fp) = self.fighters.get_mut(&self.stats.fighter_id) {
            fp.baked_motion = tracks;
            fp.budget_report = Some(report.clone());
        }
        Ok(report)
    }

    /// Converts the primary fighter (mirror match) + arena into a deterministic [`SimConfig`].
    pub fn to_sim_config(&self) -> Result<SimConfig, ArenaError> {
        let id = self.stats.fighter_id.as_str();
        self.to_sim_config_for(id, id)
    }

    /// Converts an explicit `(p1_id, p2_id)` matchup + default arena into a deterministic [`SimConfig`].
    pub fn to_sim_config_for(&self, p1_id: &str, p2_id: &str) -> Result<SimConfig, ArenaError> {
        self.to_sim_config_with_arena(p1_id, p2_id, &self.arena.id)
    }

    /// Converts an explicit `(p1_id, p2_id, arena_id)` selection into a deterministic [`SimConfig`].
    pub fn to_sim_config_with_arena(
        &self,
        p1_id: &str,
        p2_id: &str,
        arena_id: &str,
    ) -> Result<SimConfig, ArenaError> {
        let arena_src = self.arenas.get(arena_id).unwrap_or(&self.arena);
        let verts: Vec<(Vec2Fix, EdgeProp)> = arena_src
            .vertices
            .iter()
            .map(|v| (Vec2Fix::new(v.x, v.z), v.edge_prop))
            .collect();
        let arena = Arena2D::from_vertices(
            &verts,
            Vec2Fix::new(arena_src.p1_spawn_x, arena_src.p1_spawn_z),
            Vec2Fix::new(arena_src.p2_spawn_x, arena_src.p2_spawn_z),
        )?;

        let fallback = self
            .fighters
            .values()
            .next()
            .expect("BaseModPack always contains at least 1 fighter");
        let p1 = self.fighters.get(p1_id).unwrap_or(fallback);
        let p2 = self.fighters.get(p2_id).unwrap_or(fallback);

        Ok(SimConfig::from_matchup(
            arena,
            [p1.to_sim_stats(), p2.to_sim_stats()],
            [p1.to_moveset(), p2.to_moveset()],
        ))
    }

    fn fighter_disk_dir(&self, fighter_id: &str) -> PathBuf {
        let multi = self.root_dir.join("fighters").join(fighter_id);
        if multi.is_dir() {
            multi
        } else {
            self.root_dir.clone()
        }
    }

    /// Formats and writes all loaded `moves/*.toml` and `stats.toml` back to disk.
    pub fn save_editable_files(&self) -> Result<(), ModError> {
        let fighter_dir = self.fighter_disk_dir(&self.stats.fighter_id);
        let moves_dir = fighter_dir.join("moves");
        for m in &self.moves {
            let move_path = moves_dir.join(format!("{}.toml", m.id));
            let move_toml = serialize_move_toml(m);
            fs::write(&move_path, move_toml).map_err(|source| ModError::Io {
                path: move_path,
                source,
            })?;
        }

        let stats_path = fighter_dir.join("stats.toml");
        let stats_toml = serialize_stats_toml(&self.stats);
        fs::write(&stats_path, stats_toml).map_err(|source| ModError::Io {
            path: stats_path,
            source,
        })?;

        Ok(())
    }

    /// Writes client-only `visuals.toml` (Toon outline, Cel-Shading, and filter preset) back to mod root.
    pub fn save_visuals_toml(&self) -> Result<(), ModError> {
        let visuals_path = self.root_dir.join("visuals.toml");
        let content = toml::to_string_pretty(&self.visuals)
            .map_err(|e| ModError::Validation(format!("failed to serialize visuals.toml: {e}")))?;
        fs::write(&visuals_path, content).map_err(|source| ModError::Io {
            path: visuals_path,
            source,
        })
    }

    pub fn find_base_mod_dir() -> Result<PathBuf, ModError> {
        let direct = PathBuf::from("mods").join("base");
        if direct.join("manifest.toml").is_file() {
            return Ok(direct);
        }

        if let Ok(cwd) = std::env::current_dir() {
            for ancestor in cwd.ancestors() {
                let candidate = ancestor.join("mods").join("base");
                if candidate.join("manifest.toml").is_file() {
                    return Ok(candidate);
                }
            }
        }

        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        for ancestor in manifest_dir.ancestors() {
            let candidate = ancestor.join("mods").join("base");
            if candidate.join("manifest.toml").is_file() {
                return Ok(candidate);
            }
        }

        Err(ModError::NotFound(
            "could not locate mods/base/manifest.toml from cwd or workspace root".into(),
        ))
    }

    pub fn load_default() -> Result<Self, ModError> {
        let dir = Self::find_base_mod_dir()?;
        Self::load_from_dir(&dir)
    }

    pub fn model_glb_path(&self) -> PathBuf {
        self.model_glb_path_for(&self.stats.fighter_id)
            .unwrap_or_else(|| self.fighter_disk_dir(&self.stats.fighter_id).join("model.glb"))
    }

    pub fn mod_name(&self, locale: &str) -> &str {
        self.resolve_entry(locale, |f| f.mod_info.as_ref())
            .and_then(|e| e.name.as_deref())
            .unwrap_or(&self.manifest.name)
    }

    pub fn mod_description(&self, locale: &str) -> Option<&str> {
        self.resolve_entry(locale, |f| f.mod_info.as_ref())
            .and_then(|e| e.description.as_deref())
    }

    pub fn fighter_display_name(&self, locale: &str) -> &str {
        self.fighter_display_name_for(&self.stats.fighter_id, locale)
    }

    pub fn fighter_display_name_for<'a>(&'a self, fighter_id: &'a str, locale: &str) -> &'a str {
        let fallback = self
            .fighters
            .get(fighter_id)
            .map(|fp| fp.stats.display_name.as_str())
            .unwrap_or(fighter_id);
        self.resolve_fighter_entry(fighter_id, locale)
            .and_then(|e| e.name.as_deref())
            .or_else(|| {
                self.resolve_entry(locale, |f| f.fighters.get(fighter_id))
                    .and_then(|e| e.name.as_deref())
            })
            .unwrap_or(fallback)
    }

    pub fn fighter_title_for(&self, fighter_id: &str, locale: &str) -> Option<&str> {
        self.resolve_fighter_entry(fighter_id, locale)
            .and_then(|e| e.title.as_deref())
            .or_else(|| {
                self.resolve_entry(locale, |f| f.fighters.get(fighter_id))
                    .and_then(|e| e.title.as_deref())
            })
    }

    pub fn fighter_bio_for(&self, fighter_id: &str, locale: &str) -> Option<&str> {
        self.resolve_fighter_entry(fighter_id, locale)
            .and_then(|e| e.bio.as_deref().or(e.description.as_deref()))
            .or_else(|| {
                self.resolve_entry(locale, |f| f.fighters.get(fighter_id))
                    .and_then(|e| e.bio.as_deref().or(e.description.as_deref()))
            })
    }

    pub fn fighter_profile(&self, fighter_id: &str) -> FighterProfile {
        self.fighters
            .get(fighter_id)
            .map(|fp| fp.profile.clone())
            .unwrap_or_default()
    }

    pub fn fighter_description(&self, locale: &str) -> Option<&str> {
        self.fighter_description_for(&self.stats.fighter_id, locale)
    }

    pub fn fighter_description_for(&self, fighter_id: &str, locale: &str) -> Option<&str> {
        self.fighter_bio_for(fighter_id, locale)
    }

    pub fn arena_display_name(&self, locale: &str) -> &str {
        self.resolve_entry(locale, |f| f.arenas.get(&self.arena.id))
            .and_then(|e| e.name.as_deref())
            .unwrap_or(&self.arena.name)
    }

    pub fn arena_description(&self, locale: &str) -> Option<&str> {
        self.resolve_entry(locale, |f| f.arenas.get(&self.arena.id))
            .and_then(|e| e.description.as_deref())
    }

    pub fn move_display_name<'a>(&'a self, move_id: &'a str, locale: &str) -> &'a str {
        self.resolve_entry(locale, |f| f.moves.get(move_id))
            .and_then(|e| e.name.as_deref())
            .unwrap_or(move_id)
    }

    pub fn move_description(&self, move_id: &str, locale: &str) -> Option<&str> {
        self.resolve_entry(locale, |f| f.moves.get(move_id))
            .and_then(|e| e.description.as_deref())
    }

    /// Resolves localized move name preferring per-fighter `fighters/<id>/locales/<lang>.toml`,
    /// falling back to English and then mod-root `locales/<lang>.toml`.
    pub fn move_display_name_for<'a>(
        &'a self,
        fighter_id: &str,
        move_id: &'a str,
        locale: &str,
    ) -> &'a str {
        if let Some(fp) = self.fighters.get(fighter_id)
            && let Some(name) =
                resolve_locale_map_entry(&fp.locales, locale, |f| f.moves.get(move_id))
                    .and_then(|e| e.name.as_deref())
        {
            return name;
        }
        self.move_display_name(move_id, locale)
    }

    /// Resolves localized move description preferring per-fighter locales,
    /// falling back to English and then mod-root locales.
    pub fn move_description_for(
        &self,
        fighter_id: &str,
        move_id: &str,
        locale: &str,
    ) -> Option<&str> {
        if let Some(fp) = self.fighters.get(fighter_id)
            && let Some(desc) =
                resolve_locale_map_entry(&fp.locales, locale, |f| f.moves.get(move_id))
                    .and_then(|e| e.description.as_deref())
        {
            return Some(desc);
        }
        self.move_description(move_id, locale)
    }

    fn resolve_fighter_entry(&self, fighter_id: &str, locale: &str) -> Option<&LocalizedEntry> {
        let fp = self.fighters.get(fighter_id)?;
        resolve_locale_map_entry(&fp.locales, locale, |f| {
            f.fighter.as_ref().or_else(|| f.fighters.get(fighter_id))
        })
    }

    fn resolve_entry<'a, F>(&'a self, locale: &str, select: F) -> Option<&'a LocalizedEntry>
    where
        F: Fn(&'a ModLocaleFile) -> Option<&'a LocalizedEntry>,
    {
        resolve_locale_map_entry(&self.locales, locale, select)
    }
}

fn find_locale_in_map<'a>(
    locales: &'a BTreeMap<String, ModLocaleFile>,
    locale: &str,
) -> Option<&'a ModLocaleFile> {
    if let Some(exact) = locales.get(locale) {
        return Some(exact);
    }
    let target = locale.to_ascii_lowercase();
    locales
        .iter()
        .find(|(k, _)| k.to_ascii_lowercase() == target)
        .map(|(_, v)| v)
}

fn resolve_locale_map_entry<'a, F>(
    locales: &'a BTreeMap<String, ModLocaleFile>,
    locale: &str,
    select: F,
) -> Option<&'a LocalizedEntry>
where
    F: Fn(&'a ModLocaleFile) -> Option<&'a LocalizedEntry>,
{
    if let Some(loc) = find_locale_in_map(locales, locale)
        && let Some(entry) = select(loc)
    {
        return Some(entry);
    }
    if !locale.eq_ignore_ascii_case("en")
        && let Some(en) = find_locale_in_map(locales, "en")
        && let Some(entry) = select(en)
    {
        return Some(entry);
    }
    None
}

fn join_vfs_rel(prefix: &str, child: &str) -> String {
    if prefix.is_empty() {
        child.to_owned()
    } else {
        format!("{}/{child}", prefix.trim_matches('/'))
    }
}

fn load_fighter_pack_from_vfs(
    vfs: &ModVfs,
    base_root: &Path,
    prefix: &str,
    budget: &BudgetConfig,
) -> Result<FighterPack, ModError> {
    let stats: FighterStats = vfs.read_merged_toml(&join_vfs_rel(prefix, "stats.toml"))?;
    if stats.max_hp <= 0 || stats.max_stamina <= 0 || stats.max_guard_gauge <= 0 {
        return Err(ModError::Validation(
            "max_hp, max_stamina, and max_guard_gauge must be positive".into(),
        ));
    }

    let move_files = vfs.list_files_in_dir(&join_vfs_rel(prefix, "moves"), "toml")?;
    let mut loaded_moves = BTreeMap::<String, MoveDef>::new();
    for rel in move_files {
        let mv: MoveDef = vfs.read_merged_toml(&rel)?;
        if mv.active_frames == 0 {
            return Err(ModError::Validation(format!(
                "move '{}' active_frames must be positive",
                mv.id
            )));
        }
        loaded_moves.insert(mv.id.clone(), mv);
    }
    let moves = order_loaded_moves(loaded_moves);
    if moves.is_empty() {
        return Err(ModError::Validation(
            "fighter moves/ directory must define at least one move .toml".into(),
        ));
    }

    let triggers_rel = join_vfs_rel(prefix, "triggers.toml");
    let triggers = if vfs.resolve_path(&triggers_rel).is_some() {
        let tf: TriggersFile = vfs.read_merged_toml(&triggers_rel)?;
        tf.triggers
    } else {
        Vec::new()
    };

    let profile_rel = join_vfs_rel(prefix, "profile.toml");
    let mut profile: FighterProfile = if vfs.resolve_path(&profile_rel).is_some() {
        vfs.read_merged_toml(&profile_rel)?
    } else {
        FighterProfile::default()
    };
    profile.ratings = profile.ratings.clamped();

    let mut fighter_locales = BTreeMap::new();
    if !prefix.is_empty() {
        for rel in vfs.list_files_in_dir(&join_vfs_rel(prefix, "locales"), "toml")? {
            if let Some(stem) = Path::new(&rel).file_stem().and_then(|s| s.to_str()) {
                let parsed: ModLocaleFile = vfs.read_merged_toml(&rel)?;
                fighter_locales.insert(stem.to_owned(), parsed);
            }
        }
    }

    let anim_map_rel = join_vfs_rel(prefix, "anim_map.toml");
    let anim_map = if vfs.resolve_path(&anim_map_rel).is_some() {
        Some(vfs.read_merged_toml::<AnimMapConfig>(&anim_map_rel)?)
    } else {
        None
    };

    let glb_path = vfs.resolve_path(&join_vfs_rel(prefix, "model.glb"));
    let bin_path = vfs.resolve_path(&join_vfs_rel(prefix, "baked_motion.bin"));
    let mut budget_report = None;
    let baked_motion = if let Some(ref bin) = bin_path {
        if let Some(ref glb) = glb_path {
            let glb_bytes = fs::read(glb).map_err(|source| ModError::Io {
                path: glb.clone(),
                source,
            })?;
            let gltf = gltf::Gltf::from_slice(&glb_bytes).map_err(|e| {
                ModError::Validation(format!("invalid glTF/GLB {}: {e}", glb.display()))
            })?;
            budget_report = Some(check_budgets(&gltf, budget)?);
        }
        load_baked_motion_bin(bin)?
    } else if let Some(ref glb) = glb_path {
        let disk_dir = if prefix.is_empty() {
            base_root.to_path_buf()
        } else {
            base_root.join(prefix)
        };
        let out_bin = disk_dir.join("baked_motion.bin");
        let (report, tracks, _) =
            bake_glb_to_file_with_anim_map(glb, &out_bin, budget, anim_map.as_ref())?;
        budget_report = Some(report);
        tracks
    } else {
        BTreeMap::new()
    };

    let mut fighter_sfx = SfxConfig::default();
    let sfx_rel = join_vfs_rel(prefix, "sfx.toml");
    for layer in vfs.layers() {
        let p = layer.root_dir.join(&sfx_rel);
        if p.is_file() {
            let parsed: SfxConfig = read_toml(&p)?;
            fighter_sfx.overlay(parsed.clamped());
        }
    }

    let mut fighter_vfx = VfxConfig::default();
    let vfx_rel = join_vfs_rel(prefix, "vfx.toml");
    for layer in vfs.layers() {
        let p = layer.root_dir.join(&vfx_rel);
        if p.is_file() {
            let parsed: VfxConfig = read_toml(&p)?;
            fighter_vfx.overlay(parsed.clamped());
        }
    }

    Ok(FighterPack {
        id: stats.fighter_id.clone(),
        stats,
        profile,
        locales: fighter_locales,
        moves,
        triggers,
        sfx: fighter_sfx,
        vfx: fighter_vfx,
        baked_motion,
        model_glb_path: glb_path,
        budget_report,
    })
}

fn order_loaded_moves(mut loaded: BTreeMap<String, MoveDef>) -> Vec<MoveDef> {
    let mut ordered = Vec::new();
    for priority_id in ["jab", "energy_blast"] {
        if let Some(mv) = loaded.remove(priority_id) {
            ordered.push(mv);
        }
    }
    for (_, mv) in loaded {
        ordered.push(mv);
    }
    ordered
}

/// Serializes [`MoveDef`] back to TOML with quoted fixed-point strings (zero float serialization).
pub fn serialize_move_toml(m: &MoveDef) -> String {
    let kind_str = match m.kind {
        MoveKind::Melee => "Melee",
        MoveKind::Projectile => "Projectile",
        MoveKind::Throw => "Throw",
        MoveKind::CommandGrab => "CommandGrab",
    };
    let mut extra = String::new();
    if m.launcher {
        extra.push_str("launcher = true\n");
    }
    if m.anti_air {
        extra.push_str("anti_air = true\n");
    }
    if m.ground_bounce {
        extra.push_str("ground_bounce = true\n");
    }
    if m.kairos_cost != 0 {
        extra.push_str(&format!("kairos_cost = {}\n", m.kairos_cost));
    }
    if m.super_flash_frames != 0 {
        extra.push_str(&format!("super_flash_frames = {}\n", m.super_flash_frames));
    }
    if m.armor_hits != 0 {
        extra.push_str(&format!("armor_hits = {}\n", m.armor_hits));
    }
    if m.wall_bounce {
        extra.push_str("wall_bounce = true\n");
    }
    if m.dual_projectile {
        extra.push_str("dual_projectile = true\n");
    }
    if let Some(ref clip) = m.anim_clip {
        extra.push_str(&format!("anim_clip = \"{}\"\n", clip));
    }
    format!(
        "id = \"{}\"\n\
kind = \"{}\"\n\
air_ok = {}\n\
tracking_frames = {}\n\
cancel_into_dash_on_hit = {}\n\
startup_frames = {}\n\
active_frames = {}\n\
recovery_frames = {}\n\
damage = {}\n\
chip_damage = {}\n\
guard_damage = {}\n\
stamina_cost = {}\n\
hitstop_frames = {}\n\
hitstun_frames = {}\n\
blockstun_frames = {}\n\
pushback_on_hit = \"{}\"\n\
pushback_on_block = \"{}\"\n\
launch_vel_y = \"{}\"\n\
hitbox_radius = \"{}\"\n\
projectile_speed = \"{}\"\n\
projectile_radius = \"{}\"\n\
projectile_lifetime_frames = {}\n\
{}\
\n\
[hitbox_a]\n\
x = \"{}\"\n\
y = \"{}\"\n\
z = \"{}\"\n\
\n\
[hitbox_b]\n\
x = \"{}\"\n\
y = \"{}\"\n\
z = \"{}\"\n\
\n\
[projectile_spawn_offset]\n\
x = \"{}\"\n\
y = \"{}\"\n\
z = \"{}\"\n",
        m.id,
        kind_str,
        m.air_ok,
        m.tracking_frames,
        m.cancel_into_dash_on_hit,
        m.startup_frames,
        m.active_frames,
        m.recovery_frames,
        m.damage,
        m.chip_damage,
        m.guard_damage,
        m.stamina_cost,
        m.hitstop_frames,
        m.hitstun_frames,
        m.blockstun_frames,
        m.pushback_on_hit,
        m.pushback_on_block,
        m.launch_vel_y,
        m.hitbox_radius,
        m.projectile_speed,
        m.projectile_radius,
        m.projectile_lifetime_frames,
        extra,
        m.hitbox_a.x,
        m.hitbox_a.y,
        m.hitbox_a.z,
        m.hitbox_b.x,
        m.hitbox_b.y,
        m.hitbox_b.z,
        m.projectile_spawn_offset.x,
        m.projectile_spawn_offset.y,
        m.projectile_spawn_offset.z,
    )
}

/// Serializes [`FighterStats`] back to TOML with quoted fixed-point strings.
pub fn serialize_stats_toml(s: &FighterStats) -> String {
    format!(
        "fighter_id = \"{}\"\n\
display_name = \"{}\"\n\
max_hp = {}\n\
max_stamina = {}\n\
stamina_regen_per_frame = {}\n\
max_guard_gauge = {}\n\
guard_regen_per_frame = {}\n\
guard_break_stun_frames = {}\n\
run_speed = \"{}\"\n\
jump_velocity = \"{}\"\n\
gravity = \"{}\"\n\
air_drift_accel = \"{}\"\n\
max_air_horizontal_speed = \"{}\"\n\
dash_speed = \"{}\"\n\
dash_duration_frames = {}\n\
dash_cancel_frame = {}\n\
dash_stamina_cost = {}\n\
dodge_duration_frames = {}\n\
dodge_invuln_frames = {}\n\
dodge_speed = \"{}\"\n\
dodge_stamina_cost = {}\n\
substitution_stamina_cost = {}\n\
pushbox_radius = \"{}\"\n\
pushbox_height = \"{}\"\n\
hurtbox_radius = \"{}\"\n\
hurtbox_bottom_y = \"{}\"\n\
hurtbox_top_y = \"{}\"\n",
        s.fighter_id,
        s.display_name,
        s.max_hp,
        s.max_stamina,
        s.stamina_regen_per_frame,
        s.max_guard_gauge,
        s.guard_regen_per_frame,
        s.guard_break_stun_frames,
        s.run_speed,
        s.jump_velocity,
        s.gravity,
        s.air_drift_accel,
        s.max_air_horizontal_speed,
        s.dash_speed,
        s.dash_duration_frames,
        s.dash_cancel_frame,
        s.dash_stamina_cost,
        s.dodge_duration_frames,
        s.dodge_invuln_frames,
        s.dodge_speed,
        s.dodge_stamina_cost,
        s.substitution_stamina_cost,
        s.pushbox_radius,
        s.pushbox_height,
        s.hurtbox_radius,
        s.hurtbox_bottom_y,
        s.hurtbox_top_y,
    )
}

pub(crate) fn read_toml<T: de::DeserializeOwned>(path: &Path) -> Result<T, ModError> {
    let text = fs::read_to_string(path).map_err(|source| ModError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    toml::from_str(&text).map_err(|source| ModError::Toml {
        path: path.to_path_buf(),
        source,
    })
}

fn deserialize_vec3_fix<'de, D>(deserializer: D) -> Result<Vec3Fix, D::Error>
where
    D: Deserializer<'de>,
{
    Vec3FixToml::deserialize(deserializer).map(Vec3Fix::from)
}

fn deserialize_fix<'de, D>(deserializer: D) -> Result<Fix, D::Error>
where
    D: Deserializer<'de>,
{
    struct FixVisitor;

    impl<'de> Visitor<'de> for FixVisitor {
        type Value = Fix;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a quoted decimal string (e.g. \"0.065\") or integer for Fix")
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Fix::from_str(v).map_err(|e| E::custom(format!("invalid Fix string '{v}': {e}")))
        }

        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Fix::checked_from_num(v)
                .ok_or_else(|| E::custom(format!("integer {v} out of range for I48F16")))
        }

        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Fix::checked_from_num(v)
                .ok_or_else(|| E::custom(format!("unsigned integer {v} out of range for I48F16")))
        }
    }

    deserializer.deserialize_any(FixVisitor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::baker::decode_baked_motion_bytes;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_dir(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}_{nanos}"))
    }

    #[test]
    fn loads_base_mod_from_disk_as_fixed_point() {
        let pack = BaseModPack::load_default().expect("mods/base should load cleanly");
        assert_eq!(pack.manifest.id, "base");
        assert_eq!(pack.manifest.mod_type, ModType::Logic);
        assert_eq!(pack.stats.fighter_id, "kuro");
        assert_eq!(pack.fighters.len(), 4);
        assert!(pack.fighters.contains_key("kuro"));
        assert!(pack.fighters.contains_key("kaze"));
        assert!(pack.fighters.contains_key("tetsuo"));
        assert!(pack.fighters.contains_key("vex"));
        assert_eq!(pack.arenas.len(), 3);
        assert!(pack.arenas.contains_key("octagon_dojo"));
        assert!(pack.arenas.contains_key("sky_platform"));
        assert!(pack.arenas.contains_key("grand_hall"));
        assert_eq!(pack.moves[0].id, "jab");
        assert_eq!(pack.moves[1].id, "energy_blast");

        let cfg = pack.to_sim_config().expect("arena validates");
        assert!(cfg.fighter_moves(0).len() >= 11);
        let vs_cfg = pack
            .to_sim_config_for("kuro", "kaze")
            .expect("kuro vs kaze validates");
        assert_eq!(vs_cfg.fighters[0].max_hp, 1000);
        assert_eq!(vs_cfg.fighters[1].max_hp, 920);
    }

    #[test]
    fn generates_valid_glb_bakes_60hz_root_motion_and_checks_budgets() {
        let glb_bytes = generate_base_humanoid_glb();
        let gltf = gltf::Gltf::from_slice(&glb_bytes).expect("generated .glb must be valid glTF 2.0");

        let report = check_budgets(&gltf, &BudgetConfig::default()).expect("default budget passes");
        assert_eq!(report.bone_count, 10);
        assert!(report.triangle_count > 50);
        assert!(report.warnings.is_empty());

        let tracks = bake_root_motion_60hz(&gltf).expect("bake root motion");
        assert!(tracks.contains_key("run"));
        assert!(tracks.contains_key("dash"));
        assert!(tracks.contains_key("guard_break"));
        let jab_deltas = tracks.get("jab").expect("jab track present");
        assert_eq!(jab_deltas.len(), 22);
        let total_x: Fix = jab_deltas.iter().map(|v| v.x).fold(Fix::ZERO, |a, b| a + b);
        assert!(
            (total_x - Fix::lit("0.18")).abs() <= Fix::from_bits(4),
            "baked root motion total displacement should equal +0.18m, got {total_x}"
        );

        let temp_dir = unique_temp_dir("kairos_baker_test");
        fs::create_dir_all(&temp_dir).unwrap();
        let bin_path = temp_dir.join("baked_motion.bin");
        save_baked_motion_bin(&bin_path, &tracks).unwrap();
        let loaded = load_baked_motion_bin(&bin_path).unwrap();
        assert_eq!(loaded, tracks);
        let raw = fs::read(&bin_path).unwrap();
        assert_eq!(decode_baked_motion_bytes(&raw).unwrap(), tracks);
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn serializes_move_and_stats_toml_roundtrip() {
        let pack = BaseModPack::load_default().expect("mods/base");
        for mv in &pack.moves {
            let move_txt = serialize_move_toml(mv);
            let parsed_move: MoveDef = toml::from_str(&move_txt).expect("roundtrip MoveDef");
            assert_eq!(&parsed_move, mv);
        }

        let stats_txt = serialize_stats_toml(&pack.stats);
        let parsed_stats: FighterStats = toml::from_str(&stats_txt).expect("roundtrip FighterStats");
        assert_eq!(parsed_stats, pack.stats);
    }

    #[test]
    fn watcher_detects_toml_modification() {
        let dir = unique_temp_dir("kairos_watch_test");
        fs::create_dir_all(&dir).unwrap();
        let toml_file = dir.join("test.toml");
        fs::write(&toml_file, "a = 1\n").unwrap();

        let watcher = ModWatcher::new(&dir).expect("watcher init");
        std::thread::sleep(std::time::Duration::from_millis(80));
        fs::write(&toml_file, "a = 2\n").unwrap();

        let mut detected = false;
        for _ in 0..20 {
            let (toml_changed, _) = watcher.poll_changes();
            if toml_changed {
                detected = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = fs::remove_dir_all(&dir);
        assert!(detected, "notify ModWatcher should observe .toml modification");
    }

    #[test]
    fn resolves_mod_localizations_with_english_fallback() {
        let pack = BaseModPack::load_default().expect("mods/base should load cleanly");
        assert_eq!(pack.mod_name("pt-BR"), "Pacote Base KAIROS");
        assert_eq!(pack.arena_display_name("pt-BR"), "Dojo Octogonal");
        assert_eq!(pack.move_display_name("jab", "pt-BR"), "Golpe de Arena");
        assert_eq!(pack.move_display_name("energy_blast", "pt-BR"), "Disparo Cinético");
        assert_eq!(pack.move_display_name("jab", "en"), "Arena Strike");
        assert_eq!(pack.mod_name("de"), "KAIROS Base Pack");
    }

    #[test]
    fn remains_compatible_when_mod_locales_folder_is_absent() {
        let mut pack = BaseModPack::load_default().expect("mods/base should load cleanly");
        pack.locales.clear();

        assert_eq!(pack.mod_name("pt-BR"), "KAIROS Base Pack");
        assert_eq!(pack.fighter_display_name("pt-BR"), "Kuro");
        assert_eq!(pack.arena_display_name("pt-BR"), "Octagon Dojo");
        assert_eq!(pack.move_display_name("jab", "pt-BR"), "jab");
        assert!(pack.move_description("jab", "pt-BR").is_none());
    }

    #[test]
    fn template_mod_and_example_wat_load_and_execute_cleanly() {
        let base_dir = BaseModPack::find_base_mod_dir().expect("mods/base");
        let template_dir = base_dir
            .parent()
            .expect("mods parent")
            .join("template");
        let pack = BaseModPack::load_from_dir(&template_dir).expect("mods/template must load");
        assert_eq!(pack.manifest.id, "template_fighter");
        assert_eq!(pack.stats.fighter_id, "template_hero");
        assert_eq!(pack.moves.len(), 5);
        assert_eq!(pack.triggers.len(), 5);

        let cfg = pack.to_sim_config().expect("template arena validates");
        assert_eq!(cfg.fighter_moves(0).len(), 5);

        let wat_path = template_dir.join("scripts").join("example_hook.wat");
        let wat_src = fs::read_to_string(&wat_path).expect("read example_hook.wat");
        let mut rt = WasmScriptRuntime::new(DEFAULT_FUEL_PER_HOOK);
        let compiled = rt
            .compile_wat(&pack.manifest.id, &wat_src)
            .expect("example_hook.wat compiles");
        rt.set_fighter_script(0, Some(compiled));

        let mut state = kairos_sim::GameState::new(&cfg);
        state.advance_frame_with_host(
            &cfg,
            [kairos_sim::RawInput(kairos_sim::RawInput::ATTACK_LIGHT), kairos_sim::RawInput::NONE],
            &mut rt,
        );
        assert!(rt.faults().is_empty());
        let ticks = u32::from_le_bytes(state.fighters[0].custom_data[0..4].try_into().unwrap());
        assert_eq!(ticks, 1);
    }

    #[test]
    fn loads_fighter_profiles_and_per_fighter_locales() {
        let pack = BaseModPack::load_default().expect("mods/base should load");
        let kuro = pack.fighter_profile("kuro");
        assert_eq!(kuro.archetype, "all_rounder");
        assert_eq!(kuro.accent_color, "#00D4AA");
        assert_eq!(kuro.accent_rgb(), [0, 212, 170]);
        assert_eq!(kuro.ratings.range, 5);

        let kaze = pack.fighter_profile("kaze");
        assert_eq!(kaze.archetype, "rushdown");
        assert_eq!(kaze.accent_color, "#E63946");
        assert_eq!(kaze.accent_rgb(), [230, 57, 70]);
        assert_eq!(kaze.ratings.speed, 5);

        assert_eq!(
            pack.fighter_title_for("kuro", "pt-BR"),
            Some("O Sentinela Cinético")
        );
        assert_eq!(
            pack.fighter_title_for("kaze", "es"),
            Some("El Vendaval Carmesí")
        );
        assert!(pack.fighter_bio_for("kaze", "en").is_some());
        assert_eq!(
            pack.move_display_name_for("kaze", "wind_kunai", "pt-BR"),
            "Kunai do Vento"
        );
        assert!(
            pack.move_description_for("kaze", "jab", "en")
                .is_some_and(|d| d.contains("5-frame"))
        );
    }

    #[test]
    fn profile_defaults_cleanly_when_missing_and_clamps_ratings() {
        let dir = unique_temp_dir("kairos_profile_fallback");
        let base_dir = BaseModPack::find_base_mod_dir().expect("mods/base");
        let template_dir = base_dir.parent().unwrap().join("template");
        copy_dir_all(&template_dir, &dir).unwrap();
        let _ = fs::remove_file(dir.join("profile.toml"));

        let pack = BaseModPack::load_from_dir(&dir).expect("loads without profile.toml");
        let profile = pack.fighter_profile("template_hero");
        assert_eq!(profile, FighterProfile::default());
        assert_eq!(profile.ratings.speed, 3);
        assert_eq!(profile.accent_rgb(), [0, 212, 170]);

        fs::write(
            dir.join("profile.toml"),
            "archetype = \"zoner\"\naccent_color = \"invalid\"\n[ratings]\nspeed = 0\nrange = 99\n",
        )
        .unwrap();
        let clamped_pack = BaseModPack::load_from_dir(&dir).expect("clamps ratings");
        let clamped = clamped_pack.fighter_profile("template_hero");
        assert_eq!(clamped.archetype, "zoner");
        assert_eq!(clamped.accent_rgb(), [0, 212, 170]);
        assert_eq!(clamped.ratings.speed, 1);
        assert_eq!(clamped.ratings.range, 5);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn visuals_toml_loads_clamps_falls_back_and_roundtrips() {
        let dir = unique_temp_dir("kairos_visuals_toml");
        let base_dir = BaseModPack::find_base_mod_dir().expect("mods/base");
        let template_dir = base_dir.parent().unwrap().join("template");
        copy_dir_all(&template_dir, &dir).unwrap();
        let _ = fs::remove_file(dir.join("visuals.toml"));

        let fallback_pack = BaseModPack::load_from_dir(&dir).expect("loads without visuals.toml");
        assert_eq!(fallback_pack.visuals, VisualConfig::default());

        fs::write(
            dir.join("visuals.toml"),
            "outline_enabled = true\noutline_thickness = 0.5\noutline_color = \"#112233\"\ncel_bands = 10\ncel_smoothness = -1.0\nrim_strength = 2.0\nshadow_intensity = 0.45\nfilter_preset = \"anime_cel\"\n",
        )
        .unwrap();
        let mut loaded = BaseModPack::load_from_dir(&dir).expect("loads and clamps visuals.toml");
        assert!((loaded.visuals.outline_thickness - 0.08).abs() < 1e-6);
        assert_eq!(loaded.visuals.cel_bands, 6);
        assert!((loaded.visuals.cel_smoothness - 0.0).abs() < 1e-6);
        assert!((loaded.visuals.rim_strength - 1.0).abs() < 1e-6);
        assert_eq!(loaded.visuals.filter_preset, PostFilterPreset::AnimeCel);
        assert_eq!(loaded.visuals.outline_rgb_u8(), [0x11, 0x22, 0x33]);

        loaded.visuals.filter_preset = PostFilterPreset::ComicHalftone;
        loaded.visuals.set_outline_rgb_u8([0xFE, 0x10, 0x20]);
        loaded.save_visuals_toml().expect("save visuals.toml");

        let reloaded = BaseModPack::load_from_dir(&dir).expect("reload saved visuals.toml");
        assert_eq!(reloaded.visuals.filter_preset, PostFilterPreset::ComicHalftone);
        assert_eq!(reloaded.visuals.outline_color, "#FE1020");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn anim_map_toml_overrides_and_falls_back_cleanly_in_asset_baker() {
        let dir = unique_temp_dir("kairos_anim_map_baker");
        fs::create_dir_all(&dir).unwrap();
        let glb_path = dir.join("model.glb");
        let bin_path = dir.join("baked_motion.bin");
        let map_path = dir.join("anim_map.toml");
        fs::write(&glb_path, generate_base_humanoid_glb()).unwrap();
        fs::write(
            &map_path,
            "[aliases]\njab = \"custom_signature_slot\"\n",
        )
        .unwrap();

        let anim_map = AnimMapConfig::load_optional(&map_path).unwrap();
        let (budget, tracks, inv) = bake_glb_to_file_with_anim_map(
            &glb_path,
            &bin_path,
            &BudgetConfig::default(),
            anim_map.as_ref(),
        )
        .expect("bake with anim_map.toml succeeds");

        assert!(budget.bone_count > 0);
        assert!(inv.resolved_sources.len() >= EXPECTED_KAIROS_ANIMS.len());
        assert!(tracks.contains_key("custom_signature_slot"));
        assert!(tracks.contains_key("idle"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn example_audio_vfx_and_template_mods_pack_cleanly_without_changing_logic_hash() {
        let base_dir = BaseModPack::find_base_mod_dir().expect("mods/base");
        let mods_root = base_dir.parent().expect("mods root");
        let template_dir = mods_root.join("template");
        let soundtrack_dir = mods_root.join("examples").join("soundtrack_example");
        let vfx_dir = mods_root.join("examples").join("vfx_sfx_example");

        let base_pack = BaseModPack::load_from_dir(&base_dir).expect("mods/base");
        let base_report = crate::package::validate_mod_dir(&base_dir).expect("base validates");
        assert!(base_pack.soundtrack.menu.is_some());
        assert!(base_pack.sfx.entries.contains_key("whoosh"));
        assert!(base_pack.vfx.style_for("kairos_cancel").is_some());

        // Mounting cosmetic soundtrack + VFX examples on top of base must preserve logic BLAKE3
        // while overriding soundtrack, SFX, and VFX layers via ModVfs.
        let vfs = ModVfs::from_mod_dirs(&[
            base_dir.as_path(),
            soundtrack_dir.as_path(),
            vfx_dir.as_path(),
        ])
        .expect("vfs mounts base + cosmetic examples");
        let overlaid =
            BaseModPack::load_from_vfs(&vfs, &BudgetConfig::default()).expect("overlaid loads");
        let base_again = crate::package::validate_mod_dir(&base_dir).expect("base revalidates");
        assert_eq!(base_again.logic_blake3, base_report.logic_blake3);
        assert_eq!(
            overlaid.soundtrack.battle.as_deref(),
            Some("audio/battle_theme_loop.ogg")
        );
        assert_eq!(
            overlaid
                .effective_sfx_for(Some("kuro"))
                .entries
                .get("hit_heavy")
                .map(|e| e.path.as_str()),
            Some("audio/sfx/alt_hit.ogg")
        );
        assert_eq!(
            overlaid
                .effective_vfx_for(Some("kuro"))
                .style_for("kairos_cancel")
                .map(|s| s.shape),
            Some(VfxShape::Starburst)
        );
        assert!(overlaid
            .resolve_audio_bytes("audio/battle_theme_loop.ogg")
            .is_some());
        assert!(overlaid
            .resolve_audio_bytes("audio/sfx/alt_kairos_cancel.ogg")
            .is_some());

        // All 3 downloadable example mods must inspect/pack cleanly with zero logic contamination on cosmetics.
        let expected_cosmetic_logic_hash = blake3::hash(b"COSMETIC_NO_LOGIC").to_hex().to_string();
        let st_bytes = crate::package::pack_dir_to_kpack_bytes(&soundtrack_dir).expect("pack bgm");
        let st_report =
            crate::package::validate_mod_archive_bytes(&st_bytes).expect("validate bgm kpack");
        assert!(st_report.valid);
        assert_eq!(st_report.logic_file_count, 0);
        assert_eq!(st_report.logic_blake3, expected_cosmetic_logic_hash);

        let vfx_bytes = crate::package::pack_dir_to_kpack_bytes(&vfx_dir).expect("pack vfx");
        let vfx_report =
            crate::package::validate_mod_archive_bytes(&vfx_bytes).expect("validate vfx kpack");
        assert!(vfx_report.valid);
        assert_eq!(vfx_report.logic_file_count, 0);
        assert_eq!(vfx_report.logic_blake3, expected_cosmetic_logic_hash);

        let tpl_bytes =
            crate::package::pack_dir_to_kpack_bytes(&template_dir).expect("pack template");
        let tpl_report =
            crate::package::validate_mod_archive_bytes(&tpl_bytes).expect("validate tpl kpack");
        assert!(tpl_report.valid);
        assert!(tpl_report.logic_file_count >= 1);
    }
}

#[cfg(test)]
fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
        } else {
            fs::copy(entry.path(), dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}
