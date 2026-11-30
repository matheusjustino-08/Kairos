use std::env;
use std::fs;
use std::io::{self, BufRead, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use kairos_mod::anim_map::{AnimMapConfig, EXPECTED_KAIROS_ANIMS};
use kairos_mod::{BudgetConfig, BudgetWarning, bake_glb_to_file_with_anim_map};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum CliLocale {
    En,
    PtBr,
    Es,
}

impl CliLocale {
    fn detect(args: &[String]) -> Self {
        for i in 0..args.len() {
            if args[i] == "--lang"
                && let Some(tag) = args.get(i + 1)
            {
                return Self::from_tag(tag);
            }
            if let Some(tag) = args[i].strip_prefix("--lang=") {
                return Self::from_tag(tag);
            }
        }
        for key in ["KAIROS_LANG", "LC_ALL", "LANG"] {
            if let Ok(val) = env::var(key)
                && !val.trim().is_empty()
            {
                return Self::from_tag(&val);
            }
        }
        Self::En
    }

    fn from_tag(tag: &str) -> Self {
        let lower = tag.trim().to_ascii_lowercase();
        if lower.starts_with("pt") {
            Self::PtBr
        } else if lower.starts_with("es") {
            Self::Es
        } else {
            Self::En
        }
    }
}

struct CliStrings {
    usage: &'static str,
    banner: &'static str,
    prompt_fighter_id: &'static str,
    invalid_fighter_id: &'static str,
    prompt_input_path: &'static str,
    prompt_anims_dir: &'static str,
    prompt_blender_path: &'static str,
    blender_auto_found: &'static str,
    blender_required_notice: &'static str,
    scaffold_created: &'static str,
    input_missing: &'static str,
    anims_missing: &'static str,
    press_enter: &'static str,
    done_ok: &'static str,
}

fn strings_for(locale: CliLocale) -> CliStrings {
    match locale {
        CliLocale::PtBr => CliStrings {
            usage: "Uso:\n  cargo run -p kairos-mod --bin import-fighter -- [--fighter <id> --input <arquivo.fbx|.glb>] [--anims <pasta_fbx>] [--mods-dir <caminho>] [--blender-path <exe>] [--lang <en|pt-BR|es>]",
            banner: "============================================================\n  KAIROS // ASSISTENTE DE IMPORTAÇÃO DE LUTADOR (MODDING)\n  Arraste e solte arquivos aqui ou digite os caminhos.\n============================================================",
            prompt_fighter_id: "1) ID do lutador (ex: ronin, kuro, kaze): ",
            invalid_fighter_id: "ID inválido. Use apenas letras, números, '-' ou '_'.",
            prompt_input_path: "2) Caminho do modelo 3D (.glb, .gltf ou .fbx): ",
            prompt_anims_dir: "3) Pasta com animações .fbx extras (Enter para pular): ",
            prompt_blender_path: "4) Blender não encontrado no sistema. Informe o caminho do blender.exe: ",
            blender_auto_found: "Blender detectado automaticamente:",
            blender_required_notice: "Arquivos .fbx/.gltf ou --anims usam o Blender headless.",
            scaffold_created: "Arquivos base do mod criados a partir de mods/template em:",
            input_missing: "Arquivo de entrada não encontrado:",
            anims_missing: "Pasta de animações não encontrada:",
            press_enter: "\nPressione ENTER para fechar esta janela...",
            done_ok: "[OK] Importação e bake 60Hz concluídos com sucesso!",
        },
        CliLocale::Es => CliStrings {
            usage: "Uso:\n  cargo run -p kairos-mod --bin import-fighter -- [--fighter <id> --input <archivo.fbx|.glb>] [--anims <carpeta_fbx>] [--mods-dir <ruta>] [--blender-path <exe>] [--lang <en|pt-BR|es>]",
            banner: "============================================================\n  KAIROS // ASISTENTE DE IMPORTACIÓN DE LUCHADOR\n  Arrastra archivos aquí o escribe las rutas.\n============================================================",
            prompt_fighter_id: "1) ID del luchador (ej: ronin, kuro, kaze): ",
            invalid_fighter_id: "ID inválido. Usa solo letras, números, '-' o '_'.",
            prompt_input_path: "2) Ruta del modelo 3D (.glb, .gltf o .fbx): ",
            prompt_anims_dir: "3) Carpeta con animaciones .fbx extra (Enter para omitir): ",
            prompt_blender_path: "4) Blender no encontrado. Indica la ruta de blender.exe: ",
            blender_auto_found: "Blender detectado automáticamente:",
            blender_required_notice: "Los archivos .fbx/.gltf o --anims requieren Blender headless.",
            scaffold_created: "Archivos base del mod creados desde mods/template en:",
            input_missing: "No existe el archivo de entrada:",
            anims_missing: "No existe la carpeta de animaciones:",
            press_enter: "\nPulsa ENTER para cerrar esta ventana...",
            done_ok: "[OK] ¡Importación y bake 60Hz completados con éxito!",
        },
        CliLocale::En => CliStrings {
            usage: "Usage:\n  cargo run -p kairos-mod --bin import-fighter -- [--fighter <id> --input <file.fbx|.glb>] [--anims <fbx_dir>] [--mods-dir <path>] [--blender-path <exe>] [--lang <en|pt-BR|es>]",
            banner: "============================================================\n  KAIROS // INTERACTIVE FIGHTER IMPORT WIZARD\n  Drag & drop files into this terminal or type paths.\n============================================================",
            prompt_fighter_id: "1) Fighter ID (e.g. ronin, kuro, kaze): ",
            invalid_fighter_id: "Invalid ID. Use only ASCII letters, digits, '-' or '_'.",
            prompt_input_path: "2) Path to 3D model (.glb, .gltf, or .fbx): ",
            prompt_anims_dir: "3) Folder with extra .fbx animations (Enter to skip): ",
            prompt_blender_path: "4) Blender executable not found. Enter path to blender.exe: ",
            blender_auto_found: "Auto-detected Blender:",
            blender_required_notice: ".fbx/.gltf files or --anims use headless Blender conversion.",
            scaffold_created: "Scaffolded new fighter config from mods/template at:",
            input_missing: "Input file does not exist:",
            anims_missing: "Animations directory does not exist:",
            press_enter: "\nPress ENTER to exit...",
            done_ok: "[OK] Fighter import and 60Hz bake complete!",
        },
    }
}

/// Cleans drag-and-drop terminal input: trims whitespace, strips PowerShell `& `,
/// and unwraps matching single or double quotes.
pub fn sanitize_cli_path_input(raw: &str) -> PathBuf {
    let mut s = raw.trim();
    loop {
        if let Some(rest) = s.strip_prefix("& ") {
            s = rest.trim();
            continue;
        }
        if (s.starts_with('"') && s.ends_with('"') && s.len() >= 2)
            || (s.starts_with('\'') && s.ends_with('\'') && s.len() >= 2)
        {
            s = s[1..s.len() - 1].trim();
            continue;
        }
        break;
    }
    PathBuf::from(s)
}

fn is_valid_fighter_id(raw: &str) -> bool {
    !raw.is_empty()
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn find_workspace_subdir(mods_dir: &Path, sub: &str) -> Option<PathBuf> {
    if let Some(parent) = mods_dir.parent() {
        let cand = parent.join(sub);
        if cand.is_dir() {
            return Some(cand);
        }
    }
    let direct = PathBuf::from("mods").join(sub);
    if direct.is_dir() {
        return Some(direct);
    }
    if let Ok(cwd) = env::current_dir() {
        for anc in cwd.ancestors() {
            let cand = anc.join("mods").join(sub);
            if cand.is_dir() {
                return Some(cand);
            }
        }
    }
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for anc in manifest_dir.ancestors() {
        let cand = anc.join("mods").join(sub);
        if cand.is_dir() {
            return Some(cand);
        }
    }
    None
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

fn blender_works(exe: &str) -> bool {
    Command::new(exe)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Probes `BLENDER_BIN`, `blender` on PATH, and standard Windows install locations (`Blender 4.x`).
pub fn auto_detect_blender_exe() -> Option<String> {
    if let Ok(env_bin) = env::var("BLENDER_BIN") {
        let cleaned = sanitize_cli_path_input(&env_bin);
        if let Some(s) = cleaned.to_str()
            && !s.is_empty()
            && (Path::new(s).is_file() || blender_works(s))
        {
            return Some(s.to_owned());
        }
    }
    if blender_works("blender") {
        return Some("blender".to_owned());
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    for base in [
        PathBuf::from(r"C:\Program Files\Blender Foundation"),
        PathBuf::from(r"C:\Program Files (x86)\Blender Foundation"),
    ] {
        if let Ok(entries) = fs::read_dir(&base) {
            for entry in entries.flatten() {
                let exe = entry.path().join("blender.exe");
                if exe.is_file() {
                    candidates.push(exe);
                }
            }
        }
    }
    candidates.sort();
    candidates
        .pop()
        .and_then(|p| p.to_str().map(str::to_owned))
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

fn copy_dir_recursive_missing_only(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive_missing_only(&entry.path(), &target)?;
        } else if !target.exists() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Ensures brand-new imported fighters have playable `stats.toml`, `triggers.toml`, `moves/`,
/// `profile.toml`, and `locales/` scaffolded from `mods/template/` without overwriting existing files.
fn scaffold_missing_fighter_configs(
    mods_dir: &Path,
    target_dir: &Path,
    fighter_id: &str,
) -> Option<PathBuf> {
    if target_dir.join("stats.toml").is_file() {
        return None;
    }
    let template_dir = find_workspace_subdir(mods_dir, "template")?;
    for file in ["stats.toml", "triggers.toml", "profile.toml"] {
        let src = template_dir.join(file);
        let dst = target_dir.join(file);
        if src.is_file() && !dst.is_file() {
            let Ok(content) = fs::read_to_string(&src) else {
                continue;
            };
            let patched = if file == "stats.toml" {
                content
                    .replace("\"template_fighter\"", &format!("\"{fighter_id}\""))
                    .replace("template_fighter", fighter_id)
            } else {
                content
            };
            let _ = fs::write(&dst, patched);
        }
    }
    for dir_name in ["moves", "locales"] {
        let src_sub = template_dir.join(dir_name);
        let dst_sub = target_dir.join(dir_name);
        if src_sub.is_dir() {
            let _ = copy_dir_recursive_missing_only(&src_sub, &dst_sub);
        }
    }
    if target_dir.join("locales").is_dir() {
        let title_id = fighter_id.to_ascii_uppercase();
        for loc in ["en.toml", "pt-BR.toml", "es.toml"] {
            let loc_path = target_dir.join("locales").join(loc);
            if let Ok(txt) = fs::read_to_string(&loc_path) {
                let updated = txt
                    .replace("RONIN TEMPLATE", &title_id)
                    .replace("MODELO RONIN", &title_id)
                    .replace("PLANTILLA RONIN", &title_id);
                let _ = fs::write(&loc_path, updated);
            }
        }
    }
    Some(target_dir.to_path_buf())
}

struct ImportParams {
    fighter_id: String,
    input_path: PathBuf,
    anims: Option<PathBuf>,
    mods_dir: PathBuf,
    blender_exe: String,
}

fn execute_import<W: Write>(
    params: &ImportParams,
    out: &mut W,
    strings: &CliStrings,
) -> Result<(), String> {
    if !params.input_path.is_file() {
        return Err(format!(
            "{} {}",
            strings.input_missing,
            params.input_path.display()
        ));
    }
    if let Some(ref anim_dir) = params.anims
        && !anim_dir.is_dir()
    {
        return Err(format!("{} {}", strings.anims_missing, anim_dir.display()));
    }

    let target_dir = resolve_target_fighter_dir(&params.mods_dir, &params.fighter_id);
    fs::create_dir_all(&target_dir).map_err(|e| {
        format!(
            "Failed to create destination directory {}: {e}",
            target_dir.display()
        )
    })?;

    if let Some(scaffolded) =
        scaffold_missing_fighter_configs(&params.mods_dir, &target_dir, &params.fighter_id)
    {
        let _ = writeln!(
            out,
            "[import-fighter] {} {}",
            strings.scaffold_created,
            scaffolded.display()
        );
    }

    let dest_glb = target_dir.join("model.glb");
    let dest_bin = target_dir.join("baked_motion.bin");

    let ext = params
        .input_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let needs_blender = ext == "fbx" || ext == "gltf" || params.anims.is_some();

    if needs_blender {
        let script_path = find_blender_script()?;
        let _ = writeln!(
            out,
            "[import-fighter] Running headless Blender ({}) via {}...",
            params.blender_exe,
            script_path.display()
        );
        let mut cmd = Command::new(&params.blender_exe);
        cmd.arg("--background")
            .arg("--python")
            .arg(&script_path)
            .arg("--")
            .arg("--base")
            .arg(&params.input_path)
            .arg("--out")
            .arg(&dest_glb);
        if let Some(ref anim_dir) = params.anims {
            cmd.arg("--anims").arg(anim_dir);
        }

        let output = cmd.output().map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                format!(
                    "Blender executable ('{}') was not found on PATH.\n\
                     Install Blender 4.0+ from https://www.blender.org/download/ and add it to PATH,\n\
                     or pass `--blender-path \"C:\\Program Files\\Blender Foundation\\Blender 4.2\\blender.exe\"`.\n\
                     (For pre-exported `.glb` files without `--anims`, no Blender installation is required.)",
                    params.blender_exe
                )
            } else {
                format!("Failed to launch Blender ('{}'): {e}", params.blender_exe)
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
            let _ = writeln!(out, "{line}");
        }
    } else if ext == "glb" {
        let same_file =
            fs::canonicalize(&params.input_path).ok() == fs::canonicalize(&dest_glb).ok();
        if !same_file {
            fs::copy(&params.input_path, &dest_glb).map_err(|e| {
                format!(
                    "Failed to copy {} -> {}: {e}",
                    params.input_path.display(),
                    dest_glb.display()
                )
            })?;
            let _ = writeln!(
                out,
                "[import-fighter] Copied {} -> {}",
                params.input_path.display(),
                dest_glb.display()
            );
        } else {
            let _ = writeln!(
                out,
                "[import-fighter] Validating in-place {}",
                dest_glb.display()
            );
        }
    } else {
        return Err(format!(
            "Unsupported --input format '.{ext}'. Expected .glb, .gltf, or .fbx."
        ));
    }

    let anim_map_path = target_dir.join("anim_map.toml");
    let anim_map = AnimMapConfig::load_optional(&anim_map_path).map_err(|e| e.to_string())?;
    if anim_map.is_some() {
        let _ = writeln!(
            out,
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

    let _ = writeln!(
        out,
        "\n=== KAIROS Import Report ({}) ===",
        params.fighter_id
    );
    let _ = writeln!(out, "  GLB output : {}", dest_glb.display());
    let _ = writeln!(out, "  Baked root : {}", dest_bin.display());
    let _ = writeln!(
        out,
        "  Geometry   : {} triangles | {} bones",
        budget_report.triangle_count, budget_report.bone_count
    );
    for w in &budget_report.warnings {
        match w {
            BudgetWarning::TriangleCountExceeded { actual, limit } => {
                let _ = writeln!(
                    out,
                    "  [WARNING]  : Mesh exceeds triangle budget ({actual} > {limit}); consider decimating."
                );
            }
        }
    }
    let _ = writeln!(
        out,
        "  Animations : {} raw clips in GLB -> {}/{} expected KAIROS tracks resolved",
        inv.raw_track_count,
        inv.resolved_sources.len(),
        EXPECTED_KAIROS_ANIMS.len()
    );
    if !inv.direct_mapped.is_empty() {
        let _ = writeln!(
            out,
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
        let _ = writeln!(out, "  Aliases ({}): {}", inv.alias_mapped.len(), pairs.join(", "));
    }
    if !inv.fallback_mapped.is_empty() {
        let fbs: Vec<String> = inv
            .fallback_mapped
            .iter()
            .map(|(canon, fb)| format!("{canon} (fallback: {fb})"))
            .collect();
        let _ = writeln!(
            out,
            "  Fallback ({}): {}",
            inv.fallback_mapped.len(),
            fbs.join(", ")
        );
    }
    let _ = writeln!(out, "=========================================\n");
    let _ = writeln!(out, "{}", strings.done_ok);

    Ok(())
}

fn prompt_line<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    prompt: &str,
) -> Result<String, String> {
    write!(writer, "{prompt}").map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    let read = reader.read_line(&mut line).map_err(|e| e.to_string())?;
    if read == 0 && line.is_empty() {
        return Err("Unexpected EOF while reading interactive input.".to_owned());
    }
    Ok(line.trim().to_owned())
}

pub fn run_interactive_wizard<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    mods_dir: PathBuf,
    blender_override: Option<String>,
    locale_tag: &str,
    pause_on_exit: bool,
) -> Result<(), String> {
    let locale = CliLocale::from_tag(locale_tag);
    let strings = strings_for(locale);

    let _ = writeln!(writer, "{}\n", strings.banner);

    let fighter_id = loop {
        let candidate = prompt_line(reader, writer, strings.prompt_fighter_id)?;
        let normalized = candidate.trim().to_ascii_lowercase();
        if is_valid_fighter_id(&normalized) {
            break normalized;
        }
        let _ = writeln!(writer, "{}", strings.invalid_fighter_id);
    };

    let input_path = loop {
        let raw = prompt_line(reader, writer, strings.prompt_input_path)?;
        let path = sanitize_cli_path_input(&raw);
        if path.is_file() {
            break path;
        }
        let _ = writeln!(writer, "{} {}", strings.input_missing, path.display());
    };

    let anims = {
        let raw = prompt_line(reader, writer, strings.prompt_anims_dir)?;
        if raw.trim().is_empty() {
            None
        } else {
            let path = sanitize_cli_path_input(&raw);
            if !path.is_dir() {
                return Err(format!("{} {}", strings.anims_missing, path.display()));
            }
            Some(path)
        }
    };

    let ext = input_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let needs_blender = ext == "fbx" || ext == "gltf" || anims.is_some();

    let blender_exe = if let Some(b) = blender_override {
        b
    } else if needs_blender {
        let _ = writeln!(writer, "[import-fighter] {}", strings.blender_required_notice);
        if let Some(found) = auto_detect_blender_exe() {
            let _ = writeln!(
                writer,
                "[import-fighter] {} {found}",
                strings.blender_auto_found
            );
            found
        } else {
            let raw_b = prompt_line(reader, writer, strings.prompt_blender_path)?;
            sanitize_cli_path_input(&raw_b).to_string_lossy().into_owned()
        }
    } else {
        "blender".to_owned()
    };

    let params = ImportParams {
        fighter_id,
        input_path,
        anims,
        mods_dir,
        blender_exe,
    };
    let result = execute_import(&params, writer, &strings);

    if pause_on_exit {
        if let Err(ref err) = result {
            let _ = writeln!(writer, "\n[import-fighter] ERROR: {err}");
        }
        let _ = write!(writer, "{}", strings.press_enter);
        let _ = writer.flush();
        let mut _dummy = String::new();
        let _ = reader.read_line(&mut _dummy);
    }

    result
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let locale = CliLocale::detect(&args);
    let strings = strings_for(locale);
    if args.iter().any(|a| a == "-h" || a == "--help") {
        eprintln!("{}", strings.usage);
        return Ok(());
    }

    let mut fighter: Option<String> = None;
    let mut input: Option<PathBuf> = None;
    let mut anims: Option<PathBuf> = None;
    let mut mods_dir = PathBuf::from("mods").join("base");
    let mut blender_override: Option<String> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--fighter" => {
                fighter = args.get(i + 1).cloned();
                i += 2;
            }
            "--input" => {
                input = args.get(i + 1).map(|s| sanitize_cli_path_input(s));
                i += 2;
            }
            "--anims" => {
                anims = args.get(i + 1).map(|s| sanitize_cli_path_input(s));
                i += 2;
            }
            "--mods-dir" => {
                if let Some(v) = args.get(i + 1) {
                    mods_dir = sanitize_cli_path_input(v);
                }
                i += 2;
            }
            "--blender-path" => {
                if let Some(v) = args.get(i + 1) {
                    blender_override = Some(sanitize_cli_path_input(v).to_string_lossy().into_owned());
                }
                i += 2;
            }
            "--lang" => {
                i += 2;
            }
            a if a.starts_with("--lang=") => {
                i += 1;
            }
            other => {
                return Err(format!(
                    "Unknown argument '{other}'. Run with --help for usage."
                ));
            }
        }
    }

    if fighter.is_none() && input.is_none() {
        let stdin = io::stdin();
        let stdout = io::stdout();
        let mut reader = io::BufReader::new(stdin.lock());
        let mut writer = stdout.lock();
        let lang_code = match locale {
            CliLocale::PtBr => "pt-BR",
            CliLocale::Es => "es",
            CliLocale::En => "en",
        };
        return run_interactive_wizard(
            &mut reader,
            &mut writer,
            mods_dir,
            blender_override,
            lang_code,
            true,
        );
    }

    let fighter_id = fighter.ok_or_else(|| {
        eprintln!("{}", strings.usage);
        "Missing required argument --fighter <id>".to_owned()
    })?;
    let input_path = input.ok_or_else(|| {
        eprintln!("{}", strings.usage);
        "Missing required argument --input <path>".to_owned()
    })?;

    let blender_exe = blender_override
        .or_else(auto_detect_blender_exe)
        .unwrap_or_else(|| "blender".to_owned());

    let mut stdout = io::stdout().lock();
    execute_import(
        &ImportParams {
            fighter_id,
            input_path,
            anims,
            mods_dir,
            blender_exe,
        },
        &mut stdout,
        &strings,
    )
}

fn main() {
    if let Err(err) = run() {
        eprintln!("[import-fighter] ERROR: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn sanitize_cli_path_strips_quotes_and_powershell_ampersand() {
        assert_eq!(
            sanitize_cli_path_input(r#"  "C:\Models\Ninja.glb"  "#),
            PathBuf::from(r"C:\Models\Ninja.glb")
        );
        assert_eq!(
            sanitize_cli_path_input(r#"& 'E:\Kairos\mods\base\fighters\kuro\model.glb'"#),
            PathBuf::from(r"E:\Kairos\mods\base\fighters\kuro\model.glb")
        );
        assert_eq!(
            sanitize_cli_path_input("mods/base/fighters/kaze/model.glb"),
            PathBuf::from("mods/base/fighters/kaze/model.glb")
        );
    }

    #[test]
    fn interactive_wizard_imports_glb_scaffolds_new_fighter_and_waits_for_enter() {
        let workspace = std::env::temp_dir().join(format!(
            "kairos_import_wizard_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&workspace);
        let mods_dir = workspace.join("base");
        fs::create_dir_all(mods_dir.join("fighters")).expect("create fighters dir");

        let source_glb = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../mods/base/fighters/kuro/model.glb");
        assert!(source_glb.is_file(), "kuro model.glb must exist");

        let input_script = format!(
            "ronin\n& \"{}\"\n\n\n",
            source_glb.display()
        );
        let mut cursor = Cursor::new(input_script.into_bytes());
        let mut out_buf: Vec<u8> = Vec::new();

        run_interactive_wizard(
            &mut cursor,
            &mut out_buf,
            mods_dir.clone(),
            None,
            "pt-BR",
            true,
        )
        .expect("interactive GLB wizard succeeds");

        let log = String::from_utf8_lossy(&out_buf);
        assert!(log.contains("24/24") || log.contains("resolved"));
        assert!(log.contains("Pressione ENTER"));
        assert!(mods_dir.join("fighters/ronin/model.glb").is_file());
        assert!(mods_dir.join("fighters/ronin/baked_motion.bin").is_file());
        assert!(mods_dir.join("fighters/ronin/stats.toml").is_file());
        assert!(mods_dir.join("fighters/ronin/locales/pt-BR.toml").is_file());

        let _ = fs::remove_dir_all(&workspace);
    }
}
