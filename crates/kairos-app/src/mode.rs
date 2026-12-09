use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use kairos_math::Capsule3D;
use kairos_mod::{BaseModPack, BudgetConfig, ModWatcher};
use kairos_net::{
    DesyncReportInput, ENGINE_PROTOCOL_VERSION, OnlineSessionManager, SpectatorSession,
    SpectatorSyncStatus, compute_logic_mods_hash, export_desync_report, is_online_anticheat_locked,
};
use kairos_render::WireframeRenderer;
use kairos_render::camera::CameraMode;
use kairos_sim::{
    CpuController, CpuDifficulty, GameState, RawInput, SimConfig, SimEvent, SimEventKind,
};

use crate::editor::EditorState;
use crate::fighter_select::FighterSelectUi;
use crate::i18n::{I18n, Locale};
use crate::input_router::GlobalShortcut;
use crate::net_ui::OnlineUiState;
use crate::replay_ui::{ReplayUiState, auto_save_replay_file};
use crate::session::SyncTestRunner;
use crate::solo_modes::{ArcadeState, ComboTrialSession, SurvivalState};
use crate::tournament::{ParticipantControl, TournamentState};
use crate::training::{TrainingState, TrainingUiAction};
use crate::tutorial::TutorialState;
use crate::ui_screens::{
    AppScreen, PendingLaunchMode, SpectatorHudInfo, UiFlowState, UiScreenAction,
};

const ROLLBACK_CHECK_DISTANCE: usize = 4;

/// High-level active execution mode of the KAIROS shell.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SessionMode {
    Local,
    Online,
    Spectating,
    Replay,
    ReplayTakeover,
}

/// Coordinates simulation modes (`Local`, `Online`, `Spectating`, `Replay`, `ReplayTakeover`),
/// in-game tools, mod hot-reload, and replay/desync persistence.
pub struct SessionCoordinator {
    pub runner: SyncTestRunner,
    pub online: OnlineSessionManager,
    pub spectator: Option<SpectatorSession>,
    pub spectator_camera: CameraMode,
    pub net_ui: OnlineUiState,
    pub replay_ui: ReplayUiState,
    pub editor: EditorState,
    pub training: TrainingState,
    pub fighter_select: FighterSelectUi,
    pub ui_flow: UiFlowState,
    pub cpu_p1_enabled: bool,
    pub cpu_p1: CpuController,
    pub cpu_enabled: bool,
    pub cpu_p2: CpuController,
    pub watch_camera: CameraMode,
    pub tournament: Option<TournamentState>,
    pub arcade: Option<ArcadeState>,
    pub survival: Option<SurvivalState>,
    pub combo_trials: Option<ComboTrialSession>,
    pub solo_match_settled: bool,
    pub pending_survival_best_save: Option<u32>,
    pub diagnostics_open: bool,
    pub pack: BaseModPack,
    pub watcher: Option<ModWatcher>,
    pub pending_reload: Option<(bool, bool, Instant)>,
    pub preview_hitbox: Option<Capsule3D>,
    pub saved_on_exit: bool,
    pub tutorial: TutorialState,
    pub round_start_frames: Vec<u32>,
    pub match_replay_saved: bool,
}

impl SessionCoordinator {
    pub fn new(pack: BaseModPack, cfg: SimConfig, replays_dir: PathBuf, reports_dir: PathBuf) -> Result<Self, ggrs::GgrsError> {
        let (logic_hash, logic_mods) =
            compute_logic_mods_hash(&[pack.root_dir.as_path()]).unwrap_or(([0u8; 32], Vec::new()));
        let fighter_select = FighterSelectUi::new(&pack);
        let runner = SyncTestRunner::new(cfg.clone(), ROLLBACK_CHECK_DISTANCE)?;
        let initial_seed = runner.state.seed;
        let online = OnlineSessionManager::new(cfg, initial_seed, logic_hash, logic_mods);
        let prefer_zoner_p1 = fighter_select.p1_id == "kuro";
        let prefer_zoner = fighter_select.p2_id == "kuro";

        let mut ui_flow = UiFlowState::new();
        ui_flow.sync_arena_idx(&pack, &fighter_select.arena_id);

        Ok(Self {
            runner,
            online,
            spectator: None,
            spectator_camera: CameraMode::Broadcast,
            net_ui: OnlineUiState::new(),
            replay_ui: ReplayUiState::new(replays_dir, reports_dir),
            editor: EditorState::new(),
            training: TrainingState::new(),
            fighter_select,
            ui_flow,
            cpu_p1_enabled: false,
            cpu_p1: CpuController::new(0, CpuDifficulty::Normal, prefer_zoner_p1),
            cpu_enabled: false,
            cpu_p2: CpuController::new(1, CpuDifficulty::Normal, prefer_zoner),
            watch_camera: CameraMode::Broadcast,
            tournament: None,
            arcade: None,
            survival: None,
            combo_trials: None,
            solo_match_settled: false,
            pending_survival_best_save: None,
            diagnostics_open: false,
            pack,
            watcher: None,
            pending_reload: None,
            preview_hitbox: None,
            saved_on_exit: false,
            tutorial: TutorialState::new(),
            round_start_frames: vec![0],
            match_replay_saved: false,
        })
    }

    pub fn active_mode(&self) -> SessionMode {
        if self.spectator.is_some() {
            SessionMode::Spectating
        } else if self.online.is_active() {
            SessionMode::Online
        } else if let Some(ref p) = self.replay_ui.player {
            if p.takeover.is_some() {
                SessionMode::ReplayTakeover
            } else {
                SessionMode::Replay
            }
        } else {
            SessionMode::Local
        }
    }

    #[inline]
    pub fn is_online_locked(&self) -> bool {
        is_online_anticheat_locked(self.online.is_active() || self.spectator.is_some())
    }

    pub fn enter_spectator_mode(&mut self, session: SpectatorSession) {
        self.reset_mode_state(false);
        self.spectator = Some(session);
        self.spectator_camera = CameraMode::Broadcast;
        self.ui_flow.enter_screen(AppScreen::InMatch {
            paused: false,
            show_move_list: false,
            move_list_player: 0,
            pause_cursor: 0,
        });
    }

    pub fn leave_spectator_mode(&mut self) {
        self.reset_mode_state(true);
        self.ui_flow.enter_screen(AppScreen::MainMenu);
    }

    /// Cleans all transient per-mode overlays, dummy/save state, solo ladders, and debug toggles
    /// so leaving or switching modes never leaks state into another mode.
    pub fn reset_mode_state(&mut self, reset_sim_to_full_hp: bool) {
        self.editor.open = false;
        self.editor.paused = false;
        self.editor.preview_mode = false;
        self.editor.step_forward_requested = false;
        self.editor.step_back_requested = false;
        self.preview_hitbox = None;

        self.training.open = false;
        self.training.debug_pro_open = false;
        self.training.show_frame_data = false;
        self.training.frame_step_paused = false;
        self.training.frame_step_one = false;
        self.training.slow_mo_scale = 1.0;
        self.training.stop_dummy();
        self.training.saved_state = None;

        self.fighter_select.open = false;
        self.replay_ui.open = false;
        self.replay_ui.show_debug_overlay = false;
        self.net_ui.open = false;
        self.tutorial.stop();

        self.arcade = None;
        self.survival = None;
        self.combo_trials = None;
        self.solo_match_settled = false;
        self.ui_flow.in_tournament_match = false;
        self.ui_flow.reset_match_hud();

        if reset_sim_to_full_hp {
            if self.online.is_active() {
                self.online.disconnect();
            }
            self.spectator = None;
            self.ui_flow.spectator_hud = None;
            self.replay_ui.player = None;
            self.cpu_p1_enabled = false;
            self.cpu_enabled = false;
            let cfg = self.runner.cfg.clone();
            let seed = self.runner.state.seed;
            let fresh = GameState::new_match(&cfg, seed, kairos_sim::MatchRules::sandbox());
            let _ = self.runner.reset_state(fresh);
            self.online.state = GameState::new_match(&cfg, seed, kairos_sim::MatchRules::sandbox());
            self.round_start_frames = vec![0];
            self.match_replay_saved = false;
        }
    }

    /// Closes full-screen Online/Replay browsers when `Esc`/`Back` is pressed before an active match.
    pub fn handle_overlay_back_if_open(&mut self) -> bool {
        if self.net_ui.open && !self.online.is_active() {
            self.reset_mode_state(true);
            self.ui_flow.enter_screen(AppScreen::MainMenu);
            return true;
        }
        if self.replay_ui.open {
            if self.replay_ui.player.is_some() {
                return false;
            }
            self.reset_mode_state(true);
            self.ui_flow.enter_screen(AppScreen::MainMenu);
            return true;
        }
        false
    }

    pub fn start_watcher(&mut self) {
        let watch_root = self
            .pack
            .root_dir
            .parent()
            .unwrap_or(&self.pack.root_dir);
        self.watcher = ModWatcher::new(watch_root).ok();
    }

    pub fn poll_watcher(&mut self, now: Instant) {
        if self.online.is_active() {
            return;
        }
        if let Some(watcher) = &self.watcher {
            let (toml_chg, glb_chg) = watcher.poll_changes();
            if toml_chg || glb_chg {
                let (prev_toml, prev_glb, _) = self.pending_reload.unwrap_or((false, false, now));
                self.pending_reload = Some((prev_toml || toml_chg, prev_glb || glb_chg, now));
            }
        }
    }

    pub fn render_state(&self) -> &GameState {
        if let Some(ref spec) = self.spectator {
            &spec.state
        } else if self.online.is_active() {
            &self.online.state
        } else if let Some(ref p) = self.replay_ui.player {
            &p.current_state
        } else {
            &self.runner.state
        }
    }

    pub fn is_watch_only(&self) -> bool {
        self.active_mode() == SessionMode::Local && self.cpu_p1_enabled && self.cpu_enabled
    }

    pub fn update_ui_visuals(&mut self, dt_secs: f32, p1_max_hp: f32, p2_max_hp: f32) {
        self.ui_flow.active_session_mode = self.active_mode();
        self.ui_flow.watch_mode_active = self.is_watch_only();
        self.ui_flow.watch_cam_key = match self.watch_camera {
            CameraMode::BehindShoulder { player_index: 0 } => "hud.cam_p1",
            CameraMode::BehindShoulder { .. } => "hud.cam_p2",
            CameraMode::Broadcast | CameraMode::FreeOrbit { .. } => "hud.cam_broadcast",
        };
        self.ui_flow.tournament_snapshot = self.tournament.clone();
        self.ui_flow.arcade_snapshot = self.arcade.clone();
        self.ui_flow.survival_snapshot = self.survival.clone();
        self.ui_flow.combo_trial_snapshot = self.combo_trials.clone();
        self.ui_flow.spectator_hud = self.spectator.as_ref().map(|spec| {
            let (sync_key, sync_frame) = match spec.status {
                SpectatorSyncStatus::Buffering { .. } => ("hud.spectator_buffering", 0),
                SpectatorSyncStatus::Synced { last_verified_frame } => {
                    ("hud.spectator_sync_ok", last_verified_frame)
                }
                SpectatorSyncStatus::Desynced { frame, .. } => ("hud.spectator_desync", frame),
            };
            let cam_key = match self.spectator_camera {
                CameraMode::BehindShoulder { player_index: 0 } => "hud.cam_p1",
                CameraMode::BehindShoulder { .. } => "hud.cam_p2",
                CameraMode::Broadcast | CameraMode::FreeOrbit { .. } => "hud.cam_broadcast",
            };
            SpectatorHudInfo {
                room_code: spec.room_code.clone(),
                win_streak: spec.win_streak,
                spectator_count: spec.spectator_count,
                queue_len: spec.queue_len,
                cam_key,
                sync_key,
                sync_frame,
            }
        });
        let state = if let Some(ref spec) = self.spectator {
            &spec.state
        } else if self.online.is_active() {
            &self.online.state
        } else if let Some(ref p) = self.replay_ui.player {
            &p.current_state
        } else {
            &self.runner.state
        };
        self.ui_flow.update_visuals(dt_secs, state, p1_max_hp, p2_max_hp);
    }

    pub fn technical_overlay_open(&self) -> bool {
        self.editor.open
            || self.training.open
            || self.training.debug_pro_open
            || self.replay_ui.open
            || self.net_ui.open
            || self.fighter_select.open
    }

    pub fn camera_mode(&self) -> CameraMode {
        if let Some(cam) = self.ui_flow.override_camera_mode() {
            return cam;
        }
        if self.spectator.is_some() {
            return self.spectator_camera;
        }
        if self.is_watch_only() {
            return self.watch_camera;
        }
        if self.online.is_active() {
            CameraMode::BehindShoulder {
                player_index: self.online.local_player_index(),
            }
        } else if self.replay_ui.player.is_some() {
            self.replay_ui.camera_mode()
        } else {
            CameraMode::BehindShoulder { player_index: 0 }
        }
    }

    pub fn handle_shortcut(
        &mut self,
        shortcut: GlobalShortcut,
        locale: Locale,
        i18n: &I18n,
    ) -> ShortcutOutcome {
        let online_locked = self.is_online_locked();
        let active_mode = self.active_mode();
        let in_main_menu = matches!(self.ui_flow.screen, AppScreen::MainMenu);
        let in_training_match = matches!(self.ui_flow.screen, AppScreen::InMatch { .. })
            && self.ui_flow.launch_mode == PendingLaunchMode::Training
            && active_mode == SessionMode::Local
            && !self.tutorial.active
            && self.combo_trials.is_none();
        let in_replay_match =
            matches!(active_mode, SessionMode::Replay | SessionMode::ReplayTakeover);

        match shortcut {
            GlobalShortcut::Quit => {
                self.save_session_replay_once(locale, i18n);
                return ShortcutOutcome::Exit;
            }
            GlobalShortcut::ToggleEditor if !online_locked && (in_training_match || in_main_menu) => {
                self.editor.open = !self.editor.open;
                if in_main_menu && self.editor.open {
                    self.ui_flow.launch_mode = PendingLaunchMode::Training;
                    self.ui_flow.enter_screen(AppScreen::InMatch {
                        paused: false,
                        show_move_list: false,
                        move_list_player: 0,
                        pause_cursor: 0,
                    });
                }
            }
            GlobalShortcut::ToggleTraining if !online_locked && (in_training_match || in_main_menu) => {
                self.training.open = !self.training.open;
                if in_main_menu && self.training.open {
                    self.ui_flow.launch_mode = PendingLaunchMode::Training;
                    self.ui_flow.enter_screen(AppScreen::InMatch {
                        paused: false,
                        show_move_list: false,
                        move_list_player: 0,
                        pause_cursor: 0,
                    });
                }
            }
            GlobalShortcut::ToggleReplay if !online_locked => {
                if in_training_match
                    && matches!(self.ui_flow.screen, AppScreen::InMatch { paused: false, .. })
                    && !self.training.open
                {
                    self.training.loop_playback = true;
                    self.training.toggle_playback();
                } else if in_main_menu || self.replay_ui.open {
                    self.replay_ui.open = !self.replay_ui.open;
                    if in_main_menu && self.replay_ui.open {
                        self.ui_flow.enter_screen(AppScreen::InMatch {
                            paused: false,
                            show_move_list: false,
                            move_list_player: 0,
                            pause_cursor: 0,
                        });
                    } else if !self.replay_ui.open {
                        self.reset_mode_state(true);
                        self.ui_flow.enter_screen(AppScreen::MainMenu);
                    }
                }
            }
            GlobalShortcut::ToggleOnline if in_main_menu || self.net_ui.open => {
                self.net_ui.open = !self.net_ui.open;
                if in_main_menu && self.net_ui.open {
                    self.ui_flow.enter_screen(AppScreen::InMatch {
                        paused: false,
                        show_move_list: false,
                        move_list_player: 0,
                        pause_cursor: 0,
                    });
                } else if !self.net_ui.open && !self.online.is_active() {
                    self.reset_mode_state(true);
                    self.ui_flow.enter_screen(AppScreen::MainMenu);
                }
            }
            GlobalShortcut::ToggleFighterSelect if !online_locked => {
                if in_training_match
                    && matches!(self.ui_flow.screen, AppScreen::InMatch { paused: false, .. })
                    && !self.training.open
                {
                    self.training.toggle_record();
                } else if in_main_menu || (!self.ui_flow.in_tournament_match && active_mode == SessionMode::Local) {
                    self.ui_flow.sync_arena_idx(&self.pack, &self.fighter_select.arena_id);
                    self.ui_flow.open_character_select(
                        &self.pack,
                        &self.fighter_select.p1_id,
                        &self.fighter_select.p2_id,
                        PendingLaunchMode::LocalVersus,
                    );
                }
            }
            GlobalShortcut::SaveState if !online_locked && in_training_match => {
                self.training.save_state(&self.runner.state, locale, i18n);
            }
            GlobalShortcut::LoadStateOrReturnTakeover
                if !online_locked && (in_replay_match || in_training_match) =>
            {
                if let Some(player) = &mut self.replay_ui.player
                    && player.return_to_paused_frame()
                {
                    return ShortcutOutcome::None;
                }
                if in_training_match
                    && let Some(restored) = self.training.load_state(locale, i18n)
                {
                    let _ = self.runner.reset_state(restored);
                }
            }
            GlobalShortcut::ToggleDebugPro
                if !online_locked
                    && (in_training_match
                        || in_replay_match
                        || (active_mode == SessionMode::Local
                            && self.ui_flow.launch_mode == PendingLaunchMode::LocalVersus)) =>
            {
                self.training.debug_pro_open = !self.training.debug_pro_open;
                self.replay_ui.show_debug_overlay = self.training.debug_pro_open;
            }
            GlobalShortcut::ToggleFrameStepPause
                if !online_locked && (in_training_match || in_replay_match) =>
            {
                if let Some(player) = &mut self.replay_ui.player {
                    player.paused = !player.paused;
                } else {
                    self.training.frame_step_paused = !self.training.frame_step_paused;
                }
            }
            GlobalShortcut::FrameStepOne
                if !online_locked && (in_training_match || in_replay_match) =>
            {
                if let Some(player) = &mut self.replay_ui.player {
                    player.step_forward_one();
                } else {
                    self.training.frame_step_paused = true;
                    self.training.frame_step_one = true;
                }
            }
            GlobalShortcut::CycleSlowMo if !online_locked && in_training_match => {
                self.training.slow_mo_scale = if self.training.slow_mo_scale > 0.75 {
                    0.5
                } else if self.training.slow_mo_scale > 0.35 {
                    0.25
                } else {
                    1.0
                };
            }
            GlobalShortcut::CycleLocale => {
                return ShortcutOutcome::CycleLocale;
            }
            _ => {}
        }
        ShortcutOutcome::None
    }

    pub fn step_simulation_one_frame(
        &mut self,
        mut inputs: [RawInput; 2],
        locale: Locale,
        i18n: &I18n,
    ) -> Vec<SimEvent> {
        match self.active_mode() {
            SessionMode::Online => {
                let events = self.online.poll_and_step(inputs[0]);
                if let Some(desync) = self.online.detected_desync.take() {
                    let tag = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs().to_string())
                        .unwrap_or_else(|_| "0".into());
                    let _ = export_desync_report(
                        &self.replay_ui.reports_dir,
                        &tag,
                        DesyncReportInput {
                            engine_version: ENGINE_PROTOCOL_VERSION,
                            mod_api_version: self.pack.manifest.mod_api as u16,
                            seed: self.online.state.seed,
                            desync_frame: desync.frame.max(0) as u32,
                            local_checksum: Some(desync.local_checksum),
                            remote_checksum: Some(desync.remote_checksum),
                            logic_mods: &self.online.logic_mods,
                            inputs: &self.online.recorded_inputs,
                        },
                    );
                }
                events
            }
            SessionMode::Spectating => {
                if let Some(spec) = &mut self.spectator {
                    spec.step_one_frame().unwrap_or_default()
                } else {
                    Vec::new()
                }
            }
            SessionMode::Replay => {
                if let Some(player) = &mut self.replay_ui.player {
                    player.step_playback();
                }
                Vec::new()
            }
            SessionMode::ReplayTakeover => {
                if let Some(player) = &mut self.replay_ui.player {
                    player.step_takeover(inputs[0]);
                }
                Vec::new()
            }
            SessionMode::Local => {
                if !self.cpu_p1_enabled {
                    self.training.record_p1_input(inputs[0]);
                }
                if self.cpu_p1_enabled {
                    inputs[0] = self.cpu_p1.decide_input(&self.runner.state, &self.runner.cfg);
                }
                if self.tutorial.active {
                    inputs[1] = self.tutorial.dummy_input();
                    self.tutorial
                        .prepare_state_for_lesson(&mut self.runner.state, &self.runner.cfg);
                } else if self.cpu_enabled {
                    inputs[1] = self.cpu_p2.decide_input(&self.runner.state, &self.runner.cfg);
                } else if !self.cpu_p1_enabled {
                    let recording = matches!(
                        self.training.mode,
                        crate::training::DummyMode::Recording { .. }
                    );
                    if recording && inputs[1] == RawInput::NONE {
                        let p1_for_p2 = inputs[0];
                        inputs[0] = RawInput::NONE;
                        inputs[1] = self.training.resolve_p2_input(p1_for_p2);
                    } else {
                        inputs[1] = self.training.resolve_p2_input(inputs[1]);
                    }
                }
                if let Some(ref trials) = self.combo_trials
                    && trials.trial_idx == 3
                    && self.runner.state.fighters[0].state.is_neutral()
                    && self.runner.state.fighters[0].kairos_meter < kairos_sim::MAX_KAIROS_METER
                {
                    let mut st = self.runner.state.clone();
                    st.fighters[0].kairos_meter = kairos_sim::MAX_KAIROS_METER;
                    let _ = self.runner.reset_state(st);
                }
                let events = self.runner.step(inputs).unwrap_or_else(|err| {
                    panic!(
                        "{}",
                        i18n.format(locale, "errors.desync_detected", &[("err", &err.to_string())])
                    )
                });
                if self.tutorial.active {
                    self.tutorial
                        .observe_step(inputs[0], &self.runner.state, &events);
                }
                if let Some(ref mut trials) = self.combo_trials {
                    trials.observe_step(&self.runner.state, &self.runner.cfg, &events);
                }
                self.training.observe_events(&events, &self.runner.state);
                self.training
                    .observe_frame(&self.runner.state, &self.runner.cfg);
                for ev in &events {
                    match ev.kind {
                        SimEventKind::RoundStart { .. } => {
                            if !self.round_start_frames.contains(&ev.frame) {
                                self.round_start_frames.push(ev.frame);
                            }
                        }
                        SimEventKind::MatchOver {
                            winner,
                            p1_rounds,
                            p2_rounds,
                        } => {
                            if !self.solo_match_settled {
                                self.solo_match_settled = true;
                                if let Some(ref mut surv) = self.survival
                                    && !surv.game_over
                                {
                                    if winner == Some(0) {
                                        let best = surv.record_win(
                                            self.runner.state.fighters[0].hp,
                                            self.runner.cfg.fighters[0].max_hp,
                                        );
                                        self.pending_survival_best_save = Some(best);
                                    } else {
                                        surv.record_loss();
                                    }
                                }
                            }
                            if !self.match_replay_saved
                                && !self.tutorial.active
                                && !self.training.show_frame_data
                                && self.combo_trials.is_none()
                                && auto_save_replay_file(
                                    &self.replay_ui.replays_dir,
                                    self.runner.state.seed,
                                    self.online.logic_mods.clone(),
                                    self.runner.recorded_inputs.clone(),
                                    &self.fighter_select.p1_id,
                                    &self.fighter_select.p2_id,
                                    &self.fighter_select.arena_id,
                                    winner.map(usize::from),
                                    p1_rounds,
                                    p2_rounds,
                                    self.round_start_frames.clone(),
                                )
                                .is_some()
                            {
                                self.match_replay_saved = true;
                                self.replay_ui.refresh_list();
                            }
                        }
                        _ => {}
                    }
                }
                events
            }
        }
    }

    pub fn apply_training_action(
        &mut self,
        action: TrainingUiAction,
        locale: Locale,
        i18n: &I18n,
    ) {
        if self.is_online_locked() {
            return;
        }
        match action {
            TrainingUiAction::SaveState => {
                self.training.save_state(&self.runner.state, locale, i18n);
            }
            TrainingUiAction::LoadState => {
                if let Some(restored) = self.training.load_state(locale, i18n) {
                    let _ = self.runner.reset_state(restored);
                }
            }
            TrainingUiAction::None => {}
        }
    }

    pub fn apply_fighter_matchup(
        &mut self,
        renderer: Option<&mut WireframeRenderer>,
        locale: Locale,
        i18n: &I18n,
    ) {
        self.apply_fighter_matchup_with_rules(
            renderer,
            locale,
            i18n,
            kairos_sim::MatchRules::sandbox(),
        );
    }

    pub fn apply_fighter_matchup_with_rules(
        &mut self,
        renderer: Option<&mut WireframeRenderer>,
        locale: Locale,
        i18n: &I18n,
        rules: kairos_sim::MatchRules,
    ) {
        if self.is_online_locked() {
            return;
        }
        match self.pack.to_sim_config_with_arena(
            &self.fighter_select.p1_id,
            &self.fighter_select.p2_id,
            &self.fighter_select.arena_id,
        ) {
            Ok(cfg) => {
                let seed = self.runner.state.seed;
                let fresh = GameState::new_match(&cfg, seed, rules);
                self.runner.cfg = cfg.clone();
                let _ = self.runner.reset_state(fresh);
                self.online.cfg = cfg;
                self.round_start_frames = vec![0];
                self.match_replay_saved = false;
                if let Some(renderer) = renderer {
                    for (slot, fid) in [&self.fighter_select.p1_id, &self.fighter_select.p2_id]
                        .into_iter()
                        .enumerate()
                    {
                        if let Some(glb) = self.pack.model_glb_path_for(fid)
                            && glb.is_file()
                            && let Err(err) = renderer.reload_fighter_model(slot, &glb)
                        {
                            eprintln!(
                                "{}",
                                i18n.format(
                                    locale,
                                    "errors.model_reload_err",
                                    &[("err", &err.to_string())]
                                )
                            );
                        }
                    }
                    renderer.apply_vfx_config(
                        self.pack
                            .effective_vfx_for(Some(&self.fighter_select.p1_id)),
                    );
                }
            }
            Err(err) => {
                eprintln!(
                    "{}",
                    i18n.format(locale, "errors.arena_invalid", &[("err", &err.to_string())])
                );
            }
        }
    }

    pub fn process_hot_reload(
        &mut self,
        toml_changed: bool,
        glb_changed: bool,
        mut renderer: Option<&mut WireframeRenderer>,
        locale: Locale,
        i18n: &I18n,
    ) -> bool {
        let mut title_dirty = false;
        if toml_changed {
            match BaseModPack::load_from_dir(&self.pack.root_dir) {
                Ok(new_pack) => match new_pack
                    .to_sim_config_for(&self.fighter_select.p1_id, &self.fighter_select.p2_id)
                {
                    Ok(cfg) => {
                        self.pack = new_pack;
                        self.runner.cfg = cfg.clone();
                        self.online.cfg = cfg;
                        if let Some(r) = renderer.as_deref_mut() {
                            r.apply_vfx_config(
                                self.pack
                                    .effective_vfx_for(Some(&self.fighter_select.p1_id)),
                            );
                        }
                        if let Ok((h, mods)) =
                            compute_logic_mods_hash(&[self.pack.root_dir.as_path()])
                        {
                            self.online.logic_hash = h;
                            self.online.logic_mods = mods;
                        }
                        title_dirty = true;
                        let msg = i18n.get(locale, "app.hot_reloaded_toml").to_owned();
                        self.editor.status_msg = Some(msg.clone());
                        println!("{msg}");
                    }
                    Err(err) => {
                        let msg = i18n.format(
                            locale,
                            "errors.arena_invalid",
                            &[("err", &err.to_string())],
                        );
                        self.editor.status_msg = Some(msg.clone());
                        eprintln!("{msg}");
                    }
                },
                Err(err) => {
                    let msg = i18n.format(locale, "errors.mod_load", &[("err", &err.to_string())]);
                    self.editor.status_msg = Some(msg.clone());
                    eprintln!("{msg}");
                }
            }
        }

        if glb_changed {
            match self.pack.rebake_model(&BudgetConfig::default()) {
                Ok(_) => {
                    if let Ok(cfg) = self
                        .pack
                        .to_sim_config_for(&self.fighter_select.p1_id, &self.fighter_select.p2_id)
                    {
                        self.runner.cfg = cfg.clone();
                        self.online.cfg = cfg;
                    }
                    if let Ok((h, mods)) = compute_logic_mods_hash(&[self.pack.root_dir.as_path()])
                    {
                        self.online.logic_hash = h;
                        self.online.logic_mods = mods;
                    }
                    let glb_path = self.pack.model_glb_path();
                    if let Some(renderer) = renderer
                        && glb_path.is_file()
                        && let Err(err) = renderer.reload_model(&glb_path)
                    {
                        let msg = i18n.format(
                            locale,
                            "errors.model_reload_err",
                            &[("err", &err.to_string())],
                        );
                        self.editor.status_msg = Some(msg.clone());
                        eprintln!("{msg}");
                        return title_dirty;
                    }
                    let msg = i18n.get(locale, "app.hot_reloaded_glb").to_owned();
                    self.editor.status_msg = Some(msg.clone());
                    println!("{msg}");
                }
                Err(err) => {
                    let msg = i18n.format(locale, "errors.bake_err", &[("err", &err.to_string())]);
                    self.editor.status_msg = Some(msg.clone());
                    eprintln!("{msg}");
                }
            }
        }

        title_dirty
    }

    pub fn apply_ui_actions(
        &mut self,
        mut renderer: Option<&mut WireframeRenderer>,
        locale: Locale,
        i18n: &I18n,
    ) -> UiActionBatch {
        let actions = self.ui_flow.drain_actions();
        let mut batch = UiActionBatch {
            survival_best_streak: self.pending_survival_best_save.take(),
            ..UiActionBatch::default()
        };
        for action in actions {
            match action {
                UiScreenAction::None => {}
                UiScreenAction::PreviewMatchup {
                    p1_id,
                    p2_id,
                    arena_id,
                } => {
                    self.fighter_select.p1_id = p1_id;
                    self.fighter_select.p2_id = p2_id;
                    self.fighter_select.arena_id = arena_id;
                    self.apply_fighter_matchup(renderer.as_deref_mut(), locale, i18n);
                    batch.title_dirty = true;
                    batch.audio_reload = true;
                }
                UiScreenAction::EnterMatch {
                    p1_id,
                    mut p2_id,
                    arena_id,
                    rules_preset,
                    launch_mode,
                    mut cpu_difficulty,
                } => {
                    self.reset_mode_state(false);
                    self.spectator = None;
                    self.replay_ui.player = None;
                    let is_tutorial = launch_mode == PendingLaunchMode::Tutorial;
                    let is_trials = launch_mode == PendingLaunchMode::ComboTrials;
                    let is_arcade = launch_mode == PendingLaunchMode::Arcade;
                    let is_survival = launch_mode == PendingLaunchMode::Survival;
                    let training = launch_mode == PendingLaunchMode::Training || is_tutorial || is_trials;
                    let cpu_p1 = launch_mode == PendingLaunchMode::CpuVsCpu;
                    let cpu_p2 = matches!(
                        launch_mode,
                        PendingLaunchMode::CpuVersus
                            | PendingLaunchMode::CpuVsCpu
                            | PendingLaunchMode::Arcade
                            | PendingLaunchMode::Survival
                    );
                    let mut cpu_profile_p2 = self.ui_flow.cpu_profile;

                    if is_arcade {
                        let arcade = ArcadeState::new(&p1_id);
                        if let Some(stage) = arcade.current_stage() {
                            p2_id = stage.opponent_id.clone();
                            cpu_difficulty = stage.difficulty;
                            cpu_profile_p2 = stage.profile;
                        }
                        self.arcade = Some(arcade);
                        self.survival = None;
                        self.combo_trials = None;
                    } else if is_survival {
                        let surv = SurvivalState::new(&p1_id, self.ui_flow.survival_best_streak);
                        let (opp, diff, prof) = surv.current_opponent();
                        p2_id = opp;
                        cpu_difficulty = diff;
                        cpu_profile_p2 = prof;
                        self.survival = Some(surv);
                        self.arcade = None;
                        self.combo_trials = None;
                    } else if is_trials {
                        self.combo_trials = Some(ComboTrialSession::new(&p1_id));
                        self.arcade = None;
                        self.survival = None;
                    } else {
                        self.arcade = None;
                        self.survival = None;
                        self.combo_trials = None;
                    }

                    let prefer_zoner_p1 = p1_id == "kuro" || p1_id == "vex";
                    let prefer_zoner = p2_id == "kuro" || p2_id == "vex";
                    self.fighter_select.p1_id = p1_id;
                    self.fighter_select.p2_id = p2_id;
                    self.fighter_select.arena_id = arena_id;
                    self.fighter_select.rules_preset = rules_preset;
                    self.fighter_select.open = false;
                    self.editor.open = false;
                    self.replay_ui.open = false;
                    self.net_ui.open = false;
                    self.solo_match_settled = false;
                    self.cpu_p1_enabled = cpu_p1;
                    self.cpu_p1 = CpuController::new(0, cpu_difficulty, prefer_zoner_p1);
                    self.cpu_enabled = cpu_p2;
                    self.cpu_p2 = CpuController::new(1, cpu_difficulty, prefer_zoner)
                        .with_profile(cpu_profile_p2);
                    if is_tutorial {
                        self.tutorial.start();
                    } else {
                        self.tutorial.stop();
                    }
                    // Entering Training Mode drops straight into active arena combat with Frame Data HUD
                    // visible; `F2` toggles the interactive Dummy/Save-State configuration panel.
                    self.training.open = false;
                    self.training.show_frame_data = training && !is_trials;
                    let rules = if training {
                        kairos_sim::MatchRules::training()
                    } else if is_survival {
                        let mut r = rules_preset.to_match_rules(&self.pack);
                        r.rounds_to_win = 1;
                        r
                    } else {
                        rules_preset.to_match_rules(&self.pack)
                    };
                    self.apply_fighter_matchup_with_rules(
                        renderer.as_deref_mut(),
                        locale,
                        i18n,
                        rules,
                    );
                    self.cpu_p1.reset();
                    self.cpu_p2.reset();
                    self.ui_flow.reset_match_hud();
                    batch.title_dirty = true;
                    batch.match_started = true;
                    batch.audio_reload = true;
                }
                UiScreenAction::StartTournament {
                    size,
                    human_slots,
                    difficulty,
                } => {
                    let fighters = self.pack.fighter_ids();
                    let t = TournamentState::generate(
                        &fighters,
                        size,
                        human_slots,
                        difficulty,
                        self.runner.state.seed,
                    );
                    self.ui_flow.tournament_snapshot = Some(t.clone());
                    self.tournament = Some(t);
                    self.ui_flow.in_tournament_match = false;
                    self.ui_flow.enter_screen(AppScreen::TournamentBracket { cursor: 0 });
                }
                UiScreenAction::LaunchTournamentNextMatch => {
                    if let Some(pair) = self
                        .tournament
                        .as_ref()
                        .and_then(|t| t.active_pair())
                        .map(|(_, p1, p2)| (p1.clone(), p2.clone()))
                    {
                        let (p1, p2) = pair;
                        let p1_cpu = match p1.control {
                            ParticipantControl::Cpu(d) => Some(d),
                            ParticipantControl::Human => None,
                        };
                        let p2_cpu = match p2.control {
                            ParticipantControl::Cpu(d) => Some(d),
                            ParticipantControl::Human => None,
                        };
                        self.fighter_select.p1_id = p1.fighter_id.clone();
                        self.fighter_select.p2_id = p2.fighter_id.clone();
                        self.reset_mode_state(false);
                        self.replay_ui.player = None;

                        self.cpu_p1_enabled = p1_cpu.is_some();
                        self.cpu_p1 = CpuController::new(
                            0,
                            p1_cpu.unwrap_or(CpuDifficulty::Normal),
                            p1.fighter_id == "kuro",
                        );
                        self.cpu_enabled = p2_cpu.is_some();
                        self.cpu_p2 = CpuController::new(
                            1,
                            p2_cpu.unwrap_or(CpuDifficulty::Normal),
                            p2.fighter_id == "kuro",
                        );
                        self.ui_flow.launch_mode = match (p1_cpu.is_some(), p2_cpu.is_some()) {
                            (true, true) => PendingLaunchMode::CpuVsCpu,
                            (false, false) => PendingLaunchMode::LocalVersus,
                            _ => PendingLaunchMode::CpuVersus,
                        };
                        self.ui_flow.in_tournament_match = true;
                        self.ui_flow.enter_screen(AppScreen::InMatch {
                            paused: false,
                            show_move_list: false,
                            move_list_player: 0,
                            pause_cursor: 0,
                        });
                        self.apply_fighter_matchup_with_rules(
                            renderer.as_deref_mut(),
                            locale,
                            i18n,
                            kairos_sim::MatchRules::standard_bo3(),
                        );
                        self.cpu_p1.reset();
                        self.cpu_p2.reset();
                        self.ui_flow.reset_match_hud();
                        batch.title_dirty = true;
                        batch.match_started = true;
                        batch.audio_reload = true;
                    }
                }
                UiScreenAction::AdvanceTournamentMatch { winner_side } => {
                    if let Some(t) = &mut self.tournament {
                        t.record_active_winner(winner_side);
                        self.ui_flow.tournament_snapshot = Some(t.clone());
                    }
                    self.cpu_p1_enabled = false;
                    self.cpu_enabled = false;
                    self.ui_flow.in_tournament_match = false;
                    self.ui_flow.enter_screen(AppScreen::TournamentBracket { cursor: 0 });
                }
                UiScreenAction::Rematch => {
                    let seed = self.runner.state.seed.wrapping_add(1);
                    let cfg = self.runner.cfg.clone();
                    let rules = self.runner.state.rules;
                    let fresh = GameState::new_match(&cfg, seed, rules);
                    let _ = self.runner.reset_state(fresh);
                    self.round_start_frames = vec![0];
                    self.match_replay_saved = false;
                    self.solo_match_settled = false;
                    self.cpu_p1.reset();
                    self.cpu_p2.reset();
                    self.ui_flow.reset_match_hud();
                    batch.match_started = true;
                }
                UiScreenAction::AdvanceSoloNext { winner_side } => {
                    if let Some(ref mut arcade) = self.arcade {
                        arcade.record_match_result(winner_side);
                        if arcade.completed || arcade.failed {
                            let p1_id = arcade.fighter_id.clone();
                            *arcade = ArcadeState::new(&p1_id);
                        }
                        if let Some(stage) = arcade.current_stage().cloned() {
                            self.fighter_select.p2_id = stage.opponent_id;
                            let prefer_zoner =
                                self.fighter_select.p2_id == "kuro" || self.fighter_select.p2_id == "vex";
                            self.cpu_enabled = true;
                            self.cpu_p2 =
                                CpuController::new(1, stage.difficulty, prefer_zoner)
                                    .with_profile(stage.profile);
                            self.solo_match_settled = false;
                            let rules = kairos_sim::MatchRules::standard_bo3();
                            self.apply_fighter_matchup_with_rules(
                                renderer.as_deref_mut(),
                                locale,
                                i18n,
                                rules,
                            );
                            self.cpu_p2.reset();
                            self.ui_flow.reset_match_hud();
                            batch.title_dirty = true;
                            batch.match_started = true;
                            batch.audio_reload = true;
                        }
                    } else if let Some(ref mut surv) = self.survival {
                        if surv.game_over {
                            let p1_id = surv.fighter_id.clone();
                            *surv = SurvivalState::new(&p1_id, self.ui_flow.survival_best_streak);
                        }
                        let (opp, diff, prof) = surv.current_opponent();
                        let carry_hp = surv.current_hp_carry;
                        self.fighter_select.p2_id = opp;
                        let prefer_zoner =
                            self.fighter_select.p2_id == "kuro" || self.fighter_select.p2_id == "vex";
                        self.cpu_enabled = true;
                        self.cpu_p2 = CpuController::new(1, diff, prefer_zoner).with_profile(prof);
                        self.solo_match_settled = false;
                        let mut rules = kairos_sim::MatchRules::standard_bo3();
                        rules.rounds_to_win = 1;
                        self.apply_fighter_matchup_with_rules(
                            renderer.as_deref_mut(),
                            locale,
                            i18n,
                            rules,
                        );
                        if let Some(hp) = carry_hp {
                            let mut st = self.runner.state.clone();
                            let eff_max = st.effective_max_hp(&self.runner.cfg, 0);
                            st.fighters[0].hp = hp.clamp(1, eff_max);
                            let _ = self.runner.reset_state(st);
                        }
                        self.cpu_p2.reset();
                        self.ui_flow.reset_match_hud();
                        batch.title_dirty = true;
                        batch.match_started = true;
                        batch.audio_reload = true;
                    }
                }
                UiScreenAction::SoloNextTrial => {
                    if let Some(ref mut trials) = self.combo_trials {
                        trials.next_trial();
                        let seed = self.runner.state.seed.wrapping_add(1);
                        let cfg = self.runner.cfg.clone();
                        let mut fresh = GameState::new_match(&cfg, seed, kairos_sim::MatchRules::training());
                        if trials.trial_idx == 3 {
                            fresh.fighters[0].kairos_meter = kairos_sim::MAX_KAIROS_METER;
                        }
                        let _ = self.runner.reset_state(fresh);
                    }
                }
                UiScreenAction::SoloPrevTrial => {
                    if let Some(ref mut trials) = self.combo_trials {
                        trials.prev_trial();
                        let seed = self.runner.state.seed.wrapping_add(1);
                        let cfg = self.runner.cfg.clone();
                        let mut fresh = GameState::new_match(&cfg, seed, kairos_sim::MatchRules::training());
                        if trials.trial_idx == 3 {
                            fresh.fighters[0].kairos_meter = kairos_sim::MAX_KAIROS_METER;
                        }
                        let _ = self.runner.reset_state(fresh);
                    }
                }
                UiScreenAction::OpenOnlineLobby => {
                    self.reset_mode_state(false);
                    self.replay_ui.player = None;
                    self.net_ui.open = true;
                }
                UiScreenAction::OpenReplays => {
                    self.reset_mode_state(false);
                    self.replay_ui.refresh_list();
                    self.replay_ui.open = true;
                }
                UiScreenAction::ReturnToMainMenu | UiScreenAction::LeaveOnlineRoom => {
                    self.reset_mode_state(true);
                    batch.title_dirty = true;
                }
                UiScreenAction::OpenTrainingOptions => {
                    if !self.is_online_locked() {
                        self.training.open = true;
                    }
                }
                UiScreenAction::SaveSettings => {
                    batch.save_settings = true;
                }
                UiScreenAction::SaveSettingsSilent => {
                    batch.save_settings_silent = true;
                }
                UiScreenAction::SaveControls => {
                    batch.save_controls = true;
                }
                UiScreenAction::SaveControlsSilent => {
                    batch.save_controls_silent = true;
                }
                UiScreenAction::TestRumble => {
                    batch.test_rumble = true;
                }
                UiScreenAction::CycleLocale => {
                    batch.outcome = ShortcutOutcome::CycleLocale;
                }
                UiScreenAction::ExitApp => {
                    self.save_session_replay_once(locale, i18n);
                    batch.outcome = ShortcutOutcome::Exit;
                }
            }
        }
        batch
    }

    pub fn save_session_replay_once(&mut self, locale: Locale, i18n: &I18n) {
        if self.saved_on_exit {
            return;
        }
        self.saved_on_exit = true;
        let (seed, inputs) = if !self.online.recorded_inputs.is_empty() {
            (self.online.state.seed, self.online.recorded_inputs.clone())
        } else {
            (self.runner.state.seed, self.runner.recorded_inputs.clone())
        };
        if let Some(path) = auto_save_replay_file(
            &self.replay_ui.replays_dir,
            seed,
            self.online.logic_mods.clone(),
            inputs,
            &self.fighter_select.p1_id,
            &self.fighter_select.p2_id,
            &self.fighter_select.arena_id,
            None,
            0,
            0,
            self.round_start_frames.clone(),
        ) {
            println!(
                "{}",
                i18n.format(
                    locale,
                    "replay.saved_auto",
                    &[("path", &path.display().to_string())]
                )
            );
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum ShortcutOutcome {
    #[default]
    None,
    Exit,
    CycleLocale,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct UiActionBatch {
    pub outcome: ShortcutOutcome,
    pub title_dirty: bool,
    pub save_settings: bool,
    pub save_settings_silent: bool,
    pub save_controls: bool,
    pub save_controls_silent: bool,
    pub test_rumble: bool,
    pub match_started: bool,
    pub audio_reload: bool,
    pub survival_best_streak: Option<u32>,
}
