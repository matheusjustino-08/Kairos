use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use kairos_mod::download_and_install_mod;
use kairos_net::{
    DEFAULT_SIGNALING_URL, NetError, NetworkIceConfig, OnlinePhase, OnlineSessionManager,
    RequiredModDescriptor, hash_hex,
};

use crate::i18n::{I18n, Locale};

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingModsPrompt {
    pub room_code: String,
    pub required_logic_hash: String,
    pub mods: Vec<RequiredModDescriptor>,
    pub downloading: bool,
    pub error_msg: Option<String>,
}

#[derive(Debug)]
pub struct OnlineUiState {
    pub open: bool,
    pub signaling_url: String,
    pub room_code: String,
    pub status_banner: Option<String>,
    pub missing_mods_prompt: Option<MissingModsPrompt>,
    pub downloaded_mods_ready: Option<(String, Vec<PathBuf>)>,
}

impl Default for OnlineUiState {
    fn default() -> Self {
        Self::new()
    }
}

impl OnlineUiState {
    pub fn new() -> Self {
        Self {
            open: false,
            signaling_url: DEFAULT_SIGNALING_URL.to_owned(),
            room_code: "KAIROS".to_owned(),
            status_banner: None,
            missing_mods_prompt: None,
            downloaded_mods_ready: None,
        }
    }

    pub fn prompt_missing_mods(
        &mut self,
        room_code: impl Into<String>,
        required_logic_hash: impl Into<String>,
        mods: Vec<RequiredModDescriptor>,
    ) {
        self.open = true;
        self.missing_mods_prompt = Some(MissingModsPrompt {
            room_code: room_code.into(),
            required_logic_hash: required_logic_hash.into(),
            mods,
            downloading: false,
            error_msg: None,
        });
    }

    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        online: &mut OnlineSessionManager,
        network: &NetworkIceConfig,
    ) {
        let ping_str = online.metrics.ping_ms.to_string();
        let jitter_str = format!("{:.1}", online.metrics.jitter_ms);
        let ping_jitter_text = i18n.format(
            locale,
            "net.ping_jitter",
            &[("ping", &ping_str), ("jitter", &jitter_str)],
        );

        // Compact top-right telemetry badge visible during active room/match.
        if online.is_active() {
            egui::Window::new(i18n.get(locale, "menu.online_visual_locked"))
                .anchor(egui::Align2::RIGHT_TOP, [-16.0, 16.0])
                .title_bar(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.colored_label(egui::Color32::from_rgb(245, 195, 80), &ping_jitter_text);
                    ui.small(i18n.get(locale, "menu.online_visual_locked"));
                });
        }

        if !self.open {
            return;
        }

        let title = i18n.get(locale, "net.title").to_owned();
        egui::Window::new(title)
            .default_width(360.0)
            .show(ctx, |ui| {
                let short_hash = &hash_hex(&online.logic_hash)[..16];
                ui.label(i18n.format(locale, "net.logic_hash_label", &[("hash", short_hash)]));

                ui.horizontal(|ui| {
                    ui.label(i18n.get(locale, "net.signaling_url"));
                    ui.text_edit_singleline(&mut self.signaling_url);
                });

                ui.horizontal(|ui| {
                    ui.label(i18n.get(locale, "net.room_code"));
                    ui.text_edit_singleline(&mut self.room_code);
                });

                ui.horizontal(|ui| {
                    if ui.button(i18n.get(locale, "net.create_room")).clicked() {
                        let code = generate_local_room_code();
                        self.room_code = code.clone();
                        let seed = seed_from_clock();
                        let mut net_cfg = network.clone();
                        net_cfg.signaling_url = self.signaling_url.trim().to_owned();
                        online.connect_with_network_config(&code, seed, &net_cfg);
                    }
                    if ui.button(i18n.get(locale, "net.join_room")).clicked() {
                        let code = self.room_code.trim().to_ascii_uppercase();
                        self.room_code = code.clone();
                        let seed = seed_from_clock();
                        let mut net_cfg = network.clone();
                        net_cfg.signaling_url = self.signaling_url.trim().to_owned();
                        online.connect_with_network_config(&code, seed, &net_cfg);
                    }
                    if online.is_active() && ui.button(i18n.get(locale, "net.leave_room")).clicked() {
                        online.disconnect();
                    }
                });

                ui.separator();

                let status_text = match &online.phase {
                    OnlinePhase::Idle => i18n.get(locale, "net.status_idle").to_owned(),
                    OnlinePhase::WaitingPeer { room_code } => i18n.format(
                        locale,
                        "net.status_waiting_peer",
                        &[("code", room_code)],
                    ),
                    OnlinePhase::Handshaking { .. } => {
                        i18n.get(locale, "net.status_handshake").to_owned()
                    }
                    OnlinePhase::Running { local_player } => i18n.format(
                        locale,
                        "net.status_active",
                        &[("player", &(local_player + 1).to_string())],
                    ),
                    OnlinePhase::Failed(NetError::ModMismatch { local, remote }) => i18n.format(
                        locale,
                        "net.mod_mismatch",
                        &[("local", &local[..12.min(local.len())]), ("remote", &remote[..12.min(remote.len())])],
                    ),
                    OnlinePhase::Failed(err @ NetError::Socket(_)) => i18n.format(
                        locale,
                        "net.signaling_error",
                        &[("err", &err.to_string())],
                    ),
                    OnlinePhase::Failed(err) => i18n.format(
                        locale,
                        "net.handshake_failed",
                        &[("err", &err.to_string())],
                    ),
                };
                ui.label(status_text);
                ui.label(&ping_jitter_text);
                if let Some(ref banner) = self.status_banner {
                    ui.separator();
                    ui.colored_label(egui::Color32::from_rgb(0, 229, 179), banner);
                }
            });

        // Editorial modal shown when entering a lobby requiring verified Logic Mods not present locally.
        if let Some(mut prompt) = self.missing_mods_prompt.take() {
            let mut keep_open = true;
            let mut trigger_download = false;
            egui::Window::new(i18n.get(locale, "net.missing_mods_title"))
                .collapsible(false)
                .resizable(false)
                .default_width(420.0)
                .show(ctx, |ui| {
                    ui.label(i18n.format(
                        locale,
                        "net.missing_mods_body",
                        &[("code", &prompt.room_code)],
                    ));
                    ui.separator();
                    for req in &prompt.mods {
                        let short = &req.blake3_hash[..16.min(req.blake3_hash.len())];
                        ui.monospace(i18n.format(
                            locale,
                            "net.missing_mod_row",
                            &[
                                ("id", &req.mod_id),
                                ("version", &req.version),
                                ("hash", short),
                            ],
                        ));
                    }
                    if let Some(ref err) = prompt.error_msg {
                        ui.colored_label(
                            egui::Color32::from_rgb(255, 59, 29),
                            i18n.format(locale, "net.download_failed", &[("err", err)]),
                        );
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .button(i18n.get(locale, "net.download_and_join"))
                            .clicked()
                        {
                            trigger_download = true;
                        }
                        if ui.button(i18n.get(locale, "net.cancel_btn")).clicked() {
                            keep_open = false;
                        }
                    });
                });

            if trigger_download {
                let sandbox = Path::new("mods").join("downloaded");
                let mut installed_dirs = Vec::new();
                let mut err_opt = None;
                for req in &prompt.mods {
                    match download_and_install_mod(
                        &req.download_url,
                        &req.blake3_hash,
                        &sandbox,
                        &req.mod_id,
                    ) {
                        Ok(dir) => installed_dirs.push(dir),
                        Err(e) => {
                            err_opt = Some(e.to_string());
                            break;
                        }
                    }
                }
                if let Some(err) = err_opt {
                    prompt.error_msg = Some(err);
                    self.missing_mods_prompt = Some(prompt);
                } else {
                    self.downloaded_mods_ready =
                        Some((prompt.room_code.clone(), installed_dirs));
                }
            } else if keep_open {
                self.missing_mods_prompt = Some(prompt);
            }
        }
    }
}

fn generate_local_room_code() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(1);
    let digest = blake3::hash(&nanos.to_le_bytes());
    let bytes = digest.as_bytes();
    (0..6)
        .map(|i| CODE_ALPHABET[(bytes[i] as usize) % CODE_ALPHABET.len()] as char)
        .collect()
}

fn seed_from_clock() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x4B41_4952_4F53_0001)
}
