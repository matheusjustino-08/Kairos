use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use kairos_mod::{
    KairosUri, ModProfile, ModType, compute_profile_logic_blake3, default_profiles_dir,
    download_and_install_mod, list_profiles as load_profiles_in_dir, sanitize_profile_name,
    validate_mod_dir,
};
use serde::{Deserialize, Serialize};
use tauri::Manager;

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
fn launch_game(profile: String, lang: String, uri: Option<String>) -> Result<String, String> {
    let exe = find_companion_binary("kairos-app")
        .ok_or_else(|| "kairos-app binary not found beside launcher or in target/".to_owned())?;
    let mut cmd = Command::new(&exe);
    cmd.current_dir(workspace_root());
    cmd.arg("--profile").arg(&profile);
    cmd.arg("--lang").arg(&lang);
    if let Some(ref raw_uri) = uri {
        let trimmed = raw_uri.trim();
        if !trimmed.is_empty() {
            cmd.arg("--uri").arg(trimmed);
        }
    }
    cmd.spawn().map_err(|e| format!("failed launching {}: {e}", exe.display()))?;
    Ok(format!("LAUNCHED {} (--profile {profile} --lang {lang})", exe.display()))
}

#[tauri::command]
fn run_import_fighter(
    glb_path: String,
    fighter_id: String,
    output_dir: String,
) -> Result<String, String> {
    let exe = find_companion_binary("import-fighter")
        .ok_or_else(|| "import-fighter binary not found".to_owned())?;
    let out = Command::new(&exe)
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
            launch_game,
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
}
