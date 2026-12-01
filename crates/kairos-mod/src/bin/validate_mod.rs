use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

use kairos_mod::package::pack_dir_to_kpack_bytes;
use kairos_mod::validate_mod_path;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");

    let mut pack_out: Option<PathBuf> = None;
    let mut target: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => i += 1,
            "--pack" => {
                if let Some(out) = args.get(i + 1) {
                    pack_out = Some(PathBuf::from(out));
                }
                i += 2;
            }
            arg if !arg.starts_with('-') => {
                if target.is_none() {
                    target = Some(PathBuf::from(arg));
                }
                i += 1;
            }
            _ => i += 1,
        }
    }

    let Some(path) = target else {
        eprintln!("Usage: validate-mod <mod_dir_or_kpack_zip> [--json] [--pack <output.kpack>]");
        process::exit(2);
    };

    let mut report = match validate_mod_path(&path) {
        Ok(rep) => rep,
        Err(err) => {
            if json {
                let err_json = serde_json::json!({
                    "valid": false,
                    "error": err.to_string(),
                });
                eprintln!("{err_json}");
            } else {
                eprintln!("INVALID MOD: {err}");
            }
            process::exit(1);
        }
    };

    if let Some(out_path) = pack_out {
        if !path.is_dir() {
            eprintln!("INVALID PACK SOURCE: --pack requires a mod directory");
            process::exit(2);
        }
        match pack_dir_to_kpack_bytes(&path) {
            Ok(bytes) => {
                if let Some(parent) = out_path.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                if let Err(e) = fs::write(&out_path, &bytes) {
                    eprintln!("FAILED WRITING .kpack '{}': {e}", out_path.display());
                    process::exit(1);
                }
                report = match kairos_mod::validate_mod_archive_bytes(&bytes) {
                    Ok(rep) => rep,
                    Err(e) => {
                        eprintln!("INVALID PACK OUTPUT: {e}");
                        process::exit(1);
                    }
                };
            }
            Err(e) => {
                eprintln!("FAILED PACKING '{}': {e}", path.display());
                process::exit(1);
            }
        }
    }

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into())
        );
    } else {
        println!(
            "VALID mod '{}' v{} (mod_api={}, type={:?}, tris<={}, logic_files={}, cosmetic_files={})\n  logic_blake3:   {}\n  package_blake3: {}",
            report.mod_id,
            report.version,
            report.mod_api,
            report.mod_type,
            report.max_glb_triangles,
            report.logic_file_count,
            report.cosmetic_file_count,
            report.logic_blake3,
            report.package_blake3
        );
    }
}
