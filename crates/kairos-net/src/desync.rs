use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::NetError;
use crate::handshake::{LogicModEntry, hash_hex};
use crate::replay::ReplayFile;

pub struct DesyncReportInput<'a> {
    pub engine_version: &'a str,
    pub mod_api_version: u16,
    pub seed: u64,
    pub desync_frame: u32,
    pub local_checksum: Option<u128>,
    pub remote_checksum: Option<u128>,
    pub logic_mods: &'a [LogicModEntry],
    pub inputs: &'a [[u32; 2]],
}

#[derive(Serialize)]
struct ModHashRecord<'a> {
    id: &'a str,
    version: &'a str,
    priority: i32,
    blake3_hex: String,
}

/// Exports a reproducible desync package under `reports/desync_<timestamp_tag>/`
/// containing `replay.krep`, `mods_hashes.json`, and human-readable `report.txt`.
pub fn export_desync_report(
    reports_root: &Path,
    timestamp_tag: &str,
    data: DesyncReportInput<'_>,
) -> Result<PathBuf, NetError> {
    let report_dir = reports_root.join(format!("desync_{timestamp_tag}"));
    fs::create_dir_all(&report_dir).map_err(|e| NetError::Io {
        path: report_dir.clone(),
        msg: e.to_string(),
    })?;

    let end_idx = (data.desync_frame as usize + 1).min(data.inputs.len());
    let truncated_inputs = data.inputs[..end_idx].to_vec();

    let replay = ReplayFile {
        engine_version: data.engine_version.to_owned(),
        mod_api_version: data.mod_api_version,
        seed: data.seed,
        logic_mods: data.logic_mods.to_vec(),
        inputs: truncated_inputs.clone(),
    };
    replay.save_to_path(&report_dir.join("replay.krep"))?;

    let mods_json_entries: Vec<ModHashRecord<'_>> = data
        .logic_mods
        .iter()
        .map(|m| ModHashRecord {
            id: &m.id,
            version: &m.version,
            priority: m.priority,
            blake3_hex: hash_hex(&m.blake3_hash),
        })
        .collect();
    let json_text = serde_json::to_string_pretty(&mods_json_entries)
        .map_err(|e| NetError::Serialization(e.to_string()))?;
    let json_path = report_dir.join("mods_hashes.json");
    fs::write(&json_path, json_text).map_err(|e| NetError::Io {
        path: json_path,
        msg: e.to_string(),
    })?;

    let mut txt = String::new();
    let _ = writeln!(&mut txt, "KAIROS DESYNC REPORT");
    let _ = writeln!(&mut txt, "====================");
    let _ = writeln!(&mut txt, "Engine Version : {}", data.engine_version);
    let _ = writeln!(&mut txt, "Mod API Version: {}", data.mod_api_version);
    let _ = writeln!(&mut txt, "Seed           : 0x{:016x}", data.seed);
    let _ = writeln!(&mut txt, "Desync Frame   : {}", data.desync_frame);
    let _ = writeln!(&mut txt, "Captured Inputs: {} frames", truncated_inputs.len());
    let _ = writeln!(
        &mut txt,
        "Local Checksum : {}",
        data.local_checksum
            .map(|c| format!("0x{c:032x}"))
            .unwrap_or_else(|| "unavailable".into())
    );
    let _ = writeln!(
        &mut txt,
        "Remote Checksum: {}",
        data.remote_checksum
            .map(|c| format!("0x{c:032x}"))
            .unwrap_or_else(|| "unavailable".into())
    );
    let _ = writeln!(&mut txt, "\nLogic Mods Loaded (BLAKE3):");
    for m in data.logic_mods {
        let _ = writeln!(
            &mut txt,
            "  - [prio={}] {} v{} -> {}",
            m.priority,
            m.id,
            m.version,
            hash_hex(&m.blake3_hash)
        );
    }

    let txt_path = report_dir.join("report.txt");
    fs::write(&txt_path, txt).map_err(|e| NetError::Io {
        path: txt_path,
        msg: e.to_string(),
    })?;

    Ok(report_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn exports_desync_report_bundle_with_truncated_krep_and_summary() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("kairos_desync_report_{nanos}"));

        let dir = export_desync_report(
            &root,
            "test_case",
            DesyncReportInput {
                engine_version: crate::ENGINE_PROTOCOL_VERSION,
                mod_api_version: 1,
                seed: 0xCAFE_BABE_0001,
                desync_frame: 3,
                local_checksum: Some(0xAAAA),
                remote_checksum: Some(0xBBBB),
                logic_mods: &[LogicModEntry {
                    id: "base".into(),
                    version: "0.1.0".into(),
                    priority: 0,
                    blake3_hash: [0x77; 32],
                }],
                inputs: &[[1, 0], [2, 0], [3, 0], [4, 0], [5, 0], [6, 0]],
            },
        )
        .expect("export desync report");

        let replay = ReplayFile::load_from_path(&dir.join("replay.krep")).expect("valid replay");
        assert_eq!(replay.inputs.len(), 4);
        let summary = fs::read_to_string(dir.join("report.txt")).unwrap();
        assert!(summary.contains("Desync Frame   : 3"));
        assert!(summary.contains("0x0000000000000000000000000000aaaa"));
        assert!(dir.join("mods_hashes.json").is_file());

        let _ = fs::remove_dir_all(&root);
    }
}
