use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ModError;

/// The 24 canonical animation tracks expected across KAIROS Core Pack & Template rigs.
pub const EXPECTED_KAIROS_ANIMS: [&str; 24] = [
    "idle",
    "run",
    "jump",
    "dash",
    "guard",
    "dodge",
    "jab",
    "energy_blast",
    "hitstun",
    "blockstun",
    "guard_break",
    "cross_slash",
    "air_kick",
    "dash_lunge",
    "guard_crusher",
    "cyclone_combo",
    "air_dive",
    "flash_dash_strike",
    "shatter_palm",
    "wind_kunai",
    "air_strike",
    "dash_strike",
    "guard_break_strike",
    "energy_orb",
];

/// Optional per-fighter `anim_map.toml` overriding glTF clip names -> KAIROS canonical track names,
/// plus cosmetic rig-normalization and rigid weapon/armor attachment filters.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimMapConfig {
    pub target_height: Option<f32>,
    pub width_scale: Option<f32>,
    pub yaw_offset_deg: Option<f32>,
    pub palette_tint: Option<[f32; 3]>,
    pub palette_tint_strength: Option<f32>,
    #[serde(default)]
    pub attachments: Vec<String>,
    #[serde(default)]
    pub aliases: BTreeMap<String, String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, toml::Value>,
}

impl AnimMapConfig {
    pub fn load_optional(path: &Path) -> Result<Option<Self>, ModError> {
        if !path.is_file() {
            return Ok(None);
        }
        let content = fs::read_to_string(path).map_err(|source| ModError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let parsed: Self = toml::from_str(&content).map_err(|source| ModError::Toml {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(Some(parsed))
    }

    /// Looks up a user-specified mapping for `raw_name` (exact or normalized case-insensitive).
    pub fn lookup(&self, raw_name: &str) -> Option<&str> {
        if let Some(v) = self
            .aliases
            .get(raw_name)
            .map(String::as_str)
            .or_else(|| self.extra.get(raw_name).and_then(|v| v.as_str()))
        {
            return Some(v);
        }
        let target = normalize_token(raw_name);
        for (k, v) in self
            .aliases
            .iter()
            .map(|(k, v)| (k, v.as_str()))
            .chain(self.extra.iter().filter_map(|(k, v)| v.as_str().map(|s| (k, s))))
        {
            if normalize_token(k) == target {
                return Some(v);
            }
        }
        None
    }
}

/// Summary of how an imported `.glb`'s tracks mapped to KAIROS's 24 expected animation slots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnimInventoryReport {
    pub raw_track_count: usize,
    pub direct_mapped: Vec<String>,
    pub alias_mapped: Vec<(String, String)>,
    pub fallback_mapped: Vec<(String, String)>,
    /// Maps each canonical KAIROS track name -> existing clip name inside the `.glb`.
    pub resolved_sources: BTreeMap<String, String>,
}

/// Normalizes Mixamo/Quaternius/KayKit/Unity-style names to canonical snake tokens.
fn normalize_token(raw: &str) -> String {
    let stripped = raw
        .trim()
        .rsplit('|')
        .next()
        .unwrap_or(raw)
        .rsplit('/')
        .next()
        .unwrap_or(raw);
    let mut out = String::with_capacity(stripped.len());
    let mut prev_us = false;
    for ch in stripped.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_us = false;
        } else if !out.is_empty() && !prev_us {
            out.push('_');
            prev_us = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

/// Resolves a glTF clip name (e.g. `"Standing Idle"`, `"mixamo.com|Running"`, `"1H_Melee_Attack_Chop"`)
/// into its canonical KAIROS animation name if recognized, or its normalized token otherwise.
pub fn canonicalize_anim_name(raw_name: &str, custom_map: Option<&AnimMapConfig>) -> String {
    if let Some(cfg) = custom_map
        && let Some(mapped) = cfg.lookup(raw_name)
    {
        return mapped.trim().to_ascii_lowercase();
    }

    let norm = normalize_token(raw_name);
    if EXPECTED_KAIROS_ANIMS.contains(&norm.as_str()) {
        return norm;
    }

    match norm.as_str() {
        // Idle variants (Mixamo / Quaternius / KayKit)
        "standing_idle"
        | "idle_0"
        | "idle_1"
        | "idle_loop"
        | "breathing_idle"
        | "fighting_idle"
        | "combat_idle"
        | "unarmed_idle"
        | "sword_and_shield_idle"
        | "dwarf_idle" => "idle".to_owned(),

        // Run / Locomotion
        "running"
        | "run_a"
        | "run_b"
        | "run_forward"
        | "running_forward"
        | "running_in_place"
        | "fast_run"
        | "sprint"
        | "jog"
        | "jogging"
        | "walking"
        | "walk" => "run".to_owned(),

        // Jump / Air
        "jumping"
        | "jump_up"
        | "jump_loop"
        | "jump_start"
        | "jump_full_long"
        | "jump_full_short"
        | "falling_idle" => "jump".to_owned(),

        // Dash
        "dashing" | "dash_forward" | "sprint_slide" | "hop" | "step_forward" => "dash".to_owned(),

        // Dodge / Roll / Evade
        "roll"
        | "dodge_backward"
        | "dodge_left"
        | "dodge_right"
        | "evade"
        | "backflip"
        | "sidestep" => "dodge".to_owned(),

        // Guard / Block
        "block"
        | "blocking"
        | "guard_idle"
        | "standing_block_idle"
        | "shield_block"
        | "parry_idle" => "guard".to_owned(),

        // Light Melee / Jab
        "punch"
        | "punching"
        | "cross_punch"
        | "hook"
        | "light_attack"
        | "melee_attack"
        | "slash"
        | "sword_slash"
        | "1h_melee_attack_chop"
        | "1h_melee_attack_slice_diagonal"
        | "1h_melee_attack_slice_horizontal" => "jab".to_owned(),

        // Combo / Multi-hit
        "combo"
        | "combo_punch"
        | "double_slash"
        | "uppercut"
        | "2h_melee_attack_spin" => "cross_slash".to_owned(),

        // Air Attack
        "jump_attack" | "air_attack" | "flying_kick" | "aerial_kick" => "air_kick".to_owned(),

        // Dash Attack
        "dash_attack" | "running_punch" | "charge_attack" | "lunge" => "dash_lunge".to_owned(),

        // Heavy / Guard Break
        "heavy"
        | "heavy_attack"
        | "heavy_punch"
        | "kick"
        | "mma_kick"
        | "roundhouse_kick"
        | "smash"
        | "1h_melee_attack_stab"
        | "2h_melee_attack_chop" => "guard_crusher".to_owned(),

        // Projectile / Cast / Throw
        "cast"
        | "spellcast"
        | "spellcast_shoot"
        | "throw"
        | "shoot"
        | "fireball"
        | "ranged_attack"
        | "2h_ranged_shoot"
        | "1h_ranged_shoot" => "energy_blast".to_owned(),

        // Hitstun / Impact
        "hit_reaction"
        | "hitreact"
        | "hit_react"
        | "hit"
        | "impact"
        | "taking_punch"
        | "stumble" => "hitstun".to_owned(),

        // Blockstun
        "block_reaction"
        | "block_hit"
        | "standing_block_react_large"
        | "guard_hit" => "blockstun".to_owned(),

        // Guard Break / Knockdown
        "stunned"
        | "dizzy"
        | "knockdown"
        | "knocked_down"
        | "stagger"
        | "defeated" => "guard_break".to_owned(),

        _ => norm,
    }
}

/// Resolves all raw clip names against `anim_map.toml` + built-in aliases + safe `idle`/closest fallback
/// across the 24 expected KAIROS animations without ever panicking.
pub fn resolve_anim_inventory(
    raw_tracks: &[String],
    custom_map: Option<&AnimMapConfig>,
) -> AnimInventoryReport {
    let mut report = AnimInventoryReport {
        raw_track_count: raw_tracks.len(),
        ..Default::default()
    };

    if raw_tracks.is_empty() {
        return report;
    }

    // Track explicit custom_map overrides FIRST, then exact canonical matches, then built-in aliases.
    let mut custom_lookup: BTreeMap<String, String> = BTreeMap::new();
    let mut exact_lookup: BTreeMap<String, String> = BTreeMap::new();
    let mut alias_lookup: BTreeMap<String, String> = BTreeMap::new();

    for raw in raw_tracks {
        if let Some(cfg) = custom_map
            && let Some(target) = cfg.lookup(raw)
        {
            let target_canon = target.trim().to_ascii_lowercase();
            custom_lookup
                .entry(target_canon)
                .or_insert_with(|| raw.clone());
            continue;
        }
        let norm = normalize_token(raw);
        if EXPECTED_KAIROS_ANIMS.contains(&norm.as_str()) && !exact_lookup.contains_key(&norm) {
            exact_lookup.insert(norm, raw.clone());
            continue;
        }
        let canon = canonicalize_anim_name(raw, None);
        if EXPECTED_KAIROS_ANIMS.contains(&canon.as_str()) && !alias_lookup.contains_key(&canon) {
            alias_lookup.insert(canon, raw.clone());
        }
    }

    for (custom_canon, src) in &custom_lookup {
        report.alias_mapped.push((src.clone(), custom_canon.clone()));
        report
            .resolved_sources
            .insert(custom_canon.clone(), src.clone());
    }

    if let Some(cfg) = custom_map {
        for (src_key, target_val) in cfg
            .aliases
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .chain(cfg.extra.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.as_str(), s))))
        {
            let target_canon = target_val.trim().to_ascii_lowercase();
            if target_canon.is_empty() || report.resolved_sources.contains_key(&target_canon) {
                continue;
            }
            let src_norm = normalize_token(src_key);
            if let Some(matched_raw) = raw_tracks
                .iter()
                .find(|r| r.as_str() == src_key || normalize_token(r) == src_norm)
            {
                report
                    .alias_mapped
                    .push((matched_raw.clone(), target_canon.clone()));
                report
                    .resolved_sources
                    .insert(target_canon, matched_raw.clone());
            }
        }
    }

    for &expected in &EXPECTED_KAIROS_ANIMS {
        if report.resolved_sources.contains_key(expected) {
            continue;
        }
        if let Some(src) = exact_lookup.get(expected) {
            report.direct_mapped.push(expected.to_owned());
            report.resolved_sources.insert(expected.to_owned(), src.clone());
        } else if let Some(src) = alias_lookup.get(expected) {
            report.alias_mapped.push((src.clone(), expected.to_owned()));
            report.resolved_sources.insert(expected.to_owned(), src.clone());
        }
    }

    // Safe closest/idle fallback for any of the 24 expected tracks not yet resolved.
    let global_fallback_source = report
        .resolved_sources
        .get("idle")
        .cloned()
        .unwrap_or_else(|| raw_tracks[0].clone());

    for &expected in &EXPECTED_KAIROS_ANIMS {
        if report.resolved_sources.contains_key(expected) {
            continue;
        }
        let fallback_label = closest_fallback_candidate(expected, &report.resolved_sources)
            .map(|(canon_fb, src)| {
                report.resolved_sources.insert(expected.to_owned(), src);
                canon_fb.to_owned()
            })
            .unwrap_or_else(|| {
                report
                    .resolved_sources
                    .insert(expected.to_owned(), global_fallback_source.clone());
                if exact_lookup.contains_key("idle") || alias_lookup.contains_key("idle") {
                    "idle".to_owned()
                } else {
                    global_fallback_source.clone()
                }
            });

        report
            .fallback_mapped
            .push((expected.to_owned(), fallback_label));
    }

    report
}

fn closest_fallback_candidate(
    expected: &str,
    resolved: &BTreeMap<String, String>,
) -> Option<(&'static str, String)> {
    let chain: &[&str] = match expected {
        "dash" => &["run", "idle"],
        "dodge" => &["dash", "run", "idle"],
        "blockstun" => &["guard", "hitstun", "idle"],
        "guard_break" => &["hitstun", "idle"],
        "cross_slash" | "air_kick" | "dash_lunge" | "guard_crusher" | "cyclone_combo"
        | "air_dive" | "flash_dash_strike" | "shatter_palm" | "air_strike" | "dash_strike"
        | "guard_break_strike" => &["jab", "idle"],
        "wind_kunai" | "energy_orb" => &["energy_blast", "jab", "idle"],
        _ => &["idle"],
    };

    for &candidate in chain {
        if let Some(src) = resolved.get(candidate) {
            return Some((candidate, src.clone()));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_mixamo_quaternius_kaykit_aliases_and_custom_anim_map() {
        let mut custom = AnimMapConfig::default();
        custom
            .aliases
            .insert("CustomSignature".to_owned(), "guard_crusher".to_owned());

        assert_eq!(canonicalize_anim_name("Standing Idle", None), "idle");
        assert_eq!(canonicalize_anim_name("mixamo.com|Running", None), "run");
        assert_eq!(canonicalize_anim_name("Jump_Full_Long", None), "jump");
        assert_eq!(canonicalize_anim_name("1H_Melee_Attack_Chop", None), "jab");
        assert_eq!(canonicalize_anim_name("Standing Block Idle", None), "guard");
        assert_eq!(canonicalize_anim_name("Hit Reaction", None), "hitstun");
        assert_eq!(
            canonicalize_anim_name("CustomSignature", Some(&custom)),
            "guard_crusher"
        );
    }

    #[test]
    fn inventory_falls_back_cleanly_to_idle_or_closest_across_24_tracks() {
        let raw = vec![
            "Standing Idle".to_owned(),
            "Running".to_owned(),
            "Punch".to_owned(),
        ];
        let report = resolve_anim_inventory(&raw, None);
        assert_eq!(report.resolved_sources.len(), EXPECTED_KAIROS_ANIMS.len());
        assert_eq!(report.resolved_sources.get("idle").map(String::as_str), Some("Standing Idle"));
        assert_eq!(report.resolved_sources.get("run").map(String::as_str), Some("Running"));
        assert_eq!(report.resolved_sources.get("jab").map(String::as_str), Some("Punch"));
        // Combo/extra moves fall back cleanly to jab -> Standing Idle
        assert_eq!(
            report.resolved_sources.get("cross_slash").map(String::as_str),
            Some("Punch")
        );
        // Guard/Hitstun fall back cleanly to Standing Idle
        assert_eq!(
            report.resolved_sources.get("guard").map(String::as_str),
            Some("Standing Idle")
        );
        assert_eq!(
            report.resolved_sources.get("hitstun").map(String::as_str),
            Some("Standing Idle")
        );
    }

    #[test]
    fn anim_map_parses_rig_normalization_attachments_and_aliases() {
        let raw = r#"
target_height = 1.78
yaw_offset_deg = 90.0
attachments = ["Knight_Helmet", "1H_Sword"]

[aliases]
Idle = "idle"
Running_A = "run"
"#;
        let parsed: AnimMapConfig = toml::from_str(raw).expect("valid anim_map.toml");
        assert!((parsed.target_height.unwrap() - 1.78).abs() < 1e-4);
        assert!((parsed.yaw_offset_deg.unwrap() - 90.0).abs() < 1e-4);
        assert_eq!(parsed.attachments, vec!["Knight_Helmet", "1H_Sword"]);
        assert_eq!(parsed.lookup("Idle"), Some("idle"));
        assert_eq!(parsed.lookup("Running_A"), Some("run"));
    }
}
