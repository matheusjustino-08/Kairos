use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kairos_mod::download_and_install_mod;
use kairos_net::{
    DEFAULT_SIGNALING_URL, LeaderboardEntry, MatchRecord, NetError, NetworkIceConfig, OnlinePhase,
    OnlineSessionManager, PublicLobbySummary, QuickPlayJoinRequest, QuickPlayTicketResponse,
    ReportMatchRequest, RequiredModDescriptor, hash_hex,
};

use crate::i18n::{I18n, Locale};
use crate::ui_screens::compute_main_menu_zones;
use crate::ui_theme::{
    BG_PANEL, BG_PANEL_ELEVATED, DANGER_RED, GUARD_AMBER, HAIRLINE, HAIRLINE_BRIGHT,
    SIGNAL_ACCENT, STAMINA_CYAN, TEXT_MUTED, TEXT_PRIMARY, discord_url, font_body, font_display,
    font_mono, kairos_window_frame,
};
use crate::ui_widgets::{draw_chamfered_rect, draw_vignette_scrim, fullscreen_overlay_area};

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const HIGH_PING_THRESHOLD_MS: u32 = 140;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingModsPrompt {
    pub room_code: String,
    pub required_logic_hash: String,
    pub mods: Vec<RequiredModDescriptor>,
    pub downloading: bool,
    pub error_msg: Option<String>,
}

#[derive(Clone, Debug)]
struct SignalProbeResult {
    rtt_ms: Option<u32>,
    public_lobbies: Vec<PublicLobbySummary>,
    leaderboard: Vec<LeaderboardEntry>,
    match_history: Vec<MatchRecord>,
}

#[derive(Debug)]
pub struct OnlineUiState {
    pub open: bool,
    pub signaling_url: String,
    pub room_code: String,
    pub player_name: String,
    pub region: String,
    pub status_banner: Option<String>,
    pub wo_banner: Option<String>,
    pub missing_mods_prompt: Option<MissingModsPrompt>,
    pub downloaded_mods_ready: Option<(String, Vec<PathBuf>)>,
    pub public_lobbies: Vec<PublicLobbySummary>,
    pub leaderboard: Vec<LeaderboardEntry>,
    pub match_history: Vec<MatchRecord>,
    pub quickplay_ticket_id: Option<String>,
    pub quickplay_status: Option<String>,
    pub last_quickplay_poll: Option<Instant>,
    pub high_ping_confirm_room: Option<(String, u32)>,
    pub online_match_reported: bool,
    pub opponent_name: String,
    pub measured_rtt_ms: Option<u32>,
    warmup_started_at: Option<Instant>,
    warmup_ready: bool,
    warmup_triggered_for_open: bool,
    probe_rx: Option<mpsc::Receiver<SignalProbeResult>>,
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
            player_name: "Challenger".to_owned(),
            region: "global".to_owned(),
            status_banner: None,
            wo_banner: None,
            missing_mods_prompt: None,
            downloaded_mods_ready: None,
            public_lobbies: Vec::new(),
            leaderboard: Vec::new(),
            match_history: Vec::new(),
            quickplay_ticket_id: None,
            quickplay_status: None,
            last_quickplay_poll: None,
            high_ping_confirm_room: None,
            online_match_reported: false,
            opponent_name: "Rival".to_owned(),
            measured_rtt_ms: None,
            warmup_started_at: None,
            warmup_ready: false,
            warmup_triggered_for_open: false,
            probe_rx: None,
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

    pub fn http_base(&self) -> String {
        http_base_from_ws(&self.signaling_url)
    }

    pub fn refresh_public_data(&mut self) {
        let base = self.http_base();
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(3)))
            .build()
            .new_agent();

        let ping_start = Instant::now();
        if agent.get(&format!("{base}/ping")).call().is_ok() {
            self.measured_rtt_ms = Some(ping_start.elapsed().as_millis().max(1) as u32);
            self.warmup_ready = true;
            self.warmup_started_at = None;
        }
        if let Ok(mut resp) = agent.get(&format!("{base}/lobbies/public")).call()
            && let Ok(body) = resp.body_mut().read_to_string()
            && let Ok(list) = serde_json::from_str::<Vec<PublicLobbySummary>>(&body)
        {
            self.public_lobbies = list;
        }
        if let Ok(mut resp) = agent.get(&format!("{base}/leaderboard")).call()
            && let Ok(body) = resp.body_mut().read_to_string()
            && let Ok(list) = serde_json::from_str::<Vec<LeaderboardEntry>>(&body)
        {
            self.leaderboard = list;
        }
        if let Ok(mut resp) = agent.get(&format!("{base}/history")).call()
            && let Ok(body) = resp.body_mut().read_to_string()
            && let Ok(list) = serde_json::from_str::<Vec<MatchRecord>>(&body)
        {
            self.match_history = list;
        }
    }

    pub fn trigger_background_warmup(&mut self) {
        if self.probe_rx.is_some() {
            return;
        }
        let base = self.http_base();
        let (tx, rx) = mpsc::channel();
        self.probe_rx = Some(rx);
        self.warmup_started_at = Some(Instant::now());
        self.warmup_ready = false;
        std::thread::spawn(move || {
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(25)))
                .build()
                .new_agent();
            // Silent /healthz wake-up ping (Render free tier cold-start ~20s), then real RTT /ping
            let _ = agent.get(&format!("{base}/healthz")).call();
            let t0 = Instant::now();
            let rtt_ms = if agent.get(&format!("{base}/ping")).call().is_ok() {
                Some(t0.elapsed().as_millis().max(1) as u32)
            } else {
                None
            };
            let public_lobbies = agent
                .get(&format!("{base}/lobbies/public"))
                .call()
                .ok()
                .and_then(|mut r| r.body_mut().read_to_string().ok())
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            let leaderboard = agent
                .get(&format!("{base}/leaderboard"))
                .call()
                .ok()
                .and_then(|mut r| r.body_mut().read_to_string().ok())
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            let match_history = agent
                .get(&format!("{base}/history"))
                .call()
                .ok()
                .and_then(|mut r| r.body_mut().read_to_string().ok())
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
            let _ = tx.send(SignalProbeResult {
                rtt_ms,
                public_lobbies,
                leaderboard,
                match_history,
            });
        });
    }

    fn poll_background_warmup(&mut self) {
        if let Some(ref rx) = self.probe_rx
            && let Ok(res) = rx.try_recv()
        {
            self.measured_rtt_ms = res.rtt_ms;
            if !res.public_lobbies.is_empty() || self.public_lobbies.is_empty() {
                self.public_lobbies = res.public_lobbies;
            }
            if !res.leaderboard.is_empty() || self.leaderboard.is_empty() {
                self.leaderboard = res.leaderboard;
            }
            if !res.match_history.is_empty() || self.match_history.is_empty() {
                self.match_history = res.match_history;
            }
            self.warmup_ready = res.rtt_ms.is_some();
            self.warmup_started_at = None;
            self.probe_rx = None;
        }
    }

    pub fn start_quick_play(
        &mut self,
        online: &mut OnlineSessionManager,
        network: &NetworkIceConfig,
        locale: Locale,
        i18n: &I18n,
    ) {
        let base = self.http_base();
        let req = QuickPlayJoinRequest {
            display_name: self.player_name.trim().to_owned(),
            logic_blake3: hash_hex(&online.logic_hash),
            region: self.region.trim().to_owned(),
        };
        let Ok(payload) = serde_json::to_string(&req) else {
            return;
        };
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(4)))
            .build()
            .new_agent();
        match agent
            .post(&format!("{base}/quickplay/join"))
            .header("Content-Type", "application/json")
            .send(&payload)
        {
            Ok(mut resp) => {
                if let Ok(text) = resp.body_mut().read_to_string()
                    && let Ok(ticket) = serde_json::from_str::<QuickPlayTicketResponse>(&text)
                {
                    self.apply_quickplay_response(ticket, online, network, locale, i18n);
                }
            }
            Err(err) => {
                self.quickplay_status = Some(format!("Quick Play error: {err}"));
            }
        }
    }

    pub fn poll_quick_play_if_due(
        &mut self,
        online: &mut OnlineSessionManager,
        network: &NetworkIceConfig,
        locale: Locale,
        i18n: &I18n,
    ) {
        let Some(ref ticket_id) = self.quickplay_ticket_id.clone() else {
            return;
        };
        let now = Instant::now();
        if let Some(last) = self.last_quickplay_poll
            && now.saturating_duration_since(last) < Duration::from_secs(2)
        {
            return;
        }
        self.last_quickplay_poll = Some(now);
        let base = self.http_base();
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(2)))
            .build()
            .new_agent();
        if let Ok(mut resp) = agent.get(&format!("{base}/quickplay/ticket/{ticket_id}")).call()
            && let Ok(text) = resp.body_mut().read_to_string()
            && let Ok(ticket) = serde_json::from_str::<QuickPlayTicketResponse>(&text)
        {
            self.apply_quickplay_response(ticket, online, network, locale, i18n);
        }
    }

    pub fn cancel_quick_play(&mut self) {
        if let Some(tid) = self.quickplay_ticket_id.take() {
            let base = self.http_base();
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(2)))
                .build()
                .new_agent();
            let _ = agent.delete(&format!("{base}/quickplay/ticket/{tid}")).call();
        }
        self.quickplay_status = None;
    }

    pub fn report_match_result(&self, req: &ReportMatchRequest) {
        let base = self.http_base();
        if let Ok(payload) = serde_json::to_string(req) {
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(3)))
                .build()
                .new_agent();
            let _ = agent
                .post(&format!("{base}/matches/report"))
                .header("Content-Type", "application/json")
                .send(&payload);
        }
    }

    fn apply_quickplay_response(
        &mut self,
        resp: QuickPlayTicketResponse,
        online: &mut OnlineSessionManager,
        network: &NetworkIceConfig,
        locale: Locale,
        i18n: &I18n,
    ) {
        match resp {
            QuickPlayTicketResponse::Queued {
                ticket_id,
                queue_depth,
            } => {
                self.quickplay_ticket_id = Some(ticket_id);
                self.quickplay_status = Some(i18n.format(
                    locale,
                    "net.quickplay_queued",
                    &[("count", &queue_depth.to_string())],
                ));
            }
            QuickPlayTicketResponse::Matched {
                room_code,
                seed,
                opponent_name,
                ..
            } => {
                self.quickplay_ticket_id = None;
                self.opponent_name = opponent_name.clone();
                self.room_code = room_code.clone();
                self.quickplay_status = Some(i18n.format(
                    locale,
                    "net.quickplay_matched",
                    &[("opponent", &opponent_name), ("room", &room_code)],
                ));
                self.wo_banner = None;
                self.online_match_reported = false;
                let mut net_cfg = network.clone();
                net_cfg.signaling_url = self.signaling_url.trim().to_owned();
                online.connect_with_network_config(&room_code, seed, &net_cfg);
            }
            QuickPlayTicketResponse::Expired => {
                self.quickplay_ticket_id = None;
                self.quickplay_status = Some(i18n.get(locale, "net.quickplay_expired").to_owned());
            }
        }
    }

    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        online: &mut OnlineSessionManager,
        network: &NetworkIceConfig,
    ) -> bool {
        let mut back_to_menu = false;
        let ping_ms = online.metrics.ping_ms;
        let ping_str = ping_ms.to_string();
        let jitter_str = format!("{:.1}", online.metrics.jitter_ms);
        let stability_key = if ping_ms <= 80 {
            "net.stability_good"
        } else if ping_ms <= HIGH_PING_THRESHOLD_MS {
            "net.stability_fair"
        } else {
            "net.stability_high"
        };
        let ping_jitter_text = i18n.format(
            locale,
            "net.ping_jitter",
            &[("ping", &ping_str), ("jitter", &jitter_str)],
        );

        // Compact dark top-right telemetry badge visible during active room/match.
        if online.is_active() && !self.open {
            egui::Area::new(egui::Id::unique("kairos_online_telemetry_badge"))
                .anchor(egui::Align2::RIGHT_TOP, [-16.0, 96.0])
                .interactable(false)
                .show(ctx, |ui| {
                    kairos_window_frame().show(ui, |ui| {
                        let color = if ping_ms > HIGH_PING_THRESHOLD_MS {
                            SIGNAL_ACCENT
                        } else {
                            GUARD_AMBER
                        };
                        ui.colored_label(color, &ping_jitter_text);
                        ui.small(i18n.format(
                            locale,
                            "net.rollback_stability",
                            &[
                                ("rb", "2"),
                                ("stab", i18n.get(locale, stability_key)),
                            ],
                        ));
                    });
                });
        }

        if !self.open {
            self.warmup_triggered_for_open = false;
            return false;
        }
        if !self.warmup_triggered_for_open {
            self.warmup_triggered_for_open = true;
            self.trigger_background_warmup();
        }
        self.poll_background_warmup();

        self.poll_quick_play_if_due(online, network, locale, i18n);

        let screen = ctx.content_rect();
        let zones = compute_main_menu_zones(screen, false);
        let s = zones.ui_scale;
        let pad_x = (40.0 * s).clamp(20.0, 52.0);
        let modal_open =
            self.high_ping_confirm_room.is_some() || self.missing_mods_prompt.is_some();

        fullscreen_overlay_area("kairos_online_screen", egui::Order::Foreground)
            .interactable(!modal_open)
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                let painter = ui.painter();
                draw_vignette_scrim(painter, screen, false, 0.94);

                // TopBar
                let title_pos = egui::Pos2::new(zones.top_bar.min.x + pad_x, zones.top_bar.min.y + 18.0 * s);
                painter.text(
                    title_pos,
                    egui::Align2::LEFT_TOP,
                    i18n.get(locale, "net.screen_title").to_uppercase(),
                    font_display((34.0 * s).clamp(24.0, 40.0)),
                    SIGNAL_ACCENT,
                );
                painter.text(
                    egui::Pos2::new(title_pos.x, title_pos.y + (38.0 * s).clamp(26.0, 44.0)),
                    egui::Align2::LEFT_TOP,
                    i18n.get(locale, "net.screen_subtitle"),
                    font_body((13.0 * s).clamp(11.0, 15.0)),
                    TEXT_MUTED,
                );

                let back_w = (128.0 * s).clamp(96.0, 150.0);
                let back_h = (34.0 * s).clamp(28.0, 38.0);
                let back_rect = egui::Rect::from_min_size(
                    egui::Pos2::new(
                        zones.top_bar.max.x - pad_x - back_w,
                        zones.top_bar.center().y - back_h * 0.5,
                    ),
                    egui::Vec2::new(back_w, back_h),
                );
                let back_resp =
                    ui.interact(back_rect, ui.make_persistent_id("net_back_btn"), egui::Sense::click());
                draw_chamfered_rect(
                    ui.painter(),
                    back_rect,
                    6.0,
                    if back_resp.hovered() {
                        BG_PANEL_ELEVATED
                    } else {
                        BG_PANEL
                    },
                    egui::Stroke::new(
                        1.0,
                        if back_resp.hovered() {
                            SIGNAL_ACCENT
                        } else {
                            HAIRLINE_BRIGHT
                        },
                    ),
                );
                ui.painter().text(
                    back_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{} (ESC)", i18n.get(locale, "net.back_btn")),
                    font_body((12.5 * s).clamp(11.0, 14.0)),
                    TEXT_PRIMARY,
                );
                if back_resp.clicked() {
                    back_to_menu = true;
                }

                // ContentArea
                let content_rect = egui::Rect::from_min_max(
                    egui::Pos2::new(zones.content_area.min.x + pad_x, zones.content_area.min.y + 8.0),
                    egui::Pos2::new(zones.content_area.max.x - pad_x, zones.content_area.max.y - 8.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                    ui.set_clip_rect(content_rect);
                    egui::ScrollArea::vertical()
                        .id_salt("kairos_online_content_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let wide = content_rect.width() >= 760.0;
                            let cols = if wide { 2 } else { 1 };
                            ui.columns(cols, |columns| {
                                // Column 0: Matchmaking & Room Code
                                egui::Frame::NONE
                                    .fill(BG_PANEL)
                                    .stroke(egui::Stroke::new(1.0, HAIRLINE))
                                    .inner_margin(egui::Margin::same(14))
                                    .show(&mut columns[0], |ui| {
                                        ui.set_min_width((ui.available_width() - 4.0).max(180.0));
                                        ui.horizontal(|ui| {
                                            ui.label(i18n.get(locale, "net.player_tag"));
                                            ui.text_edit_singleline(&mut self.player_name);
                                        });
                                        ui.add_space(6.0);
                                        ui.horizontal_wrapped(|ui| {
                                            if self.quickplay_ticket_id.is_some() {
                                                if ui.button(i18n.get(locale, "net.cancel_quickplay")).clicked() {
                                                    self.cancel_quick_play();
                                                }
                                            } else if ui.button(i18n.get(locale, "net.quick_play_clean")).clicked() {
                                                self.start_quick_play(online, network, locale, i18n);
                                            }
                                            if ui.button(i18n.get(locale, "net.create_room")).clicked() {
                                                self.wo_banner = None;
                                                self.online_match_reported = false;
                                                let code = generate_local_room_code();
                                                self.room_code = code.clone();
                                                let seed = seed_from_clock();
                                                let mut net_cfg = network.clone();
                                                net_cfg.signaling_url = self.signaling_url.trim().to_owned();
                                                online.connect_with_network_config(&code, seed, &net_cfg);
                                            }
                                            if online.is_active()
                                                && ui.button(i18n.get(locale, "net.leave_room")).clicked()
                                            {
                                                online.disconnect();
                                            }
                                        });
                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            ui.label(i18n.get(locale, "net.room_code_hint"));
                                            ui.add(
                                                egui::TextEdit::singleline(&mut self.room_code)
                                                    .desired_width(110.0),
                                            );
                                            if ui.button(i18n.get(locale, "net.join_room")).clicked() {
                                                let code = self.room_code.trim().to_ascii_uppercase();
                                                self.room_code = code.clone();
                                                if online.metrics.ping_ms > HIGH_PING_THRESHOLD_MS {
                                                    self.high_ping_confirm_room =
                                                        Some((code, online.metrics.ping_ms));
                                                } else {
                                                    self.wo_banner = None;
                                                    self.online_match_reported = false;
                                                    let seed = seed_from_clock();
                                                    let mut net_cfg = network.clone();
                                                    net_cfg.signaling_url =
                                                        self.signaling_url.trim().to_owned();
                                                    online.connect_with_network_config(
                                                        &code, seed, &net_cfg,
                                                    );
                                                }
                                            }
                                        });

                                        if !self.warmup_ready
                                            && let Some(started) = self.warmup_started_at
                                            && started.elapsed() >= Duration::from_secs(3)
                                        {
                                            ui.add_space(4.0);
                                            ui.colored_label(
                                                GUARD_AMBER,
                                                i18n.get(locale, "net.waking_server"),
                                            );
                                        }
                                        if let Some(ref qp) = self.quickplay_status {
                                            ui.add_space(4.0);
                                            ui.colored_label(STAMINA_CYAN, qp);
                                        }

                                        ui.separator();
                                        let status_text = match &online.phase {
                                            OnlinePhase::Idle => {
                                                i18n.get(locale, "net.status_idle").to_owned()
                                            }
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
                                            OnlinePhase::Failed(NetError::ModMismatch {
                                                local,
                                                remote,
                                            }) => i18n.format(
                                                locale,
                                                "net.mod_mismatch",
                                                &[
                                                    ("local", &local[..12.min(local.len())]),
                                                    ("remote", &remote[..12.min(remote.len())]),
                                                ],
                                            ),
                                            OnlinePhase::Failed(err @ NetError::Socket(_)) => {
                                                i18n.format(
                                                    locale,
                                                    "net.signaling_error",
                                                    &[("err", &err.to_string())],
                                                )
                                            }
                                            OnlinePhase::Failed(err) => i18n.format(
                                                locale,
                                                "net.handshake_failed",
                                                &[("err", &err.to_string())],
                                            ),
                                        };
                                        ui.label(status_text);
                                        if let Some(rtt) = self.measured_rtt_ms {
                                            ui.small(i18n.format(
                                                locale,
                                                "net.measured_ping",
                                                &[("ms", &rtt.to_string())],
                                            ));
                                        }
                                        if let Some(ref wo) = self.wo_banner {
                                            ui.colored_label(GUARD_AMBER, wo);
                                        }
                                        if let Some(ref banner) = self.status_banner {
                                            ui.colored_label(STAMINA_CYAN, banner);
                                        }
                                    });

                                // Column 1 (or stacked below on narrow widths): Public Lobbies & Leaderboard
                                let right_col = if wide { 1 } else { 0 };
                                if !wide {
                                    columns[0].add_space(10.0);
                                }
                                egui::Frame::NONE
                                    .fill(BG_PANEL)
                                    .stroke(egui::Stroke::new(1.0, HAIRLINE))
                                    .inner_margin(egui::Margin::same(14))
                                    .show(&mut columns[right_col], |ui| {
                                        ui.set_min_width((ui.available_width() - 4.0).max(180.0));
                                        ui.horizontal(|ui| {
                                            ui.strong(i18n.get(locale, "net.public_lobbies_title"));
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .button(i18n.get(locale, "net.refresh_lobbies"))
                                                        .clicked()
                                                    {
                                                        self.trigger_background_warmup();
                                                    }
                                                },
                                            );
                                        });
                                        if self.public_lobbies.is_empty() {
                                            ui.small(i18n.get(locale, "net.no_public_lobbies"));
                                        } else {
                                            egui::ScrollArea::vertical()
                                                .id_salt("kairos_public_lobbies_scroll")
                                                .max_height(130.0)
                                                .show(ui, |ui| {
                                                    let lobbies = self.public_lobbies.clone();
                                                    for room in lobbies {
                                                        ui.horizontal(|ui| {
                                                            let rtt_ms = self
                                                                .measured_rtt_ms
                                                                .unwrap_or(room.host_ping_ms);
                                                            ui.label(format!(
                                                                "[{}] {} ({}/{}) · {} · {} ms",
                                                                room.room_code,
                                                                room.lobby_name,
                                                                room.player_count,
                                                                room.max_players,
                                                                room.region,
                                                                rtt_ms
                                                            ));
                                                            if ui
                                                                .button(i18n.get(locale, "net.join_room"))
                                                                .clicked()
                                                            {
                                                                self.room_code =
                                                                    room.room_code.clone();
                                                                let seed = seed_from_clock();
                                                                let mut net_cfg = network.clone();
                                                                net_cfg.signaling_url =
                                                                    self.signaling_url.trim().to_owned();
                                                                online.connect_with_network_config(
                                                                    &room.room_code,
                                                                    seed,
                                                                    &net_cfg,
                                                                );
                                                            }
                                                        });
                                                    }
                                                });
                                        }

                                        ui.separator();
                                        ui.strong(i18n.get(locale, "net.leaderboard_title"));
                                        if self.leaderboard.is_empty() {
                                            ui.small(i18n.get(locale, "net.no_leaderboard"));
                                        } else {
                                            for (idx, row) in self.leaderboard.iter().take(5).enumerate() {
                                                ui.label(format!(
                                                    "#{} {} — {} ELO ({}W / {}L)",
                                                    idx + 1,
                                                    row.player_name,
                                                    row.elo,
                                                    row.wins,
                                                    row.losses
                                                ));
                                            }
                                        }

                                        if !self.match_history.is_empty() {
                                            ui.separator();
                                            ui.strong(i18n.get(locale, "net.history_title"));
                                            for rec in self.match_history.iter().take(4) {
                                                let wo_tag = if rec.is_wo { " [W.O.]" } else { "" };
                                                ui.small(format!(
                                                    "{} ({}) vs {} ({}) · {}-{}{}",
                                                    rec.p1_name,
                                                    rec.p1_fighter,
                                                    rec.p2_name,
                                                    rec.p2_fighter,
                                                    rec.p1_rounds,
                                                    rec.p2_rounds,
                                                    wo_tag
                                                ));
                                            }
                                        }
                                    });
                            });

                            ui.add_space(10.0);
                            egui::Frame::NONE
                                .fill(BG_PANEL)
                                .stroke(egui::Stroke::new(1.0, HAIRLINE))
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    egui::CollapsingHeader::new(i18n.get(locale, "net.advanced_section"))
                                        .default_open(false)
                                        .show(ui, |ui| {
                                            let short_hash = &hash_hex(&online.logic_hash)[..16];
                                            ui.horizontal_wrapped(|ui| {
                                                ui.monospace(i18n.format(
                                                    locale,
                                                    "net.logic_hash_label",
                                                    &[("hash", short_hash)],
                                                ));
                                                ui.hyperlink_to(
                                                    i18n.get(locale, "menu.discord"),
                                                    discord_url(),
                                                );
                                            });
                                            ui.horizontal(|ui| {
                                                ui.label(i18n.get(locale, "net.signaling_url"));
                                                ui.text_edit_singleline(&mut self.signaling_url);
                                            });
                                            ui.monospace(format!(
                                                "{ping_jitter_text} | {}",
                                                i18n.format(
                                                    locale,
                                                    "net.rollback_stability",
                                                    &[
                                                        ("rb", "2"),
                                                        ("stab", i18n.get(locale, stability_key))
                                                    ]
                                                )
                                            ));
                                        });
                                });
                        });
                });

                // BottomBar hint
                ui.painter().text(
                    egui::Pos2::new(zones.hints_rect.min.x + pad_x, zones.hints_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    format!("ESC: {}", i18n.get(locale, "net.back_btn")),
                    font_mono((11.0 * s).clamp(10.0, 12.5)),
                    TEXT_MUTED,
                );
            });

        // High-Ping (>140ms) confirmation dialog (styled in KAIROS dark theme)
        if let Some((room_code, ping)) = self.high_ping_confirm_room.take() {
            let mut keep = true;
            egui::Window::new(i18n.get(locale, "net.high_ping_title"))
                .frame(kairos_window_frame())
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(i18n.format(
                        locale,
                        "net.high_ping_body",
                        &[("ping", &ping.to_string()), ("room", &room_code)],
                    ));
                    ui.horizontal(|ui| {
                        if ui.button(i18n.get(locale, "net.high_ping_confirm")).clicked() {
                            let seed = seed_from_clock();
                            let mut net_cfg = network.clone();
                            net_cfg.signaling_url = self.signaling_url.trim().to_owned();
                            online.connect_with_network_config(&room_code, seed, &net_cfg);
                            keep = false;
                        }
                        if ui.button(i18n.get(locale, "net.cancel_btn")).clicked() {
                            keep = false;
                        }
                    });
                });
            if keep {
                self.high_ping_confirm_room = Some((room_code, ping));
            }
        }

        // Editorial modal shown when entering a lobby requiring verified Logic Mods not present locally.
        if let Some(mut prompt) = self.missing_mods_prompt.take() {
            let mut keep_open = true;
            let mut trigger_download = false;
            egui::Window::new(i18n.get(locale, "net.missing_mods_title"))
                .frame(kairos_window_frame())
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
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
                            DANGER_RED,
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
                    self.downloaded_mods_ready = Some((prompt.room_code.clone(), installed_dirs));
                }
            } else if keep_open {
                self.missing_mods_prompt = Some(prompt);
            }
        }
        back_to_menu
    }
}

pub fn http_base_from_ws(ws_url: &str) -> String {
    let trimmed = ws_url.trim().trim_end_matches('/');
    if let Some(rest) = trimmed.strip_prefix("wss://") {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("ws://") {
        format!("http://{rest}")
    } else {
        trimmed.to_owned()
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
