use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use crate::ModError;
use crate::package::{is_safe_archive_path, validate_mod_archive_bytes};
use crate::uri::is_valid_mod_slug;

pub const MAX_DOWNLOAD_BYTES: usize = 64 * 1024 * 1024;

/// Verifies BLAKE3 of `bytes` FIRST, rejects zip-slip / invalid mods, and atomically extracts
/// exclusively inside `<sandbox_root>/<mod_id>`. If verification fails, zero files are written.
pub fn extract_verified_mod_archive(
    bytes: &[u8],
    expected_blake3_hex: &str,
    sandbox_root: &Path,
    mod_id: &str,
) -> Result<PathBuf, ModError> {
    if !is_valid_mod_slug(mod_id) {
        return Err(ModError::Validation(format!(
            "invalid mod slug '{mod_id}' for sandbox extraction"
        )));
    }

    let expected = expected_blake3_hex.trim().to_ascii_lowercase();
    if expected.is_empty() {
        return Err(ModError::Validation(
            "expected BLAKE3 digest must not be empty".into(),
        ));
    }

    let actual_pkg = blake3::hash(bytes).to_hex().to_string();
    let report = validate_mod_archive_bytes(bytes)?;
    if actual_pkg != expected && report.logic_blake3 != expected {
        return Err(ModError::Validation(format!(
            "BLAKE3 mismatch for '{mod_id}': expected {expected}, archive={actual_pkg}, logic={}",
            report.logic_blake3
        )));
    }
    if !report.mod_id.eq_ignore_ascii_case(mod_id) {
        return Err(ModError::Validation(format!(
            "archive manifest mod_id '{}' does not match requested '{mod_id}'",
            report.mod_id
        )));
    }

    fs::create_dir_all(sandbox_root).map_err(|source| ModError::Io {
        path: sandbox_root.to_path_buf(),
        source,
    })?;
    let canonical_sandbox = fs::canonicalize(sandbox_root).map_err(|source| ModError::Io {
        path: sandbox_root.to_path_buf(),
        source,
    })?;

    let stage_dir = sandbox_root.join(format!(".staging_{mod_id}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage_dir);
    fs::create_dir_all(&stage_dir).map_err(|source| ModError::Io {
        path: stage_dir.clone(),
        source,
    })?;
    let canonical_stage = fs::canonicalize(&stage_dir).map_err(|source| ModError::Io {
        path: stage_dir.clone(),
        source,
    })?;

    let extract_res = (|| -> Result<(), ModError> {
        let mut archive = ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| ModError::Validation(format!("zip open error: {e}")))?;

        let mut names = Vec::with_capacity(archive.len());
        for i in 0..archive.len() {
            let entry = archive
                .by_index(i)
                .map_err(|e| ModError::Validation(format!("zip entry error: {e}")))?;
            if entry.is_dir() {
                continue;
            }
            let raw = entry
                .name()
                .map_err(|e| ModError::Validation(format!("zip entry name error: {e}")))?
                .replace('\\', "/");
            if !is_safe_archive_path(&raw) {
                return Err(ModError::Validation(format!("unsafe archive path '{raw}'")));
            }
            names.push((i, raw.trim_start_matches("./").to_owned()));
        }

        let has_root_manifest = names
            .iter()
            .any(|(_, p)| p.eq_ignore_ascii_case("manifest.toml") || p.eq_ignore_ascii_case("mod.toml"));
        let strip_prefix = if !has_root_manifest {
            names
                .first()
                .and_then(|(_, p)| p.split('/').next())
                .filter(|prefix| names.iter().all(|(_, p)| p.starts_with(&format!("{prefix}/"))))
                .map(|s| format!("{s}/"))
        } else {
            None
        };

        for (idx, raw_rel) in names {
            let rel = if let Some(ref pref) = strip_prefix {
                &raw_rel[pref.len()..]
            } else {
                raw_rel.as_str()
            };
            if !is_safe_archive_path(rel) {
                return Err(ModError::Validation(format!("unsafe path '{rel}'")));
            }
            let out_path = canonical_stage.join(rel);
            if !out_path.starts_with(&canonical_stage) {
                return Err(ModError::Validation(format!(
                    "sandbox escape blocked for '{rel}'"
                )));
            }
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|source| ModError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
            let entry = archive
                .by_index(idx)
                .map_err(|e| ModError::Validation(format!("zip read error: {e}")))?;
            let mut data = Vec::with_capacity(entry.size() as usize);
            entry
                .take((MAX_DOWNLOAD_BYTES + 1) as u64)
                .read_to_end(&mut data)
                .map_err(|e| ModError::Validation(format!("zip read failed: {e}")))?;
            fs::write(&out_path, &data).map_err(|source| ModError::Io {
                path: out_path,
                source,
            })?;
        }
        Ok(())
    })();

    if let Err(err) = extract_res {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(err);
    }

    let final_dir = canonical_sandbox.join(mod_id);
    if final_dir.exists() {
        let _ = fs::remove_dir_all(&final_dir);
    }
    fs::rename(&stage_dir, &final_dir).map_err(|source| ModError::Io {
        path: final_dir.clone(),
        source,
    })?;
    Ok(final_dir)
}

/// Downloads a `.kpack` / `.zip` mod archive via HTTPS/HTTP with a strict 64 MiB limit and verifies
/// its BLAKE3 hash prior to sandboxed extraction.
pub fn download_and_install_mod(
    url: &str,
    expected_blake3_hex: &str,
    sandbox_root: &Path,
    mod_id: &str,
) -> Result<PathBuf, ModError> {
    let trimmed_url = url.trim();
    if !(trimmed_url.starts_with("https://") || trimmed_url.starts_with("http://")) {
        return Err(ModError::Validation(format!(
            "download URL must use http:// or https://: '{trimmed_url}'"
        )));
    }
    let response = ureq::get(trimmed_url)
        .call()
        .map_err(|e| ModError::Validation(format!("HTTP download error: {e}")))?;
    let bytes = response
        .into_body()
        .with_config()
        .limit(MAX_DOWNLOAD_BYTES as u64)
        .read_to_vec()
        .map_err(|e| ModError::Validation(format!("failed reading HTTP body: {e}")))?;
    extract_verified_mod_archive(&bytes, expected_blake3_hex, sandbox_root, mod_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BaseModPack;
    use crate::package::{pack_dir_to_kpack_bytes, validate_mod_dir};
    use std::io::Write;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    #[test]
    fn extractor_rejects_bad_blake3_and_zip_slip_without_touching_sandbox() {
        let base_dir = BaseModPack::find_base_mod_dir().expect("mods/base");
        let tpl = base_dir.parent().unwrap().join("template");
        let kpack = pack_dir_to_kpack_bytes(&tpl).expect("pack template");
        let rep = validate_mod_dir(&tpl).expect("template report");

        let sandbox = std::env::temp_dir().join(format!("kairos_dl_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&sandbox);
        fs::create_dir_all(&sandbox).unwrap();

        // 1. Mismatched BLAKE3 writes zero files
        let bad_hash = "0000000000000000000000000000000000000000000000000000000000000000";
        let err = extract_verified_mod_archive(&kpack, bad_hash, &sandbox, &rep.mod_id).unwrap_err();
        assert!(matches!(err, ModError::Validation(_)));
        assert!(!sandbox.join(&rep.mod_id).exists());

        // 2. Zip-slip entry rejected even if archive BLAKE3 matched!
        let mut slip_buf = Cursor::new(Vec::new());
        {
            let mut w = ZipWriter::new(&mut slip_buf);
            let opts = SimpleFileOptions::default();
            w.start_file("manifest.toml", opts).unwrap();
            w.write_all(
                b"id = \"evil_mod\"\nname = \"Evil\"\nversion = \"1.0.0\"\nmod_api = 1\npriority = 1\ntype = \"logic\"\n",
            )
            .unwrap();
            w.start_file("../pwned.txt", opts).unwrap();
            w.write_all(b"escaped").unwrap();
            w.finish().unwrap();
        }
        let slip_bytes = slip_buf.into_inner();
        let slip_hash = blake3::hash(&slip_bytes).to_hex().to_string();
        assert!(
            extract_verified_mod_archive(&slip_bytes, &slip_hash, &sandbox, "evil_mod").is_err()
        );
        assert!(!sandbox.parent().unwrap().join("pwned.txt").exists());
        assert!(!sandbox.join("evil_mod").exists());

        // 3. Valid archive + matching BLAKE3 extracts cleanly inside sandbox
        let extracted =
            extract_verified_mod_archive(&kpack, &rep.logic_blake3, &sandbox, &rep.mod_id)
                .expect("valid verified extract");
        assert!(extracted.join("manifest.toml").is_file());
        let _ = fs::remove_dir_all(&sandbox);
    }
}
