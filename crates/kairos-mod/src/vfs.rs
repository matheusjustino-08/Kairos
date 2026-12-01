use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

use crate::{CURRENT_MOD_API, ModError, ModManifest, read_toml};

/// Single mounted mod layer inside [`ModVfs`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModLayer {
    pub root_dir: PathBuf,
    pub manifest: ModManifest,
}

/// Layered Virtual File System mounting mods by `(priority, id)` order and supporting
/// granular TOML patching without duplicating base fighters or arenas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModVfs {
    layers: Vec<ModLayer>,
}

impl ModVfs {
    /// Validates `mod_api == CURRENT_MOD_API`, checks declared dependencies (including cycle
    /// detection), and mounts layers ordered deterministically by `(priority, id)`.
    pub fn from_mod_dirs(dirs: &[&Path]) -> Result<Self, ModError> {
        if dirs.is_empty() {
            return Err(ModError::NotFound("no mod directories provided to VFS".into()));
        }

        let mut by_id = BTreeMap::<String, ModLayer>::new();
        for &dir in dirs {
            let manifest_path = if dir.join("manifest.toml").is_file() {
                dir.join("manifest.toml")
            } else {
                dir.join("mod.toml")
            };
            let manifest: ModManifest = read_toml(&manifest_path)?;
            if manifest.mod_api != CURRENT_MOD_API {
                return Err(ModError::IncompatibleApi {
                    mod_id: manifest.id,
                    found: manifest.mod_api,
                    expected: CURRENT_MOD_API,
                });
            }
            if by_id.contains_key(&manifest.id) {
                return Err(ModError::Validation(format!(
                    "duplicate mod id '{}' mounted in VFS",
                    manifest.id
                )));
            }
            by_id.insert(
                manifest.id.clone(),
                ModLayer {
                    root_dir: dir.to_path_buf(),
                    manifest,
                },
            );
        }

        for layer in by_id.values() {
            for dep in &layer.manifest.dependencies {
                if !by_id.contains_key(dep) {
                    return Err(ModError::MissingDependency {
                        mod_id: layer.manifest.id.clone(),
                        dependency: dep.clone(),
                    });
                }
            }
        }

        detect_dependency_cycles(&by_id)?;

        let mut layers: Vec<ModLayer> = by_id.into_values().collect();
        layers.sort_by(|a, b| {
            a.manifest
                .priority
                .cmp(&b.manifest.priority)
                .then_with(|| a.manifest.id.cmp(&b.manifest.id))
        });

        Ok(Self { layers })
    }

    pub fn layers(&self) -> &[ModLayer] {
        &self.layers
    }

    /// Lowest-priority layer (typically the base pack root).
    pub fn base_layer(&self) -> &ModLayer {
        &self.layers[0]
    }

    /// Highest-priority layer.
    pub fn top_layer(&self) -> &ModLayer {
        self.layers.last().expect("ModVfs always contains at least 1 layer")
    }

    /// Resolves the highest-priority layer containing `rel_path`.
    pub fn resolve_path(&self, rel_path: &str) -> Option<PathBuf> {
        let rel = normalize_rel(rel_path);
        for layer in self.layers.iter().rev() {
            let cand = layer.root_dir.join(&rel);
            if cand.is_file() {
                return Some(cand);
            }
        }
        None
    }

    /// Reads raw bytes from the highest-priority layer that provides `rel_path`.
    pub fn read_bytes(&self, rel_path: &str) -> Result<Vec<u8>, ModError> {
        let Some(path) = self.resolve_path(rel_path) else {
            return Err(ModError::NotFound(format!(
                "missing virtual file '{rel_path}' in ModVfs"
            )));
        };
        fs::read(&path).map_err(|source| ModError::Io { path, source })
    }

    /// Reads and recursively merges TOML tables for `rel_path` across all layers in ascending
    /// `(priority, id)` order, enabling single-field or single-move granular patching.
    pub fn read_merged_toml_value(&self, rel_path: &str) -> Result<(PathBuf, toml::Value), ModError> {
        let rel = normalize_rel(rel_path);
        let mut merged: Option<(PathBuf, toml::Value)> = None;

        for layer in &self.layers {
            let cand = layer.root_dir.join(&rel);
            if !cand.is_file() {
                continue;
            }
            let val: toml::Value = read_toml(&cand)?;
            merged = Some(match merged {
                None => (cand, val),
                Some((_, base)) => (cand, merge_toml_values(base, val)),
            });
        }

        merged.ok_or_else(|| {
            ModError::NotFound(format!("missing virtual TOML '{rel_path}' in ModVfs"))
        })
    }

    /// Reads, merges, and deserializes a typed TOML struct from `rel_path` across all VFS layers.
    pub fn read_merged_toml<T: DeserializeOwned>(&self, rel_path: &str) -> Result<T, ModError> {
        let (source_path, value) = self.read_merged_toml_value(rel_path)?;
        value.try_into::<T>().map_err(|source| ModError::Toml {
            path: source_path,
            source,
        })
    }

    /// Returns the sorted union of virtual file paths (`rel_dir/<name>.<ext>`) across all layers.
    pub fn list_files_in_dir(&self, rel_dir: &str, ext: &str) -> Result<BTreeSet<String>, ModError> {
        let rel = normalize_rel(rel_dir);
        let mut out = BTreeSet::new();
        for layer in &self.layers {
            let dir_path = if rel.as_os_str().is_empty() {
                layer.root_dir.clone()
            } else {
                layer.root_dir.join(&rel)
            };
            if !dir_path.is_dir() {
                continue;
            }
            let entries = fs::read_dir(&dir_path).map_err(|source| ModError::Io {
                path: dir_path.clone(),
                source,
            })?;
            for entry_res in entries {
                let entry = entry_res.map_err(|source| ModError::Io {
                    path: dir_path.clone(),
                    source,
                })?;
                let path = entry.path();
                if path.is_file()
                    && path.extension().and_then(|e| e.to_str()) == Some(ext)
                    && let Some(name) = path.file_name().and_then(|n| n.to_str())
                {
                    let joined = if rel_dir.is_empty() {
                        name.to_owned()
                    } else {
                        format!("{}/{name}", rel_dir.trim_matches('/'))
                    };
                    out.insert(joined);
                }
            }
        }
        Ok(out)
    }

    /// Returns the sorted union of immediate subdirectory names under `rel_dir` across all layers.
    pub fn list_subdirs(&self, rel_dir: &str) -> Result<BTreeSet<String>, ModError> {
        let rel = normalize_rel(rel_dir);
        let mut out = BTreeSet::new();
        for layer in &self.layers {
            let dir_path = if rel.as_os_str().is_empty() {
                layer.root_dir.clone()
            } else {
                layer.root_dir.join(&rel)
            };
            if !dir_path.is_dir() {
                continue;
            }
            let entries = fs::read_dir(&dir_path).map_err(|source| ModError::Io {
                path: dir_path.clone(),
                source,
            })?;
            for entry_res in entries {
                let entry = entry_res.map_err(|source| ModError::Io {
                    path: dir_path.clone(),
                    source,
                })?;
                let path = entry.path();
                if path.is_dir()
                    && let Some(name) = path.file_name().and_then(|n| n.to_str())
                {
                    out.insert(name.to_owned());
                }
            }
        }
        Ok(out)
    }
}

fn normalize_rel(rel_path: &str) -> PathBuf {
    let mut out = PathBuf::new();
    for seg in rel_path.split(['/', '\\']) {
        if !seg.is_empty() && seg != "." {
            out.push(seg);
        }
    }
    out
}

fn merge_toml_values(base: toml::Value, patch: toml::Value) -> toml::Value {
    match (base, patch) {
        (toml::Value::Table(mut base_tbl), toml::Value::Table(patch_tbl)) => {
            for (k, v) in patch_tbl {
                if let Some(existing) = base_tbl.remove(&k) {
                    base_tbl.insert(k, merge_toml_values(existing, v));
                } else {
                    base_tbl.insert(k, v);
                }
            }
            toml::Value::Table(base_tbl)
        }
        (_, replacement) => replacement,
    }
}

fn detect_dependency_cycles(by_id: &BTreeMap<String, ModLayer>) -> Result<(), ModError> {
    #[derive(Copy, Clone, PartialEq, Eq)]
    enum Mark {
        Visiting,
        Visited,
    }

    fn visit(
        id: &str,
        by_id: &BTreeMap<String, ModLayer>,
        marks: &mut BTreeMap<String, Mark>,
    ) -> Result<(), ModError> {
        match marks.get(id) {
            Some(Mark::Visited) => return Ok(()),
            Some(Mark::Visiting) => {
                return Err(ModError::CyclicDependency {
                    mod_id: id.to_owned(),
                });
            }
            None => {}
        }
        marks.insert(id.to_owned(), Mark::Visiting);
        if let Some(layer) = by_id.get(id) {
            for dep in &layer.manifest.dependencies {
                visit(dep, by_id, marks)?;
            }
        }
        marks.insert(id.to_owned(), Mark::Visited);
        Ok(())
    }

    let mut marks = BTreeMap::new();
    for id in by_id.keys() {
        visit(id, by_id, &mut marks)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BaseModPack;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_tmp(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}_{nanos}"))
    }

    #[test]
    fn vfs_supports_granular_single_move_and_single_stat_patching_by_priority() {
        let base_dir = BaseModPack::find_base_mod_dir().expect("mods/base");
        let tmp = unique_tmp("kairos_vfs_patch");
        let patch_low = tmp.join("patch_low");
        let patch_high = tmp.join("patch_high");
        fs::create_dir_all(patch_low.join("fighters").join("kuro").join("moves")).unwrap();
        fs::create_dir_all(patch_high.join("fighters").join("kuro")).unwrap();

        fs::write(
            patch_low.join("manifest.toml"),
            "id = \"balance_low\"\nname = \"Balance Low\"\nversion = \"0.1.0\"\nmod_api = 1\npriority = 5\ntype = \"logic\"\ndependencies = [\"base\"]\n",
        )
        .unwrap();
        // Granular patch: override only jab damage without duplicating the rest of jab.toml
        fs::write(
            patch_low
                .join("fighters")
                .join("kuro")
                .join("moves")
                .join("jab.toml"),
            "damage = 145\n",
        )
        .unwrap();

        fs::write(
            patch_high.join("manifest.toml"),
            "id = \"balance_high\"\nname = \"Balance High\"\nversion = \"0.1.0\"\nmod_api = 1\npriority = 20\ntype = \"logic\"\ndependencies = [\"base\", \"balance_low\"]\n",
        )
        .unwrap();
        // Higher priority overrides only max_hp in stats.toml
        fs::write(
            patch_high
                .join("fighters")
                .join("kuro")
                .join("stats.toml"),
            "max_hp = 1350\n",
        )
        .unwrap();

        // Mount out of priority order to prove deterministic (priority, id) sorting
        let vfs = ModVfs::from_mod_dirs(&[
            patch_high.as_path(),
            base_dir.as_path(),
            patch_low.as_path(),
        ])
        .expect("VFS mounts cleanly");

        let ids: Vec<&str> = vfs.layers().iter().map(|l| l.manifest.id.as_str()).collect();
        assert_eq!(ids, vec!["base", "balance_low", "balance_high"]);

        let pack = BaseModPack::load_from_vfs(&vfs, &crate::BudgetConfig::default())
            .expect("patched pack loads");
        assert_eq!(pack.stats.max_hp, 1350);
        assert_eq!(pack.stats.fighter_id, "kuro");
        assert_eq!(pack.moves[0].id, "jab");
        assert_eq!(pack.moves[0].damage, 145);
        assert_eq!(pack.moves[0].startup_frames, 6);
        assert_eq!(pack.moves[1].id, "energy_blast");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn vfs_rejects_incompatible_mod_api_and_missing_dependencies_cleanly() {
        let base_dir = BaseModPack::find_base_mod_dir().expect("mods/base");
        let tmp = unique_tmp("kairos_vfs_err");
        let bad_api = tmp.join("bad_api");
        let missing_dep = tmp.join("missing_dep");
        fs::create_dir_all(&bad_api).unwrap();
        fs::create_dir_all(&missing_dep).unwrap();

        fs::write(
            bad_api.join("manifest.toml"),
            "id = \"future_mod\"\nname = \"Future\"\nversion = \"1.0.0\"\nmod_api = 2\npriority = 10\ntype = \"logic\"\n",
        )
        .unwrap();

        let err_api = ModVfs::from_mod_dirs(&[base_dir.as_path(), bad_api.as_path()]).unwrap_err();
        assert!(matches!(
            err_api,
            ModError::IncompatibleApi {
                ref mod_id,
                found: 2,
                expected: 1
            } if mod_id == "future_mod"
        ));
        let (key, args) = err_api.i18n_key_and_args();
        assert_eq!(key, "errors.mod_api_incompatible");
        assert!(args.iter().any(|(k, v)| *k == "mod_id" && v == "future_mod"));

        fs::write(
            missing_dep.join("manifest.toml"),
            "id = \"addon\"\nname = \"Addon\"\nversion = \"1.0.0\"\nmod_api = 1\npriority = 10\ntype = \"logic\"\ndependencies = [\"nonexistent_pack\"]\n",
        )
        .unwrap();

        let err_dep =
            ModVfs::from_mod_dirs(&[base_dir.as_path(), missing_dep.as_path()]).unwrap_err();
        assert!(matches!(
            err_dep,
            ModError::MissingDependency {
                ref mod_id,
                ref dependency
            } if mod_id == "addon" && dependency == "nonexistent_pack"
        ));
        let (dep_key, _) = err_dep.i18n_key_and_args();
        assert_eq!(dep_key, "errors.mod_missing_dependency");

        let _ = fs::remove_dir_all(&tmp);
    }
}
