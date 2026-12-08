use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use kairos_mod::package::pack_dir_to_kpack_bytes;
use kairos_mod::{
    KairosUri, ModProfile, ModType, compute_profile_logic_blake3, default_profiles_dir,
    download_and_install_mod, list_profiles as load_profiles_in_dir, sanitize_profile_name,
    validate_mod_dir,
};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static GAME_RUNNING: AtomicBool = AtomicBool::new(false);

fn configure_no_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn spawn_game_and_track(
    app: tauri::AppHandle,
    mut cmd: Command,
    exe: &Path,
) -> Result<(), String> {
    if GAME_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("GAME_ALREADY_RUNNING".to_owned());
    }

    configure_no_window(&mut cmd);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            GAME_RUNNING.store(false, Ordering::SeqCst);
            return Err(format!("failed launching {}: {e}", exe.display()));
        }
    };

    let _ = app.emit("kairos://game-state", "running");
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.minimize();
    }

    std::thread::spawn(move || {
        let _ = child.wait();
        GAME_RUNNING.store(false, Ordering::SeqCst);
        let _ = app.emit("kairos://game-state", "exited");
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
    });

    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModInfo {
    pub mod_id: String,
    pub name: String,
    pub version: String,
    pub mod_type: String,
    pub path: String,
    pub logic_blake3: String,
    pub valid: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateStatus {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub notes: String,
    pub download_url: Option<String>,
    pub offline: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudioMoveSpec {
    pub id: String,
    pub label: String,
    pub button: String,
    pub kind: String,
    pub startup: u16,
    pub active: u16,
    pub recovery: u16,
    pub damage: i32,
    pub reach: String,
    pub radius: String,
    #[serde(default)]
    pub launcher: bool,
    #[serde(default)]
    pub ground_bounce: bool,
    #[serde(default)]
    pub anti_air: bool,
    #[serde(default)]
    pub guard_break: bool,
    #[serde(default)]
    pub meter_cost: i32,
    #[serde(default)]
    pub cancel_into: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct StudioExportRequest {
    pub mode: String,
    pub mod_id: String,
    pub mod_name: String,
    pub author: String,
    pub glb_path: String,
    pub archetype: String,
    pub max_hp: i32,
    pub run_speed: String,
    pub jump_velocity: String,
    pub gravity: String,
    pub move_name: String,
    pub startup: u16,
    pub active: u16,
    pub recovery: u16,
    pub damage: i32,
    pub reach: String,
    pub radius: String,
    #[serde(default)]
    pub moves: Vec<StudioMoveSpec>,
    pub sfx_path: String,
    pub bgm_path: String,
    pub vfx_primary: String,
    pub vfx_secondary: String,
    pub arena_radius: String,
    pub arena_shape: String,
    pub rules_preset: String,
    pub one_hit_ko: bool,
    pub infinite_kairos: bool,
    pub hp_scale: String,
    pub damage_scale: String,
    pub gravity_scale: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioExportResult {
    pub mod_dir: String,
    pub kpack_path: String,
    pub logic_blake3: String,
    pub package_blake3: String,
    pub max_glb_triangles: usize,
}

fn workspace_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        if dir.join("mods").is_dir() {
            return dir.to_path_buf();
        }
        if let Some(p) = dir.parent().and_then(|d| d.parent())
            && p.join("mods").is_dir()
        {
            return p.to_path_buf();
        }
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cwd.join("mods").is_dir() {
        return cwd;
    }
    if let Some(parent) = cwd.parent()
        && parent.join("mods").is_dir()
    {
        return parent.to_path_buf();
    }
    cwd
}

fn find_companion_binary(name: &str) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.join(&exe_name));
    }
    let root = workspace_root();
    candidates.push(root.join(&exe_name));
    candidates.push(root.join("target").join("release").join(&exe_name));
    candidates.push(root.join("target").join("debug").join(&exe_name));
    candidates.into_iter().find(|p| p.is_file())
}

fn scan_mods_in_root(root: &Path) -> Vec<LocalModInfo> {
    let mut out = Vec::new();
    for parent in [root.join("mods"), root.join("mods").join("downloaded")] {
        let Ok(entries) = fs::read_dir(&parent) else {
            continue;
        };
        for ent in entries.flatten() {
            let dir = ent.path();
            if !dir.is_dir() {
                continue;
            }
            if !(dir.join("manifest.toml").is_file() || dir.join("mod.toml").is_file()) {
                continue;
            }
            if let Ok(rep) = validate_mod_dir(&dir) {
                let rel = dir
                    .strip_prefix(root)
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| dir.to_string_lossy().replace('\\', "/"));
                let mod_type = match rep.mod_type {
                    ModType::Logic => "logic".to_owned(),
                    ModType::Cosmetic => "cosmetic".to_owned(),
                };
                out.push(LocalModInfo {
                    mod_id: rep.mod_id,
                    name: rep.name,
                    version: rep.version,
                    mod_type,
                    path: rel,
                    logic_blake3: rep.logic_blake3,
                    valid: rep.valid,
                });
            }
        }
    }
    out.sort_by(|a, b| a.mod_id.cmp(&b.mod_id));
    out.dedup_by(|a, b| a.mod_id == b.mod_id);
    out
}

pub fn delete_profile_in_dir(profiles_dir: &Path, name: &str) -> Result<(), String> {
    let slug = sanitize_profile_name(name).map_err(|e| e.to_string())?;
    if slug == "default" {
        return Err("cannot delete default profile".to_owned());
    }
    let path = profiles_dir.join(format!("{slug}.toml"));
    if path.is_file() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn duplicate_profile_in_dir(
    profiles_dir: &Path,
    source_name: &str,
    new_name: &str,
) -> Result<ModProfile, String> {
    let all = load_profiles_in_dir(profiles_dir);
    let source = all
        .into_iter()
        .find(|p| p.name == source_name)
        .unwrap_or_else(ModProfile::default_base);
    let _ = sanitize_profile_name(new_name).map_err(|e| e.to_string())?;
    let copy = ModProfile {
        name: new_name.trim().to_owned(),
        mods: source.mods,
    };
    copy.save_in_dir(profiles_dir).map_err(|e| e.to_string())?;
    Ok(copy)
}

pub fn is_newer_semver(current: &str, candidate: &str) -> bool {
    let parse = |s: &str| -> (u64, u64, u64) {
        let clean = s.trim().trim_start_matches('v');
        let mut parts = clean.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse(candidate) > parse(current)
}

pub fn parse_update_manifest_json(raw: &str, current_version: &str) -> Result<UpdateStatus, String> {
    let v: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("invalid latest.json: {e}"))?;
    let latest = v
        .get("version")
        .and_then(|x| x.as_str())
        .map(str::to_owned)
        .ok_or_else(|| "missing version in latest.json".to_owned())?;
    let notes = v
        .get("notes")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_owned();
    let platform_key = if cfg!(windows) {
        "windows-x86_64"
    } else {
        "linux-x86_64"
    };
    let download_url = v
        .get("platforms")
        .and_then(|p| p.get(platform_key))
        .and_then(|e| e.get("url"))
        .and_then(|u| u.as_str())
        .map(str::to_owned);
    Ok(UpdateStatus {
        current_version: current_version.to_owned(),
        update_available: is_newer_semver(current_version, &latest),
        latest_version: Some(latest),
        notes,
        download_url,
        offline: false,
    })
}

#[tauri::command]
fn list_profiles() -> Vec<ModProfile> {
    let root = workspace_root();
    load_profiles_in_dir(&default_profiles_dir(&root))
}

#[tauri::command]
fn save_profile(profile: ModProfile) -> Result<(), String> {
    let root = workspace_root();
    profile
        .save_in_dir(&default_profiles_dir(&root))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_profile(name: String) -> Result<(), String> {
    let root = workspace_root();
    delete_profile_in_dir(&default_profiles_dir(&root), &name)
}

#[tauri::command]
fn duplicate_profile(source_name: String, new_name: String) -> Result<ModProfile, String> {
    let root = workspace_root();
    duplicate_profile_in_dir(&default_profiles_dir(&root), &source_name, &new_name)
}

#[tauri::command]
fn compute_profile_hash(profile: ModProfile) -> Result<String, String> {
    let root = workspace_root();
    compute_profile_logic_blake3(&profile, &root).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_installed_mods() -> Vec<LocalModInfo> {
    let root = workspace_root();
    scan_mods_in_root(&root)
}

#[tauri::command]
fn is_game_running() -> bool {
    GAME_RUNNING.load(Ordering::SeqCst)
}

#[tauri::command]
fn launch_game(
    app: tauri::AppHandle,
    profile: String,
    lang: String,
    uri: Option<String>,
    user: Option<String>,
) -> Result<String, String> {
    let exe = find_companion_binary("kairos-app")
        .ok_or_else(|| "kairos-app binary not found beside launcher or in target/".to_owned())?;
    let mut cmd = Command::new(&exe);
    cmd.current_dir(workspace_root());
    cmd.arg("--profile").arg(&profile);
    cmd.arg("--lang").arg(&lang);
    if let Some(ref raw_user) = user {
        let trimmed = raw_user.trim();
        if !trimmed.is_empty() {
            cmd.arg("--user").arg(trimmed);
        }
    }
    if let Some(ref raw_uri) = uri {
        let trimmed = raw_uri.trim();
        if !trimmed.is_empty() {
            cmd.arg("--uri").arg(trimmed);
        }
    }
    spawn_game_and_track(app, cmd, &exe)?;
    Ok("LAUNCHED".to_owned())
}

#[tauri::command]
fn launch_training_test(
    app: tauri::AppHandle,
    mod_dir: String,
    fighter_id: String,
    lang: String,
    user: Option<String>,
) -> Result<String, String> {
    let exe = find_companion_binary("kairos-app")
        .ok_or_else(|| "kairos-app binary not found beside launcher or in target/".to_owned())?;
    let mut cmd = Command::new(&exe);
    cmd.current_dir(workspace_root());
    cmd.arg("--mod").arg(mod_dir.trim());
    cmd.arg("--mode").arg("training");
    cmd.arg("--fighter").arg(fighter_id.trim());
    cmd.arg("--lang").arg(lang.trim());
    if let Some(ref raw_user) = user {
        let trimmed = raw_user.trim();
        if !trimmed.is_empty() {
            cmd.arg("--user").arg(trimmed);
        }
    }
    spawn_game_and_track(app, cmd, &exe)?;
    Ok("TRAINING_LAUNCHED".to_owned())
}

fn sanitize_studio_mod_id(raw: &str) -> Result<String, String> {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    if cleaned.is_empty()
        || cleaned == "base"
        || cleaned.starts_with('.')
        || cleaned.contains("..")
    {
        return Err(format!("invalid mod_id '{raw}'"));
    }
    Ok(cleaned)
}

fn toml_escape(raw: &str) -> String {
    raw.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Creates a validated mod directory and exports a `.kpack` package under `root`.
pub fn studio_create_and_export_in_root(
    root: &Path,
    req: &StudioExportRequest,
) -> Result<StudioExportResult, String> {
    let mod_id = sanitize_studio_mod_id(&req.mod_id)?;
    let mod_name = if req.mod_name.trim().is_empty() {
        mod_id.clone()
    } else {
        req.mod_name.trim().to_owned()
    };
    let author = if req.author.trim().is_empty() {
        "KAIROS Creator".to_owned()
    } else {
        req.author.trim().to_owned()
    };

    let mod_dir = root.join("mods").join(&mod_id);
    if mod_dir.exists() {
        fs::remove_dir_all(&mod_dir).map_err(|e| format!("reset mod dir failed: {e}"))?;
    }
    fs::create_dir_all(&mod_dir).map_err(|e| format!("create mod dir failed: {e}"))?;

    let manifest_toml = format!(
        "# author = \"{}\"\nid = \"{}\"\nname = \"{}\"\nversion = \"1.0.0\"\nmod_api = 1\npriority = 10\ntype = \"logic\"\ndependencies = []\n",
        toml_escape(&author),
        toml_escape(&mod_id),
        toml_escape(&mod_name),
    );
    fs::write(mod_dir.join("manifest.toml"), manifest_toml)
        .map_err(|e| format!("write manifest.toml failed: {e}"))?;

    match req.mode.as_str() {
        "arena" => {
            let arenas_dir = mod_dir.join("arenas");
            fs::create_dir_all(&arenas_dir).map_err(|e| format!("create arenas dir: {e}"))?;
            let r: f64 = req
                .arena_radius
                .trim()
                .parse::<f64>()
                .unwrap_or(6.5)
                .clamp(3.0, 20.0);
            let vertices = if req.arena_shape.eq_ignore_ascii_case("square") {
                format!(
                    "[[vertices]]\nx = \"{r:.2}\"\nz = \"{r:.2}\"\nedge_prop = \"wall_splat\"\n\n\
                     [[vertices]]\nx = \"-{r:.2}\"\nz = \"{r:.2}\"\nedge_prop = \"wall_splat\"\n\n\
                     [[vertices]]\nx = \"-{r:.2}\"\nz = \"-{r:.2}\"\nedge_prop = \"wall_splat\"\n\n\
                     [[vertices]]\nx = \"{r:.2}\"\nz = \"-{r:.2}\"\nedge_prop = \"wall_splat\"\n"
                )
            } else {
                let d = r * 0.42;
                format!(
                    "[[vertices]]\nx = \"{r:.2}\"\nz = \"{d:.2}\"\nedge_prop = \"wall_splat\"\n\n\
                     [[vertices]]\nx = \"{d:.2}\"\nz = \"{r:.2}\"\nedge_prop = \"wall_splat\"\n\n\
                     [[vertices]]\nx = \"-{d:.2}\"\nz = \"{r:.2}\"\nedge_prop = \"wall_splat\"\n\n\
                     [[vertices]]\nx = \"-{r:.2}\"\nz = \"{d:.2}\"\nedge_prop = \"wall_splat\"\n\n\
                     [[vertices]]\nx = \"-{r:.2}\"\nz = \"-{d:.2}\"\nedge_prop = \"wall_splat\"\n\n\
                     [[vertices]]\nx = \"-{d:.2}\"\nz = \"-{r:.2}\"\nedge_prop = \"wall_splat\"\n\n\
                     [[vertices]]\nx = \"{d:.2}\"\nz = \"-{r:.2}\"\nedge_prop = \"wall_splat\"\n\n\
                     [[vertices]]\nx = \"{r:.2}\"\nz = \"-{d:.2}\"\nedge_prop = \"wall_splat\"\n"
                )
            };
            let arena_toml = format!(
                "id = \"{}\"\nname = \"{}\"\np1_spawn_x = \"-1.50\"\np1_spawn_z = \"0.0\"\np2_spawn_x = \"1.50\"\np2_spawn_z = \"0.0\"\n\n{}",
                toml_escape(&mod_id),
                toml_escape(&mod_name),
                vertices
            );
            fs::write(arenas_dir.join(format!("{mod_id}.toml")), arena_toml)
                .map_err(|e| format!("write arena.toml failed: {e}"))?;
        }
        "rules" => {
            let (one_hit_ko, infinite_kairos, hp_scale, dmg_scale, grav_scale) =
                match req.rules_preset.as_str() {
                    "one_hit_ko" => (true, req.infinite_kairos, "1.0", "1.0", "1.0"),
                    "low_gravity" => (req.one_hit_ko, req.infinite_kairos, "1.0", "1.0", "0.55"),
                    "infinite_kairos" => (req.one_hit_ko, true, "1.0", "1.0", "1.0"),
                    _ => (
                        req.one_hit_ko,
                        req.infinite_kairos,
                        req.hp_scale.trim(),
                        req.damage_scale.trim(),
                        req.gravity_scale.trim(),
                    ),
                };
            let rules_toml = format!(
                "one_hit_ko = {one_hit_ko}\nhp_scale = \"{}\"\ndamage_scale = \"{}\"\ngravity_scale = \"{}\"\ninfinite_kairos = {infinite_kairos}\n",
                if hp_scale.is_empty() { "1.0" } else { hp_scale },
                if dmg_scale.is_empty() { "1.0" } else { dmg_scale },
                if grav_scale.is_empty() { "1.0" } else { grav_scale },
            );
            fs::write(mod_dir.join("rules.toml"), rules_toml)
                .map_err(|e| format!("write rules.toml failed: {e}"))?;
        }
        _ => {
            let fighter_dir = mod_dir.join("fighters").join(&mod_id);
            let moves_dir = fighter_dir.join("moves");
            let locales_dir = fighter_dir.join("locales");
            fs::create_dir_all(&moves_dir).map_err(|e| format!("create moves dir: {e}"))?;
            fs::create_dir_all(&locales_dir).map_err(|e| format!("create locales dir: {e}"))?;

            let run_spd = if req.run_speed.trim().is_empty() { "0.10" } else { req.run_speed.trim() };
            let jump_vel = if req.jump_velocity.trim().is_empty() { "0.22" } else { req.jump_velocity.trim() };
            let grav = if req.gravity.trim().is_empty() { "0.016" } else { req.gravity.trim() };
            let stats_toml = format!(
                "fighter_id = \"{}\"\ndisplay_name = \"{}\"\nmax_hp = {}\nmax_stamina = 1000\nstamina_regen_per_frame = 4\nmax_guard_gauge = 600\nguard_regen_per_frame = 3\nguard_break_stun_frames = 38\nrun_speed = \"{}\"\njump_velocity = \"{}\"\ngravity = \"{}\"\nair_drift_accel = \"0.010\"\nmax_air_horizontal_speed = \"0.095\"\ndash_speed = \"0.24\"\ndash_duration_frames = 14\ndash_cancel_frame = 4\ndash_stamina_cost = 150\ndodge_duration_frames = 18\ndodge_invuln_frames = 8\ndodge_speed = \"0.14\"\ndodge_stamina_cost = 120\nsubstitution_stamina_cost = 450\npushbox_radius = \"0.36\"\npushbox_height = \"1.80\"\nhurtbox_radius = \"0.30\"\nhurtbox_bottom_y = \"0.10\"\nhurtbox_top_y = \"1.78\"\n",
                toml_escape(&mod_id),
                toml_escape(&mod_name),
                req.max_hp.clamp(200, 5000),
                toml_escape(run_spd),
                toml_escape(jump_vel),
                toml_escape(grav),
            );
            fs::write(fighter_dir.join("stats.toml"), stats_toml)
                .map_err(|e| format!("write stats.toml failed: {e}"))?;

            let effective_moves: Vec<StudioMoveSpec> = if req.moves.is_empty() {
                vec![StudioMoveSpec {
                    id: "jab".into(),
                    label: if req.move_name.trim().is_empty() {
                        "Signature Strike".into()
                    } else {
                        req.move_name.trim().to_owned()
                    },
                    button: "Light".into(),
                    kind: "Melee".into(),
                    startup: req.startup,
                    active: req.active,
                    recovery: req.recovery,
                    damage: req.damage,
                    reach: req.reach.clone(),
                    radius: req.radius.clone(),
                    launcher: false,
                    ground_bounce: false,
                    anti_air: false,
                    guard_break: false,
                    meter_cost: 0,
                    cancel_into: Vec::new(),
                }]
            } else {
                req.moves.clone()
            };

            let mut normalized_moves = Vec::with_capacity(effective_moves.len());
            for (idx, m) in effective_moves.iter().enumerate() {
                let raw_id = m.id.trim().to_ascii_lowercase();
                let mut clean_id: String = raw_id
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
                    .collect();
                if clean_id.is_empty() {
                    clean_id = format!("move_{}", idx + 1);
                }
                let reach = if m.reach.trim().is_empty() {
                    "1.15"
                } else {
                    m.reach.trim()
                };
                let radius = if m.radius.trim().is_empty() {
                    "0.24"
                } else {
                    m.radius.trim()
                };
                let kind_norm = match m.kind.trim().to_ascii_lowercase().as_str() {
                    "projectile" => "Projectile",
                    "throw" => "Throw",
                    "commandgrab" | "command_grab" => "CommandGrab",
                    _ => "Melee",
                };
                let btn_norm = match m.button.trim() {
                    "GuardBreak" | "Projectile" | "Throw" | "ExSpecial" | "Super" => m.button.trim(),
                    _ => "Light",
                };
                let is_super = m.kind.eq_ignore_ascii_case("super") || btn_norm == "Super";
                let is_proj = kind_norm == "Projectile";
                let kairos_cost = if is_super {
                    m.meter_cost.max(100)
                } else if btn_norm == "ExSpecial" {
                    m.meter_cost.max(25)
                } else {
                    m.meter_cost.max(0)
                };
                let super_flash = if is_super { 14 } else { 0 };
                let guard_damage = if m.guard_break { 380 } else { 140 };
                let launch_vel_y = if m.launcher { "0.22" } else { "0.00" };
                let hitstun = if m.launcher || m.ground_bounce { 26 } else { 16 };

                let move_toml = format!(
                    "id = \"{id}\"\nkind = \"{kind}\"\nair_ok = true\ntracking_frames = 5\ncancel_into_dash_on_hit = true\nlauncher = {launcher}\nanti_air = {anti_air}\nground_bounce = {ground_bounce}\nkairos_cost = {kairos_cost}\nsuper_flash_frames = {super_flash}\nstartup_frames = {startup}\nactive_frames = {active}\nrecovery_frames = {recovery}\ndamage = {damage}\nchip_damage = 10\nguard_damage = {guard_damage}\nstamina_cost = 0\nhitstop_frames = 5\nhitstun_frames = {hitstun}\nblockstun_frames = 10\npushback_on_hit = \"0.35\"\npushback_on_block = \"0.28\"\nlaunch_vel_y = \"{launch_vel_y}\"\nhitbox_radius = \"{radius}\"\nprojectile_speed = \"{proj_spd}\"\nprojectile_radius = \"{proj_rad}\"\nprojectile_lifetime_frames = {proj_life}\n\n[hitbox_a]\nx = \"0.20\"\ny = \"1.18\"\nz = \"0.05\"\n\n[hitbox_b]\nx = \"{reach}\"\ny = \"1.25\"\nz = \"0.00\"\n\n[projectile_spawn_offset]\nx = \"0.45\"\ny = \"1.25\"\nz = \"0.00\"\n",
                    id = toml_escape(&clean_id),
                    kind = kind_norm,
                    launcher = m.launcher,
                    anti_air = m.anti_air,
                    ground_bounce = m.ground_bounce,
                    kairos_cost = kairos_cost,
                    super_flash = super_flash,
                    startup = m.startup.clamp(1, 60),
                    active = m.active.clamp(1, 30),
                    recovery = m.recovery.clamp(1, 90),
                    damage = m.damage.clamp(1, 9999),
                    guard_damage = guard_damage,
                    hitstun = hitstun,
                    launch_vel_y = launch_vel_y,
                    radius = toml_escape(radius),
                    reach = toml_escape(reach),
                    proj_spd = if is_proj { "0.24" } else { "0.00" },
                    proj_rad = if is_proj { "0.28" } else { "0.00" },
                    proj_life = if is_proj { 48 } else { 0 },
                );
                fs::write(moves_dir.join(format!("{clean_id}.toml")), move_toml)
                    .map_err(|e| format!("write {clean_id}.toml failed: {e}"))?;

                let label = if m.label.trim().is_empty() {
                    clean_id.clone()
                } else {
                    m.label.trim().to_owned()
                };
                normalized_moves.push((clean_id, label, btn_norm.to_owned(), m.cancel_into.clone()));
            }

            let mut triggers_toml = String::new();
            for (src_id, _, _, targets) in &normalized_moves {
                for raw_target in targets {
                    let target_clean = raw_target.trim().to_ascii_lowercase();
                    if let Some((_, _, target_btn, _)) =
                        normalized_moves.iter().find(|(id, _, _, _)| id == &target_clean)
                    {
                        triggers_toml.push_str(&format!(
                            "[[triggers]]\nbutton = \"{target_btn}\"\ncontext = \"Combo\"\nfrom_move = \"{src_id}\"\nmove_id = \"{target_clean}\"\npriority = 30\n\n"
                        ));
                    }
                }
            }
            for (idx, (mv_id, _, btn_norm, _)) in normalized_moves.iter().enumerate() {
                let ctx = if idx == 0 || btn_norm == "Light" {
                    "Ground"
                } else {
                    "Any"
                };
                let prio = if btn_norm == "Super" {
                    26
                } else if btn_norm == "ExSpecial" {
                    24
                } else {
                    15usize.saturating_sub(idx).max(5)
                };
                triggers_toml.push_str(&format!(
                    "[[triggers]]\nbutton = \"{btn_norm}\"\ncontext = \"{ctx}\"\nmove_id = \"{mv_id}\"\npriority = {prio}\n\n"
                ));
            }
            fs::write(fighter_dir.join("triggers.toml"), triggers_toml)
                .map_err(|e| format!("write triggers.toml failed: {e}"))?;

            let archetype = if req.archetype.trim().is_empty() {
                "all_rounder"
            } else {
                req.archetype.trim()
            };
            let mut moves_locale_block = String::new();
            for (mv_id, mv_label, _, _) in &normalized_moves {
                moves_locale_block.push_str(&format!("{mv_id} = \"{}\"\n", toml_escape(mv_label)));
            }
            for loc in ["en", "pt-BR", "es"] {
                let loc_toml = format!(
                    "display_name = \"{}\"\narchetype = \"{}\"\n\n[moves]\n{}",
                    toml_escape(&mod_name),
                    toml_escape(archetype),
                    moves_locale_block,
                );
                fs::write(locales_dir.join(format!("{loc}.toml")), loc_toml)
                    .map_err(|e| format!("write locale {loc}.toml failed: {e}"))?;
            }

            let glb_src = req.glb_path.trim();
            if !glb_src.is_empty() && Path::new(glb_src).is_file() {
                fs::copy(glb_src, fighter_dir.join("model.glb"))
                    .map_err(|e| format!("copy .glb failed: {e}"))?;
            }
        }
    }

    let vfx_primary = if req.vfx_primary.trim().is_empty() { "#FF4F17" } else { req.vfx_primary.trim() };
    let vfx_secondary = if req.vfx_secondary.trim().is_empty() { "#00F0FF" } else { req.vfx_secondary.trim() };
    fs::write(
        mod_dir.join("vfx.toml"),
        format!(
            "hit_spark_color = \"{}\"\nparry_flash_color = \"{}\"\n",
            toml_escape(vfx_primary),
            toml_escape(vfx_secondary),
        ),
    )
    .map_err(|e| format!("write vfx.toml failed: {e}"))?;

    let sfx_src = req.sfx_path.trim();
    if !sfx_src.is_empty() && Path::new(sfx_src).is_file() {
        let audio_sfx_dir = mod_dir.join("audio").join("sfx");
        fs::create_dir_all(&audio_sfx_dir).map_err(|e| format!("create audio/sfx dir: {e}"))?;
        let ext = Path::new(sfx_src)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("wav");
        let dest_name = format!("studio_hit.{ext}");
        fs::copy(sfx_src, audio_sfx_dir.join(&dest_name))
            .map_err(|e| format!("copy sfx failed: {e}"))?;
        fs::write(
            mod_dir.join("audio").join("sfx.toml"),
            format!("hit_light = \"audio/sfx/{dest_name}\"\n"),
        )
        .map_err(|e| format!("write audio/sfx.toml failed: {e}"))?;
    }

    let bgm_src = req.bgm_path.trim();
    if !bgm_src.is_empty() && Path::new(bgm_src).is_file() {
        let audio_bgm_dir = mod_dir.join("audio").join("bgm");
        fs::create_dir_all(&audio_bgm_dir).map_err(|e| format!("create audio/bgm dir: {e}"))?;
        let ext = Path::new(bgm_src)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("ogg");
        let dest_name = format!("studio_theme.{ext}");
        fs::copy(bgm_src, audio_bgm_dir.join(&dest_name))
            .map_err(|e| format!("copy bgm failed: {e}"))?;
        fs::write(
            mod_dir.join("audio").join("soundtrack.toml"),
            format!("battle = \"audio/bgm/{dest_name}\"\nbattle_playlist = [\"audio/bgm/{dest_name}\"]\n"),
        )
        .map_err(|e| format!("write audio/soundtrack.toml failed: {e}"))?;
    }

    let report = validate_mod_dir(&mod_dir).map_err(|e| format!("validate mod failed: {e}"))?;
    let kpack_bytes = pack_dir_to_kpack_bytes(&mod_dir).map_err(|e| format!("pack kpack failed: {e}"))?;
    let exports_dir = root.join("exports");
    fs::create_dir_all(&exports_dir).map_err(|e| format!("create exports dir: {e}"))?;
    let kpack_path = exports_dir.join(format!("{mod_id}.kpack"));
    fs::write(&kpack_path, &kpack_bytes).map_err(|e| format!("write kpack failed: {e}"))?;
    let package_blake3 = blake3::hash(&kpack_bytes).to_hex().to_string();

    Ok(StudioExportResult {
        mod_dir: mod_dir.display().to_string(),
        kpack_path: kpack_path.display().to_string(),
        logic_blake3: report.logic_blake3,
        package_blake3,
        max_glb_triangles: report.max_glb_triangles,
    })
}

#[tauri::command]
fn studio_create_and_export_mod(req: StudioExportRequest) -> Result<StudioExportResult, String> {
    studio_create_and_export_in_root(&workspace_root(), &req)
}

#[tauri::command]
fn run_import_fighter(
    glb_path: String,
    fighter_id: String,
    output_dir: String,
) -> Result<String, String> {
    let exe = find_companion_binary("import-fighter")
        .ok_or_else(|| "import-fighter binary not found".to_owned())?;
    let mut cmd = Command::new(&exe);
    configure_no_window(&mut cmd);
    let out = cmd
        .current_dir(workspace_root())
        .arg("--fighter")
        .arg(fighter_id.trim())
        .arg("--input")
        .arg(glb_path.trim())
        .arg("--mods-dir")
        .arg(output_dir.trim())
        .output()
        .map_err(|e| format!("failed spawning import-fighter: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if out.status.success() {
        Ok(format!("IMPORT OK: {}", stdout.trim()))
    } else {
        Err(format!("IMPORT FAILED: {} {}", stdout.trim(), stderr.trim()))
    }
}

#[tauri::command]
fn fetch_mod_hub(index_url: String) -> Result<Vec<serde_json::Value>, String> {
    let raw = match ureq::get(index_url.trim()).call() {
        Ok(resp) => resp
            .into_body()
            .read_to_string()
            .map_err(|e| format!("read hub index failed: {e}"))?,
        Err(net_err) => {
            let local = workspace_root().join("site").join("public").join("mods-index.json");
            if local.is_file() {
                fs::read_to_string(&local).map_err(|e| e.to_string())?
            } else {
                return Err(format!("hub fetch error: {net_err}"));
            }
        }
    };
    let parsed: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("invalid mods-index.json: {e}"))?;
    let arr = parsed
        .get("mods")
        .and_then(|m| m.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(arr)
}

#[tauri::command]
fn install_mod_from_hub(
    mod_id: String,
    url: String,
    expected_blake3: String,
) -> Result<String, String> {
    let sandbox = workspace_root().join("mods").join("downloaded");
    let dest = download_and_install_mod(&url, &expected_blake3, &sandbox, &mod_id)
        .map_err(|e| e.to_string())?;
    Ok(format!("INSTALLED {mod_id} -> {}", dest.display()))
}

#[tauri::command]
fn handle_kairos_uri(uri: String) -> Result<String, String> {
    let parsed = KairosUri::parse(&uri).map_err(|e| e.to_string())?;
    Ok(match parsed {
        KairosUri::JoinRoom { room_code } => format!("URI JOIN ROOM: {room_code}"),
        KairosUri::Mod { mod_id } => format!("URI INSTALL MOD: {mod_id}"),
    })
}

#[tauri::command]
fn check_updates(manifest_url: String) -> UpdateStatus {
    let current = env!("CARGO_PKG_VERSION").to_owned();
    let Ok(resp) = ureq::get(manifest_url.trim()).call() else {
        return UpdateStatus {
            current_version: current,
            latest_version: None,
            update_available: false,
            notes: String::new(),
            download_url: None,
            offline: true,
        };
    };
    let Ok(body) = resp.into_body().read_to_string() else {
        return UpdateStatus {
            current_version: current,
            latest_version: None,
            update_available: false,
            notes: String::new(),
            download_url: None,
            offline: true,
        };
    };
    parse_update_manifest_json(&body, &current).unwrap_or(UpdateStatus {
        current_version: current,
        latest_version: None,
        update_available: false,
        notes: String::new(),
        download_url: None,
        offline: true,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_profiles,
            save_profile,
            delete_profile,
            duplicate_profile,
            compute_profile_hash,
            list_installed_mods,
            is_game_running,
            launch_game,
            launch_training_test,
            studio_create_and_export_mod,
            run_import_fighter,
            fetch_mod_hub,
            install_mod_from_hub,
            handle_kairos_uri,
            check_updates
        ])
        .run(tauri::generate_context!())
        .expect("error while running KAIROS Launcher");
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_mod::ModProfileEntry;

    #[test]
    fn profile_crud_duplicate_delete_and_blake3_hash() {
        let tmp = std::env::temp_dir().join(format!("kairos_launcher_prof_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let p = ModProfile {
            name: "tourney_a".into(),
            mods: vec![ModProfileEntry {
                mod_id: "base".into(),
                path: "mods/base".into(),
                enabled: true,
                priority: 0,
            }],
        };
        p.save_in_dir(&tmp).unwrap();
        let dup = duplicate_profile_in_dir(&tmp, "tourney_a", "tourney_b").unwrap();
        assert_eq!(dup.name, "tourney_b");
        assert!(delete_profile_in_dir(&tmp, "default").is_err());
        delete_profile_in_dir(&tmp, "tourney_b").unwrap();
        assert!(!tmp.join("tourney_b.toml").exists());

        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
        let hash = compute_profile_logic_blake3(&p, repo_root).unwrap();
        assert_eq!(hash.len(), 64);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn uri_handler_and_update_manifest_parsing_work() {
        assert_eq!(
            handle_kairos_uri("kairos://join/k9p4x2".into()).unwrap(),
            "URI JOIN ROOM: K9P4X2"
        );
        assert_eq!(
            handle_kairos_uri("kairos://mod/template_fighter".into()).unwrap(),
            "URI INSTALL MOD: template_fighter"
        );
        assert!(handle_kairos_uri("kairos://mod/../bad".into()).is_err());

        assert!(is_newer_semver("1.0.0", "1.1.0"));
        assert!(!is_newer_semver("1.0.0", "1.0.0"));

        let manifest = r#"{
            "version": "1.2.0",
            "notes": "Balance patch",
            "platforms": {
                "windows-x86_64": { "url": "https://example.com/win.zip" },
                "linux-x86_64": { "url": "https://example.com/lin.tar.gz" }
            }
        }"#;
        let parsed = parse_update_manifest_json(manifest, "1.0.0").unwrap();
        assert!(parsed.update_available);
        assert_eq!(parsed.latest_version.as_deref(), Some("1.2.0"));
        assert!(!parsed.offline);
    }

    #[test]
    fn studio_exports_valid_fighter_and_rules_kpacks_with_blake3() {
        let tmp = std::env::temp_dir().join(format!("kairos_studio_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let fighter_req = StudioExportRequest {
            mode: "fighter".into(),
            mod_id: "ronin_studio".into(),
            mod_name: "Ronin Studio".into(),
            author: "KAIROS QA".into(),
            glb_path: String::new(),
            archetype: "rushdown".into(),
            max_hp: 980,
            run_speed: "0.11".into(),
            jump_velocity: "0.23".into(),
            gravity: "0.016".into(),
            move_name: "Quick Slash".into(),
            startup: 6,
            active: 4,
            recovery: 11,
            damage: 85,
            reach: "1.20".into(),
            radius: "0.25".into(),
            moves: vec![
                StudioMoveSpec {
                    id: "jab".into(),
                    label: "Quick Slash".into(),
                    button: "Light".into(),
                    kind: "Melee".into(),
                    startup: 6,
                    active: 4,
                    recovery: 11,
                    damage: 85,
                    reach: "1.20".into(),
                    radius: "0.25".into(),
                    launcher: false,
                    ground_bounce: false,
                    anti_air: false,
                    guard_break: false,
                    meter_cost: 0,
                    cancel_into: vec!["cross_slash".into(), "sky_breaker".into()],
                },
                StudioMoveSpec {
                    id: "cross_slash".into(),
                    label: "Cross Slash".into(),
                    button: "Light".into(),
                    kind: "Melee".into(),
                    startup: 8,
                    active: 5,
                    recovery: 14,
                    damage: 115,
                    reach: "1.40".into(),
                    radius: "0.28".into(),
                    launcher: true,
                    ground_bounce: false,
                    anti_air: true,
                    guard_break: false,
                    meter_cost: 0,
                    cancel_into: vec!["sky_breaker".into()],
                },
                StudioMoveSpec {
                    id: "sky_breaker".into(),
                    label: "Sky Breaker".into(),
                    button: "GuardBreak".into(),
                    kind: "Melee".into(),
                    startup: 12,
                    active: 5,
                    recovery: 20,
                    damage: 165,
                    reach: "1.55".into(),
                    radius: "0.32".into(),
                    launcher: false,
                    ground_bounce: true,
                    anti_air: false,
                    guard_break: true,
                    meter_cost: 0,
                    cancel_into: Vec::new(),
                },
            ],
            sfx_path: String::new(),
            bgm_path: String::new(),
            vfx_primary: "#FF4F17".into(),
            vfx_secondary: "#00F0FF".into(),
            arena_radius: "6.5".into(),
            arena_shape: "octagon".into(),
            rules_preset: "standard".into(),
            one_hit_ko: false,
            infinite_kairos: false,
            hp_scale: "1.0".into(),
            damage_scale: "1.0".into(),
            gravity_scale: "1.0".into(),
        };
        let res = studio_create_and_export_in_root(&tmp, &fighter_req).expect("fighter export");
        assert_eq!(res.logic_blake3.len(), 64);
        assert_eq!(res.package_blake3.len(), 64);
        assert!(Path::new(&res.kpack_path).exists());

        let rules_req = StudioExportRequest {
            mode: "rules".into(),
            mod_id: "turbo_one_hit".into(),
            mod_name: "1-Hit KO Studio".into(),
            rules_preset: "one_hit_ko".into(),
            one_hit_ko: true,
            ..fighter_req
        };
        let rres = studio_create_and_export_in_root(&tmp, &rules_req).expect("rules export");
        assert_eq!(rres.logic_blake3.len(), 64);
        assert!(Path::new(&rres.kpack_path).exists());
        assert_ne!(res.logic_blake3, rres.logic_blake3);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn game_running_flag_prevents_double_claim() {
        GAME_RUNNING.store(false, Ordering::SeqCst);
        assert!(!is_game_running());
        assert!(
            GAME_RUNNING
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        );
        assert!(is_game_running());
        assert!(
            GAME_RUNNING
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
        );
        GAME_RUNNING.store(false, Ordering::SeqCst);
        assert!(!is_game_running());
    }
}
