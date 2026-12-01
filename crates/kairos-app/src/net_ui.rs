use std::time::{SystemTime, UNIX_EPOCH};

use kairos_net::{NetError, NetworkIceConfig, OnlinePhase, OnlineSessionManager, hash_hex};

use crate::i18n::{I18n, Locale};

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Debug)]
pub struct OnlineUiState {
    pub open: bool,
    pub signaling_url: String,
    pub room_code: String,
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
            signaling_url: "ws://127.0.0.1:3536".to_owned(),
            room_code: "KAIROS".to_owned(),
        }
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
            });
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
