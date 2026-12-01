use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{ModError, validate_mod_dir};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModProfileEntry {
    pub mod_id: String,
    pub path: String,
    pub enabled: bool,
    pub priority: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModProfile {
    pub name: String,
    #[serde(default)]
    pub mods: Vec<ModProfileEntry>,
}

impl ModProfile {
    pub fn default_base() -> Self {
        Self {
            name: "default".to_owned(),
            mods: vec![ModProfileEntry {
                mod_id: "base".to_owned(),
                path: "mods/base".to_owned(),
                enabled: true,
                priority: 0,
            }],
        }
    }

    pub fn load(path: &Path) -> Result<Self, ModError> {
        let txt = fs::read_to_string(path).map_err(|source| ModError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        toml::from_str(&txt).map_err(|source| ModError::Toml {
            path: path.to_path_buf(),
            source,
        })
    }

    pub fn save_in_dir(&self, profiles_dir: &Path) -> Result<PathBuf, ModError> {
        let slug = sanitize_profile_name(&self.name)?;
        fs::create_dir_all(profiles_dir).map_err(|source| ModError::Io {
            path: profiles_dir.to_path_buf(),
            source,
        })?;
        let path = profiles_dir.join(format!("{slug}.toml"));
        let txt = toml::to_string_pretty(self)
            .map_err(|e| ModError::Validation(format!("profile serialize error: {e}")))?;
        fs::write(&path, txt).map_err(|source| ModError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(path)
    }

    pub fn active_mod_dirs(&self, workspace_root: &Path) -> Vec<PathBuf> {
        let mut enabled: Vec<&ModProfileEntry> =
            self.mods.iter().filter(|m| m.enabled).collect();
        enabled.sort_by(|a, b| a.priority.cmp(&b.priority).then(a.mod_id.cmp(&b.mod_id)));
        enabled
            .into_iter()
            .map(|m| {
                let p = Path::new(&m.path);
                if p.is_absolute() {
                    p.to_path_buf()
                } else {
                    workspace_root.join(p)
                }
            })
            .collect()
    }
}

pub fn sanitize_profile_name(name: &str) -> Result<String, ModError> {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() || clean.contains("..") {
        return Err(ModError::Validation("invalid mod profile name".into()));
    }
    Ok(clean)
}

pub fn default_profiles_dir(workspace_root: &Path) -> PathBuf {
    workspace_root.join("mods").join("profiles")
}

pub fn list_profiles(profiles_dir: &Path) -> Vec<ModProfile> {
    let mut out = Vec::new();
    if let Ok(read) = fs::read_dir(profiles_dir) {
        for ent in read.flatten() {
            let p = ent.path();
            if p.extension().and_then(|s| s.to_str()) == Some("toml")
                && let Ok(prof) = ModProfile::load(&p)
            {
                out.push(prof);
            }
        }
    }
    if out.is_empty() {
        out.push(ModProfile::default_base());
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Computes the combined Logic BLAKE3 digest across all enabled layers in `profile`.
pub fn compute_profile_logic_blake3(
    profile: &ModProfile,
    workspace_root: &Path,
) -> Result<String, ModError> {
    let dirs = profile.active_mod_dirs(workspace_root);
    let mut combined = blake3::Hasher::new();
    for dir in dirs {
        let rep = validate_mod_dir(&dir)?;
        combined.update(rep.mod_id.as_bytes());
        combined.update(&[0u8]);
        combined.update(rep.logic_blake3.as_bytes());
        combined.update(&[0xffu8]);
    }
    Ok(combined.finalize().to_hex().to_string())
}
