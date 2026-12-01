use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use kairos_mod::{ModManifest, ModType};
use serde::{Deserialize, Serialize};

use crate::NetError;

pub const ENGINE_PROTOCOL_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogicModEntry {
    pub id: String,
    pub version: String,
    pub priority: i32,
    pub blake3_hash: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HandshakePacket {
    Hello {
        engine_version: String,
        mod_api_version: u16,
        logic_hash: [u8; 32],
        logic_mods: Vec<LogicModEntry>,
    },
    Ping {
        seq: u64,
        sent_ms: u64,
    },
    Pong {
        seq: u64,
        sent_ms: u64,
    },
}

pub fn encode_handshake_packet(pkt: &HandshakePacket) -> Result<Vec<u8>, NetError> {
    postcard::to_allocvec(pkt).map_err(|e| NetError::Serialization(e.to_string()))
}

pub fn decode_handshake_packet(bytes: &[u8]) -> Result<HandshakePacket, NetError> {
    postcard::from_bytes(bytes).map_err(|e| NetError::Serialization(e.to_string()))
}

pub fn hash_hex(digest: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

/// Computes the deterministic BLAKE3 hash of all active `ModType::Logic` mods sorted by
/// VFS priority `(priority, id)`. Ignores `ModType::Cosmetic` mods, `locales/`, and client-only `.glb` visuals.
pub fn compute_logic_mods_hash(mod_dirs: &[&Path]) -> Result<([u8; 32], Vec<LogicModEntry>), NetError> {
    let mut logic_manifests: Vec<(i32, String, ModManifest, &Path)> = Vec::new();

    for &dir in mod_dirs {
        let manifest_path = if dir.join("manifest.toml").is_file() {
            dir.join("manifest.toml")
        } else {
            dir.join("mod.toml")
        };
        let text = fs::read_to_string(&manifest_path).map_err(|e| NetError::Io {
            path: manifest_path.clone(),
            msg: e.to_string(),
        })?;
        let manifest: ModManifest = toml::from_str(&text).map_err(|e| NetError::Toml {
            path: manifest_path,
            msg: e.to_string(),
        })?;
        if manifest.mod_type != ModType::Logic {
            continue;
        }
        logic_manifests.push((manifest.priority, manifest.id.clone(), manifest, dir));
    }

    logic_manifests.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

    let mut entries = Vec::with_capacity(logic_manifests.len());
    let mut root_hasher = blake3::Hasher::new();

    for (_, _, manifest, dir) in logic_manifests {
        let mod_digest = hash_single_logic_mod_dir(dir)?;
        root_hasher.update(&manifest.priority.to_le_bytes());
        root_hasher.update(manifest.id.as_bytes());
        root_hasher.update(&[0u8]);
        root_hasher.update(manifest.version.as_bytes());
        root_hasher.update(&[0u8]);
        root_hasher.update(&mod_digest);

        entries.push(LogicModEntry {
            id: manifest.id,
            version: manifest.version,
            priority: manifest.priority,
            blake3_hash: mod_digest,
        });
    }

    Ok((*root_hasher.finalize().as_bytes(), entries))
}

fn hash_single_logic_mod_dir(root: &Path) -> Result<[u8; 32], NetError> {
    let mut files = BTreeMap::<String, PathBuf>::new();
    collect_logic_files(root, root, &mut files)?;

    let mut hasher = blake3::Hasher::new();
    for (rel, abs) in files {
        hasher.update(rel.as_bytes());
        hasher.update(&[0u8]);
        let bytes = fs::read(&abs).map_err(|e| NetError::Io {
            path: abs.clone(),
            msg: e.to_string(),
        })?;
        if rel.ends_with(".toml") {
            let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
            hasher.update(text.as_bytes());
        } else {
            hasher.update(&bytes);
        }
        hasher.update(&[0xFFu8]);
    }
    Ok(*hasher.finalize().as_bytes())
}

fn collect_logic_files(
    root: &Path,
    current: &Path,
    out: &mut BTreeMap<String, PathBuf>,
) -> Result<(), NetError> {
    let entries = fs::read_dir(current).map_err(|e| NetError::Io {
        path: current.to_path_buf(),
        msg: e.to_string(),
    })?;

    for entry_res in entries {
        let entry = entry_res.map_err(|e| NetError::Io {
            path: current.to_path_buf(),
            msg: e.to_string(),
        })?;
        let path = entry.path();
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            // Skip client-only translation and audio directories during simulation logic hashing.
            if file_name.eq_ignore_ascii_case("locales")
                || file_name.eq_ignore_ascii_case("audio")
            {
                continue;
            }
            collect_logic_files(root, &path, out)?;
        } else if path.is_file() {
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            // Skip client-side visual/audio mesh & presentation configs from simulation logic hashing.
            if file_name.eq_ignore_ascii_case("model.glb")
                || file_name.eq_ignore_ascii_case("profile.toml")
                || file_name.eq_ignore_ascii_case("visuals.toml")
                || file_name.eq_ignore_ascii_case("anim_map.toml")
                || file_name.eq_ignore_ascii_case("sfx.toml")
                || file_name.eq_ignore_ascii_case("soundtrack.toml")
                || file_name.eq_ignore_ascii_case("vfx.toml")
                || file_name.eq_ignore_ascii_case("settings.toml")
                || file_name.eq_ignore_ascii_case("controls.toml")
            {
                continue;
            }
            if matches!(ext, "toml" | "bin" | "wasm")
                && let Ok(rel) = path.strip_prefix(root)
            {
                let norm = rel.to_string_lossy().replace('\\', "/");
                out.insert(norm, path);
            }
        }
    }
    Ok(())
}

pub fn verify_handshake(local: &HandshakePacket, remote: &HandshakePacket) -> Result<(), NetError> {
    let (
        HandshakePacket::Hello {
            engine_version: local_ev,
            mod_api_version: local_api,
            logic_hash: local_hash,
            ..
        },
        HandshakePacket::Hello {
            engine_version: remote_ev,
            mod_api_version: remote_api,
            logic_hash: remote_hash,
            ..
        },
    ) = (local, remote)
    else {
        return Err(NetError::ProtocolMismatch {
            detail: "expected Hello packet".into(),
        });
    };

    if local_ev != remote_ev || local_api != remote_api {
        return Err(NetError::ProtocolMismatch {
            detail: format!(
                "version mismatch: local=({local_ev}, api {local_api}) vs remote=({remote_ev}, api {remote_api})"
            ),
        });
    }

    if local_hash != remote_hash {
        return Err(NetError::ModMismatch {
            local: hash_hex(local_hash),
            remote: hash_hex(remote_hash),
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_mod::BaseModPack;

    #[test]
    fn cosmetic_audio_vfx_and_soundtrack_mods_never_change_logic_handshake_hash() {
        let base_dir = BaseModPack::find_base_mod_dir().expect("mods/base");
        let mods_root = base_dir.parent().expect("mods root");
        let soundtrack_dir = mods_root.join("examples").join("soundtrack_example");
        let vfx_dir = mods_root.join("examples").join("vfx_sfx_example");

        let (base_hash, base_entries) =
            compute_logic_mods_hash(&[base_dir.as_path()]).expect("base hash");
        let (layered_hash, layered_entries) = compute_logic_mods_hash(&[
            base_dir.as_path(),
            soundtrack_dir.as_path(),
            vfx_dir.as_path(),
        ])
        .expect("layered hash");

        assert_eq!(base_hash, layered_hash);
        assert_eq!(base_entries, layered_entries);
    }
}
