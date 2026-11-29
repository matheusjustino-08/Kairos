use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use kairos_mod::anim_map::{AnimMapConfig, EXPECTED_KAIROS_ANIMS};
use kairos_mod::{BudgetConfig, BudgetWarning, bake_glb_to_file_with_anim_map};

fn print_usage() {
    eprintln!(
        "Usage:\n  cargo run -p kairos-mod --bin import-fighter -- --fighter <kuro|kaze|id> --input <file.fbx|.glb> [--anims <fbx_dir>] [--mods-dir <path>] [--blender-path <exe>]"
    );
}

fn find_blender_script() -> Result<PathBuf, String> {
    let direct = PathBuf::from("tools").join("mixamo_to_glb.py");
    if direct.is_file() {
        return Ok(direct);
    }
    if let Ok(cwd) = env::current_dir() {
        for anc in cwd.ancestors() {
            let cand = anc.join("tools").join("mixamo_to_glb.py");
            if cand.is_file() {
                return Ok(cand);
            }
        }
    }
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for anc in manifest_dir.ancestors() {
        let cand = anc.join("tools").join("mixamo_to_glb.py");
        if cand.is_file() {
            return Ok(cand);
        }
    }
    Err("Could not locate tools/mixamo_to_glb.py relative to cwd or workspace root.".to_owned())
}

fn resolve_target_fighter_dir(mods_dir: &Path, fighter: &str) -> PathBuf {
    let multi = mods_dir.join("fighters");
    if multi.is_dir() {
        return multi.join(fighter);
    }
    if mods_dir.join("stats.toml").is_file() {
        return mods_dir.to_path_buf();
    }
    multi.join(fighter)
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_usage();
        return Ok(());
    }

    let mut fighter: Option<String> = None;
    let mut input: Option<PathBuf> = None;
    let mut anims: Option<PathBuf> = None;
    let mut mods_dir = PathBuf::from("mods").join("base");
    let mut blender_exe = "blender".to_owned();

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--fighter" => {
                fighter = args.get(i + 1).cloned();
                i += 2;
            }
            "--input" => {
                input = args.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--anims" => {
                anims = args.get(i + 1).map(PathBuf::from);
                i += 2;
            }
            "--mods-dir" => {
                if let Some(v) = args.get(i + 1) {
                    mods_dir = PathBuf::from(v);
                }
                i += 2;
            }
            "--blender-path" => {
                if let Some(v) = args.get(i + 1) {
                    blender_exe = v.clone();
                }
                i += 2;
            }
            other => {
                return Err(format!("Unknown argument '{other}'. Run with --help for usage."));
            }
        }
    }

    let fighter_id = fighter.ok_or_else(|| {
        print_usage();
        "Missing required argument --fighter <id>".to_owned()
    })?;
    let input_path = input.ok_or_else(|| {
        print_usage();
        "Missing required argument --input <path>".to_owned()
    })?;

    if !input_path.is_file() {
        return Err(format!("Input file does not exist: {}", input_path.display()));
    }

    let target_dir = resolve_target_fighter_dir(&mods_dir, &fighter_id);
    fs::create_dir_all(&target_dir).map_err(|e| {
        format!(
            "Failed to create destination directory {}: {e}",
            target_dir.display()
        )
    })?;

    let dest_glb = target_dir.join("model.glb");
    let dest_bin = target_dir.join("baked_motion.bin");

    let ext = input_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let needs_blender = ext == "fbx" || ext == "gltf" || anims.is_some();

    if needs_blender {
        let script_path = find_blender_script()?;
        println!(
            "[import-fighter] Running headless Blender ({blender_exe}) via {}...",
            script_path.display()
        );
        let mut cmd = Command::new(&blender_exe);
        cmd.arg("--background")
            .arg("--python")
            .arg(&script_path)
            .arg("--")
            .arg("--base")
            .arg(&input_path)
            .arg("--out")
            .arg(&dest_glb);
        if let Some(ref anim_dir) = anims {
            if !anim_dir.is_dir() {
                return Err(format!(
                    "--anims directory does not exist: {}",
                    anim_dir.display()
                ));
            }
            cmd.arg("--anims").arg(anim_dir);
        }

        let output = cmd.output().map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                format!(
                    "Blender executable ('{blender_exe}') was not found on PATH.\n\
                     Install Blender 4.0+ from https://www.blender.org/download/ and add it to PATH,\n\
                     or pass `--blender-path \"C:\\Program Files\\Blender Foundation\\Blender 4.2\\blender.exe\"`.\n\
                     (For pre-exported `.glb` files without `--anims`, no Blender installation is required.)"
                )
            } else {
                format!("Failed to launch Blender ('{blender_exe}'): {e}")
            }
        })?;

        if !output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "Blender exited with status {}.\nstdout:\n{stdout}\nstderr:\n{stderr}",
                output.status
            ));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines().filter(|l| l.contains("[mixamo_to_glb]")) {
            println!("{line}");
        }
    } else if ext == "glb" {
        let same_file = fs::canonicalize(&input_path).ok() == fs::canonicalize(&dest_glb).ok();
        if !same_file {
            fs::copy(&input_path, &dest_glb).map_err(|e| {
                format!(
                    "Failed to copy {} -> {}: {e}",
                    input_path.display(),
                    dest_glb.display()
                )
            })?;
            println!(
                "[import-fighter] Copied {} -> {}",
                input_path.display(),
                dest_glb.display()
            );
        } else {
            println!("[import-fighter] Validating in-place {}", dest_glb.display());
        }
    } else {
        return Err(format!(
            "Unsupported --input format '.{ext}'. Expected .glb, .gltf, or .fbx."
        ));
    }

    let anim_map_path = target_dir.join("anim_map.toml");
    let anim_map = AnimMapConfig::load_optional(&anim_map_path).map_err(|e| e.to_string())?;
    if anim_map.is_some() {
        println!(
            "[import-fighter] Loaded custom overrides from {}",
            anim_map_path.display()
        );
    }

    let (budget_report, _tracks, inv) = bake_glb_to_file_with_anim_map(
        &dest_glb,
        &dest_bin,
        &BudgetConfig::default(),
        anim_map.as_ref(),
    )
    .map_err(|e| format!("Asset Baker failed on {}: {e}", dest_glb.display()))?;

    println!("\n=== KAIROS Import Report ({fighter_id}) ===");
    println!("  GLB output : {}", dest_glb.display());
    println!("  Baked root : {}", dest_bin.display());
    println!(
        "  Geometry   : {} triangles | {} bones",
        budget_report.triangle_count, budget_report.bone_count
    );
    for w in &budget_report.warnings {
        match w {
            BudgetWarning::TriangleCountExceeded { actual, limit } => {
                println!(
                    "  [WARNING]  : Mesh exceeds triangle budget ({actual} > {limit}); consider decimating."
                );
            }
        }
    }
    println!(
        "  Animations : {} raw clips in GLB -> {}/{} expected KAIROS tracks resolved",
        inv.raw_track_count,
        inv.resolved_sources.len(),
        EXPECTED_KAIROS_ANIMS.len()
    );
    if !inv.direct_mapped.is_empty() {
        println!(
            "  Direct ({}) : {}",
            inv.direct_mapped.len(),
            inv.direct_mapped.join(", ")
        );
    }
    if !inv.alias_mapped.is_empty() {
        let pairs: Vec<String> = inv
            .alias_mapped
            .iter()
            .map(|(src, canon)| format!("{src} -> {canon}"))
            .collect();
        println!("  Aliases ({}): {}", inv.alias_mapped.len(), pairs.join(", "));
    }
    if !inv.fallback_mapped.is_empty() {
        let fbs: Vec<String> = inv
            .fallback_mapped
            .iter()
            .map(|(canon, fb)| format!("{canon} (fallback: {fb})"))
            .collect();
        println!(
            "  Fallback ({}): {}",
            inv.fallback_mapped.len(),
            fbs.join(", ")
        );
    }
    println!("=========================================\n");

    Ok(())
}

fn main() {
    if let Err(err) = run() {
        eprintln!("[import-fighter] ERROR: {err}");
        std::process::exit(1);
    }
}
