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
pub use kairos_sim::{AttackHeight, EdgeProp};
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
    #[serde(deserialize_with = "deserialize_fix")]
    pub walk_forward_speed: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub walk_backward_speed: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub sidestep_speed: Fix,
    pub sidestep_duration_frames: u16,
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
    pub startup_frames: u16,
    pub active_frames: u16,
    pub recovery_frames: u16,
    pub damage: i32,
    pub chip_damage: i32,
    pub hitstop_frames: u16,
    pub hitstun_frames: u16,
    pub blockstun_frames: u16,
    #[serde(deserialize_with = "deserialize_fix")]
    pub pushback_on_hit: Fix,
    #[serde(deserialize_with = "deserialize_fix")]
    pub pushback_on_block: Fix,
    pub height: AttackHeight,
    pub homing: bool,
    pub high_crush: bool,
    pub low_crush: bool,
    #[serde(deserialize_with = "deserialize_fix")]
    pub hitbox_radius: Fix,
    #[serde(deserialize_with = "deserialize_vec3_fix")]
    pub hitbox_a: Vec3Fix,
    #[serde(deserialize_with = "deserialize_vec3_fix")]
    pub hitbox_b: Vec3Fix,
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
    pub jab: MoveDef,
    pub locales: BTreeMap<String, ModLocaleFile>,
    pub baked_motion: BTreeMap<String, Vec<Vec3Fix>>,
    pub budget_report: Option<BudgetReport>,
}

impl BaseModPack {
    /// Loads `manifest.toml`, `stats.toml`, `arena.toml`, `moves/jab.toml`,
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
        if stats.max_hp <= 0 {
            return Err(ModError::Validation("max_hp must be positive".into()));
        }

        let arena: ArenaDef = read_toml(&dir.join("arena.toml"))?;
        if arena.vertices.len() < 3 {
            return Err(ModError::Validation(
                "arena must have at least 3 vertices".into(),
            ));
        }

        let jab: MoveDef = read_toml(&dir.join("moves").join("jab.toml"))?;
        if jab.active_frames == 0 {
            return Err(ModError::Validation(
                "move active_frames must be positive".into(),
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
            jab,
            locales,
            baked_motion,
            budget_report,
        })
    }

    /// Re-runs the Asset Baker on `model.glb` -> `baked_motion.bin` and updates `self`.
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
            walk_forward_speed: self.stats.walk_forward_speed,
            walk_backward_speed: self.stats.walk_backward_speed,
            sidestep_speed: self.stats.sidestep_speed,
            sidestep_duration_frames: self.stats.sidestep_duration_frames,
            pushbox_radius: self.stats.pushbox_radius,
            pushbox_height: self.stats.pushbox_height,
            hurtbox_radius: self.stats.hurtbox_radius,
            hurtbox_bottom_y: self.stats.hurtbox_bottom_y,
            hurtbox_top_y: self.stats.hurtbox_top_y,
        };

        let mut root_motion = [Vec3Fix::ZERO; MAX_MOVE_FRAMES];
        let mut root_motion_len = 0u16;
        if let Some(deltas) = self.baked_motion.get(&self.jab.id) {
            let count = deltas.len().min(MAX_MOVE_FRAMES);
            for (i, d) in deltas.iter().take(count).enumerate() {
                root_motion[i] = *d;
            }
            root_motion_len = count as u16;
        }

        let jab = SimMoveData {
            startup_frames: self.jab.startup_frames,
            active_frames: self.jab.active_frames,
            recovery_frames: self.jab.recovery_frames,
            damage: self.jab.damage,
            chip_damage: self.jab.chip_damage,
            hitstop_frames: self.jab.hitstop_frames,
            hitstun_frames: self.jab.hitstun_frames,
            blockstun_frames: self.jab.blockstun_frames,
            pushback_on_hit: self.jab.pushback_on_hit,
            pushback_on_block: self.jab.pushback_on_block,
            height: self.jab.height,
            homing: self.jab.homing,
            high_crush: self.jab.high_crush,
            low_crush: self.jab.low_crush,
            hitbox_radius: self.jab.hitbox_radius,
            hitbox_a: self.jab.hitbox_a,
            hitbox_b: self.jab.hitbox_b,
            root_motion,
            root_motion_len,
        };

        Ok(SimConfig::from_parts(
            arena,
            [stats, stats],
            [jab; MAX_SIM_MOVES],
            1,
        ))
    }

    /// Formats and writes `moves/jab.toml` and `stats.toml` back to disk using exact `Fix` strings.
    pub fn save_editable_files(&self) -> Result<(), ModError> {
        let move_path = self.root_dir.join("moves").join("jab.toml");
        let move_toml = serialize_move_toml(&self.jab);
        fs::write(&move_path, move_toml).map_err(|source| ModError::Io {
            path: move_path,
            source,
        })?;

        let stats_path = self.root_dir.join("stats.toml");
        let stats_toml = serialize_stats_toml(&self.stats);
        fs::write(&stats_path, stats_toml).map_err(|source| ModError::Io {
            path: stats_path,
            source,
        })?;

        Ok(())
    }

    /// Searches `./mods/base/` and ancestor workspace directories for `mods/base/manifest.toml`.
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

    /// Locates and loads the default `/mods/base/` pack.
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
            .unwrap_or_else(|| {
                if self.jab.id == move_id {
                    self.jab.id.as_str()
                } else {
                    move_id
                }
            })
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

/// Serializes [`MoveDef`] back to TOML with quoted fixed-point strings (zero float serialization).
pub fn serialize_move_toml(m: &MoveDef) -> String {
    let height_str = match m.height {
        AttackHeight::High => "High",
        AttackHeight::Mid => "Mid",
        AttackHeight::Low => "Low",
        AttackHeight::SpecialMid => "SpecialMid",
    };
    format!(
        "id = \"{}\"\n\
startup_frames = {}\n\
active_frames = {}\n\
recovery_frames = {}\n\
damage = {}\n\
chip_damage = {}\n\
hitstop_frames = {}\n\
hitstun_frames = {}\n\
blockstun_frames = {}\n\
pushback_on_hit = \"{}\"\n\
pushback_on_block = \"{}\"\n\
height = \"{}\"\n\
homing = {}\n\
high_crush = {}\n\
low_crush = {}\n\
hitbox_radius = \"{}\"\n\
\n\
[hitbox_a]\n\
x = \"{}\"\n\
y = \"{}\"\n\
z = \"{}\"\n\
\n\
[hitbox_b]\n\
x = \"{}\"\n\
y = \"{}\"\n\
z = \"{}\"\n",
        m.id,
        m.startup_frames,
        m.active_frames,
        m.recovery_frames,
        m.damage,
        m.chip_damage,
        m.hitstop_frames,
        m.hitstun_frames,
        m.blockstun_frames,
        m.pushback_on_hit,
        m.pushback_on_block,
        height_str,
        m.homing,
        m.high_crush,
        m.low_crush,
        m.hitbox_radius,
        m.hitbox_a.x,
        m.hitbox_a.y,
        m.hitbox_a.z,
        m.hitbox_b.x,
        m.hitbox_b.y,
        m.hitbox_b.z,
    )
}

/// Serializes [`FighterStats`] back to TOML with quoted fixed-point strings.
pub fn serialize_stats_toml(s: &FighterStats) -> String {
    format!(
        "fighter_id = \"{}\"\n\
display_name = \"{}\"\n\
max_hp = {}\n\
walk_forward_speed = \"{}\"\n\
walk_backward_speed = \"{}\"\n\
sidestep_speed = \"{}\"\n\
sidestep_duration_frames = {}\n\
pushbox_radius = \"{}\"\n\
pushbox_height = \"{}\"\n\
hurtbox_radius = \"{}\"\n\
hurtbox_bottom_y = \"{}\"\n\
hurtbox_top_y = \"{}\"\n",
        s.fighter_id,
        s.display_name,
        s.max_hp,
        s.walk_forward_speed,
        s.walk_backward_speed,
        s.sidestep_speed,
        s.sidestep_duration_frames,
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
        assert_eq!(pack.stats.fighter_id, "kuro");
        assert_eq!(pack.jab.id, "jab");

        let cfg = pack.to_sim_config().expect("arena validates");
        assert_eq!(cfg.move_count, 1);
    }

    #[test]
    fn generates_valid_glb_bakes_60hz_root_motion_and_checks_budgets() {
        let glb_bytes = generate_base_humanoid_glb();
        let gltf = gltf::Gltf::from_slice(&glb_bytes).expect("generated .glb must be valid glTF 2.0");

        let report = check_budgets(&gltf, &BudgetConfig::default()).expect("default budget passes");
        assert_eq!(report.bone_count, 10);
        assert!(report.triangle_count > 50);
        assert!(report.warnings.is_empty());

        // Strict budget warning + bone limit error checks
        let strict_warn = check_budgets(
            &gltf,
            &BudgetConfig {
                warn_triangles: 10,
                max_bones: 128,
            },
        )
        .expect("should warn rather than error on triangle count");
        assert_eq!(
            strict_warn.warnings,
            vec![BudgetWarning::TriangleCountExceeded {
                actual: report.triangle_count,
                limit: 10,
            }]
        );

        let bone_err = check_budgets(
            &gltf,
            &BudgetConfig {
                warn_triangles: 30_000,
                max_bones: 4,
            },
        );
        assert!(matches!(
            bone_err,
            Err(ModError::BoneBudgetExceeded { actual: 10, max: 4 })
        ));

        // Bake 60Hz Root Motion and verify binary roundtrip
        let tracks = bake_root_motion_60hz(&gltf).expect("bake root motion");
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
        let move_txt = serialize_move_toml(&pack.jab);
        let parsed_move: MoveDef = toml::from_str(&move_txt).expect("roundtrip MoveDef");
        assert_eq!(parsed_move, pack.jab);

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
        assert_eq!(pack.move_display_name("jab", "pt-BR"), "Jab Rápido");
        assert_eq!(pack.move_display_name("jab", "en"), "Quick Jab");
        assert_eq!(pack.move_display_name("jab", "es"), "Jab Rápido");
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
