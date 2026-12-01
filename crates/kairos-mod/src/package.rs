use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use gltf::Gltf;
use serde::{Deserialize, Serialize};
use zip::ZipArchive;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::{CURRENT_MOD_API, ModError, ModManifest, ModType};

pub const MAX_MOD_GLB_TRIANGLES: usize = 30_000;
const MAX_ENTRY_BYTES: usize = 64 * 1024 * 1024;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileClass {
    Logic,
    Cosmetic,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModValidationReport {
    pub mod_id: String,
    pub name: String,
    pub version: String,
    pub mod_api: u32,
    pub mod_type: ModType,
    pub logic_blake3: String,
    pub package_blake3: String,
    pub logic_file_count: usize,
    pub cosmetic_file_count: usize,
    pub max_glb_triangles: usize,
    pub valid: bool,
}

/// Rejects path traversal (`..`), NUL bytes, leading `/` or `\`, and Windows drive prefixes.
pub fn is_safe_archive_path(raw: &str) -> bool {
    if raw.is_empty() || raw.contains('\0') {
        return false;
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return false;
    }
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    let normalized = raw.replace('\\', "/");
    for seg in normalized.split('/') {
        if seg == ".." || seg.contains(':') {
            return false;
        }
    }
    true
}

/// Deterministic Logic vs Cosmetic classifier matching `kairos-net`'s BLAKE3 handshake rules:
/// `.glb`, textures, audio, `locales/*`, `visuals.toml`, `anim_map.toml`, `profile.toml`,
/// `settings.toml`, `controls.toml`, and docs are strictly Cosmetic and never alter simulation hashes.
pub fn is_logic_rel_path(rel_path: &str) -> bool {
    let norm = rel_path.replace('\\', "/");
    let lower = norm.trim_start_matches("./").to_ascii_lowercase();
    if lower
        .split('/')
        .any(|seg| seg == "locales" || seg == "audio")
    {
        return false;
    }
    let file_name = lower.rsplit('/').next().unwrap_or("");
    if matches!(
        file_name,
        "model.glb"
            | "profile.toml"
            | "visuals.toml"
            | "anim_map.toml"
            | "sfx.toml"
            | "soundtrack.toml"
            | "vfx.toml"
            | "settings.toml"
            | "controls.toml"
            | "credits.md"
            | "readme.md"
            | "readme.txt"
    ) {
        return false;
    }
    let ext = file_name.rsplit('.').next().unwrap_or("");
    if matches!(
        ext,
        "glb" | "gltf" | "png" | "jpg" | "jpeg" | "webp" | "wav" | "ogg" | "mp3" | "flac" | "md" | "txt"
    ) {
        return false;
    }
    matches!(ext, "toml" | "bin" | "wasm" | "wat")
}

/// Counts total triangles across all meshes/primitives of a `.glb` asset.
pub fn count_glb_triangles(bytes: &[u8]) -> Result<usize, ModError> {
    let gltf = Gltf::from_slice(bytes)
        .map_err(|e| ModError::Validation(format!("invalid .glb mesh asset: {e}")))?;
    let mut tris = 0usize;
    for mesh in gltf.meshes() {
        for prim in mesh.primitives() {
            let count = if let Some(acc) = prim.indices() {
                acc.count()
            } else if let Some(pos) = prim.get(&gltf::Semantic::Positions) {
                pos.count()
            } else {
                0
            };
            tris = tris.saturating_add(match prim.mode() {
                gltf::mesh::Mode::Triangles => count / 3,
                gltf::mesh::Mode::TriangleStrip | gltf::mesh::Mode::TriangleFan => {
                    count.saturating_sub(2)
                }
                _ => 0,
            });
        }
    }
    Ok(tris)
}

pub fn validate_mod_path(path: &Path) -> Result<ModValidationReport, ModError> {
    if path.is_dir() {
        validate_mod_dir(path)
    } else if path.is_file() {
        let bytes = fs::read(path).map_err(|source| ModError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        validate_mod_archive_bytes(&bytes)
    } else {
        Err(ModError::NotFound(format!(
            "mod package path does not exist: {}",
            path.display()
        )))
    }
}

pub fn validate_mod_dir(dir: &Path) -> Result<ModValidationReport, ModError> {
    if !dir.is_dir() {
        return Err(ModError::NotFound(format!(
            "mod directory not found: {}",
            dir.display()
        )));
    }
    let mut entries = BTreeMap::<String, Vec<u8>>::new();
    collect_dir_entries(dir, dir, &mut entries)?;
    validate_entries(entries, None)
}

pub fn validate_mod_archive_bytes(bytes: &[u8]) -> Result<ModValidationReport, ModError> {
    let package_hash = blake3::hash(bytes).to_hex().to_string();
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| ModError::Validation(format!("invalid .kpack/.zip archive: {e}")))?;

    let mut raw_entries = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let entry = archive
            .by_index(i)
            .map_err(|e| ModError::Validation(format!("zip entry error: {e}")))?;
        let raw_name = entry
            .name()
            .map_err(|e| ModError::Validation(format!("zip entry name error: {e}")))?
            .into_owned();
        if !is_safe_archive_path(&raw_name) || entry.enclosed_name().is_none() {
            return Err(ModError::Validation(format!(
                "unsafe archive path rejected (zip-slip protection): '{raw_name}'"
            )));
        }
        if entry.is_dir() {
            continue;
        }
        if entry.size() as usize > MAX_ENTRY_BYTES {
            return Err(ModError::Validation(format!(
                "archive entry '{raw_name}' exceeds 64 MiB safety cap"
            )));
        }
        let mut data = Vec::with_capacity(entry.size() as usize);
        entry
            .take((MAX_ENTRY_BYTES + 1) as u64)
            .read_to_end(&mut data)
            .map_err(|e| ModError::Validation(format!("failed reading '{raw_name}': {e}")))?;
        if data.len() > MAX_ENTRY_BYTES {
            return Err(ModError::Validation(format!(
                "archive entry '{raw_name}' decompressed past 64 MiB cap"
            )));
        }
        let norm = raw_name.replace('\\', "/").trim_start_matches("./").to_owned();
        raw_entries.push((norm, data));
    }

    // Strip a single common top-level wrapper folder when the archive wraps `mod_id/...`
    let has_root_manifest = raw_entries
        .iter()
        .any(|(p, _)| p.eq_ignore_ascii_case("manifest.toml") || p.eq_ignore_ascii_case("mod.toml"));
    let stripped_entries = if !has_root_manifest {
        let first_seg = raw_entries
            .first()
            .and_then(|(p, _)| p.split('/').next())
            .map(str::to_owned);
        if let Some(prefix) = first_seg
            && raw_entries
                .iter()
                .all(|(p, _)| p.starts_with(&format!("{prefix}/")))
        {
            raw_entries
                .into_iter()
                .map(|(p, d)| (p[prefix.len() + 1..].to_owned(), d))
                .collect()
        } else {
            raw_entries
        }
    } else {
        raw_entries
    };

    let mut map = BTreeMap::new();
    for (k, v) in stripped_entries {
        if !is_safe_archive_path(&k) {
            return Err(ModError::Validation(format!("unsafe path '{k}'")));
        }
        map.insert(k, v);
    }

    validate_entries(map, Some(package_hash))
}

fn validate_entries(
    entries: BTreeMap<String, Vec<u8>>,
    override_pkg_hash: Option<String>,
) -> Result<ModValidationReport, ModError> {
    let manifest_bytes = entries
        .get("manifest.toml")
        .or_else(|| entries.get("mod.toml"))
        .ok_or_else(|| {
            ModError::Validation("missing required manifest.toml or mod.toml at mod root".into())
        })?;

    let manifest_str = std::str::from_utf8(manifest_bytes)
        .map_err(|_| ModError::Validation("manifest is not valid UTF-8".into()))?;
    let manifest: ModManifest = toml::from_str(manifest_str)
        .map_err(|e| ModError::Validation(format!("invalid manifest TOML: {e}")))?;

    if manifest.mod_api != CURRENT_MOD_API {
        return Err(ModError::IncompatibleApi {
            mod_id: manifest.id,
            found: manifest.mod_api,
            expected: CURRENT_MOD_API,
        });
    }
    if manifest.id.trim().is_empty()
        || manifest.id.contains('/')
        || manifest.id.contains('\\')
        || manifest.id.contains("..")
    {
        return Err(ModError::Validation(format!(
            "invalid mod id '{}'",
            manifest.id
        )));
    }

    let mut logic_hasher = blake3::Hasher::new();
    let mut pkg_hasher = blake3::Hasher::new();
    let mut logic_file_count = 0usize;
    let mut cosmetic_file_count = 0usize;
    let mut max_glb_triangles = 0usize;

    for (rel_path, data) in &entries {
        pkg_hasher.update(rel_path.as_bytes());
        pkg_hasher.update(&[0u8]);
        pkg_hasher.update(data);
        pkg_hasher.update(&[0xffu8]);

        if rel_path.to_ascii_lowercase().ends_with(".glb") {
            let tris = count_glb_triangles(data)?;
            if tris > MAX_MOD_GLB_TRIANGLES {
                return Err(ModError::Validation(format!(
                    ".glb '{rel_path}' has {tris} triangles (limit {MAX_MOD_GLB_TRIANGLES})"
                )));
            }
            max_glb_triangles = max_glb_triangles.max(tris);
        }

        if manifest.mod_type != ModType::Cosmetic && is_logic_rel_path(rel_path) {
            logic_file_count += 1;
            logic_hasher.update(rel_path.as_bytes());
            logic_hasher.update(&[0u8]);
            logic_hasher.update(data);
            logic_hasher.update(&[0xffu8]);
        } else {
            cosmetic_file_count += 1;
        }
    }

    let logic_blake3 = if manifest.mod_type == ModType::Cosmetic && logic_file_count == 0 {
        blake3::hash(b"COSMETIC_NO_LOGIC").to_hex().to_string()
    } else {
        logic_hasher.finalize().to_hex().to_string()
    };
    let package_blake3 =
        override_pkg_hash.unwrap_or_else(|| pkg_hasher.finalize().to_hex().to_string());

    Ok(ModValidationReport {
        mod_id: manifest.id,
        name: manifest.name,
        version: manifest.version,
        mod_api: manifest.mod_api,
        mod_type: manifest.mod_type,
        logic_blake3,
        package_blake3,
        logic_file_count,
        cosmetic_file_count,
        max_glb_triangles,
        valid: true,
    })
}

fn collect_dir_entries(
    root: &Path,
    cur: &Path,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), ModError> {
    let read = fs::read_dir(cur).map_err(|source| ModError::Io {
        path: cur.to_path_buf(),
        source,
    })?;
    for entry_res in read {
        let entry = entry_res.map_err(|source| ModError::Io {
            path: cur.to_path_buf(),
            source,
        })?;
        let p = entry.path();
        if p.is_dir() {
            collect_dir_entries(root, &p, out)?;
        } else if p.is_file() {
            let rel = p
                .strip_prefix(root)
                .map_err(|_| ModError::Validation("failed to strip root prefix".into()))?
                .to_string_lossy()
                .replace('\\', "/");
            if !is_safe_archive_path(&rel) {
                return Err(ModError::Validation(format!("unsafe path '{rel}'")));
            }
            let bytes = fs::read(&p).map_err(|source| ModError::Io { path: p, source })?;
            out.insert(rel, bytes);
        }
    }
    Ok(())
}

/// Builds a deterministic uncompressed/deflated `.kpack` zip archive in memory (used by tooling & tests).
pub fn pack_dir_to_kpack_bytes(dir: &Path) -> Result<Vec<u8>, ModError> {
    let mut entries = BTreeMap::new();
    collect_dir_entries(dir, dir, &mut entries)?;
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (rel, data) in entries {
            writer
                .start_file(&rel, opts)
                .map_err(|e| ModError::Validation(format!("zip write start error: {e}")))?;
            writer
                .write_all(&data)
                .map_err(|e| ModError::Validation(format!("zip write data error: {e}")))?;
        }
        writer
            .finish()
            .map_err(|e| ModError::Validation(format!("zip finish error: {e}")))?;
    }
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BaseModPack;

    fn make_tmp(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!(
            "kairos_pkg_{name}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn validates_base_and_template_mods_and_preserves_logic_vs_cosmetic_hash() {
        let base_dir = BaseModPack::find_base_mod_dir().expect("mods/base");
        let rep_base = validate_mod_dir(&base_dir).expect("base validates");
        assert_eq!(rep_base.mod_id, "base");
        assert_eq!(rep_base.mod_api, 1);
        assert!(rep_base.max_glb_triangles <= MAX_MOD_GLB_TRIANGLES);

        let kpack = pack_dir_to_kpack_bytes(&base_dir).expect("pack base");
        let rep_zip = validate_mod_archive_bytes(&kpack).expect("kpack validates");
        assert_eq!(rep_zip.logic_blake3, rep_base.logic_blake3);

        // Copying template and editing cosmetic visuals.toml / locale must NOT alter logic_blake3
        let tpl = base_dir.parent().unwrap().join("template");
        let tmp = make_tmp("cosmetic_iso");
        fs::create_dir_all(tmp.join("locales")).unwrap();
        fs::write(
            tmp.join("manifest.toml"),
            fs::read_to_string(tpl.join("manifest.toml")).unwrap(),
        )
        .unwrap();
        fs::write(tmp.join("visuals.toml"), "cel_bands = 4\n").unwrap();
        let rep1 = validate_mod_dir(&tmp).unwrap();
        fs::write(tmp.join("visuals.toml"), "cel_bands = 2\n").unwrap();
        fs::write(tmp.join("locales/en.toml"), "title = \"Test\"\n").unwrap();
        let rep2 = validate_mod_dir(&tmp).unwrap();
        assert_eq!(rep1.logic_blake3, rep2.logic_blake3);
        assert_ne!(rep1.package_blake3, rep2.package_blake3);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn rejects_zip_slip_paths_and_incompatible_mod_api() {
        assert!(!is_safe_archive_path("../evil.toml"));
        assert!(!is_safe_archive_path("fighters/../../escape.txt"));
        assert!(!is_safe_archive_path("/etc/passwd"));
        assert!(!is_safe_archive_path("C:\\Windows\\system32"));
        assert!(is_safe_archive_path("fighters/kuro/stats.toml"));

        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = ZipWriter::new(&mut buf);
            let opts = SimpleFileOptions::default();
            w.start_file("../escape.toml", opts).unwrap();
            w.write_all(b"evil = true").unwrap();
            w.finish().unwrap();
        }
        let err = validate_mod_archive_bytes(&buf.into_inner()).unwrap_err();
        assert!(matches!(err, ModError::Validation(_)));

        let mut bad_api = Cursor::new(Vec::new());
        {
            let mut w = ZipWriter::new(&mut bad_api);
            let opts = SimpleFileOptions::default();
            w.start_file("manifest.toml", opts).unwrap();
            w.write_all(
                b"id = \"bad\"\nname = \"Bad\"\nversion = \"1.0.0\"\nmod_api = 2\npriority = 1\ntype = \"logic\"\n",
            )
            .unwrap();
            w.finish().unwrap();
        }
        assert!(matches!(
            validate_mod_archive_bytes(&bad_api.into_inner()),
            Err(ModError::IncompatibleApi { .. })
        ));
    }
}
