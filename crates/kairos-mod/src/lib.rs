#![forbid(unsafe_code)]
//! Mod loader, Asset Baker (`.glb` -> 60Hz `I48F16`), Resource Budgets, and hot-reload watcher for KAIROS.

pub mod baker;
pub mod glb_gen;
pub mod watcher;

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use kairos_math::{Fix, Vec2Fix, Vec3Fix};
pub use kairos_sim::{EdgeProp, MoveKind};
use kairos_sim::{
    Arena2D, ArenaError, FighterSimStats, MAX_MOVE_FRAMES, MAX_SIM_MOVES, SimConfig, SimMoveData,
};
use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};

pub use baker::{
    BudgetConfig, BudgetReport, BudgetWarning, bake_glb_to_file, bake_root_motion_60hz,
    check_budgets, load_baked_motion_bin, save_baked_motion_bin,
};
pub use glb_gen::generate_base_humanoid_glb;
pub use watcher::{ModReloadKind, ModWatcher};

/// Errors produced when locating, parsing, or baking a mod directory.
#[derive(Debug)]
pub enum ModError {
    NotFound(String),
    Io { path: PathBuf, source: std::io::Error },
    Toml { path: PathBuf, source: toml::de::Error },
    Validation(String),
    BoneBudgetExceeded { actual: u32, max: u32 },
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
}

impl MoveDef {
    #[inline]
    pub const fn total_frames(&self) -> u16 {
        self.startup_frames + self.active_frames + self.recovery_frames
    }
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

/// Localized display text entry inside a mod's optional `locales/<lang>.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalizedEntry {
    #[serde(default, alias = "display_name")]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

/// Optional localization catalog loaded from `mods/<id>/locales/<lang>.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModLocaleFile {
    #[serde(default, rename = "mod")]
    pub mod_info: Option<LocalizedEntry>,
    #[serde(default)]
    pub fighters: BTreeMap<String, LocalizedEntry>,
    #[serde(default)]
    pub arenas: BTreeMap<String, LocalizedEntry>,
    #[serde(default)]
    pub moves: BTreeMap<String, LocalizedEntry>,
}

/// Complete base mod pack loaded from `/mods/base/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseModPack {
    pub root_dir: PathBuf,
    pub manifest: ModManifest,
    pub stats: FighterStats,
    pub arena: ArenaDef,
    pub moves: Vec<MoveDef>,
    pub locales: BTreeMap<String, ModLocaleFile>,
    pub baked_motion: BTreeMap<String, Vec<Vec3Fix>>,
    pub budget_report: Option<BudgetReport>,
}

impl BaseModPack {
    /// Loads `manifest.toml`, `stats.toml`, `arena.toml`, `moves/*.toml`,
    /// optional `locales/*.toml`, and `baked_motion.bin` (auto-baking from `model.glb` if missing).
    pub fn load_from_dir(dir: &Path) -> Result<Self, ModError> {
        Self::load_from_dir_with_budget(dir, &BudgetConfig::default())
    }

    pub fn load_from_dir_with_budget(dir: &Path, budget: &BudgetConfig) -> Result<Self, ModError> {
        let manifest: ModManifest = read_toml(&dir.join("manifest.toml"))?;
        if manifest.mod_api != 1 {
            return Err(ModError::Validation(format!(
                "unsupported mod_api {}, expected 1",
                manifest.mod_api
            )));
        }

        let stats: FighterStats = read_toml(&dir.join("stats.toml"))?;
        if stats.max_hp <= 0 || stats.max_stamina <= 0 || stats.max_guard_gauge <= 0 {
            return Err(ModError::Validation(
                "max_hp, max_stamina, and max_guard_gauge must be positive".into(),
            ));
        }

        let arena: ArenaDef = read_toml(&dir.join("arena.toml"))?;
        if arena.vertices.len() < 3 {
            return Err(ModError::Validation(
                "arena must have at least 3 vertices".into(),
            ));
        }

        let moves = load_ordered_moves(&dir.join("moves"))?;
        if moves.is_empty() {
            return Err(ModError::Validation(
                "mods/<id>/moves/ must define at least moves/jab.toml".into(),
            ));
        }

        let locales = load_mod_locales(&dir.join("locales"))?;

        let glb_path = dir.join("model.glb");
        let bin_path = dir.join("baked_motion.bin");
        let mut budget_report = None;
        let baked_motion = if bin_path.is_file() {
            if glb_path.is_file() {
                let glb_bytes = fs::read(&glb_path).map_err(|source| ModError::Io {
                    path: glb_path.clone(),
                    source,
                })?;
                let gltf = gltf::Gltf::from_slice(&glb_bytes).map_err(|e| {
                    ModError::Validation(format!("invalid glTF/GLB {}: {e}", glb_path.display()))
                })?;
                budget_report = Some(check_budgets(&gltf, budget)?);
            }
            load_baked_motion_bin(&bin_path)?
        } else if glb_path.is_file() {
            let (report, tracks) = bake_glb_to_file(&glb_path, &bin_path, budget)?;
            budget_report = Some(report);
            tracks
        } else {
            BTreeMap::new()
        };

        Ok(Self {
            root_dir: dir.to_path_buf(),
            manifest,
            stats,
            arena,
            moves,
            locales,
            baked_motion,
            budget_report,
        })
    }

    pub fn jab(&self) -> &MoveDef {
        &self.moves[0]
    }

    pub fn rebake_model(&mut self, budget: &BudgetConfig) -> Result<BudgetReport, ModError> {
        let glb_path = self.root_dir.join("model.glb");
        let bin_path = self.root_dir.join("baked_motion.bin");
        let (report, tracks) = bake_glb_to_file(&glb_path, &bin_path, budget)?;
        self.baked_motion = tracks;
        self.budget_report = Some(report.clone());
        Ok(report)
    }

    /// Converts mod data + baked 60Hz Root Motion into a deterministic [`SimConfig`].
    pub fn to_sim_config(&self) -> Result<SimConfig, ArenaError> {
        let verts: Vec<(Vec2Fix, EdgeProp)> = self
            .arena
            .vertices
            .iter()
            .map(|v| (Vec2Fix::new(v.x, v.z), v.edge_prop))
            .collect();
        let arena = Arena2D::from_vertices(
            &verts,
            Vec2Fix::new(self.arena.p1_spawn_x, self.arena.p1_spawn_z),
            Vec2Fix::new(self.arena.p2_spawn_x, self.arena.p2_spawn_z),
        )?;

        let stats = FighterSimStats {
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
        };

        let to_sim_move = |m: &MoveDef| -> SimMoveData {
            let mut root_motion = [Vec3Fix::ZERO; MAX_MOVE_FRAMES];
            let mut root_motion_len = 0u16;
            if let Some(deltas) = self.baked_motion.get(&m.id) {
                let count = deltas.len().min(MAX_MOVE_FRAMES);
                for (i, d) in deltas.iter().take(count).enumerate() {
                    root_motion[i] = *d;
                }
                root_motion_len = count as u16;
            }
            SimMoveData {
                kind: m.kind,
                air_ok: m.air_ok,
                tracking_frames: m.tracking_frames,
                cancel_into_dash_on_hit: m.cancel_into_dash_on_hit,
                startup_frames: m.startup_frames,
                active_frames: m.active_frames,
                recovery_frames: m.recovery_frames,
                damage: m.damage,
                chip_damage: m.chip_damage,
                guard_damage: m.guard_damage,
                stamina_cost: m.stamina_cost,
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
            }
        };

        let fallback = to_sim_move(&self.moves[0]);
        let mut sim_moves = [fallback; MAX_SIM_MOVES];
        let count = self.moves.len().min(MAX_SIM_MOVES);
        for (i, m) in self.moves.iter().take(count).enumerate() {
            sim_moves[i] = to_sim_move(m);
        }

        Ok(SimConfig::from_parts(arena, [stats, stats], sim_moves, count))
    }

    /// Formats and writes all loaded `moves/*.toml` and `stats.toml` back to disk.
    pub fn save_editable_files(&self) -> Result<(), ModError> {
        let moves_dir = self.root_dir.join("moves");
        for m in &self.moves {
            let move_path = moves_dir.join(format!("{}.toml", m.id));
            let move_toml = serialize_move_toml(m);
            fs::write(&move_path, move_toml).map_err(|source| ModError::Io {
                path: move_path,
                source,
            })?;
        }

        let stats_path = self.root_dir.join("stats.toml");
        let stats_toml = serialize_stats_toml(&self.stats);
        fs::write(&stats_path, stats_toml).map_err(|source| ModError::Io {
            path: stats_path,
            source,
        })?;

        Ok(())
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
        self.root_dir.join("model.glb")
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
        self.resolve_entry(locale, |f| f.fighters.get(&self.stats.fighter_id))
            .and_then(|e| e.name.as_deref())
            .unwrap_or(&self.stats.display_name)
    }

    pub fn fighter_description(&self, locale: &str) -> Option<&str> {
        self.resolve_entry(locale, |f| f.fighters.get(&self.stats.fighter_id))
            .and_then(|e| e.description.as_deref())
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

    fn resolve_entry<'a, F>(&'a self, locale: &str, select: F) -> Option<&'a LocalizedEntry>
    where
        F: Fn(&'a ModLocaleFile) -> Option<&'a LocalizedEntry>,
    {
        if let Some(loc) = self.find_locale(locale)
            && let Some(entry) = select(loc)
        {
            return Some(entry);
        }
        if !locale.eq_ignore_ascii_case("en")
            && let Some(en) = self.find_locale("en")
            && let Some(entry) = select(en)
        {
            return Some(entry);
        }
        None
    }

    fn find_locale(&self, locale: &str) -> Option<&ModLocaleFile> {
        if let Some(exact) = self.locales.get(locale) {
            return Some(exact);
        }
        let target = locale.to_ascii_lowercase();
        self.locales
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase() == target)
            .map(|(_, v)| v)
    }
}

fn load_ordered_moves(moves_dir: &Path) -> Result<Vec<MoveDef>, ModError> {
    let mut loaded = BTreeMap::<String, MoveDef>::new();
    let entries = fs::read_dir(moves_dir).map_err(|source| ModError::Io {
        path: moves_dir.to_path_buf(),
        source,
    })?;

    for entry_res in entries {
        let entry = entry_res.map_err(|source| ModError::Io {
            path: moves_dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        let mv: MoveDef = read_toml(&path)?;
        if mv.active_frames == 0 {
            return Err(ModError::Validation(format!(
                "move '{}' active_frames must be positive",
                mv.id
            )));
        }
        loaded.insert(mv.id.clone(), mv);
    }

    let mut ordered = Vec::new();
    for priority_id in ["jab", "energy_blast"] {
        if let Some(mv) = loaded.remove(priority_id) {
            ordered.push(mv);
        }
    }
    for (_, mv) in loaded {
        ordered.push(mv);
    }
    Ok(ordered)
}

/// Serializes [`MoveDef`] back to TOML with quoted fixed-point strings (zero float serialization).
pub fn serialize_move_toml(m: &MoveDef) -> String {
    let kind_str = match m.kind {
        MoveKind::Melee => "Melee",
        MoveKind::Projectile => "Projectile",
    };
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

fn load_mod_locales(locales_dir: &Path) -> Result<BTreeMap<String, ModLocaleFile>, ModError> {
    let mut map = BTreeMap::new();
    if !locales_dir.is_dir() {
        return Ok(map);
    }

    let entries = fs::read_dir(locales_dir).map_err(|source| ModError::Io {
        path: locales_dir.to_path_buf(),
        source,
    })?;

    for entry_res in entries {
        let entry = entry_res.map_err(|source| ModError::Io {
            path: locales_dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("toml") {
            continue;
        }
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            let parsed: ModLocaleFile = read_toml(&path)?;
            map.insert(stem.to_owned(), parsed);
        }
    }

    Ok(map)
}

fn read_toml<T: de::DeserializeOwned>(path: &Path) -> Result<T, ModError> {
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
        assert_eq!(pack.moves.len(), 2);
        assert_eq!(pack.moves[0].id, "jab");
        assert_eq!(pack.moves[1].id, "energy_blast");

        let cfg = pack.to_sim_config().expect("arena validates");
        assert_eq!(cfg.move_count, 2);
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
}
