use std::env;
use std::path::PathBuf;
use std::process;

use kairos_mod::validate_mod_path;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let target = args.iter().find(|a| !a.starts_with('-')).map(PathBuf::from);

    let Some(path) = target else {
        eprintln!("Usage: validate-mod <mod_dir_or_kpack_zip> [--json]");
        process::exit(2);
    };

    match validate_mod_path(&path) {
        Ok(report) => {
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
    }
}
