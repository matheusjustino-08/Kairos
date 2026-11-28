#![forbid(unsafe_code)]
//! Minimal TOML mod loader for KAIROS Phase 1.
//!
//! Parses fighter stats, moves, arena definitions, and optional localization catalogs
//! directly into `Fix` (`I48F16`) fixed-point values without using `f32`/`f64`.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use kairos_math::{Fix, Vec3Fix};
use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};

/// Errors produced when locating or parsing a mod directory.
#[derive(Debug)]
pub enum ModError {
    NotFound(String),
    Io { path: PathBuf, source: std::io::Error },
    Toml { path: PathBuf, source: toml::de::Error },
    Validation(String),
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

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttackHeight {
    High,
    Mid,
    Low,
    SpecialMid,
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

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeProp {
    WallSplat,
    RingOut,
    WallBreak,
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

/// Complete Phase 1 base mod pack loaded from `/mods/base/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseModPack {
    pub manifest: ModManifest,
    pub stats: FighterStats,
    pub arena: ArenaDef,
    pub jab: MoveDef,
    pub locales: BTreeMap<String, ModLocaleFile>,
}

impl BaseModPack {
    /// Loads `manifest.toml`, `stats.toml`, `arena.toml`, `moves/jab.toml`,
    /// and any optional `locales/*.toml` translations from `dir`.
    pub fn load_from_dir(dir: &Path) -> Result<Self, ModError> {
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

        Ok(Self {
            manifest,
            stats,
            arena,
            jab,
            locales,
        })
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

    #[test]
    fn loads_base_mod_from_disk_as_fixed_point() {
        let pack = BaseModPack::load_default().expect("mods/base should load cleanly");

        assert_eq!(pack.manifest.id, "base");
        assert_eq!(pack.manifest.mod_api, 1);
        assert_eq!(pack.manifest.mod_type, ModType::Logic);

        assert_eq!(pack.stats.fighter_id, "kuro");
        assert_eq!(pack.stats.max_hp, 1000);
        assert_eq!(pack.stats.walk_forward_speed, Fix::lit("0.065"));
        assert_eq!(pack.stats.walk_backward_speed, Fix::lit("0.050"));
        assert_eq!(pack.stats.sidestep_speed, Fix::lit("0.075"));
        assert_eq!(pack.stats.sidestep_duration_frames, 18);
        assert_eq!(pack.stats.pushbox_radius, Fix::lit("0.35"));
        assert_eq!(pack.stats.pushbox_height, Fix::lit("1.80"));
        assert_eq!(pack.stats.hurtbox_radius, Fix::lit("0.28"));

        assert_eq!(pack.arena.id, "octagon_dojo");
        assert_eq!(pack.arena.vertices.len(), 8);
        assert_eq!(pack.arena.p1_spawn_x, Fix::lit("-1.25"));
        assert_eq!(pack.arena.p2_spawn_x, Fix::lit("1.25"));
        assert_eq!(pack.arena.vertices[0].edge_prop, EdgeProp::WallSplat);

        assert_eq!(pack.jab.id, "jab");
        assert_eq!(pack.jab.startup_frames, 7);
        assert_eq!(pack.jab.active_frames, 3);
        assert_eq!(pack.jab.recovery_frames, 12);
        assert_eq!(pack.jab.total_frames(), 22);
        assert_eq!(pack.jab.damage, 80);
        assert_eq!(pack.jab.hitstop_frames, 8);
        assert_eq!(pack.jab.hitstun_frames, 17);
        assert_eq!(pack.jab.blockstun_frames, 10);
        assert_eq!(pack.jab.pushback_on_hit, Fix::lit("0.45"));
        assert_eq!(pack.jab.pushback_on_block, Fix::lit("0.35"));
        assert_eq!(pack.jab.height, AttackHeight::High);
        assert!(!pack.jab.homing);
        assert_eq!(pack.jab.hitbox_radius, Fix::lit("0.15"));
        assert_eq!(
            pack.jab.hitbox_a,
            Vec3Fix::new(Fix::lit("0.25"), Fix::lit("1.35"), Fix::lit("0.10"))
        );
        assert_eq!(
            pack.jab.hitbox_b,
            Vec3Fix::new(Fix::lit("1.15"), Fix::lit("1.40"), Fix::lit("0.00"))
        );
    }

    #[test]
    fn resolves_mod_localizations_with_english_fallback() {
        let pack = BaseModPack::load_default().expect("mods/base should load cleanly");

        assert_eq!(pack.mod_name("pt-BR"), "Pacote Base KAIROS");
        assert_eq!(pack.arena_display_name("pt-BR"), "Dojo Octogonal");
        assert_eq!(pack.move_display_name("jab", "pt-BR"), "Jab Rápido");
        assert_eq!(pack.move_display_name("jab", "en"), "Quick Jab");
        assert_eq!(pack.move_display_name("jab", "es"), "Jab Rápido");
        assert_eq!(pack.fighter_display_name("es"), "Kuro");
        assert!(pack.fighter_description("es").is_some());

        // Unknown locale falls back to English
        assert_eq!(pack.mod_name("de"), "KAIROS Base Pack");
        assert_eq!(pack.move_display_name("jab", "de"), "Quick Jab");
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
