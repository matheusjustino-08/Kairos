use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use kairos_mod::{BaseModPack, TriggerButton, TriggerContext};
use kairos_render::camera::CameraMode;
use kairos_sim::{CpuDifficulty, CpuProfile, GameState, SimEvent, SimEventKind};

use crate::solo_modes::{ArcadeState, ComboTrialSession, SurvivalState};

use crate::fighter_select::RulesPreset;
use crate::i18n::{I18n, Locale};
use crate::input_router::NavAction;
use crate::mode::SessionMode;
use crate::settings::{AppSettings, ControlAction, ControlsConfig, InputBinding};
use crate::tournament::{BracketSize, ParticipantControl, TournamentState};
use crate::ui_theme::{
    BG_PANEL, BG_PANEL_ELEVATED, BG_VOID, DANGER_RED, GUARD_AMBER, HAIRLINE, HAIRLINE_BRIGHT,
    P1_DEFAULT_ACCENT, P2_DEFAULT_ACCENT, SIGNAL_ACCENT, STAMINA_CYAN, TEXT_DARK, TEXT_MUTED,
    TEXT_PRIMARY, approach_exp, color_from_rgb, compute_ui_scale, ease_out_expo, font_body,
    font_display, font_mono, with_alpha,
};
use crate::ui_widgets::{
    draw_chamfered_rect, draw_fighter_emblem, draw_footer_hints, draw_health_bar,
    draw_keybind_row, draw_menu_button, draw_poster_nav_item, draw_rating_bar, draw_resource_bar,
    draw_slider_row, draw_stepper_row, draw_toggle_row, draw_vignette_scrim, fullscreen_overlay_area,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PendingLaunchMode {
    CpuVersus,
    Arcade,
    Survival,
    ComboTrials,
    CpuVsCpu,
    LocalVersus,
    Tutorial,
    Training,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AppScreen {
    MainMenu,
    CharacterSelect {
        p1_idx: usize,
        p2_idx: usize,
        p1_ready: bool,
        p2_ready: bool,
        active_slot: usize,
    },
    TournamentSetup {
        size: BracketSize,
        human_slots: usize,
        difficulty: CpuDifficulty,
        cursor: usize,
    },
    TournamentBracket {
        cursor: usize,
    },
    Settings {
        return_to_match: bool,
        tab: usize,
        row_cursor: usize,
        awaiting_rebind: Option<ControlAction>,
    },
    InMatch {
        paused: bool,
        show_move_list: bool,
        move_list_player: usize,
        pause_cursor: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiScreenAction {
    None,
    PreviewMatchup {
        p1_id: String,
        p2_id: String,
        arena_id: String,
    },
    EnterMatch {
        p1_id: String,
        p2_id: String,
        arena_id: String,
        rules_preset: RulesPreset,
        launch_mode: PendingLaunchMode,
        cpu_difficulty: CpuDifficulty,
    },
    StartTournament {
        size: BracketSize,
        human_slots: usize,
        difficulty: CpuDifficulty,
    },
    LaunchTournamentNextMatch,
    AdvanceTournamentMatch {
        winner_side: Option<usize>,
    },
    AdvanceSoloNext {
        winner_side: Option<usize>,
    },
    SoloNextTrial,
    SoloPrevTrial,
    OpenOnlineLobby,
    OpenReplays,
    Rematch,
    ReturnToMainMenu,
    LeaveOnlineRoom,
    OpenTrainingOptions,
    SaveSettings,
    SaveSettingsSilent,
    SaveControls,
    SaveControlsSilent,
    TestRumble,
    CycleLocale,
    ExitApp,
}

/// Unified pause menu entries shared across keyboard, gamepad, and pointer rendering.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PauseAction {
    Resume,
    TrainingOptions,
    Rematch,
    MoveList,
    ChangeFighters,
    Settings,
    MainMenu,
    LeaveRoom,
}

/// Manages screen state machine, explicit keyboard/gamepad focus indices, and 60 FPS UI animations.
pub struct DiagnosticsOverlayData<'a> {
    pub session_mode: SessionMode,
    pub paused: bool,
    pub window_focused: bool,
    pub cursor_grabbed: bool,
    pub cursor_locked_native: bool,
    pub egui_wants_pointer: bool,
    pub egui_wants_kb: bool,
    pub raw_mouse_delta: (f64, f64),
    pub camera_yaw_deg: f32,
    pub camera_pitch_deg: f32,
    pub held_wasd: [bool; 4],
    pub p1_raw: kairos_sim::RawInput,
    pub state: &'a GameState,
    pub cfg: &'a kairos_sim::SimConfig,
    pub p1_anim_track: &'a str,
}

impl DiagnosticsOverlayData<'_> {
    pub fn lines(&self) -> Vec<String> {
        let p1 = &self.state.fighters[0];
        let p2 = &self.state.fighters[1];
        let clean = self.p1_raw.clean_socd();
        let active_move = match p1.state {
            kairos_sim::FighterState::Attack { move_id, .. } => self
                .cfg
                .fighter_move(0, move_id)
                .map(|m| m.anim_name().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("#{move_id}")),
            _ => "-".to_owned(),
        };
        let p2_hitstun = match p2.state {
            kairos_sim::FighterState::Hitstun { remaining }
            | kairos_sim::FighterState::Blockstun { remaining }
            | kairos_sim::FighterState::GuardBreak { remaining }
            | kairos_sim::FighterState::Knockdown { remaining }
            | kairos_sim::FighterState::Thrown { remaining, .. } => remaining,
            _ => 0,
        };
        let f2f = |v: kairos_math::Fix| (v.to_bits() as f32) / 65536.0;
        let wasd_str = format!(
            "{}{}{}{}",
            if self.held_wasd[0] { "W" } else { "-" },
            if self.held_wasd[1] { "A" } else { "-" },
            if self.held_wasd[2] { "S" } else { "-" },
            if self.held_wasd[3] { "D" } else { "-" },
        );
        vec![
            format!(
                "SessionMode={:?} paused={} focus={} grab={} (locked={})",
                self.session_mode,
                self.paused,
                self.window_focused,
                self.cursor_grabbed,
                self.cursor_locked_native
            ),
            format!(
                "egui_wants_pointer={} egui_wants_kb={} frame={}",
                self.egui_wants_pointer, self.egui_wants_kb, self.state.frame
            ),
            format!(
                "raw_mouse_delta=({:.1}, {:.1}) cam_yaw={:.1}° cam_pitch={:.1}°",
                self.raw_mouse_delta.0,
                self.raw_mouse_delta.1,
                self.camera_yaw_deg,
                self.camera_pitch_deg
            ),
            format!(
                "WASD=[{}] -> move=({:+}, {:+}) yaw_step={} buttons=0x{:04X}",
                wasd_str,
                clean.right_axis(),
                clean.forward_axis(),
                self.p1_raw.yaw_step(),
                self.p1_raw.0 & 0x0FFF
            ),
            format!(
                "P1 pos=({:.2}, {:.2}, {:.2}) vel=({:.2}, {:.2}, {:.2}) hp={}",
                f2f(p1.pos.x),
                f2f(p1.pos.y),
                f2f(p1.pos.z),
                f2f(p1.vel.x),
                f2f(p1.vel.y),
                f2f(p1.vel.z),
                p1.hp
            ),
            format!(
                "P1 state={:?} move={} anim={}",
                p1.state, active_move, self.p1_anim_track
            ),
            format!(
                "P2 pos=({:.2}, {:.2}, {:.2}) hp={} hitstun={}",
                f2f(p2.pos.x),
                f2f(p2.pos.y),
                f2f(p2.pos.z),
                p2.hp,
                p2_hitstun
            ),
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpectatorHudInfo {
    pub room_code: String,
    pub win_streak: u32,
    pub spectator_count: usize,
    pub queue_len: usize,
    pub cam_key: &'static str,
    pub sync_key: &'static str,
    pub sync_frame: u32,
}

pub const MAIN_MENU_ROOT_COUNT: usize = 6;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum MainMenuView {
    #[default]
    Root,
    PlaySubmenu,
    TrainingSubmenu,
}

#[derive(Copy, Clone, Debug)]
pub struct MainMenuZones {
    pub top_bar: Rect,
    pub content_area: Rect,
    pub bottom_bar: Rect,
    pub hints_rect: Rect,
    pub fps_rect: Option<Rect>,
    pub ui_scale: f32,
}

pub fn compute_main_menu_zones(screen: Rect, show_fps: bool) -> MainMenuZones {
    let ui_scale = compute_ui_scale(screen);
    let top_h = (84.0 * ui_scale).clamp(62.0, 104.0);
    let bottom_h = (42.0 * ui_scale).clamp(34.0, 50.0);
    let top_bar = Rect::from_min_max(screen.min, Pos2::new(screen.max.x, (screen.min.y + top_h).min(screen.max.y)));
    let bottom_y = (screen.max.y - bottom_h).max(top_bar.max.y);
    let bottom_bar = Rect::from_min_max(Pos2::new(screen.min.x, bottom_y), screen.max);
    let content_area = Rect::from_min_max(
        Pos2::new(screen.min.x, top_bar.max.y),
        Pos2::new(screen.max.x, bottom_bar.min.y),
    );
    let fps_rect = if show_fps {
        let w = (128.0 * ui_scale).clamp(96.0, 152.0);
        let h = (24.0 * ui_scale).clamp(18.0, 28.0);
        let margin_r = 20.0 * ui_scale;
        Some(Rect::from_min_size(
            Pos2::new((bottom_bar.max.x - margin_r - w).max(bottom_bar.min.x), bottom_bar.center().y - h * 0.5),
            Vec2::new(w, h),
        ))
    } else {
        None
    };
    let hints_max_x = fps_rect
        .map(|r| (r.min.x - 12.0 * ui_scale).max(bottom_bar.min.x))
        .unwrap_or(bottom_bar.max.x);
    let hints_rect = Rect::from_min_max(bottom_bar.min, Pos2::new(hints_max_x, bottom_bar.max.y));

    MainMenuZones {
        top_bar,
        content_area,
        bottom_bar,
        hints_rect,
        fps_rect,
        ui_scale,
    }
}

pub struct UiFlowState {
    pub screen: AppScreen,
    pub main_menu_view: MainMenuView,
    pub main_cursor: usize,
    pub sub_cursor: usize,
    pub launch_mode: PendingLaunchMode,
    pub cpu_difficulty: CpuDifficulty,
    pub cpu_profile: CpuProfile,
    pub screen_enter_t: f32,
    pub stat_bar_anim: f32,
    pub orbit_yaw: f32,
    pub char_select_cam_yaw: f32,
    pub main_hover_anim: [f32; 8],
    pub arena_idx: usize,
    pub rules_preset: RulesPreset,
    pub awaiting_gamepad_rebind: Option<ControlAction>,
    pub user_tag: Option<String>,
    pub pause_hover_anim: [f32; 7],
    pub victory_hover_anim: [f32; 3],
    pub victory_active: bool,
    pub victory_cursor: usize,
    pub banner_key: Option<&'static str>,
    pub banner_round: u8,
    pub banner_timer: f32,
    pub banner_duration: f32,
    pub p1_hp_trail: f32,
    pub p2_hp_trail: f32,
    pub hud_callout_key: Option<&'static str>,
    pub hud_callout_player: usize,
    pub hud_callout_timer: f32,
    pub cam_soft_lock: bool,
    pub watch_mode_active: bool,
    pub watch_cam_key: &'static str,
    pub in_tournament_match: bool,
    pub last_match_winner: Option<usize>,
    pub tournament_snapshot: Option<TournamentState>,
    pub arcade_snapshot: Option<ArcadeState>,
    pub survival_snapshot: Option<SurvivalState>,
    pub combo_trial_snapshot: Option<ComboTrialSession>,
    pub survival_best_streak: u32,
    pub spectator_hud: Option<SpectatorHudInfo>,
    pub active_session_mode: SessionMode,
    pub gamepad_snapshot: crate::input_router::GamepadLiveSnapshot,
    pub pending_actions: Vec<UiScreenAction>,
}

impl Default for UiFlowState {
    fn default() -> Self {
        Self {
            screen: AppScreen::MainMenu,
            main_menu_view: MainMenuView::Root,
            main_cursor: 0,
            sub_cursor: 0,
            launch_mode: PendingLaunchMode::CpuVersus,
            cpu_difficulty: CpuDifficulty::Normal,
            cpu_profile: CpuProfile::Balanced,
            screen_enter_t: 0.0,
            stat_bar_anim: 1.0,
            orbit_yaw: 0.35,
            char_select_cam_yaw: 1.24,
            main_hover_anim: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            arena_idx: 0,
            rules_preset: RulesPreset::Standard,
            awaiting_gamepad_rebind: None,
            user_tag: None,
            pause_hover_anim: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            victory_hover_anim: [1.0, 0.0, 0.0],
            victory_active: false,
            victory_cursor: 0,
            banner_key: None,
            banner_round: 1,
            banner_timer: 0.0,
            banner_duration: 1.0,
            p1_hp_trail: 1.0,
            p2_hp_trail: 1.0,
            hud_callout_key: None,
            hud_callout_player: 0,
            hud_callout_timer: 0.0,
            cam_soft_lock: true,
            watch_mode_active: false,
            watch_cam_key: "hud.cam_broadcast",
            in_tournament_match: false,
            last_match_winner: None,
            tournament_snapshot: None,
            arcade_snapshot: None,
            survival_snapshot: None,
            combo_trial_snapshot: None,
            survival_best_streak: 0,
            spectator_hud: None,
            active_session_mode: SessionMode::Local,
            gamepad_snapshot: Default::default(),
            pending_actions: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct CharSelectLayout {
    card_w: f32,
    card_top: f32,
    card_h: f32,
    left_card_x: f32,
    right_card_x: f32,
    center_x: f32,
    diff_box_w: f32,
    mid_box_w: f32,
    cta_w: f32,
    cta_y: f32,
    back_y: f32,
    rules_y: f32,
    arena_y: f32,
}

fn compute_char_select_layout(screen: Rect, slide: f32) -> CharSelectLayout {
    let margin_x = (screen.width() * 0.022).clamp(16.0, 28.0);
    let min_center_gap = (screen.width() * 0.24).clamp(210.0, 320.0);
    let max_card_for_gap = ((screen.width() - margin_x * 2.0 - min_center_gap) * 0.5).max(210.0);
    let card_w = (screen.width() * 0.31).min(max_card_for_gap).clamp(210.0, 390.0);
    let actual_center_gap = (screen.width() - margin_x * 2.0 - card_w * 2.0).max(160.0);
    let center_col_w = (actual_center_gap - 28.0).clamp(140.0, 300.0);

    let cta_y = screen.max.y - 88.0;
    let back_y = cta_y - 46.0;
    let rules_y = back_y - 46.0;
    let arena_y = rules_y - 40.0;

    CharSelectLayout {
        card_w,
        card_top: screen.min.y + 84.0,
        card_h: (screen.height() - 156.0).max(320.0),
        left_card_x: screen.min.x + margin_x - slide,
        right_card_x: screen.max.x - margin_x - card_w + slide,
        center_x: screen.center().x,
        diff_box_w: center_col_w.min(300.0),
        mid_box_w: center_col_w.min(264.0),
        cta_w: center_col_w.min(232.0),
        cta_y,
        back_y,
        rules_y,
        arena_y,
    }
}

fn compute_char_select_chip_metrics(card_rect: Rect, total_chips: usize) -> (f32, f32, f32, f32, f32) {
    let chip_pad = 14.0;
    let chip_gap = if total_chips >= 5 { 5.0 } else { 6.0 };
    let inner_w = (card_rect.width() - chip_pad * 2.0).max(120.0);
    let chip_w = ((inner_w - chip_gap * (total_chips.saturating_sub(1) as f32))
        / (total_chips.max(1) as f32))
        .max(24.0);
    let chip_y = card_rect.max.y - 50.0;
    let chip_font = if chip_w < 54.0 {
        11.5
    } else if chip_w < 68.0 {
        13.0
    } else {
        15.0
    };
    (chip_pad, chip_gap, chip_w, chip_y, chip_font)
}

impl UiFlowState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the unified Pause menu options appropriate for the active mode and session.
    pub fn pause_items_for_context(&self) -> Vec<PauseAction> {
        match self.active_session_mode {
            SessionMode::Online => vec![
                PauseAction::Resume,
                PauseAction::MoveList,
                PauseAction::Settings,
                PauseAction::LeaveRoom,
            ],
            SessionMode::Spectating | SessionMode::Replay | SessionMode::ReplayTakeover => vec![
                PauseAction::Resume,
                PauseAction::Settings,
                PauseAction::MainMenu,
            ],
            SessionMode::Local => match self.launch_mode {
                PendingLaunchMode::Training => vec![
                    PauseAction::Resume,
                    PauseAction::TrainingOptions,
                    PauseAction::Settings,
                    PauseAction::Rematch,
                    PauseAction::MoveList,
                    PauseAction::ChangeFighters,
                    PauseAction::MainMenu,
                ],
                PendingLaunchMode::Tutorial | PendingLaunchMode::ComboTrials => vec![
                    PauseAction::Resume,
                    PauseAction::Rematch,
                    PauseAction::Settings,
                    PauseAction::MoveList,
                    PauseAction::MainMenu,
                ],
                _ if self.in_tournament_match => vec![
                    PauseAction::Resume,
                    PauseAction::Rematch,
                    PauseAction::Settings,
                    PauseAction::MoveList,
                    PauseAction::MainMenu,
                ],
                _ => vec![
                    PauseAction::Resume,
                    PauseAction::Rematch,
                    PauseAction::Settings,
                    PauseAction::MoveList,
                    PauseAction::ChangeFighters,
                    PauseAction::MainMenu,
                ],
            },
        }
    }

    pub fn is_menu_or_paused(&self) -> bool {
        match self.screen {
            AppScreen::MainMenu
            | AppScreen::CharacterSelect { .. }
            | AppScreen::TournamentSetup { .. }
            | AppScreen::TournamentBracket { .. }
            | AppScreen::Settings { .. } => true,
            AppScreen::InMatch { paused, .. } => paused || self.victory_active,
        }
    }

    pub fn reset_match_hud(&mut self) {
        self.victory_active = false;
        self.victory_cursor = 0;
        self.victory_hover_anim = [1.0, 0.0, 0.0];
        self.banner_key = None;
        self.banner_round = 1;
        self.banner_timer = 0.0;
        self.banner_duration = 1.0;
        self.hud_callout_key = None;
        self.hud_callout_timer = 0.0;
        self.p1_hp_trail = 1.0;
        self.p2_hp_trail = 1.0;
    }

    pub fn is_awaiting_rebind(&self) -> bool {
        matches!(
            self.screen,
            AppScreen::Settings {
                awaiting_rebind: Some(_),
                ..
            }
        )
    }

    pub fn is_awaiting_gamepad_rebind(&self) -> bool {
        self.awaiting_gamepad_rebind.is_some()
    }

    pub fn apply_captured_gamepad_binding(
        &mut self,
        button_name: String,
        controls: &mut ControlsConfig,
    ) -> bool {
        if let Some(action) = self.awaiting_gamepad_rebind.take() {
            controls.set_gamepad_binding(action, button_name);
            self.pending_actions.push(UiScreenAction::SaveControls);
            return true;
        }
        false
    }

    pub fn apply_captured_binding(
        &mut self,
        binding: InputBinding,
        controls: &mut ControlsConfig,
    ) -> bool {
        if let AppScreen::Settings {
            awaiting_rebind, ..
        } = &mut self.screen
            && let Some(action) = awaiting_rebind.take()
        {
            controls.set_binding(action, binding);
            self.pending_actions.push(UiScreenAction::SaveControls);
            return true;
        }
        false
    }

    pub fn should_step_simulation(&self, active_mode: SessionMode) -> bool {
        if matches!(active_mode, SessionMode::Online | SessionMode::Spectating) {
            return true;
        }
        matches!(self.screen, AppScreen::InMatch { paused: false, .. })
    }

    pub fn override_camera_mode(&self) -> Option<CameraMode> {
        match self.screen {
            AppScreen::MainMenu
            | AppScreen::TournamentSetup { .. }
            | AppScreen::TournamentBracket { .. } => Some(CameraMode::FreeOrbit {
                yaw_rad: self.orbit_yaw,
                pitch_rad: 0.19,
                distance: 5.4,
            }),
            AppScreen::CharacterSelect { .. } => Some(CameraMode::FreeOrbit {
                yaw_rad: self.char_select_cam_yaw,
                pitch_rad: 0.14,
                distance: 5.0,
            }),
            AppScreen::Settings {
                return_to_match: false,
                ..
            } => Some(CameraMode::FreeOrbit {
                yaw_rad: self.orbit_yaw,
                pitch_rad: 0.20,
                distance: 5.6,
            }),
            AppScreen::Settings {
                return_to_match: true,
                ..
            }
            | AppScreen::InMatch { .. } => None,
        }
    }

    pub fn enter_screen(&mut self, next: AppScreen) {
        if matches!(next, AppScreen::MainMenu) {
            self.main_menu_view = MainMenuView::Root;
            self.sub_cursor = 0;
        }
        self.screen = next;
        self.screen_enter_t = 0.0;
        self.stat_bar_anim = 0.0;
    }

    pub fn selected_arena_id(&self, pack: &BaseModPack) -> String {
        let arena_ids = pack.arena_ids();
        arena_ids
            .get(self.arena_idx % arena_ids.len().max(1))
            .copied()
            .unwrap_or("octagon_dojo")
            .to_owned()
    }

    pub fn sync_arena_idx(&mut self, pack: &BaseModPack, arena_id: &str) {
        let arena_ids = pack.arena_ids();
        if let Some(pos) = arena_ids.iter().position(|id| *id == arena_id) {
            self.arena_idx = pos;
        }
    }

    pub fn open_character_select(&mut self, pack: &BaseModPack, p1_id: &str, p2_id: &str, mode: PendingLaunchMode) {
        let ids = pack.fighter_ids();
        let p1_idx = ids.iter().position(|id| *id == p1_id).unwrap_or(0);
        let p2_idx = ids.iter().position(|id| *id == p2_id).unwrap_or(ids.len().saturating_sub(1));
        self.launch_mode = mode;
        self.enter_screen(AppScreen::CharacterSelect {
            p1_idx,
            p2_idx,
            p1_ready: false,
            p2_ready: matches!(
                mode,
                PendingLaunchMode::Training
                    | PendingLaunchMode::Arcade
                    | PendingLaunchMode::Survival
                    | PendingLaunchMode::ComboTrials
            ),
            active_slot: 0,
        });
    }

    pub fn ingest_sim_events(&mut self, events: &[SimEvent]) {
        for evt in events {
            match evt.kind {
                SimEventKind::PerfectParry { defender, .. } => {
                    self.hud_callout_key = Some("hud.perfect_parry");
                    self.hud_callout_player = (defender as usize).min(1);
                    self.hud_callout_timer = 0.95;
                }
                SimEventKind::KairosCancel { player, .. } => {
                    self.hud_callout_key = Some("hud.kairos_cancel");
                    self.hud_callout_player = (player as usize).min(1);
                    self.hud_callout_timer = 0.95;
                }
                SimEventKind::RoundStart { round } => {
                    self.banner_key = Some("hud.round_announce");
                    self.banner_round = round;
                    self.banner_duration = 1.25;
                    self.banner_timer = 1.25;
                }
                SimEventKind::FightStart { round } => {
                    self.banner_key = Some("hud.fight_banner");
                    self.banner_round = round;
                    self.banner_duration = 0.72;
                    self.banner_timer = 0.72;
                }
                SimEventKind::RoundKo { round, winner } => {
                    self.banner_key = Some(if winner.is_some() {
                        "hud.ko_banner"
                    } else {
                        "hud.double_ko_banner"
                    });
                    self.banner_round = round;
                    self.banner_duration = 1.50;
                    self.banner_timer = 1.50;
                }
                SimEventKind::TimeOver { round, .. } => {
                    self.banner_key = Some("hud.time_over_banner");
                    self.banner_round = round;
                    self.banner_duration = 1.50;
                    self.banner_timer = 1.50;
                }
                SimEventKind::MatchOver { .. } => {
                    self.banner_key = None;
                    self.banner_timer = 0.0;
                    self.victory_cursor = 0;
                    self.victory_active = true;
                }
                _ => {}
            }
        }
    }

    pub fn update_visuals(&mut self, dt: f32, state: &GameState, p1_max_hp: f32, p2_max_hp: f32) {
        self.screen_enter_t = (self.screen_enter_t + dt / 0.22).min(1.0);
        self.stat_bar_anim = (self.stat_bar_anim + dt * 3.8).min(1.0);
        self.orbit_yaw = (self.orbit_yaw + dt * 0.15) % std::f32::consts::TAU;
        let target_cs_yaw = match self.screen {
            AppScreen::CharacterSelect { active_slot, .. } => {
                if active_slot == 0 { 1.24 } else { 1.90 }
            }
            _ => 1.57,
        };
        self.char_select_cam_yaw = approach_exp(self.char_select_cam_yaw, target_cs_yaw, 7.5, dt);
        self.victory_active = matches!(self.screen, AppScreen::InMatch { .. })
            && matches!(state.round_phase, kairos_sim::RoundPhase::MatchOver { .. });
        self.last_match_winner = match state.round_phase {
            kairos_sim::RoundPhase::MatchOver { winner } => winner.map(usize::from),
            _ => None,
        };
        if self.banner_timer > 0.0 {
            self.banner_timer = (self.banner_timer - dt).max(0.0);
            if self.banner_timer <= 0.0 {
                self.banner_key = None;
            }
        }
        if self.hud_callout_timer > 0.0 {
            self.hud_callout_timer = (self.hud_callout_timer - dt).max(0.0);
            if self.hud_callout_timer <= 0.0 {
                self.hud_callout_key = None;
            }
        }

        let active_menu_cursor = match self.main_menu_view {
            MainMenuView::Root => self.main_cursor,
            MainMenuView::PlaySubmenu | MainMenuView::TrainingSubmenu => self.sub_cursor,
        };
        for i in 0..8 {
            let target_main = if i == active_menu_cursor { 1.0 } else { 0.0 };
            self.main_hover_anim[i] = approach_exp(self.main_hover_anim[i], target_main, 18.0, dt);

            if i < 7 {
                let pause_cursor = match self.screen {
                    AppScreen::InMatch { pause_cursor, .. } => pause_cursor,
                    _ => 0,
                };
                let target_pause = if i == pause_cursor { 1.0 } else { 0.0 };
                self.pause_hover_anim[i] =
                    approach_exp(self.pause_hover_anim[i], target_pause, 16.0, dt);
            }

            if i < 3 {
                let target_v = if i == self.victory_cursor { 1.0 } else { 0.0 };
                self.victory_hover_anim[i] =
                    approach_exp(self.victory_hover_anim[i], target_v, 16.0, dt);
            }
        }

        let p1_ratio = ((state.fighters[0].hp as f32) / p1_max_hp.max(1.0)).clamp(0.0, 1.0);
        let p2_ratio = ((state.fighters[1].hp as f32) / p2_max_hp.max(1.0)).clamp(0.0, 1.0);
        if p1_ratio > self.p1_hp_trail {
            self.p1_hp_trail = p1_ratio;
        } else {
            self.p1_hp_trail = approach_exp(self.p1_hp_trail, p1_ratio, 3.8, dt);
        }
        if p2_ratio > self.p2_hp_trail {
            self.p2_hp_trail = p2_ratio;
        } else {
            self.p2_hp_trail = approach_exp(self.p2_hp_trail, p2_ratio, 3.8, dt);
        }
    }

    /// Consumes queued keyboard/gamepad [`NavAction`]s deterministically.
    pub fn apply_nav_actions(
        &mut self,
        actions: &[NavAction],
        pack: &BaseModPack,
        current_p1: &str,
        current_p2: &str,
    ) {
        for &act in actions {
            match act {
                NavAction::CycleLanguage => {
                    self.pending_actions.push(UiScreenAction::CycleLocale);
                }
                _ => self.handle_single_nav(act, pack, current_p1, current_p2),
            }
        }
    }

    fn handle_single_nav(
        &mut self,
        act: NavAction,
        pack: &BaseModPack,
        current_p1: &str,
        current_p2: &str,
    ) {
        let fighter_ids = pack.fighter_ids();
        let fighter_count = fighter_ids.len().max(1);

        match &mut self.screen {
            AppScreen::MainMenu => match self.main_menu_view {
                MainMenuView::Root => match act {
                    NavAction::Up => {
                        self.main_cursor =
                            (self.main_cursor + MAIN_MENU_ROOT_COUNT - 1) % MAIN_MENU_ROOT_COUNT;
                    }
                    NavAction::Down => {
                        self.main_cursor = (self.main_cursor + 1) % MAIN_MENU_ROOT_COUNT;
                    }
                    NavAction::Confirm => {
                        self.trigger_main_menu_item(self.main_cursor, pack, current_p1, current_p2);
                    }
                    _ => {}
                },
                MainMenuView::PlaySubmenu => {
                    const COUNT: usize = 7;
                    match act {
                        NavAction::Up => self.sub_cursor = (self.sub_cursor + COUNT - 1) % COUNT,
                        NavAction::Down => self.sub_cursor = (self.sub_cursor + 1) % COUNT,
                        NavAction::Confirm => {
                            self.trigger_main_menu_item(
                                self.sub_cursor,
                                pack,
                                current_p1,
                                current_p2,
                            );
                        }
                        NavAction::Back => {
                            self.main_menu_view = MainMenuView::Root;
                            self.sub_cursor = 0;
                        }
                        _ => {}
                    }
                }
                MainMenuView::TrainingSubmenu => {
                    const COUNT: usize = 4;
                    match act {
                        NavAction::Up => self.sub_cursor = (self.sub_cursor + COUNT - 1) % COUNT,
                        NavAction::Down => self.sub_cursor = (self.sub_cursor + 1) % COUNT,
                        NavAction::Confirm => {
                            self.trigger_main_menu_item(
                                self.sub_cursor,
                                pack,
                                current_p1,
                                current_p2,
                            );
                        }
                        NavAction::Back => {
                            self.main_menu_view = MainMenuView::Root;
                            self.sub_cursor = 0;
                        }
                        _ => {}
                    }
                }
            },
            AppScreen::TournamentSetup {
                size,
                human_slots,
                difficulty,
                cursor,
            } => match act {
                NavAction::Up => *cursor = (*cursor + 4) % 5,
                NavAction::Down => *cursor = (*cursor + 1) % 5,
                NavAction::Left => match *cursor {
                    0 => {
                        *size = size.toggle();
                        *human_slots = (*human_slots).min(size.slots());
                    }
                    1 => {
                        *human_slots = if *human_slots == 0 {
                            size.slots()
                        } else {
                            *human_slots - 1
                        };
                    }
                    2 => {
                        *difficulty = match *difficulty {
                            CpuDifficulty::Easy => CpuDifficulty::Hard,
                            CpuDifficulty::Normal => CpuDifficulty::Easy,
                            CpuDifficulty::Hard => CpuDifficulty::Normal,
                        };
                    }
                    _ => {}
                },
                NavAction::Right => match *cursor {
                    0 => {
                        *size = size.toggle();
                        *human_slots = (*human_slots).min(size.slots());
                    }
                    1 => {
                        *human_slots = (*human_slots + 1) % (size.slots() + 1);
                    }
                    2 => {
                        *difficulty = match *difficulty {
                            CpuDifficulty::Easy => CpuDifficulty::Normal,
                            CpuDifficulty::Normal => CpuDifficulty::Hard,
                            CpuDifficulty::Hard => CpuDifficulty::Easy,
                        };
                    }
                    _ => {}
                },
                NavAction::Confirm => match *cursor {
                    0 => {
                        *size = size.toggle();
                        *human_slots = (*human_slots).min(size.slots());
                    }
                    1 => *human_slots = (*human_slots + 1) % (size.slots() + 1),
                    2 => {
                        *difficulty = match *difficulty {
                            CpuDifficulty::Easy => CpuDifficulty::Normal,
                            CpuDifficulty::Normal => CpuDifficulty::Hard,
                            CpuDifficulty::Hard => CpuDifficulty::Easy,
                        };
                    }
                    3 => {
                        let sz = *size;
                        let hs = *human_slots;
                        let df = *difficulty;
                        self.pending_actions.push(UiScreenAction::StartTournament {
                            size: sz,
                            human_slots: hs,
                            difficulty: df,
                        });
                    }
                    _ => self.enter_screen(AppScreen::MainMenu),
                },
                NavAction::Back => self.enter_screen(AppScreen::MainMenu),
                _ => {}
            },
            AppScreen::TournamentBracket { cursor } => match act {
                NavAction::Up | NavAction::Left => *cursor = (*cursor + 2) % 3,
                NavAction::Down | NavAction::Right => *cursor = (*cursor + 1) % 3,
                NavAction::Confirm => match *cursor {
                    0 => {
                        if self
                            .tournament_snapshot
                            .as_ref()
                            .and_then(|t| t.champion())
                            .is_some()
                        {
                            self.enter_screen(AppScreen::TournamentSetup {
                                size: BracketSize::Four,
                                human_slots: 1,
                                difficulty: self.cpu_difficulty,
                                cursor: 0,
                            });
                        } else {
                            self.pending_actions
                                .push(UiScreenAction::LaunchTournamentNextMatch);
                        }
                    }
                    1 => self.enter_screen(AppScreen::TournamentSetup {
                        size: BracketSize::Four,
                        human_slots: 1,
                        difficulty: self.cpu_difficulty,
                        cursor: 0,
                    }),
                    _ => self.enter_screen(AppScreen::MainMenu),
                },
                NavAction::Back => self.enter_screen(AppScreen::MainMenu),
                _ => {}
            },
            AppScreen::Settings {
                return_to_match,
                tab,
                row_cursor,
                awaiting_rebind,
            } => {
                if awaiting_rebind.is_some() {
                    if matches!(act, NavAction::Back | NavAction::Pause) {
                        *awaiting_rebind = None;
                    }
                    return;
                }
                match act {
                    NavAction::Left | NavAction::Secondary => {
                        *tab = (*tab + 3) % 4;
                        *row_cursor = 0;
                    }
                    NavAction::Right => {
                        *tab = (*tab + 1) % 4;
                        *row_cursor = 0;
                    }
                    NavAction::Up => {
                        let count = settings_tab_row_count(*tab);
                        *row_cursor = (*row_cursor + count - 1) % count;
                    }
                    NavAction::Down => {
                        let count = settings_tab_row_count(*tab);
                        *row_cursor = (*row_cursor + 1) % count;
                    }
                    NavAction::Back | NavAction::Pause => {
                        let to_match = *return_to_match;
                        if to_match {
                            self.enter_screen(AppScreen::InMatch {
                                paused: true,
                                show_move_list: false,
                                move_list_player: 0,
                                pause_cursor: 2,
                            });
                        } else {
                            self.enter_screen(AppScreen::MainMenu);
                        }
                    }
                    _ => {}
                }
            }
            AppScreen::CharacterSelect {
                p1_idx,
                p2_idx,
                p1_ready,
                p2_ready,
                active_slot,
            } => match act {
                NavAction::Left => {
                    if *active_slot == 0 {
                        *p1_idx = (*p1_idx + fighter_count - 1) % fighter_count;
                        *p1_ready = false;
                    } else {
                        *p2_idx = (*p2_idx + fighter_count - 1) % fighter_count;
                        *p2_ready = false;
                    }
                    let next_p1 = fighter_ids[*p1_idx].to_owned();
                    let next_p2 = fighter_ids[*p2_idx].to_owned();
                    let arena_id = self.selected_arena_id(pack);
                    self.stat_bar_anim = 0.0;
                    self.pending_actions.push(UiScreenAction::PreviewMatchup {
                        p1_id: next_p1,
                        p2_id: next_p2,
                        arena_id,
                    });
                }
                NavAction::Right => {
                    if *active_slot == 0 {
                        *p1_idx = (*p1_idx + 1) % fighter_count;
                        *p1_ready = false;
                    } else {
                        *p2_idx = (*p2_idx + 1) % fighter_count;
                        *p2_ready = false;
                    }
                    let next_p1 = fighter_ids[*p1_idx].to_owned();
                    let next_p2 = fighter_ids[*p2_idx].to_owned();
                    let arena_id = self.selected_arena_id(pack);
                    self.stat_bar_anim = 0.0;
                    self.pending_actions.push(UiScreenAction::PreviewMatchup {
                        p1_id: next_p1,
                        p2_id: next_p2,
                        arena_id,
                    });
                }
                NavAction::Up | NavAction::Down | NavAction::Secondary => {
                    *active_slot = 1 - *active_slot;
                }
                NavAction::Confirm => {
                    if !*p1_ready {
                        *p1_ready = true;
                        *active_slot = 1;
                    } else if !*p2_ready {
                        *p2_ready = true;
                    } else {
                        let sel_p1 = fighter_ids[*p1_idx].to_owned();
                        let sel_p2 = fighter_ids[*p2_idx].to_owned();
                        let arena_ids = pack.arena_ids();
                        let arena_id = arena_ids
                            .get(self.arena_idx % arena_ids.len().max(1))
                            .copied()
                            .unwrap_or("octagon_dojo")
                            .to_owned();
                        let rules_preset = self.rules_preset;
                        let launch_mode = self.launch_mode;
                        let cpu_difficulty = self.cpu_difficulty;
                        self.enter_screen(AppScreen::InMatch {
                            paused: false,
                            show_move_list: false,
                            move_list_player: 0,
                            pause_cursor: 0,
                        });
                        self.pending_actions.push(UiScreenAction::EnterMatch {
                            p1_id: sel_p1,
                            p2_id: sel_p2,
                            arena_id,
                            rules_preset,
                            launch_mode,
                            cpu_difficulty,
                        });
                    }
                }
                NavAction::Back => {
                    if *p2_ready {
                        *p2_ready = false;
                        *active_slot = 1;
                    } else if *p1_ready {
                        *p1_ready = false;
                        *active_slot = 0;
                    } else {
                        self.enter_screen(AppScreen::MainMenu);
                    }
                }
                _ => {}
            },
            AppScreen::InMatch {
                paused,
                show_move_list,
                move_list_player,
                pause_cursor,
            } => {
                if self.victory_active && !*paused {
                    match act {
                        NavAction::Up => self.victory_cursor = (self.victory_cursor + 2) % 3,
                        NavAction::Down => self.victory_cursor = (self.victory_cursor + 1) % 3,
                        NavAction::Confirm => {
                            let chosen = self.victory_cursor;
                            self.trigger_victory_item(chosen, pack, current_p1, current_p2);
                        }
                        NavAction::Back => {
                            self.trigger_victory_item(2, pack, current_p1, current_p2);
                        }
                        _ => {}
                    }
                } else {
                    match act {
                        NavAction::Pause => {
                            if *show_move_list {
                                *show_move_list = false;
                            } else {
                                *paused = !*paused;
                                *pause_cursor = 0;
                            }
                        }
                        NavAction::Back if *paused => {
                            if *show_move_list {
                                *show_move_list = false;
                            } else {
                                *paused = false;
                            }
                        }
                        NavAction::Up if *paused && !*show_move_list => {
                            let count = self.pause_items_for_context().len().max(1);
                            if let AppScreen::InMatch { pause_cursor, .. } = &mut self.screen {
                                *pause_cursor = (*pause_cursor + count - 1) % count;
                            }
                        }
                        NavAction::Down if *paused && !*show_move_list => {
                            let count = self.pause_items_for_context().len().max(1);
                            if let AppScreen::InMatch { pause_cursor, .. } = &mut self.screen {
                                *pause_cursor = (*pause_cursor + 1) % count;
                            }
                        }
                        NavAction::Left | NavAction::Right | NavAction::Secondary
                            if *paused && *show_move_list =>
                        {
                            *move_list_player = 1 - *move_list_player;
                        }
                        NavAction::Confirm if *paused && !*show_move_list => {
                            let chosen = *pause_cursor;
                            self.trigger_pause_item(chosen, pack, current_p1, current_p2);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn trigger_main_menu_item(
        &mut self,
        idx: usize,
        pack: &BaseModPack,
        current_p1: &str,
        current_p2: &str,
    ) {
        self.in_tournament_match = false;
        match self.main_menu_view {
            MainMenuView::Root => match idx {
                0 => {
                    self.main_menu_view = MainMenuView::PlaySubmenu;
                    self.sub_cursor = 0;
                }
                1 => {
                    self.enter_screen(AppScreen::InMatch {
                        paused: false,
                        show_move_list: false,
                        move_list_player: 0,
                        pause_cursor: 0,
                    });
                    self.pending_actions.push(UiScreenAction::OpenOnlineLobby);
                }
                2 => {
                    self.main_menu_view = MainMenuView::TrainingSubmenu;
                    self.sub_cursor = 0;
                }
                3 => {
                    self.enter_screen(AppScreen::InMatch {
                        paused: false,
                        show_move_list: false,
                        move_list_player: 0,
                        pause_cursor: 0,
                    });
                    self.pending_actions.push(UiScreenAction::OpenReplays);
                }
                4 => {
                    self.awaiting_gamepad_rebind = None;
                    self.enter_screen(AppScreen::Settings {
                        return_to_match: false,
                        tab: 0,
                        row_cursor: 0,
                        awaiting_rebind: None,
                    });
                }
                _ => self.pending_actions.push(UiScreenAction::ExitApp),
            },
            MainMenuView::PlaySubmenu => match idx {
                0 => self.open_character_select(
                    pack,
                    current_p1,
                    current_p2,
                    PendingLaunchMode::CpuVersus,
                ),
                1 => self.open_character_select(
                    pack,
                    current_p1,
                    current_p2,
                    PendingLaunchMode::Arcade,
                ),
                2 => self.open_character_select(
                    pack,
                    current_p1,
                    current_p2,
                    PendingLaunchMode::Survival,
                ),
                3 => self.enter_screen(AppScreen::TournamentSetup {
                    size: BracketSize::Four,
                    human_slots: 1,
                    difficulty: self.cpu_difficulty,
                    cursor: 0,
                }),
                4 => self.open_character_select(
                    pack,
                    current_p1,
                    current_p2,
                    PendingLaunchMode::LocalVersus,
                ),
                5 => self.open_character_select(
                    pack,
                    current_p1,
                    current_p2,
                    PendingLaunchMode::CpuVsCpu,
                ),
                _ => {
                    self.main_menu_view = MainMenuView::Root;
                    self.sub_cursor = 0;
                }
            },
            MainMenuView::TrainingSubmenu => match idx {
                0 => self.open_character_select(
                    pack,
                    current_p1,
                    current_p2,
                    PendingLaunchMode::Training,
                ),
                1 => {
                    self.enter_screen(AppScreen::InMatch {
                        paused: false,
                        show_move_list: false,
                        move_list_player: 0,
                        pause_cursor: 0,
                    });
                    let arena_ids = pack.arena_ids();
                    let arena_id = arena_ids
                        .get(self.arena_idx % arena_ids.len().max(1))
                        .copied()
                        .unwrap_or("octagon_dojo")
                        .to_owned();
                    self.pending_actions.push(UiScreenAction::EnterMatch {
                        p1_id: current_p1.to_owned(),
                        p2_id: current_p2.to_owned(),
                        arena_id,
                        rules_preset: RulesPreset::Standard,
                        launch_mode: PendingLaunchMode::Tutorial,
                        cpu_difficulty: CpuDifficulty::Easy,
                    });
                }
                2 => self.open_character_select(
                    pack,
                    current_p1,
                    current_p2,
                    PendingLaunchMode::ComboTrials,
                ),
                _ => {
                    self.main_menu_view = MainMenuView::Root;
                    self.sub_cursor = 0;
                }
            },
        }
    }

    fn trigger_pause_item(
        &mut self,
        idx: usize,
        pack: &BaseModPack,
        current_p1: &str,
        current_p2: &str,
    ) {
        let items = self.pause_items_for_context();
        let Some(&action) = items.get(idx).or_else(|| items.last()) else {
            return;
        };
        match action {
            PauseAction::Resume => {
                if let AppScreen::InMatch {
                    paused,
                    show_move_list,
                    ..
                } = &mut self.screen
                {
                    *paused = false;
                    *show_move_list = false;
                }
            }
            PauseAction::TrainingOptions => {
                if let AppScreen::InMatch {
                    paused,
                    show_move_list,
                    ..
                } = &mut self.screen
                {
                    *paused = false;
                    *show_move_list = false;
                }
                self.pending_actions
                    .push(UiScreenAction::OpenTrainingOptions);
            }
            PauseAction::Rematch => {
                if let AppScreen::InMatch {
                    paused,
                    show_move_list,
                    ..
                } = &mut self.screen
                {
                    *paused = false;
                    *show_move_list = false;
                }
                self.reset_match_hud();
                self.pending_actions.push(UiScreenAction::Rematch);
            }
            PauseAction::MoveList => {
                if let AppScreen::InMatch { show_move_list, .. } = &mut self.screen {
                    *show_move_list = true;
                }
            }
            PauseAction::Settings => self.enter_screen(AppScreen::Settings {
                return_to_match: true,
                tab: 0,
                row_cursor: 0,
                awaiting_rebind: None,
            }),
            PauseAction::ChangeFighters => {
                self.open_character_select(pack, current_p1, current_p2, self.launch_mode);
            }
            PauseAction::LeaveRoom => {
                self.reset_match_hud();
                self.pending_actions.push(UiScreenAction::LeaveOnlineRoom);
                self.enter_screen(AppScreen::MainMenu);
            }
            PauseAction::MainMenu => {
                self.reset_match_hud();
                self.pending_actions.push(UiScreenAction::ReturnToMainMenu);
                self.enter_screen(AppScreen::MainMenu);
            }
        }
    }

    fn trigger_victory_item(
        &mut self,
        idx: usize,
        pack: &BaseModPack,
        current_p1: &str,
        current_p2: &str,
    ) {
        let winner_side = self.last_match_winner;
        let in_tourn = self.in_tournament_match;
        let in_solo_ladder = matches!(
            self.launch_mode,
            PendingLaunchMode::Arcade | PendingLaunchMode::Survival
        );
        self.reset_match_hud();
        if in_tourn {
            match idx {
                0 => {
                    self.in_tournament_match = false;
                    self.pending_actions
                        .push(UiScreenAction::AdvanceTournamentMatch { winner_side });
                }
                1 => {
                    self.in_tournament_match = false;
                    self.open_character_select(pack, current_p1, current_p2, self.launch_mode);
                }
                _ => {
                    self.in_tournament_match = false;
                    self.pending_actions.push(UiScreenAction::ReturnToMainMenu);
                    self.enter_screen(AppScreen::MainMenu);
                }
            }
            return;
        }
        if in_solo_ladder {
            match idx {
                0 => self
                    .pending_actions
                    .push(UiScreenAction::AdvanceSoloNext { winner_side }),
                1 => self.open_character_select(pack, current_p1, current_p2, self.launch_mode),
                _ => {
                    self.pending_actions.push(UiScreenAction::ReturnToMainMenu);
                    self.enter_screen(AppScreen::MainMenu);
                }
            }
            return;
        }
        match idx {
            0 => self.pending_actions.push(UiScreenAction::Rematch),
            1 => self.open_character_select(pack, current_p1, current_p2, self.launch_mode),
            _ => {
                self.pending_actions.push(UiScreenAction::ReturnToMainMenu);
                self.enter_screen(AppScreen::MainMenu);
            }
        }
    }

    pub fn drain_actions(&mut self) -> Vec<UiScreenAction> {
        std::mem::take(&mut self.pending_actions)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        state: &GameState,
        p1_id: &str,
        p2_id: &str,
        active_mode: SessionMode,
        _gamepad_count: usize,
        technical_overlay_open: bool,
        settings: &mut AppSettings,
        controls: &mut ControlsConfig,
        fps_ema: f32,
    ) {
        self.survival_best_streak = settings.survival_best_streak;
        self.active_session_mode = active_mode;
        match self.screen {
            AppScreen::MainMenu => {
                self.draw_main_menu(ctx, locale, i18n, pack, p1_id, p2_id, settings, fps_ema);
            }
            AppScreen::CharacterSelect { .. } => {
                self.draw_character_select(ctx, locale, i18n, pack, settings);
            }
            AppScreen::TournamentSetup { .. } => {
                self.draw_tournament_setup(ctx, locale, i18n, pack, settings);
            }
            AppScreen::TournamentBracket { .. } => {
                self.draw_tournament_bracket(ctx, locale, i18n, pack, settings);
            }
            AppScreen::Settings { .. } => {
                self.draw_settings_screen(ctx, locale, i18n, settings, controls);
            }
            AppScreen::InMatch { paused, show_move_list, .. } => {
                if !technical_overlay_open {
                    self.draw_combat_hud(
                        ctx,
                        locale,
                        i18n,
                        pack,
                        state,
                        p1_id,
                        p2_id,
                        active_mode,
                        settings,
                    );
                    if !paused {
                        self.draw_solo_hud(ctx, locale, i18n, pack, settings);
                    }
                }
                if paused {
                    if show_move_list {
                        self.draw_move_list_overlay(ctx, locale, i18n, pack, p1_id, p2_id);
                    } else {
                        self.draw_pause_overlay(ctx, locale, i18n, pack, p1_id, p2_id);
                    }
                } else if matches!(state.round_phase, kairos_sim::RoundPhase::MatchOver { .. }) {
                    self.victory_active = true;
                    self.draw_victory_overlay(ctx, locale, i18n, pack, state, p1_id, p2_id);
                }
            }
        }

        if settings.video.show_fps && fps_ema > 0.5 {
            let screen = ctx.content_rect();
            let zones = compute_main_menu_zones(screen, true);
            if let Some(badge) = zones.fps_rect {
                let ms = 1000.0 / fps_ema.max(1.0);
                let txt = i18n.format(
                    locale,
                    "settings.fps_counter",
                    &[
                        ("fps", &format!("{:.0}", fps_ema)),
                        ("ms", &format!("{:.1}", ms)),
                    ],
                );
                fullscreen_overlay_area("kairos_fps_counter", egui::Order::Tooltip)
                    .interactable(false)
                    .show(ctx, |ui| {
                        draw_chamfered_rect(
                            ui.painter(),
                            badge,
                            4.0,
                            Color32::from_rgba_unmultiplied(10, 13, 18, 210),
                            Stroke::new(1.0, HAIRLINE),
                        );
                        ui.painter().text(
                            badge.center(),
                            Align2::CENTER_CENTER,
                            txt,
                            font_mono((10.5 * zones.ui_scale).clamp(9.0, 12.0)),
                            STAMINA_CYAN,
                        );
                    });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_diagnostics_overlay(
        &self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        diag: &DiagnosticsOverlayData<'_>,
    ) {
        let screen = ctx.content_rect();
        let panel_w = 500.0_f32.min(screen.width() - 28.0);
        let lines = diag.lines();
        let line_h = 15.5;
        let panel_h = 46.0 + (lines.len() as f32) * line_h + 18.0;
        let panel = Rect::from_min_size(
            Pos2::new(screen.max.x - panel_w - 14.0, screen.min.y + 88.0),
            Vec2::new(panel_w, panel_h),
        );

        fullscreen_overlay_area("kairos_f12_diagnostics", egui::Order::Debug)
            .interactable(false)
            .show(ctx, |ui| {
                let p = ui.painter();
                draw_chamfered_rect(
                    p,
                    panel,
                    6.0,
                    Color32::from_rgba_unmultiplied(8, 11, 16, 228),
                    Stroke::new(1.2, STAMINA_CYAN),
                );
                p.text(
                    Pos2::new(panel.min.x + 12.0, panel.min.y + 12.0),
                    Align2::LEFT_TOP,
                    i18n.get(locale, "diag.title"),
                    font_mono(12.0),
                    STAMINA_CYAN,
                );
                p.text(
                    Pos2::new(panel.min.x + 12.0, panel.min.y + 28.0),
                    Align2::LEFT_TOP,
                    i18n.get(locale, "diag.hint"),
                    font_mono(9.5),
                    TEXT_MUTED,
                );
                for (idx, line) in lines.iter().enumerate() {
                    p.text(
                        Pos2::new(panel.min.x + 12.0, panel.min.y + 46.0 + (idx as f32) * line_h),
                        Align2::LEFT_TOP,
                        line,
                        font_mono(10.5),
                        TEXT_PRIMARY,
                    );
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_main_menu(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        p1_id: &str,
        p2_id: &str,
        settings: &AppSettings,
        fps_ema: f32,
    ) {
        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let enter_t = ease_out_expo(self.screen_enter_t);
        let enter_slide = (1.0 - enter_t) * -28.0;
        let show_fps_badge = settings.video.show_fps && fps_ema > 0.5;
        let zones = compute_main_menu_zones(screen, show_fps_badge);
        let s = zones.ui_scale;

        fullscreen_overlay_area("kairos_main_menu", egui::Order::Middle).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, true, enter_t.max(0.25));

            let margin_x = 44.0 * s;
            let left_x = zones.top_bar.min.x + margin_x + enter_slide;

            // ZONE 1 (TopBar): Clean KAIROS brand + optional non-base pack or user tag
            let logo_bar_h = 44.0 * s;
            let logo_y = zones.top_bar.center().y;
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(left_x - 12.0 * s, logo_y - logo_bar_h * 0.5),
                    Vec2::new(4.0, logo_bar_h),
                ),
                0.0,
                SIGNAL_ACCENT,
            );
            painter.text(
                Pos2::new(left_x, logo_y),
                Align2::LEFT_CENTER,
                "KAIROS",
                font_display((58.0 * s).clamp(40.0, 68.0)),
                TEXT_PRIMARY,
            );

            let has_custom_pack = pack.manifest.id != "base";
            let top_badge_text: Option<String> = match (&self.user_tag, has_custom_pack) {
                (Some(user), true) => Some(format!("{} · {}", user, pack.mod_name(lang))),
                (Some(user), false) => Some(user.clone()),
                (None, true) => Some(pack.mod_name(lang).to_owned()),
                (None, false) => None,
            };
            if let Some(badge_txt) = top_badge_text {
                let badge_w = (badge_txt.chars().count() as f32 * 8.0 * s + 28.0 * s)
                    .clamp(120.0 * s, 320.0 * s);
                let badge_h = (30.0 * s).clamp(24.0, 34.0);
                let top_chip = Rect::from_min_size(
                    Pos2::new(zones.top_bar.max.x - margin_x - badge_w, logo_y - badge_h * 0.5),
                    Vec2::new(badge_w, badge_h),
                );
                draw_chamfered_rect(
                    painter,
                    top_chip,
                    6.0,
                    Color32::from_rgba_unmultiplied(11, 12, 16, 195),
                    Stroke::new(1.0, HAIRLINE),
                );
                painter.text(
                    top_chip.center(),
                    Align2::CENTER_CENTER,
                    badge_txt,
                    font_body((12.5 * s).clamp(11.0, 15.0)),
                    TEXT_PRIMARY,
                );
            }

            // ZONE 2 (ContentArea): Left hierarchical navigation list + Right clean mode card
            let items: Vec<(&str, Option<String>, &str, Color32)> = match self.main_menu_view {
                MainMenuView::Root => vec![
                    (i18n.get(locale, "menu.root_play"), None, "menu.desc_root_play", SIGNAL_ACCENT),
                    (i18n.get(locale, "menu.root_online"), None, "menu.desc_root_online", SIGNAL_ACCENT),
                    (i18n.get(locale, "menu.root_training"), None, "menu.desc_root_training", STAMINA_CYAN),
                    (i18n.get(locale, "menu.root_replays"), None, "menu.desc_root_replays", SIGNAL_ACCENT),
                    (i18n.get(locale, "menu.root_settings"), None, "menu.desc_root_settings", SIGNAL_ACCENT),
                    (i18n.get(locale, "menu.root_quit"), None, "menu.desc_root_quit", DANGER_RED),
                ],
                MainMenuView::PlaySubmenu => vec![
                    (i18n.get(locale, "menu.play_cpu"), None, "menu.desc_0", SIGNAL_ACCENT),
                    (i18n.get(locale, "menu.arcade"), None, "menu.desc_arcade", SIGNAL_ACCENT),
                    (
                        i18n.get(locale, "menu.survival"),
                        if settings.survival_best_streak > 0 {
                            Some(settings.survival_best_streak.to_string())
                        } else {
                            None
                        },
                        "menu.desc_survival",
                        GUARD_AMBER,
                    ),
                    (i18n.get(locale, "menu.tournament"), None, "menu.desc_2", SIGNAL_ACCENT),
                    (i18n.get(locale, "menu.play_local"), None, "menu.desc_3", SIGNAL_ACCENT),
                    (i18n.get(locale, "menu.watch_cpu"), None, "menu.desc_1", SIGNAL_ACCENT),
                    (i18n.get(locale, "menu.back_to_root"), None, "menu.desc_root_play", TEXT_MUTED),
                ],
                MainMenuView::TrainingSubmenu => vec![
                    (i18n.get(locale, "menu.training_mode"), None, "menu.desc_4", SIGNAL_ACCENT),
                    (i18n.get(locale, "menu.tutorial"), None, "menu.desc_tutorial", STAMINA_CYAN),
                    (i18n.get(locale, "menu.combo_trials"), None, "menu.desc_trials", STAMINA_CYAN),
                    (i18n.get(locale, "menu.back_to_root"), None, "menu.desc_root_training", TEXT_MUTED),
                ],
            };

            let item_count = items.len();
            let active_cursor = match self.main_menu_view {
                MainMenuView::Root => self.main_cursor.min(item_count - 1),
                MainMenuView::PlaySubmenu | MainMenuView::TrainingSubmenu => {
                    self.sub_cursor.min(item_count - 1)
                }
            };

            let list_w = (350.0 * s).min((zones.content_area.width() * 0.44).max(220.0));
            let content_pad_y = 18.0 * s;
            let left_rect = Rect::from_min_max(
                Pos2::new(left_x, zones.content_area.min.y + content_pad_y),
                Pos2::new(left_x + list_w, zones.content_area.max.y - content_pad_y),
            );

            let item_h = match self.main_menu_view {
                MainMenuView::Root => (46.0 * s).clamp(34.0, 52.0),
                MainMenuView::PlaySubmenu | MainMenuView::TrainingSubmenu => {
                    (40.0 * s).clamp(32.0, 46.0)
                }
            };
            let item_gap = (7.0 * s).clamp(4.0, 10.0);

            let mut clicked_idx = None;
            let mut hovered_idx = None;

            ui.scope_builder(egui::UiBuilder::new().max_rect(left_rect), |ui| {
                ui.set_clip_rect(left_rect);
                egui::ScrollArea::vertical()
                    .id_salt("kairos_main_menu_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let sub_title = match self.main_menu_view {
                            MainMenuView::Root => None,
                            MainMenuView::PlaySubmenu => Some(i18n.get(locale, "menu.submenu_play_title")),
                            MainMenuView::TrainingSubmenu => Some(i18n.get(locale, "menu.submenu_training_title")),
                        };
                        if let Some(title) = sub_title {
                            let (title_rect, _) = ui.allocate_exact_size(
                                Vec2::new((list_w - 10.0).max(160.0), (28.0 * s).clamp(22.0, 32.0)),
                                Sense::hover(),
                            );
                            ui.painter().text(
                                Pos2::new(title_rect.min.x + 4.0, title_rect.center().y),
                                Align2::LEFT_CENTER,
                                title.to_uppercase(),
                                font_display((24.0 * s).clamp(18.0, 28.0)),
                                SIGNAL_ACCENT,
                            );
                            ui.add_space(6.0 * s);
                        } else {
                            let total_h = (item_count as f32) * item_h + ((item_count - 1) as f32) * item_gap;
                            let top_pad = ((left_rect.height() - total_h) * 0.35).max(0.0);
                            if top_pad > 2.0 {
                                ui.add_space(top_pad);
                            }
                        }

                        for (i, (label, sub, _, accent)) in items.iter().enumerate() {
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new((list_w - 14.0).max(160.0), item_h),
                                Sense::hover(),
                            );
                            let (clicked, hovered) = draw_poster_nav_item(
                                ui,
                                &format!("main_btn_{}_{}", self.main_menu_view as u8, i),
                                rect,
                                s,
                                label,
                                sub.as_deref(),
                                active_cursor == i,
                                self.main_hover_anim[i.min(7)],
                                *accent,
                            );
                            if hovered {
                                hovered_idx = Some(i);
                            }
                            if clicked {
                                clicked_idx = Some(i);
                            }
                            if i + 1 < item_count {
                                ui.add_space(item_gap);
                            }
                        }
                    });
            });

            if let Some(h) = hovered_idx {
                match self.main_menu_view {
                    MainMenuView::Root => self.main_cursor = h,
                    MainMenuView::PlaySubmenu | MainMenuView::TrainingSubmenu => self.sub_cursor = h,
                }
            }
            if let Some(c) = clicked_idx {
                match self.main_menu_view {
                    MainMenuView::Root => self.main_cursor = c,
                    MainMenuView::PlaySubmenu | MainMenuView::TrainingSubmenu => self.sub_cursor = c,
                }
                self.trigger_main_menu_item(c, pack, p1_id, p2_id);
            }

            // Right Mode Info Card inside ContentArea (clean human title + description)
            let (mode_title, _, desc_key, mode_acc) = &items[active_cursor];
            let right_avail_w = (zones.content_area.max.x - margin_x - (left_rect.max.x + 28.0 * s)).max(180.0);
            let dossier_w = (390.0 * s).min(right_avail_w);
            let dossier_h = (122.0 * s).clamp(96.0, 144.0).min(zones.content_area.height() - 24.0);
            let dossier_x = zones.content_area.max.x - margin_x - dossier_w;
            if dossier_x >= left_rect.max.x + 16.0 * s {
                let dossier_rect = Rect::from_min_size(
                    Pos2::new(
                        dossier_x,
                        (zones.content_area.max.y - 24.0 * s - dossier_h)
                            .max(zones.content_area.min.y + 12.0),
                    ),
                    Vec2::new(dossier_w, dossier_h),
                );
                let painter = ui.painter();
                draw_chamfered_rect(
                    painter,
                    dossier_rect,
                    10.0 * s,
                    BG_VOID,
                    Stroke::new(1.0, HAIRLINE),
                );
                painter.rect_filled(
                    Rect::from_min_size(dossier_rect.min, Vec2::new(4.0, dossier_h)),
                    0.0,
                    *mode_acc,
                );
                painter.text(
                    Pos2::new(dossier_rect.min.x + 18.0 * s, dossier_rect.min.y + 24.0 * s),
                    Align2::LEFT_CENTER,
                    *mode_title,
                    font_display((28.0 * s).clamp(21.0, 32.0)),
                    TEXT_PRIMARY,
                );
                let desc_galley = painter.layout(
                    i18n.get(locale, desc_key).to_owned(),
                    font_body((14.0 * s).clamp(11.5, 16.0)),
                    TEXT_MUTED,
                    (dossier_w - 36.0 * s).max(120.0),
                );
                painter.galley(
                    Pos2::new(dossier_rect.min.x + 18.0 * s, dossier_rect.min.y + 46.0 * s),
                    desc_galley,
                    TEXT_MUTED,
                );
            }

            // ZONE 3 (BottomBar): Hints clipped left of FPS badge so they never overlap
            if settings.hud.show_footer_hints {
                let hints: &[(&str, &str)] = match self.main_menu_view {
                    MainMenuView::Root => &[
                        ("WASD / ↑↓", i18n.get(locale, "nav.move_cursor")),
                        ("ENTER / A", i18n.get(locale, "nav.confirm")),
                        ("F12", i18n.get(locale, "nav.cycle_lang")),
                    ],
                    MainMenuView::PlaySubmenu | MainMenuView::TrainingSubmenu => &[
                        ("WASD / ↑↓", i18n.get(locale, "nav.move_cursor")),
                        ("ENTER / A", i18n.get(locale, "nav.confirm")),
                        ("ESC / B", i18n.get(locale, "nav.back")),
                    ],
                };
                draw_footer_hints(ui.painter(), zones.hints_rect, hints);
            }
        });
    }

    fn draw_character_select(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        settings: &AppSettings,
    ) {
        let fighter_ids: Vec<String> = pack.fighter_ids().into_iter().map(str::to_owned).collect();
        if fighter_ids.is_empty() {
            return;
        }
        let (mut p1_idx, mut p2_idx, mut p1_ready, mut p2_ready, mut active_slot) = match self.screen {
            AppScreen::CharacterSelect {
                p1_idx,
                p2_idx,
                p1_ready,
                p2_ready,
                active_slot,
            } => (
                p1_idx % fighter_ids.len(),
                p2_idx % fighter_ids.len(),
                p1_ready,
                p2_ready,
                active_slot.min(1),
            ),
            _ => return,
        };

        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let slide = (1.0 - ease_out_expo(self.screen_enter_t)) * 32.0;
        let bar_anim = ease_out_expo(self.stat_bar_anim);

        let mut preview_dirty = false;
        let mut trigger_enter_match = false;
        let mut go_back = false;

        let arena_ids: Vec<String> = pack.arena_ids().into_iter().map(str::to_owned).collect();
        let mut arena_id_selected = self.selected_arena_id(pack);

        fullscreen_overlay_area("kairos_char_select", egui::Order::Middle).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, false, 0.52);

            // Top editorial header
            let top_bar = Rect::from_min_size(screen.min, Vec2::new(screen.width(), 64.0));
            painter.rect_filled(top_bar, 0.0, BG_PANEL);
            painter.line_segment(
                [Pos2::new(top_bar.min.x, top_bar.max.y), top_bar.max],
                Stroke::new(1.0, HAIRLINE),
            );
            painter.text(
                Pos2::new(screen.min.x + 32.0, top_bar.center().y),
                Align2::LEFT_CENTER,
                i18n.get(locale, "char_select.title"),
                font_display(28.0),
                TEXT_PRIMARY,
            );
            let stage_txt = i18n.format(
                locale,
                "char_select.stage_label",
                &[(
                    "arena",
                    &pack
                        .arena_display_name_for(&arena_id_selected, lang)
                        .to_uppercase(),
                )],
            );
            painter.text(
                Pos2::new(screen.max.x - 32.0, top_bar.center().y),
                Align2::RIGHT_CENTER,
                stage_txt,
                font_mono(12.0),
                TEXT_MUTED,
            );

            let layout = compute_char_select_layout(screen, slide);
            let card_w = layout.card_w;
            let card_top = layout.card_top;
            let card_h = layout.card_h;

            for side in 0..2usize {
                let fid = if side == 0 {
                    &fighter_ids[p1_idx]
                } else {
                    &fighter_ids[p2_idx]
                };
                let profile = pack.fighter_profile(fid);
                let accent = color_from_rgb(profile.accent_rgb());
                let is_ready = if side == 0 { p1_ready } else { p2_ready };
                let is_focused = active_slot == side;
                let card_x = if side == 0 {
                    layout.left_card_x
                } else {
                    layout.right_card_x
                };
                let card_rect = Rect::from_min_size(Pos2::new(card_x, card_top), Vec2::new(card_w, card_h));

                let border_color = if is_ready {
                    accent
                } else if is_focused {
                    HAIRLINE_BRIGHT
                } else {
                    HAIRLINE
                };
                {
                    let painter = ui.painter();
                    draw_chamfered_rect(
                        painter,
                        card_rect,
                        14.0,
                        BG_PANEL,
                        Stroke::new(if is_focused || is_ready { 2.0 } else { 1.0 }, border_color),
                    );

                    // Player / CPU side header & READY pill
                    let tag_key = if side == 0 {
                        if self.launch_mode == PendingLaunchMode::CpuVsCpu {
                            "char_select.cpu_tag"
                        } else {
                            "char_select.p1_tag"
                        }
                    } else if matches!(
                        self.launch_mode,
                        PendingLaunchMode::CpuVersus | PendingLaunchMode::CpuVsCpu
                    ) {
                        "char_select.cpu_tag"
                    } else {
                        "char_select.p2_tag"
                    };
                    painter.text(
                        Pos2::new(card_rect.min.x + 18.0, card_rect.min.y + 18.0),
                        Align2::LEFT_CENTER,
                        i18n.get(locale, tag_key),
                        font_mono(12.0),
                        accent,
                    );
                    let status_txt = if is_ready {
                        i18n.get(locale, "char_select.ready")
                    } else {
                        i18n.get(locale, "char_select.not_ready")
                    };
                    let status_rect = Rect::from_min_size(
                        Pos2::new(card_rect.max.x - 116.0, card_rect.min.y + 8.0),
                        Vec2::new(98.0, 22.0),
                    );
                    painter.rect_filled(
                        status_rect,
                        0.0,
                        if is_ready { accent } else { BG_PANEL_ELEVATED },
                    );
                    painter.text(
                        status_rect.center(),
                        Align2::CENTER_CENTER,
                        status_txt,
                        font_mono(10.5),
                        if is_ready { TEXT_DARK } else { TEXT_MUTED },
                    );

                    // Emblem + Name + Title + Archetype
                    let f_name = pack.fighter_display_name_for(fid, lang);
                    let arch_key = format!("archetype.{}", profile.archetype);
                    let arch_label = i18n.get(locale, &arch_key);
                    let emblem_rect = Rect::from_min_size(
                        Pos2::new(card_rect.min.x + 18.0, card_rect.min.y + 42.0),
                        Vec2::new(78.0, 78.0),
                    );
                    draw_fighter_emblem(painter, emblem_rect, f_name, arch_label, accent);

                    let text_left = emblem_rect.max.x + 14.0;
                    painter.text(
                        Pos2::new(text_left, emblem_rect.min.y + 2.0),
                        Align2::LEFT_TOP,
                        f_name.to_uppercase(),
                        font_display(44.0),
                        TEXT_PRIMARY,
                    );
                    if let Some(title) = pack.fighter_title_for(fid, lang) {
                        painter.text(
                            Pos2::new(text_left, emblem_rect.min.y + 52.0),
                            Align2::LEFT_TOP,
                            title,
                            font_mono(11.5),
                            accent,
                        );
                    }

                    // Bio paragraph
                    let bio_y = emblem_rect.max.y + 14.0;
                    if let Some(bio) = pack.fighter_bio_for(fid, lang) {
                        let galley = painter.layout(
                            bio.to_owned(),
                            font_body(13.0),
                            TEXT_MUTED,
                            card_w - 36.0,
                        );
                        painter.galley(Pos2::new(card_rect.min.x + 18.0, bio_y), galley, TEXT_MUTED);
                    }

                    // Attribute rating bars
                    let ratings_y = (bio_y + 70.0).min(card_rect.max.y - 162.0);
                    let bars = [
                        (i18n.get(locale, "char_select.stat_speed"), profile.ratings.speed),
                        (i18n.get(locale, "char_select.stat_range"), profile.ratings.range),
                        (i18n.get(locale, "char_select.stat_damage"), profile.ratings.damage),
                        (i18n.get(locale, "char_select.stat_defense"), profile.ratings.defense),
                    ];
                    for (bi, (lbl, val)) in bars.iter().enumerate() {
                        draw_rating_bar(
                            painter,
                            Pos2::new(card_rect.min.x + 18.0, ratings_y + (bi as f32) * 22.0),
                            card_w - 36.0,
                            lbl,
                            *val,
                            bar_anim,
                            accent,
                        );
                    }
                }

                // Roster selection chips at bottom of card (plus deterministic RANDOM slot for CPU modes)
                let show_random = side == 1
                    && matches!(
                        self.launch_mode,
                        PendingLaunchMode::CpuVersus | PendingLaunchMode::CpuVsCpu
                    );
                let total_chips = fighter_ids.len() + if show_random { 1 } else { 0 };
                let (chip_pad, chip_gap, chip_w, chip_y, chip_font) =
                    compute_char_select_chip_metrics(card_rect, total_chips);

                for (ri, r_id) in fighter_ids.iter().enumerate() {
                    let chip_rect = Rect::from_min_size(
                        Pos2::new(card_rect.min.x + chip_pad + (ri as f32) * (chip_w + chip_gap), chip_y),
                        Vec2::new(chip_w, 34.0),
                    );
                    let selected = if side == 0 { ri == p1_idx } else { ri == p2_idx };
                    let r_acc = color_from_rgb(pack.fighter_profile(r_id).accent_rgb());
                    let resp = ui.interact(
                        chip_rect,
                        ui.make_persistent_id(format!("cs_chip_{side}_{ri}")),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        active_slot = side;
                    }
                    let fill = if selected { r_acc } else { BG_PANEL_ELEVATED };
                    draw_chamfered_rect(
                        ui.painter(),
                        chip_rect,
                        6.0,
                        fill,
                        Stroke::new(1.0, if selected || resp.hovered() { r_acc } else { HAIRLINE }),
                    );
                    ui.painter().text(
                        chip_rect.center(),
                        Align2::CENTER_CENTER,
                        pack.fighter_display_name_for(r_id, lang).to_uppercase(),
                        font_display(chip_font),
                        if selected { TEXT_DARK } else { TEXT_PRIMARY },
                    );
                    if resp.clicked() {
                        active_slot = side;
                        if side == 0 {
                            if p1_idx != ri {
                                p1_idx = ri;
                                preview_dirty = true;
                            }
                            p1_ready = true;
                        } else {
                            if p2_idx != ri {
                                p2_idx = ri;
                                preview_dirty = true;
                            }
                            p2_ready = true;
                        }
                    }
                }

                if show_random {
                    let ri = fighter_ids.len();
                    let chip_rect = Rect::from_min_size(
                        Pos2::new(card_rect.min.x + chip_pad + (ri as f32) * (chip_w + chip_gap), chip_y),
                        Vec2::new(chip_w, 34.0),
                    );
                    let resp = ui.interact(
                        chip_rect,
                        ui.make_persistent_id("cs_chip_cpu_random"),
                        Sense::click(),
                    );
                    draw_chamfered_rect(
                        ui.painter(),
                        chip_rect,
                        6.0,
                        BG_PANEL_ELEVATED,
                        Stroke::new(1.0, if resp.hovered() { GUARD_AMBER } else { HAIRLINE }),
                    );
                    ui.painter().text(
                        chip_rect.center(),
                        Align2::CENTER_CENTER,
                        i18n.get(locale, "char_select.random_chip"),
                        font_mono((chip_font - 1.5).max(9.5)),
                        GUARD_AMBER,
                    );
                    if resp.clicked() {
                        active_slot = 1;
                        let step = ((self.orbit_yaw * 100.0) as usize) + p1_idx + 1;
                        let next_idx = (p2_idx + step.max(1)) % fighter_ids.len();
                        let picked = if fighter_ids.len() > 1 && next_idx == p2_idx {
                            (p2_idx + 1) % fighter_ids.len()
                        } else {
                            next_idx
                        };
                        if p2_idx != picked {
                            p2_idx = picked;
                            preview_dirty = true;
                        }
                        p2_ready = true;
                    }
                }
            }

            // CPU difficulty bar centered between cards when Versus CPU is active
            let center_x = layout.center_x;
            if matches!(
                self.launch_mode,
                PendingLaunchMode::CpuVersus | PendingLaunchMode::CpuVsCpu
            ) {
                let diff_box_w = layout.diff_box_w;
                let diff_top = screen.min.y + 88.0;
                ui.painter().text(
                    Pos2::new(center_x, diff_top),
                    Align2::CENTER_TOP,
                    i18n.get(locale, "char_select.diff_label"),
                    font_mono(10.5),
                    TEXT_MUTED,
                );
                let pill_gap = 6.0;
                let pill_w = (diff_box_w - pill_gap * 2.0) / 3.0;
                let pill_y = diff_top + 18.0;
                for (di, diff) in CpuDifficulty::ALL.iter().enumerate() {
                    let pill_x = center_x - diff_box_w * 0.5 + (di as f32) * (pill_w + pill_gap);
                    let pill_rect = Rect::from_min_size(Pos2::new(pill_x, pill_y), Vec2::new(pill_w, 30.0));
                    let selected = self.cpu_difficulty == *diff;
                    let resp = ui.interact(
                        pill_rect,
                        ui.make_persistent_id(format!("cs_cpu_diff_{di}")),
                        Sense::click(),
                    );
                    let pill_accent = match diff {
                        CpuDifficulty::Easy => STAMINA_CYAN,
                        CpuDifficulty::Normal => GUARD_AMBER,
                        CpuDifficulty::Hard => DANGER_RED,
                    };
                    draw_chamfered_rect(
                        ui.painter(),
                        pill_rect,
                        5.0,
                        if selected { pill_accent } else { BG_PANEL },
                        Stroke::new(1.0, if selected || resp.hovered() { pill_accent } else { HAIRLINE }),
                    );
                    ui.painter().text(
                        pill_rect.center(),
                        Align2::CENTER_CENTER,
                        i18n.get(locale, diff.i18n_key()),
                        font_mono(11.0),
                        if selected { TEXT_DARK } else { TEXT_PRIMARY },
                    );
                    if resp.clicked() {
                        self.cpu_difficulty = *diff;
                    }
                }
                let profile_rect = Rect::from_center_size(
                    Pos2::new(center_x, pill_y + 52.0),
                    Vec2::new(diff_box_w, 30.0),
                );
                let prof_delta = draw_stepper_row(
                    ui,
                    "cs_cpu_profile",
                    profile_rect,
                    i18n.get(locale, "char_select.profile_label"),
                    i18n.get(locale, self.cpu_profile.i18n_key()),
                    false,
                    STAMINA_CYAN,
                )
                .0;
                if prof_delta > 0 {
                    self.cpu_profile = self.cpu_profile.next();
                } else if prof_delta < 0 {
                    self.cpu_profile = self.cpu_profile.prev();
                }
            }

            // Center-bottom Arena + Rules selectors
            let mid_box_w = layout.mid_box_w;
            let arena_row_rect = Rect::from_center_size(
                Pos2::new(center_x, layout.arena_y),
                Vec2::new(mid_box_w, 34.0),
            );
            let arena_delta = draw_stepper_row(
                ui,
                "cs_arena_pick",
                arena_row_rect,
                i18n.get(locale, "char_select.arena_label"),
                pack.arena_display_name_for(&arena_id_selected, lang),
                false,
                STAMINA_CYAN,
            )
            .0;
            if arena_delta != 0 && !arena_ids.is_empty() {
                if arena_delta > 0 {
                    self.arena_idx = (self.arena_idx + 1) % arena_ids.len();
                } else {
                    self.arena_idx = (self.arena_idx + arena_ids.len() - 1) % arena_ids.len();
                }
                preview_dirty = true;
            }
            arena_id_selected = self.selected_arena_id(pack);

            let rules_row_rect = Rect::from_center_size(
                Pos2::new(center_x, layout.rules_y),
                Vec2::new(mid_box_w, 34.0),
            );
            let rules_delta = draw_stepper_row(
                ui,
                "cs_rules_pick",
                rules_row_rect,
                i18n.get(locale, "char_select.rules_label"),
                i18n.get(locale, self.rules_preset.i18n_key()),
                false,
                GUARD_AMBER,
            )
            .0;
            if rules_delta > 0 {
                self.rules_preset = self.rules_preset.next();
            } else if rules_delta < 0 {
                self.rules_preset = self.rules_preset.prev();
            }

            // Center-bottom Start Fight / Back CTA buttons
            let cta_w = layout.cta_w;
            let cta_rect = Rect::from_center_size(
                Pos2::new(center_x, layout.cta_y),
                Vec2::new(cta_w, 50.0),
            );
            let (cta_click, _) = draw_menu_button(
                ui,
                "cs_enter_arena",
                cta_rect,
                i18n.get(locale, "char_select.start_fight"),
                None,
                p1_ready && p2_ready,
                if p1_ready && p2_ready { 1.0 } else { 0.45 },
                P1_DEFAULT_ACCENT,
            );
            if cta_click {
                trigger_enter_match = true;
            }

            let back_rect = Rect::from_center_size(
                Pos2::new(center_x, layout.back_y),
                Vec2::new((cta_w * 0.72).min(mid_box_w), 34.0),
            );
            let (back_click, _) = draw_menu_button(
                ui,
                "cs_back_btn",
                back_rect,
                i18n.get(locale, "nav.back_short"),
                None,
                false,
                0.0,
                TEXT_MUTED,
            );
            if back_click {
                go_back = true;
            }

            if settings.hud.show_footer_hints {
                let footer = Rect::from_min_max(Pos2::new(screen.min.x, screen.max.y - 46.0), screen.max);
                draw_footer_hints(
                    ui.painter(),
                    footer,
                    &[
                        ("A / D", i18n.get(locale, "nav.move_cursor")),
                        ("W / S", i18n.get(locale, "nav.switch_side")),
                        ("ENTER / J", i18n.get(locale, "nav.confirm")),
                        ("ESC / L", i18n.get(locale, "nav.back")),
                    ],
                );
            }
        });

        if preview_dirty {
            self.stat_bar_anim = 0.0;
            self.pending_actions.push(UiScreenAction::PreviewMatchup {
                p1_id: fighter_ids[p1_idx].clone(),
                p2_id: fighter_ids[p2_idx].clone(),
                arena_id: arena_id_selected.clone(),
            });
        }
        if go_back {
            self.pending_actions.push(UiScreenAction::ReturnToMainMenu);
            self.enter_screen(AppScreen::MainMenu);
            return;
        }
        if trigger_enter_match {
            let launch_mode = self.launch_mode;
            let cpu_difficulty = self.cpu_difficulty;
            let rules_preset = self.rules_preset;
            self.enter_screen(AppScreen::InMatch {
                paused: false,
                show_move_list: false,
                move_list_player: 0,
                pause_cursor: 0,
            });
            self.pending_actions.push(UiScreenAction::EnterMatch {
                p1_id: fighter_ids[p1_idx].clone(),
                p2_id: fighter_ids[p2_idx].clone(),
                arena_id: arena_id_selected.clone(),
                rules_preset,
                launch_mode,
                cpu_difficulty,
            });
        } else {
            self.screen = AppScreen::CharacterSelect {
                p1_idx,
                p2_idx,
                p1_ready,
                p2_ready,
                active_slot,
            };
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_tournament_setup(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        _pack: &BaseModPack,
        _settings: &AppSettings,
    ) {
        let (mut size, mut human_slots, mut difficulty, mut cursor) = match self.screen {
            AppScreen::TournamentSetup {
                size,
                human_slots,
                difficulty,
                cursor,
            } => (size, human_slots, difficulty, cursor),
            _ => return,
        };
        let screen = ctx.content_rect();
        let mut launch_now = false;
        let mut go_back = false;

        fullscreen_overlay_area("kairos_tournament_setup", egui::Order::Foreground).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, false, 0.90);

            let panel_w = 520.0_f32.min(screen.width() * 0.90);
            let panel_h = 430.0;
            let panel = Rect::from_center_size(screen.center(), Vec2::new(panel_w, panel_h));
            draw_chamfered_rect(
                painter,
                panel,
                10.0,
                BG_PANEL,
                Stroke::new(1.2, HAIRLINE_BRIGHT),
            );
            painter.text(
                Pos2::new(panel.min.x + 28.0, panel.min.y + 32.0),
                Align2::LEFT_CENTER,
                i18n.get(locale, "tournament.setup_title"),
                font_display(28.0),
                TEXT_PRIMARY,
            );
            painter.text(
                Pos2::new(panel.min.x + 28.0, panel.min.y + 58.0),
                Align2::LEFT_CENTER,
                i18n.get(locale, "tournament.setup_subtitle"),
                font_mono(10.5),
                TEXT_MUTED,
            );
            painter.line_segment(
                [
                    Pos2::new(panel.min.x + 28.0, panel.min.y + 76.0),
                    Pos2::new(panel.max.x - 28.0, panel.min.y + 76.0),
                ],
                Stroke::new(1.0, SIGNAL_ACCENT),
            );

            let row_w = panel_w - 56.0;
            let x0 = panel.min.x + 28.0;
            let mut y = panel.min.y + 96.0;

            let size_val = match size {
                BracketSize::Four => i18n.get(locale, "tournament.slots_4"),
                BracketSize::Eight => i18n.get(locale, "tournament.slots_8"),
            };
            let (delta0, hov0) = draw_stepper_row(
                ui,
                "tourn_size",
                Rect::from_min_size(Pos2::new(x0, y), Vec2::new(row_w, 40.0)),
                i18n.get(locale, "tournament.bracket_size"),
                size_val,
                cursor == 0,
                SIGNAL_ACCENT,
            );
            if hov0 || delta0 != 0 {
                cursor = 0;
            }
            if delta0 != 0 {
                size = size.toggle();
                human_slots = human_slots.min(size.slots());
            }
            y += 50.0;

            let humans_txt = format!("{human_slots} / {}", size.slots());
            let (delta1, hov1) = draw_stepper_row(
                ui,
                "tourn_humans",
                Rect::from_min_size(Pos2::new(x0, y), Vec2::new(row_w, 40.0)),
                i18n.get(locale, "tournament.human_slots"),
                &humans_txt,
                cursor == 1,
                STAMINA_CYAN,
            );
            if hov1 || delta1 != 0 {
                cursor = 1;
            }
            if delta1 < 0 {
                human_slots = if human_slots == 0 {
                    size.slots()
                } else {
                    human_slots - 1
                };
            } else if delta1 > 0 {
                human_slots = (human_slots + 1) % (size.slots() + 1);
            }
            y += 50.0;

            let diff_txt = match difficulty {
                CpuDifficulty::Easy => i18n.get(locale, "char_select.diff_easy"),
                CpuDifficulty::Normal => i18n.get(locale, "char_select.diff_normal"),
                CpuDifficulty::Hard => i18n.get(locale, "char_select.diff_hard"),
            };
            let (delta2, hov2) = draw_stepper_row(
                ui,
                "tourn_diff",
                Rect::from_min_size(Pos2::new(x0, y), Vec2::new(row_w, 40.0)),
                i18n.get(locale, "tournament.cpu_difficulty"),
                diff_txt,
                cursor == 2,
                GUARD_AMBER,
            );
            if hov2 || delta2 != 0 {
                cursor = 2;
            }
            if delta2 < 0 {
                difficulty = match difficulty {
                    CpuDifficulty::Easy => CpuDifficulty::Hard,
                    CpuDifficulty::Normal => CpuDifficulty::Easy,
                    CpuDifficulty::Hard => CpuDifficulty::Normal,
                };
            } else if delta2 > 0 {
                difficulty = match difficulty {
                    CpuDifficulty::Easy => CpuDifficulty::Normal,
                    CpuDifficulty::Normal => CpuDifficulty::Hard,
                    CpuDifficulty::Hard => CpuDifficulty::Easy,
                };
            }
            y += 66.0;

            let (c_start, h_start) = draw_menu_button(
                ui,
                "tourn_start_btn",
                Rect::from_min_size(Pos2::new(x0, y), Vec2::new(row_w, 44.0)),
                i18n.get(locale, "tournament.start_bracket"),
                None,
                cursor == 3,
                if cursor == 3 { 1.0 } else { 0.0 },
                SIGNAL_ACCENT,
            );
            if h_start {
                cursor = 3;
            }
            if c_start {
                cursor = 3;
                launch_now = true;
            }
            y += 54.0;

            let (c_back, h_back) = draw_menu_button(
                ui,
                "tourn_back_btn",
                Rect::from_min_size(Pos2::new(x0, y), Vec2::new(row_w, 40.0)),
                i18n.get(locale, "tournament.back"),
                None,
                cursor == 4,
                if cursor == 4 { 1.0 } else { 0.0 },
                TEXT_PRIMARY,
            );
            if h_back {
                cursor = 4;
            }
            if c_back {
                go_back = true;
            }
        });

        if go_back {
            self.enter_screen(AppScreen::MainMenu);
        } else if launch_now {
            self.pending_actions.push(UiScreenAction::StartTournament {
                size,
                human_slots,
                difficulty,
            });
        } else {
            self.screen = AppScreen::TournamentSetup {
                size,
                human_slots,
                difficulty,
                cursor,
            };
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_tournament_bracket(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        _settings: &AppSettings,
    ) {
        let mut cursor = match self.screen {
            AppScreen::TournamentBracket { cursor } => cursor,
            _ => return,
        };
        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let has_champion = self
            .tournament_snapshot
            .as_ref()
            .and_then(|t| t.champion())
            .is_some();
        let mut trigger_btn: Option<usize> = None;

        fullscreen_overlay_area("kairos_tournament_bracket", egui::Order::Foreground).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, false, 0.92);

            let panel_w = (screen.width() * 0.90).clamp(620.0, 1080.0);
            let panel_h = (screen.height() * 0.84).clamp(460.0, 640.0);
            let panel = Rect::from_center_size(screen.center(), Vec2::new(panel_w, panel_h));
            draw_chamfered_rect(
                painter,
                panel,
                10.0,
                BG_PANEL,
                Stroke::new(1.2, HAIRLINE_BRIGHT),
            );
            painter.text(
                Pos2::new(panel.min.x + 28.0, panel.min.y + 30.0),
                Align2::LEFT_CENTER,
                i18n.get(locale, "tournament.bracket_title"),
                font_display(28.0),
                TEXT_PRIMARY,
            );
            painter.line_segment(
                [
                    Pos2::new(panel.min.x + 28.0, panel.min.y + 54.0),
                    Pos2::new(panel.max.x - 28.0, panel.min.y + 54.0),
                ],
                Stroke::new(1.0, SIGNAL_ACCENT),
            );

            if let Some(ref tourn) = self.tournament_snapshot {
                if let Some(champ) = tourn.champion() {
                    let champ_name = format!(
                        "{} ({})",
                        pack.fighter_display_name_for(&champ.fighter_id, lang)
                            .to_uppercase(),
                        champ.display_label
                    );
                    let champ_txt = i18n.format(
                        locale,
                        "tournament.champion_banner",
                        &[("fighter", &champ_name)],
                    );
                    let banner = Rect::from_min_size(
                        Pos2::new(panel.min.x + 28.0, panel.min.y + 66.0),
                        Vec2::new(panel_w - 56.0, 38.0),
                    );
                    draw_chamfered_rect(
                        painter,
                        banner,
                        6.0,
                        Color32::from_rgba_unmultiplied(255, 79, 23, 36),
                        Stroke::new(1.5, SIGNAL_ACCENT),
                    );
                    painter.text(
                        banner.center(),
                        Align2::CENTER_CENTER,
                        champ_txt,
                        font_display(20.0),
                        SIGNAL_ACCENT,
                    );
                }

                let rounds = tourn.size.round_count();
                let top_y = panel.min.y + if has_champion { 116.0 } else { 70.0 };
                let area_h = (panel.max.y - top_y - 84.0).max(200.0);
                let col_gap = 18.0;
                let col_w = ((panel_w - 56.0 - col_gap * ((rounds - 1) as f32)) / (rounds as f32))
                    .max(150.0);

                for round in 0..rounds {
                    let col_x = panel.min.x + 28.0 + (round as f32) * (col_w + col_gap);
                    let r_key = if rounds == 3 && round == 0 {
                        "tournament.round_qf"
                    } else if round + 1 == rounds {
                        "tournament.round_final"
                    } else {
                        "tournament.round_sf"
                    };
                    painter.text(
                        Pos2::new(col_x, top_y),
                        Align2::LEFT_TOP,
                        i18n.get(locale, r_key),
                        font_mono(10.5),
                        TEXT_MUTED,
                    );

                    let round_matches: Vec<(usize, &crate::tournament::BracketMatch)> = tourn
                        .matches
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| m.round == round)
                        .collect();
                    let count = round_matches.len().max(1);
                    let slot_h = (area_h - 26.0) / (count as f32);

                    for (ri, (m_idx, m)) in round_matches.iter().enumerate() {
                        let box_h = 64.0_f32.min(slot_h - 10.0).max(46.0);
                        let box_y = top_y + 24.0 + (ri as f32) * slot_h + (slot_h - box_h) * 0.5;
                        let box_rect =
                            Rect::from_min_size(Pos2::new(col_x, box_y), Vec2::new(col_w, box_h));
                        let is_active = tourn.current_match_idx == Some(*m_idx);
                        let stroke_col = if is_active {
                            SIGNAL_ACCENT
                        } else if m.winner.is_some() {
                            HAIRLINE_BRIGHT
                        } else {
                            HAIRLINE
                        };
                        draw_chamfered_rect(
                            painter,
                            box_rect,
                            6.0,
                            BG_PANEL_ELEVATED,
                            Stroke::new(if is_active { 1.6 } else { 1.0 }, stroke_col),
                        );

                        // Orthogonal bracket tree connector lines joining this match to next round
                        if round + 1 < rounds {
                            let mid_x = box_rect.max.x + col_gap * 0.5;
                            let line_col = if m.winner.is_some() {
                                SIGNAL_ACCENT
                            } else {
                                HAIRLINE
                            };
                            painter.line_segment(
                                [
                                    Pos2::new(box_rect.max.x, box_rect.center().y),
                                    Pos2::new(mid_x, box_rect.center().y),
                                ],
                                Stroke::new(1.0, line_col),
                            );
                            if ri % 2 == 0 && ri + 1 < count {
                                let pair_y = top_y
                                    + 24.0
                                    + ((ri + 1) as f32) * slot_h
                                    + (slot_h - box_h) * 0.5
                                    + box_h * 0.5;
                                let avg_y = (box_rect.center().y + pair_y) * 0.5;
                                painter.line_segment(
                                    [Pos2::new(mid_x, box_rect.center().y), Pos2::new(mid_x, pair_y)],
                                    Stroke::new(1.0, HAIRLINE_BRIGHT),
                                );
                                painter.line_segment(
                                    [Pos2::new(mid_x, avg_y), Pos2::new(box_rect.max.x + col_gap, avg_y)],
                                    Stroke::new(1.0, HAIRLINE_BRIGHT),
                                );
                            }
                        }

                        for (side_idx, slot_opt) in [m.p1, m.p2].into_iter().enumerate() {
                            let row_y = box_rect.min.y
                                + if side_idx == 0 {
                                    box_h * 0.28
                                } else {
                                    box_h * 0.72
                                };
                            let is_win = slot_opt.is_some() && m.winner == slot_opt;
                            let (lbl, col) = if let Some(s) = slot_opt
                                && let Some(p) = tourn.participants.get(s)
                            {
                                let kind_tag = match p.control {
                                    ParticipantControl::Human => {
                                        i18n.get(locale, "tournament.human_badge")
                                    }
                                    ParticipantControl::Cpu(_) => {
                                        i18n.get(locale, "tournament.cpu_badge")
                                    }
                                };
                                (
                                    format!("{} [{}]", p.display_label, kind_tag),
                                    if is_win {
                                        SIGNAL_ACCENT
                                    } else {
                                        TEXT_PRIMARY
                                    },
                                )
                            } else {
                                (i18n.get(locale, "tournament.tbd").to_owned(), TEXT_MUTED)
                            };
                            painter.text(
                                Pos2::new(box_rect.min.x + 10.0, row_y),
                                Align2::LEFT_CENTER,
                                lbl,
                                font_mono(10.5),
                                col,
                            );
                        }
                    }
                }
            }

            let btn_y = panel.max.y - 56.0;
            let btn_gap = 12.0;
            let btn_w = (panel_w - 56.0 - btn_gap * 2.0) / 3.0;
            let primary_lbl = if has_champion {
                i18n.get(locale, "tournament.new_bracket")
            } else {
                i18n.get(locale, "tournament.launch_next")
            };
            let btns = [
                (primary_lbl, SIGNAL_ACCENT),
                (i18n.get(locale, "tournament.new_bracket"), STAMINA_CYAN),
                (i18n.get(locale, "tournament.exit_bracket"), TEXT_PRIMARY),
            ];
            for (i, (lbl, col)) in btns.iter().enumerate() {
                let rect = Rect::from_min_size(
                    Pos2::new(panel.min.x + 28.0 + (i as f32) * (btn_w + btn_gap), btn_y),
                    Vec2::new(btn_w, 40.0),
                );
                let (clicked, hovered) = draw_menu_button(
                    ui,
                    &format!("tourn_brk_btn_{i}"),
                    rect,
                    lbl,
                    None,
                    cursor == i,
                    if cursor == i { 1.0 } else { 0.0 },
                    *col,
                );
                if hovered {
                    cursor = i;
                }
                if clicked {
                    cursor = i;
                    trigger_btn = Some(i);
                }
            }
        });

        self.screen = AppScreen::TournamentBracket { cursor };
        if let Some(choice) = trigger_btn {
            match choice {
                0 if !has_champion => {
                    self.pending_actions
                        .push(UiScreenAction::LaunchTournamentNextMatch);
                }
                0 | 1 => {
                    self.enter_screen(AppScreen::TournamentSetup {
                        size: BracketSize::Four,
                        human_slots: 1,
                        difficulty: self.cpu_difficulty,
                        cursor: 0,
                    });
                }
                _ => self.enter_screen(AppScreen::MainMenu),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_combat_hud(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        state: &GameState,
        p1_id: &str,
        p2_id: &str,
        active_mode: SessionMode,
        settings: &AppSettings,
    ) {
        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let p1_base_hp = pack
            .fighter_pack(p1_id)
            .map(|fp| fp.stats.max_hp)
            .unwrap_or(1000);
        let p2_base_hp = pack
            .fighter_pack(p2_id)
            .map(|fp| fp.stats.max_hp)
            .unwrap_or(1000);
        let p1_max_hp = kairos_sim::effective_max_hp(p1_base_hp, &state.rules) as f32;
        let p2_max_hp = kairos_sim::effective_max_hp(p2_base_hp, &state.rules) as f32;
        let p1_max_stm = pack
            .fighter_pack(p1_id)
            .map(|fp| fp.stats.max_stamina as f32)
            .unwrap_or(100.0);
        let p2_max_stm = pack
            .fighter_pack(p2_id)
            .map(|fp| fp.stats.max_stamina as f32)
            .unwrap_or(100.0);
        let p1_max_grd = pack
            .fighter_pack(p1_id)
            .map(|fp| fp.stats.max_guard_gauge as f32)
            .unwrap_or(100.0);
        let p2_max_grd = pack
            .fighter_pack(p2_id)
            .map(|fp| fp.stats.max_guard_gauge as f32)
            .unwrap_or(100.0);

        let p1_hp = ((state.fighters[0].hp as f32) / p1_max_hp.max(1.0)).clamp(0.0, 1.0);
        let p2_hp = ((state.fighters[1].hp as f32) / p2_max_hp.max(1.0)).clamp(0.0, 1.0);
        let p1_stm = ((state.fighters[0].stamina as f32) / p1_max_stm.max(1.0)).clamp(0.0, 1.0);
        let p2_stm = ((state.fighters[1].stamina as f32) / p2_max_stm.max(1.0)).clamp(0.0, 1.0);
        let p1_grd = ((state.fighters[0].guard_gauge as f32) / p1_max_grd.max(1.0)).clamp(0.0, 1.0);
        let p2_grd = ((state.fighters[1].guard_gauge as f32) / p2_max_grd.max(1.0)).clamp(0.0, 1.0);

        let p1_accent = color_from_rgb(pack.fighter_profile(p1_id).accent_rgb());
        let p2_accent = color_from_rgb(pack.fighter_profile(p2_id).accent_rgb());
        let p1_trail = self.p1_hp_trail;
        let p2_trail = self.p2_hp_trail;

        fullscreen_overlay_area("kairos_combat_hud", egui::Order::Background)
            .interactable(false)
            .show(ctx, |ui| {
                let painter = ui.painter();
                let center_x = screen.center().x;
                let top_y = screen.min.y + 18.0;

                let hud_scale = settings.hud.hud_scale.clamp(0.80, 1.25);
                let clock_w = 108.0 * hud_scale;
                let clock_rect = Rect::from_center_size(
                    Pos2::new(center_x, top_y + 22.0 * hud_scale),
                    Vec2::new(clock_w, 50.0 * hud_scale),
                );
                draw_chamfered_rect(
                    painter,
                    clock_rect,
                    8.0,
                    BG_PANEL,
                    Stroke::new(1.5, HAIRLINE_BRIGHT),
                );
                let secs = if state.rules.infinite_time {
                    (state.frame / 60).min(999)
                } else {
                    u32::from(state.round_timer_frames.div_ceil(60).min(99))
                };
                let clock_col = if !state.rules.infinite_time && secs <= 10 {
                    DANGER_RED
                } else {
                    TEXT_PRIMARY
                };
                painter.text(
                    Pos2::new(clock_rect.center().x, clock_rect.min.y + 19.0 * hud_scale),
                    Align2::CENTER_CENTER,
                    format!("{secs:02}"),
                    font_display(32.0 * hud_scale),
                    clock_col,
                );
                let mode_tag = match active_mode {
                    SessionMode::Online => i18n.get(locale, "hud.online_tag").to_owned(),
                    SessionMode::Spectating => i18n.get(locale, "hud.spectator_tag").to_owned(),
                    SessionMode::Replay | SessionMode::ReplayTakeover => {
                        i18n.get(locale, "hud.replay_tag").to_owned()
                    }
                    SessionMode::Local
                        if self.launch_mode == PendingLaunchMode::ComboTrials =>
                    {
                        i18n.get(locale, "menu.combo_trials").to_uppercase()
                    }
                    SessionMode::Local if self.launch_mode == PendingLaunchMode::Arcade => {
                        i18n.get(locale, "menu.arcade").to_uppercase()
                    }
                    SessionMode::Local if self.launch_mode == PendingLaunchMode::Survival => {
                        i18n.get(locale, "menu.survival").to_uppercase()
                    }
                    SessionMode::Local if self.watch_mode_active => {
                        i18n.get(locale, "hud.watch_tag").to_owned()
                    }
                    SessionMode::Local
                        if state.rules.auto_regenerate
                            || self.launch_mode == PendingLaunchMode::Training =>
                    {
                        i18n.get(locale, "hud.training_tag").to_owned()
                    }
                    SessionMode::Local if !state.rules.infinite_time => i18n.format(
                        locale,
                        "hud.round_announce",
                        &[("round", &state.current_round.to_string())],
                    ),
                    SessionMode::Local => i18n.get(locale, "hud.round_label").to_owned(),
                };
                painter.text(
                    Pos2::new(clock_rect.center().x, clock_rect.max.y - 10.0 * hud_scale),
                    Align2::CENTER_CENTER,
                    mode_tag,
                    font_mono(9.0 * hud_scale),
                    TEXT_MUTED,
                );

                // Round win pips tucked right below the center clock
                if !state.rules.auto_regenerate {
                    let target_wins = state.rules.rounds_to_win.clamp(1, 5);
                    let pip_w = 14.0 * hud_scale;
                    let pip_h = 6.0 * hud_scale;
                    let pip_gap = 4.0 * hud_scale;
                    let pip_y = clock_rect.max.y + 7.0 * hud_scale;
                    for r in 0..target_wins {
                        let p1_won = r < state.p1_rounds;
                        let p1_pip_x =
                            center_x - 6.0 * hud_scale - ((r as f32 + 1.0) * pip_w) - (r as f32) * pip_gap;
                        draw_chamfered_rect(
                            painter,
                            Rect::from_min_size(Pos2::new(p1_pip_x, pip_y), Vec2::new(pip_w, pip_h)),
                            2.0,
                            if p1_won { p1_accent } else { BG_PANEL },
                            Stroke::new(1.0, if p1_won { p1_accent } else { HAIRLINE_BRIGHT }),
                        );

                        let p2_won = r < state.p2_rounds;
                        let p2_pip_x = center_x + 6.0 * hud_scale + (r as f32) * (pip_w + pip_gap);
                        draw_chamfered_rect(
                            painter,
                            Rect::from_min_size(Pos2::new(p2_pip_x, pip_y), Vec2::new(pip_w, pip_h)),
                            2.0,
                            if p2_won { p2_accent } else { BG_PANEL },
                            Stroke::new(1.0, if p2_won { p2_accent } else { HAIRLINE_BRIGHT }),
                        );
                    }
                }

                let bar_w = (((screen.width() - clock_w - 110.0) * 0.5) * hud_scale.min(1.08))
                    .clamp(180.0, 480.0);
                // P1 left side
                let p1_x = center_x - clock_w * 0.5 - 16.0 - bar_w;
                painter.text(
                    Pos2::new(p1_x, top_y),
                    Align2::LEFT_TOP,
                    pack.fighter_display_name_for(p1_id, lang).to_uppercase(),
                    font_display(18.0 * hud_scale),
                    p1_accent,
                );
                draw_health_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p1_x, top_y + 24.0 * hud_scale),
                        Vec2::new(bar_w, 22.0 * hud_scale),
                    ),
                    p1_hp,
                    p1_trail,
                    p1_accent,
                    false,
                );
                draw_resource_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p1_x, top_y + 52.0 * hud_scale),
                        Vec2::new(bar_w * 0.68, 12.0 * hud_scale),
                    ),
                    p1_stm,
                    STAMINA_CYAN,
                    Some(i18n.get(locale, "hud.stamina_label")),
                    false,
                );
                draw_resource_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p1_x + bar_w * 0.70, top_y + 52.0 * hud_scale),
                        Vec2::new(bar_w * 0.30, 12.0 * hud_scale),
                    ),
                    p1_grd,
                    GUARD_AMBER,
                    Some(i18n.get(locale, "hud.guard_label")),
                    false,
                );
                let p1_pos_ratio = ((state.fighters[0].posture as f32) / p1_max_grd.max(1.0)).clamp(0.0, 1.0);
                let p1_pos_col = if p1_pos_ratio >= 0.70 {
                    DANGER_RED
                } else {
                    Color32::from_rgb(240, 118, 52)
                };
                draw_resource_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p1_x, top_y + 68.0 * hud_scale),
                        Vec2::new(bar_w * 0.44, 11.0 * hud_scale),
                    ),
                    p1_pos_ratio,
                    p1_pos_col,
                    Some(i18n.get(locale, "hud.posture_label")),
                    false,
                );
                draw_kairos_meter_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p1_x + bar_w * 0.46, top_y + 68.0 * hud_scale),
                        Vec2::new(bar_w * 0.54, 11.0 * hud_scale),
                    ),
                    state.fighters[0].kairos_meter,
                    i18n.get(locale, "hud.kairos_label"),
                    false,
                );

                // P2 right side
                let p2_x = center_x + clock_w * 0.5 + 16.0;
                painter.text(
                    Pos2::new(p2_x + bar_w, top_y),
                    Align2::RIGHT_TOP,
                    pack.fighter_display_name_for(p2_id, lang).to_uppercase(),
                    font_display(18.0 * hud_scale),
                    p2_accent,
                );
                draw_health_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p2_x, top_y + 24.0 * hud_scale),
                        Vec2::new(bar_w, 22.0 * hud_scale),
                    ),
                    p2_hp,
                    p2_trail,
                    p2_accent,
                    true,
                );
                draw_resource_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p2_x, top_y + 52.0 * hud_scale),
                        Vec2::new(bar_w * 0.30, 12.0 * hud_scale),
                    ),
                    p2_grd,
                    GUARD_AMBER,
                    Some(i18n.get(locale, "hud.guard_label")),
                    true,
                );
                draw_resource_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p2_x + bar_w * 0.32, top_y + 52.0 * hud_scale),
                        Vec2::new(bar_w * 0.68, 12.0 * hud_scale),
                    ),
                    p2_stm,
                    STAMINA_CYAN,
                    Some(i18n.get(locale, "hud.stamina_label")),
                    true,
                );
                let p2_pos_ratio = ((state.fighters[1].posture as f32) / p2_max_grd.max(1.0)).clamp(0.0, 1.0);
                let p2_pos_col = if p2_pos_ratio >= 0.70 {
                    DANGER_RED
                } else {
                    Color32::from_rgb(240, 118, 52)
                };
                draw_kairos_meter_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p2_x, top_y + 68.0 * hud_scale),
                        Vec2::new(bar_w * 0.54, 11.0 * hud_scale),
                    ),
                    state.fighters[1].kairos_meter,
                    i18n.get(locale, "hud.kairos_label"),
                    true,
                );
                draw_resource_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(p2_x + bar_w * 0.56, top_y + 68.0 * hud_scale),
                        Vec2::new(bar_w * 0.44, 11.0 * hud_scale),
                    ),
                    p2_pos_ratio,
                    p2_pos_col,
                    Some(i18n.get(locale, "hud.posture_label")),
                    true,
                );

                // Transient Perfect Parry / Kairos Cancel Swiss-Brutalist callout
                if let Some(key) = self.hud_callout_key
                    && self.hud_callout_timer > 0.0
                {
                    let fade = (self.hud_callout_timer / 0.25).clamp(0.0, 1.0);
                    let call_accent = if key == "hud.perfect_parry" {
                        Color32::from_rgb(245, 250, 255)
                    } else if self.hud_callout_player == 0 {
                        STAMINA_CYAN
                    } else {
                        P2_DEFAULT_ACCENT
                    };
                    let badge_x = if self.hud_callout_player == 0 {
                        p1_x + bar_w * 0.48
                    } else {
                        p2_x + bar_w * 0.52
                    };
                    let badge_rect = Rect::from_center_size(
                        Pos2::new(badge_x, top_y + 104.0 * hud_scale),
                        Vec2::new(196.0 * hud_scale, 28.0 * hud_scale),
                    );
                    draw_chamfered_rect(
                        painter,
                        badge_rect,
                        6.0,
                        with_alpha(BG_PANEL_ELEVATED, (235.0 * fade) as u8),
                        Stroke::new(1.5, with_alpha(call_accent, (255.0 * fade) as u8)),
                    );
                    painter.text(
                        badge_rect.center(),
                        Align2::CENTER_CENTER,
                        i18n.get(locale, key),
                        font_display(13.0 * hud_scale),
                        with_alpha(call_accent, (255.0 * fade) as u8),
                    );
                }

                // Full-screen Swiss-Brutalist Round / Fight / K.O. / Time Over banner
                if let Some(key) = self.banner_key
                    && self.banner_timer > 0.0
                {
                    let prog = 1.0 - (self.banner_timer / self.banner_duration.max(0.01)).clamp(0.0, 1.0);
                    let fade_in = (prog * 6.0).clamp(0.0, 1.0);
                    let fade_out = (self.banner_timer / 0.22).clamp(0.0, 1.0);
                    let alpha = fade_in.min(fade_out);
                    let pop = 0.88 + 0.12 * ease_out_expo(fade_in);
                    let banner_accent = match key {
                        "hud.ko_banner" | "hud.double_ko_banner" => DANGER_RED,
                        "hud.time_over_banner" => GUARD_AMBER,
                        "hud.fight_banner" => P1_DEFAULT_ACCENT,
                        _ => STAMINA_CYAN,
                    };
                    let banner_txt = if key == "hud.round_announce" {
                        i18n.format(locale, key, &[("round", &self.banner_round.to_string())])
                    } else {
                        i18n.get(locale, key).to_owned()
                    };
                    let ribbon = Rect::from_center_size(
                        screen.center(),
                        Vec2::new((screen.width() * 0.62).clamp(320.0, 740.0), 86.0 * pop),
                    );
                    draw_chamfered_rect(
                        painter,
                        ribbon,
                        10.0,
                        Color32::from_rgba_unmultiplied(11, 14, 20, (232.0 * alpha) as u8),
                        Stroke::new(2.0, with_alpha(banner_accent, (255.0 * alpha) as u8)),
                    );
                    painter.text(
                        ribbon.center(),
                        Align2::CENTER_CENTER,
                        banner_txt,
                        font_display(46.0 * pop),
                        with_alpha(TEXT_PRIMARY, (255.0 * alpha) as u8),
                    );
                }

                // Non-interactive Swiss-Brutalist Spectator bar OR pause/camera hints
                if active_mode == SessionMode::Spectating
                    && let Some(ref spec) = self.spectator_hud
                {
                    let strip_w = (screen.width() - 48.0).clamp(360.0, 860.0);
                    let strip = Rect::from_center_size(
                        Pos2::new(center_x, screen.max.y - 34.0),
                        Vec2::new(strip_w, 42.0),
                    );
                    draw_chamfered_rect(
                        painter,
                        strip,
                        6.0,
                        Color32::from_rgba_unmultiplied(11, 14, 20, 224),
                        Stroke::new(1.5, STAMINA_CYAN),
                    );
                    let sync_text = i18n.format(
                        locale,
                        spec.sync_key,
                        &[("frame", &spec.sync_frame.to_string())],
                    );
                    let stats_line = i18n.format(
                        locale,
                        "hud.spectator_stats",
                        &[
                            ("room", &spec.room_code),
                            ("p1_rounds", &state.p1_rounds.to_string()),
                            ("p2_rounds", &state.p2_rounds.to_string()),
                            ("streak", &spec.win_streak.to_string()),
                            ("specs", &spec.spectator_count.to_string()),
                            ("queue", &spec.queue_len.to_string()),
                            ("sync", &sync_text),
                        ],
                    );
                    painter.text(
                        Pos2::new(strip.min.x + 14.0, strip.center().y - 7.0),
                        Align2::LEFT_CENTER,
                        stats_line,
                        font_mono(11.0),
                        TEXT_PRIMARY,
                    );
                    let cam_line = i18n.format(
                        locale,
                        "hud.spectator_controls",
                        &[("cam", i18n.get(locale, spec.cam_key))],
                    );
                    painter.text(
                        Pos2::new(strip.min.x + 14.0, strip.center().y + 9.0),
                        Align2::LEFT_CENTER,
                        cam_line,
                        font_mono(10.0),
                        STAMINA_CYAN,
                    );
                } else if self.watch_mode_active {
                    let strip_w = (screen.width() - 48.0).clamp(360.0, 760.0);
                    let strip = Rect::from_center_size(
                        Pos2::new(center_x, screen.max.y - 30.0),
                        Vec2::new(strip_w, 34.0),
                    );
                    draw_chamfered_rect(
                        painter,
                        strip,
                        6.0,
                        BG_PANEL,
                        Stroke::new(1.0, SIGNAL_ACCENT),
                    );
                    let watch_line = i18n.format(
                        locale,
                        "hud.watch_controls",
                        &[("cam", i18n.get(locale, self.watch_cam_key))],
                    );
                    painter.text(
                        strip.center(),
                        Align2::CENTER_CENTER,
                        watch_line,
                        font_mono(10.5),
                        TEXT_PRIMARY,
                    );
                } else if settings.hud.show_footer_hints {
                    let cam_key = if self.cam_soft_lock {
                        "hud.cam_soft_lock"
                    } else {
                        "hud.cam_free_360"
                    };
                    painter.text(
                        Pos2::new(screen.max.x - 24.0, screen.max.y - 32.0),
                        Align2::RIGHT_BOTTOM,
                        i18n.get(locale, cam_key),
                        font_mono(10.0),
                        with_alpha(STAMINA_CYAN, 200),
                    );
                    painter.text(
                        Pos2::new(screen.max.x - 24.0, screen.max.y - 16.0),
                        Align2::RIGHT_BOTTOM,
                        i18n.get(locale, "hud.pause_hint"),
                        font_mono(10.5),
                        with_alpha(TEXT_MUTED, 190),
                    );
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_victory_overlay(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        state: &GameState,
        p1_id: &str,
        p2_id: &str,
    ) {
        let winner = match state.round_phase {
            kairos_sim::RoundPhase::MatchOver { winner } => winner,
            _ => return,
        };
        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let p1_name = pack.fighter_display_name_for(p1_id, lang).to_uppercase();
        let p2_name = pack.fighter_display_name_for(p2_id, lang).to_uppercase();
        let p1_accent = color_from_rgb(pack.fighter_profile(p1_id).accent_rgb());
        let p2_accent = color_from_rgb(pack.fighter_profile(p2_id).accent_rgb());

        let (headline, accent) = match winner {
            Some(0) => (
                i18n.format(locale, "hud.p1_wins", &[("fighter_name", &p1_name)]),
                p1_accent,
            ),
            Some(1) => {
                let key = if self.launch_mode == PendingLaunchMode::CpuVersus {
                    "hud.cpu_wins"
                } else {
                    "hud.p2_wins"
                };
                (
                    i18n.format(locale, key, &[("fighter_name", &p2_name)]),
                    p2_accent,
                )
            }
            _ => (i18n.get(locale, "hud.draw_match").to_owned(), GUARD_AMBER),
        };
        let score_txt = i18n.format(
            locale,
            "hud.final_score",
            &[
                ("p1_rounds", &state.p1_rounds.to_string()),
                ("p2_rounds", &state.p2_rounds.to_string()),
            ],
        );

        let mut cursor = self.victory_cursor.min(2);
        let mut clicked = None;
        let mut hovered = None;

        fullscreen_overlay_area("kairos_victory_overlay", egui::Order::Foreground).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, false, 0.86);

            let panel_w = 480.0_f32.min(screen.width() * 0.88);
            let panel_h = 436.0;
            let panel = Rect::from_center_size(screen.center(), Vec2::new(panel_w, panel_h));
            draw_chamfered_rect(
                painter,
                panel,
                14.0,
                BG_PANEL,
                Stroke::new(1.5, accent),
            );
            painter.text(
                Pos2::new(panel.center().x, panel.min.y + 38.0),
                Align2::CENTER_CENTER,
                headline,
                font_display(30.0),
                accent,
            );
            painter.text(
                Pos2::new(panel.center().x, panel.min.y + 72.0),
                Align2::CENTER_CENTER,
                score_txt,
                font_mono(14.0),
                TEXT_PRIMARY,
            );
            painter.line_segment(
                [
                    Pos2::new(panel.min.x + 28.0, panel.min.y + 92.0),
                    Pos2::new(panel.max.x - 28.0, panel.min.y + 92.0),
                ],
                Stroke::new(1.0, HAIRLINE_BRIGHT),
            );

            // Match telemetry summary (P1 vs P2)
            let stats_rect = Rect::from_min_size(
                Pos2::new(panel.min.x + 28.0, panel.min.y + 106.0),
                Vec2::new(panel_w - 56.0, 128.0),
            );
            draw_chamfered_rect(
                painter,
                stats_rect,
                8.0,
                BG_PANEL_ELEVATED,
                Stroke::new(1.0, HAIRLINE),
            );
            painter.text(
                Pos2::new(stats_rect.min.x + 14.0, stats_rect.min.y + 18.0),
                Align2::LEFT_CENTER,
                &p1_name,
                font_mono(11.5),
                p1_accent,
            );
            painter.text(
                Pos2::new(stats_rect.max.x - 14.0, stats_rect.min.y + 18.0),
                Align2::RIGHT_CENTER,
                &p2_name,
                font_mono(11.5),
                p2_accent,
            );

            let stat_rows = [
                (
                    i18n.get(locale, "hud.stat_parries"),
                    state.match_stats[0].perfect_parries,
                    state.match_stats[1].perfect_parries,
                ),
                (
                    i18n.get(locale, "hud.stat_cancels"),
                    state.match_stats[0].kairos_cancels,
                    state.match_stats[1].kairos_cancels,
                ),
                (
                    i18n.get(locale, "hud.stat_combo"),
                    state.match_stats[0].max_combo,
                    state.match_stats[1].max_combo,
                ),
            ];
            for (ri, (label, v1, v2)) in stat_rows.iter().enumerate() {
                let ry = stats_rect.min.y + 48.0 + (ri as f32) * 28.0;
                painter.text(
                    Pos2::new(stats_rect.min.x + 16.0, ry),
                    Align2::LEFT_CENTER,
                    format!("{v1}"),
                    font_display(16.0),
                    TEXT_PRIMARY,
                );
                painter.text(
                    Pos2::new(stats_rect.center().x, ry),
                    Align2::CENTER_CENTER,
                    *label,
                    font_mono(11.0),
                    TEXT_MUTED,
                );
                painter.text(
                    Pos2::new(stats_rect.max.x - 16.0, ry),
                    Align2::RIGHT_CENTER,
                    format!("{v2}"),
                    font_display(16.0),
                    TEXT_PRIMARY,
                );
            }

            // 3 Action Buttons: Next Bracket Match / Rematch / Change Fighters / Main Menu
            let primary_label = if self.in_tournament_match {
                let is_last = self
                    .tournament_snapshot
                    .as_ref()
                    .and_then(|t| t.current_match_idx.zip(Some(t.matches.len())))
                    .is_some_and(|(idx, len)| idx + 1 >= len);
                if is_last {
                    i18n.get(locale, "hud.tournament_view_champion")
                } else {
                    i18n.get(locale, "hud.tournament_next")
                }
            } else if self.launch_mode == PendingLaunchMode::Arcade {
                if winner == Some(0) && !self.arcade_snapshot.as_ref().is_some_and(|a| a.stage_idx + 1 >= a.stages.len()) {
                    i18n.get(locale, "solo.arcade_next")
                } else {
                    i18n.get(locale, "solo.arcade_restart")
                }
            } else if self.launch_mode == PendingLaunchMode::Survival {
                if winner == Some(0) {
                    i18n.get(locale, "solo.survival_next")
                } else {
                    i18n.get(locale, "solo.survival_retry")
                }
            } else {
                i18n.get(locale, "hud.rematch")
            };
            let btns = [
                (primary_label, accent),
                (i18n.get(locale, "hud.change_fighters"), STAMINA_CYAN),
                (i18n.get(locale, "hud.return_menu"), TEXT_PRIMARY),
            ];
            for (i, (lbl, col)) in btns.iter().enumerate() {
                let rect = Rect::from_min_size(
                    Pos2::new(panel.min.x + 28.0, panel.min.y + 254.0 + (i as f32) * 54.0),
                    Vec2::new(panel_w - 56.0, 44.0),
                );
                let (c, h) = draw_menu_button(
                    ui,
                    &format!("victory_btn_{i}"),
                    rect,
                    lbl,
                    None,
                    cursor == i,
                    self.victory_hover_anim[i],
                    *col,
                );
                if h {
                    hovered = Some(i);
                }
                if c {
                    clicked = Some(i);
                }
            }
        });

        if let Some(h) = hovered {
            cursor = h;
        }
        self.victory_cursor = cursor;
        if let Some(c) = clicked {
            self.trigger_victory_item(c, pack, p1_id, p2_id);
        }
    }

    fn draw_solo_hud(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        _pack: &BaseModPack,
        settings: &AppSettings,
    ) {
        if let Some(ref arcade) = self.arcade_snapshot {
            let msg = i18n.format(
                locale,
                "solo.arcade_stage",
                &[
                    ("cur", &(arcade.stage_idx + 1).to_string()),
                    ("tot", &arcade.stages.len().to_string()),
                ],
            );
            egui::Area::new(egui::Id::unique("kairos_arcade_hud"))
                .order(egui::Order::Background)
                .fixed_pos(Pos2::new(24.0, 114.0))
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(10, 13, 18, 210))
                        .stroke(Stroke::new(1.0, SIGNAL_ACCENT))
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(msg).monospace().color(SIGNAL_ACCENT));
                        });
                });
        } else if let Some(ref surv) = self.survival_snapshot {
            let best = surv.best_streak.max(settings.survival_best_streak);
            let msg = i18n.format(
                locale,
                "solo.survival_hud",
                &[
                    ("streak", &surv.streak.to_string()),
                    ("best", &best.to_string()),
                ],
            );
            egui::Area::new(egui::Id::unique("kairos_survival_hud"))
                .order(egui::Order::Background)
                .fixed_pos(Pos2::new(24.0, 114.0))
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(10, 13, 18, 210))
                        .stroke(Stroke::new(1.0, GUARD_AMBER))
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(msg).monospace().color(GUARD_AMBER));
                        });
                });
        } else if let Some(ref trials) = self.combo_trial_snapshot
            && let Some(trial) = trials.current_trial()
        {
            let mut next_clicked = false;
            let mut prev_clicked = false;
            let header = i18n.format(
                locale,
                "solo.trial_header",
                &[
                    ("cur", &(trials.trial_idx + 1).to_string()),
                    ("tot", &trials.trials.len().to_string()),
                    ("done", &trials.completed_count().to_string()),
                ],
            );
            egui::Area::new(egui::Id::unique("kairos_trials_hud"))
                .order(egui::Order::Foreground)
                .fixed_pos(Pos2::new(24.0, 116.0))
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(10, 13, 18, 224))
                        .stroke(Stroke::new(1.0, STAMINA_CYAN))
                        .inner_margin(egui::Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_min_width(250.0);
                            ui.label(
                                egui::RichText::new(header)
                                    .monospace()
                                    .strong()
                                    .color(STAMINA_CYAN),
                            );
                            ui.label(i18n.get(locale, trial.title_key));
                            ui.separator();
                            for (si, step) in trial.steps.iter().enumerate() {
                                let done = trials.completed[trials.trial_idx]
                                    || si < trials.current_step;
                                let prefix = if done { "[OK]" } else { "[ ]" };
                                let col = if done {
                                    Color32::from_rgb(76, 224, 146)
                                } else {
                                    TEXT_PRIMARY
                                };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{prefix} {}",
                                        i18n.get(locale, step.label_key)
                                    ))
                                    .monospace()
                                    .color(col),
                                );
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if ui.button(i18n.get(locale, "solo.trial_prev")).clicked() {
                                    prev_clicked = true;
                                }
                                if ui.button(i18n.get(locale, "solo.trial_next")).clicked() {
                                    next_clicked = true;
                                }
                            });
                        });
                });
            if prev_clicked {
                self.pending_actions.push(UiScreenAction::SoloPrevTrial);
            }
            if next_clicked {
                self.pending_actions.push(UiScreenAction::SoloNextTrial);
            }
        }
    }

    fn draw_pause_overlay(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        p1_id: &str,
        p2_id: &str,
    ) {
        let actions = self.pause_items_for_context();
        if actions.is_empty() {
            return;
        }
        let mut cursor = match self.screen {
            AppScreen::InMatch { pause_cursor, .. } => pause_cursor.min(actions.len() - 1),
            _ => return,
        };
        let screen = ctx.content_rect();
        let accent = P1_DEFAULT_ACCENT;

        fullscreen_overlay_area("kairos_pause_overlay", egui::Order::Foreground).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, false, 0.85);

            let panel_w = 380.0_f32.min(screen.width() * 0.82);
            let step_h = 52.0_f32.min((screen.height() - 120.0) / (actions.len() as f32).max(1.0));
            let btn_h = (step_h - 8.0).clamp(32.0, 44.0);
            let panel_h = (88.0 + (actions.len() as f32) * step_h).min(screen.height() - 28.0);
            let panel = Rect::from_center_size(screen.center(), Vec2::new(panel_w, panel_h));
            draw_chamfered_rect(
                painter,
                panel,
                14.0,
                BG_PANEL,
                Stroke::new(1.5, HAIRLINE_BRIGHT),
            );
            painter.text(
                Pos2::new(panel.center().x, panel.min.y + 34.0),
                Align2::CENTER_CENTER,
                i18n.get(locale, "pause.title"),
                font_display(28.0),
                TEXT_PRIMARY,
            );
            painter.line_segment(
                [
                    Pos2::new(panel.min.x + 24.0, panel.min.y + 62.0),
                    Pos2::new(panel.max.x - 24.0, panel.min.y + 62.0),
                ],
                Stroke::new(1.0, accent),
            );

            let mut clicked = None;
            let mut hovered = None;
            for (i, action) in actions.iter().enumerate() {
                let (lbl, col) = match action {
                    PauseAction::Resume => (i18n.get(locale, "pause.resume"), accent),
                    PauseAction::TrainingOptions => {
                        (i18n.get(locale, "pause.training_options"), STAMINA_CYAN)
                    }
                    PauseAction::Rematch => (i18n.get(locale, "pause.rematch"), GUARD_AMBER),
                    PauseAction::MoveList => (i18n.get(locale, "pause.move_list"), STAMINA_CYAN),
                    PauseAction::ChangeFighters => {
                        (i18n.get(locale, "pause.fighter_select"), P2_DEFAULT_ACCENT)
                    }
                    PauseAction::Settings => (i18n.get(locale, "pause.settings"), STAMINA_CYAN),
                    PauseAction::MainMenu => (i18n.get(locale, "pause.main_menu"), TEXT_PRIMARY),
                    PauseAction::LeaveRoom => (i18n.get(locale, "pause.leave_room"), DANGER_RED),
                };
                let rect = Rect::from_min_size(
                    Pos2::new(panel.min.x + 24.0, panel.min.y + 76.0 + (i as f32) * step_h),
                    Vec2::new(panel_w - 48.0, btn_h),
                );
                let (c, h) = draw_menu_button(
                    ui,
                    &format!("pause_btn_{i}"),
                    rect,
                    lbl,
                    None,
                    cursor == i,
                    self.pause_hover_anim[i.min(6)],
                    col,
                );
                if h {
                    hovered = Some(i);
                }
                if c {
                    clicked = Some(i);
                }
            }

            if let Some(h) = hovered {
                cursor = h;
            }
            if let AppScreen::InMatch { pause_cursor, .. } = &mut self.screen {
                *pause_cursor = cursor;
            }
            if let Some(c) = clicked {
                self.trigger_pause_item(c, pack, p1_id, p2_id);
            }
        });
    }

    fn draw_move_list_overlay(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        pack: &BaseModPack,
        p1_id: &str,
        p2_id: &str,
    ) {
        let mut active_player = match self.screen {
            AppScreen::InMatch { move_list_player, .. } => move_list_player.min(1),
            _ => return,
        };
        let screen = ctx.content_rect();
        let lang = locale.as_code();
        let mut close_movelist = false;

        fullscreen_overlay_area("kairos_move_list", egui::Order::Foreground).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            let painter = ui.painter();
            draw_vignette_scrim(painter, screen, false, 0.90);

            let modal_w = (screen.width() * 0.84).clamp(540.0, 960.0);
            let modal_h = (screen.height() * 0.82).clamp(380.0, 680.0);
            let modal = Rect::from_center_size(screen.center(), Vec2::new(modal_w, modal_h));
            draw_chamfered_rect(
                painter,
                modal,
                16.0,
                BG_PANEL,
                Stroke::new(1.5, HAIRLINE_BRIGHT),
            );

            painter.text(
                Pos2::new(modal.min.x + 28.0, modal.min.y + 24.0),
                Align2::LEFT_TOP,
                i18n.get(locale, "movelist.title"),
                font_display(28.0),
                TEXT_PRIMARY,
            );
            painter.text(
                Pos2::new(modal.min.x + 28.0, modal.min.y + 56.0),
                Align2::LEFT_TOP,
                i18n.get(locale, "movelist.subtitle"),
                font_mono(11.5),
                TEXT_MUTED,
            );

            // Player 1 / Player 2 tabs
            for slot in 0..2usize {
                let fid = if slot == 0 { p1_id } else { p2_id };
                let acc = color_from_rgb(pack.fighter_profile(fid).accent_rgb());
                let tab_rect = Rect::from_min_size(
                    Pos2::new(modal.max.x - 320.0 + (slot as f32) * 148.0, modal.min.y + 24.0),
                    Vec2::new(138.0, 38.0),
                );
                let selected = active_player == slot;
                let resp = ui.interact(
                    tab_rect,
                    ui.make_persistent_id(format!("ml_tab_{slot}")),
                    Sense::click(),
                );
                draw_chamfered_rect(
                    ui.painter(),
                    tab_rect,
                    6.0,
                    if selected { acc } else { BG_PANEL_ELEVATED },
                    Stroke::new(1.0, acc),
                );
                ui.painter().text(
                    tab_rect.center(),
                    Align2::CENTER_CENTER,
                    pack.fighter_display_name_for(fid, lang).to_uppercase(),
                    font_display(15.0),
                    if selected { TEXT_DARK } else { TEXT_PRIMARY },
                );
                if resp.clicked() {
                    active_player = slot;
                }
            }

            let fid = if active_player == 0 { p1_id } else { p2_id };
            let f_acc = color_from_rgb(pack.fighter_profile(fid).accent_rgb());

            let header_y = modal.min.y + 92.0;
            ui.painter().line_segment(
                [Pos2::new(modal.min.x + 24.0, header_y), Pos2::new(modal.max.x - 24.0, header_y)],
                Stroke::new(1.0, f_acc),
            );
            ui.painter().text(
                Pos2::new(modal.min.x + 32.0, header_y + 14.0),
                Align2::LEFT_CENTER,
                i18n.get(locale, "movelist.trigger_header"),
                font_mono(11.0),
                TEXT_MUTED,
            );
            ui.painter().text(
                Pos2::new(modal.max.x - 210.0, header_y + 14.0),
                Align2::LEFT_CENTER,
                i18n.get(locale, "movelist.frame_data_header"),
                font_mono(11.0),
                TEXT_MUTED,
            );
            ui.painter().text(
                Pos2::new(modal.max.x - 105.0, header_y + 14.0),
                Align2::LEFT_CENTER,
                i18n.get(locale, "movelist.damage_header"),
                font_mono(11.0),
                TEXT_MUTED,
            );
            ui.painter().text(
                Pos2::new(modal.max.x - 42.0, header_y + 14.0),
                Align2::RIGHT_CENTER,
                i18n.get(locale, "movelist.guard_dmg_header"),
                font_mono(11.0),
                TEXT_MUTED,
            );

            if let Some(fp) = pack.fighter_pack(fid) {
                let mut row_y = header_y + 34.0;
                let row_h = 62.0;
                for trig in &fp.triggers {
                    if row_y + row_h > modal.max.y - 68.0 {
                        break;
                    }
                    let Some(mv) = fp.moves.iter().find(|m| m.id == trig.move_id) else {
                        continue;
                    };
                    let row_rect = Rect::from_min_size(
                        Pos2::new(modal.min.x + 24.0, row_y),
                        Vec2::new(modal_w - 48.0, row_h - 6.0),
                    );
                    draw_chamfered_rect(
                        ui.painter(),
                        row_rect,
                        6.0,
                        BG_PANEL_ELEVATED,
                        Stroke::new(1.0, HAIRLINE),
                    );

                    let ctx_lbl = match trig.context {
                        TriggerContext::Ground => i18n.get(locale, "movelist.ctx_ground"),
                        TriggerContext::Air => i18n.get(locale, "movelist.ctx_air"),
                        TriggerContext::Dash => i18n.get(locale, "movelist.ctx_dash"),
                        TriggerContext::Combo => i18n.get(locale, "movelist.ctx_combo"),
                        TriggerContext::Any => i18n.get(locale, "movelist.ctx_any"),
                    };
                    let btn_lbl = match trig.button {
                        TriggerButton::Light => i18n.get(locale, "movelist.btn_light"),
                        TriggerButton::Projectile => i18n.get(locale, "movelist.btn_projectile"),
                        TriggerButton::GuardBreak => i18n.get(locale, "movelist.btn_guard_break"),
                        TriggerButton::Throw => i18n.get(locale, "movelist.btn_throw"),
                        TriggerButton::ExSpecial => i18n.get(locale, "movelist.btn_ex_special"),
                        TriggerButton::Super => i18n.get(locale, "movelist.btn_super"),
                    };
                    let trigger_badge = if let Some(ref from_id) = trig.from_move {
                        let from_name = pack.move_display_name_for(fid, from_id, lang);
                        format!(
                            "{} {} {}",
                            ctx_lbl,
                            i18n.format(locale, "movelist.from_prefix", &[("move", from_name)]),
                            btn_lbl
                        )
                    } else {
                        format!("{ctx_lbl} + {btn_lbl}")
                    };

                    ui.painter().text(
                        Pos2::new(row_rect.min.x + 14.0, row_rect.min.y + 15.0),
                        Align2::LEFT_CENTER,
                        pack.move_display_name_for(fid, &mv.id, lang),
                        font_display(16.0),
                        f_acc,
                    );
                    ui.painter().text(
                        Pos2::new(row_rect.min.x + 14.0, row_rect.min.y + 37.0),
                        Align2::LEFT_CENTER,
                        pack.move_description_for(fid, &mv.id, lang).unwrap_or(""),
                        font_body(12.0),
                        TEXT_MUTED,
                    );
                    ui.painter().text(
                        Pos2::new(row_rect.min.x + 250.0, row_rect.min.y + 15.0),
                        Align2::LEFT_CENTER,
                        trigger_badge,
                        font_mono(11.0),
                        TEXT_PRIMARY,
                    );
                    ui.painter().text(
                        Pos2::new(modal.max.x - 210.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        format!("{} / {} / {}", mv.startup_frames, mv.active_frames, mv.recovery_frames),
                        font_mono(13.0),
                        TEXT_PRIMARY,
                    );
                    ui.painter().text(
                        Pos2::new(modal.max.x - 105.0, row_rect.center().y),
                        Align2::LEFT_CENTER,
                        format!("{}", mv.damage),
                        font_mono(13.0),
                        TEXT_PRIMARY,
                    );
                    ui.painter().text(
                        Pos2::new(modal.max.x - 42.0, row_rect.center().y),
                        Align2::RIGHT_CENTER,
                        format!("{}", mv.guard_damage),
                        font_mono(13.0),
                        GUARD_AMBER,
                    );
                    row_y += row_h;
                }
            }

            let back_rect = Rect::from_min_size(
                Pos2::new(modal.max.x - 172.0, modal.max.y - 52.0),
                Vec2::new(148.0, 36.0),
            );
            let (back_click, _) = draw_menu_button(
                ui,
                "ml_back",
                back_rect,
                i18n.get(locale, "nav.back"),
                None,
                true,
                1.0,
                f_acc,
            );
            if back_click {
                close_movelist = true;
            }
        });

        if let AppScreen::InMatch {
            move_list_player,
            show_move_list,
            ..
        } = &mut self.screen
        {
            *move_list_player = active_player;
            if close_movelist {
                *show_move_list = false;
            }
        }
    }

    fn draw_settings_screen(
        &mut self,
        ctx: &egui::Context,
        locale: Locale,
        i18n: &I18n,
        settings: &mut AppSettings,
        controls: &mut ControlsConfig,
    ) {
        let (return_to_match, mut tab, mut row_cursor, mut awaiting_rebind) = match self.screen {
            AppScreen::Settings {
                return_to_match,
                tab,
                row_cursor,
                awaiting_rebind,
            } => (return_to_match, tab.min(3), row_cursor, awaiting_rebind),
            _ => return,
        };

        let screen = ctx.content_rect();
        let accent = P1_DEFAULT_ACCENT;
        let mut settings_dirty = false;
        let mut settings_slider_dirty = false;
        let mut controls_dirty = false;
        let mut controls_slider_dirty = false;
        let mut close_settings = false;

        fullscreen_overlay_area("kairos_settings_screen", egui::Order::Foreground).show(ctx, |ui| {
            ui.set_clip_rect(screen);
            draw_vignette_scrim(ui.painter(), screen, false, 0.88);

            let s = compute_ui_scale(screen);
            let modal_w = (screen.width() * 0.88).clamp(540.0, 960.0).min(screen.width() - 24.0);
            let modal_h = (screen.height() * 0.86).clamp(420.0, 660.0).min(screen.height() - 24.0);
            let modal = Rect::from_center_size(screen.center(), Vec2::new(modal_w, modal_h));
            draw_chamfered_rect(
                ui.painter(),
                modal,
                16.0 * s,
                BG_PANEL,
                Stroke::new(1.5, HAIRLINE_BRIGHT),
            );

            ui.painter().text(
                Pos2::new(modal.min.x + 28.0, modal.min.y + 20.0),
                Align2::LEFT_TOP,
                i18n.get(locale, "settings.title"),
                font_display((28.0 * s).clamp(22.0, 32.0)),
                TEXT_PRIMARY,
            );
            ui.painter().text(
                Pos2::new(modal.min.x + 28.0, modal.min.y + 52.0),
                Align2::LEFT_TOP,
                i18n.get(locale, "settings.subtitle"),
                font_body((12.0 * s).clamp(10.5, 14.0)),
                TEXT_MUTED,
            );

            let tab_keys = [
                "settings.tab_video",
                "settings.tab_audio",
                "settings.tab_interface",
                "settings.tab_controls",
            ];
            let tab_gap = 8.0;
            let tab_w = ((modal_w - 56.0 - tab_gap * 3.0) / 4.0).max(100.0);
            for (ti, key) in tab_keys.iter().enumerate() {
                let rect = Rect::from_min_size(
                    Pos2::new(modal.min.x + 28.0 + (ti as f32) * (tab_w + tab_gap), modal.min.y + 78.0),
                    Vec2::new(tab_w, 32.0),
                );
                let active = tab == ti;
                let resp = ui.interact(
                    rect,
                    ui.make_persistent_id(format!("set_tab_{ti}")),
                    Sense::click(),
                );
                draw_chamfered_rect(
                    ui.painter(),
                    rect,
                    6.0,
                    if active { accent } else { BG_PANEL_ELEVATED },
                    Stroke::new(1.0, if active || resp.hovered() { accent } else { HAIRLINE }),
                );
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    i18n.get(locale, key),
                    font_mono((11.5 * s).clamp(10.0, 13.0)),
                    if active { TEXT_DARK } else { TEXT_PRIMARY },
                );
                if resp.clicked() {
                    tab = ti;
                    row_cursor = 0;
                    awaiting_rebind = None;
                }
            }

            let scroll_rect = Rect::from_min_max(
                Pos2::new(modal.min.x + 24.0, modal.min.y + 120.0),
                Pos2::new(modal.max.x - 20.0, modal.max.y - 62.0),
            );
            let on_lbl = i18n.get(locale, "settings.on");
            let off_lbl = i18n.get(locale, "settings.off");
            let content_h = if tab == 3 { 382.0 } else { 264.0 };
            let modal_left_x = modal.min.x;

            ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_rect), |ui| {
                ui.set_clip_rect(scroll_rect);
                egui::ScrollArea::vertical()
                    .id_salt(("kairos_settings_scroll", tab))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let inner_w = (scroll_rect.width() - 14.0).max(320.0);
                        let (body_rect, _) =
                            ui.allocate_exact_size(Vec2::new(inner_w, content_h), Sense::hover());
                        let body_top = body_rect.min.y + 4.0;
                        let row_w = inner_w - 8.0;
                        let modal = Rect::from_min_size(
                            Pos2::new(modal_left_x.max(body_rect.min.x - 28.0), body_rect.min.y),
                            Vec2::new(row_w + 56.0, content_h),
                        );

                        match tab {
                0 => {
                    let row_h = 44.0;
                    let step = 52.0;
                    let win_val = i18n.get(locale, settings.video.window_mode.i18n_key());
                    let (d, h) = draw_stepper_row(
                        ui,
                        "sv_win",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.window_mode"),
                        win_val,
                        row_cursor == 0,
                        accent,
                    );
                    if h {
                        row_cursor = 0;
                    }
                    if d != 0 {
                        settings.video.window_mode = if d > 0 {
                            settings.video.window_mode.next()
                        } else {
                            settings.video.window_mode.prev()
                        };
                        settings_dirty = true;
                    }

                    let (t, h) = draw_toggle_row(
                        ui,
                        "sv_vsync",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.vsync"),
                        settings.video.vsync,
                        on_lbl,
                        off_lbl,
                        row_cursor == 1,
                        accent,
                    );
                    if h {
                        row_cursor = 1;
                    }
                    if t {
                        settings.video.vsync = !settings.video.vsync;
                        settings_dirty = true;
                    }

                    let fps_val = i18n.get(locale, settings.video.fps_limit.i18n_key());
                    let (d, h) = draw_stepper_row(
                        ui,
                        "sv_fps",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step * 2.0), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.fps_limit"),
                        fps_val,
                        row_cursor == 2,
                        accent,
                    );
                    if h {
                        row_cursor = 2;
                    }
                    if d != 0 {
                        settings.video.fps_limit = if d > 0 {
                            settings.video.fps_limit.next()
                        } else {
                            settings.video.fps_limit.prev()
                        };
                        settings_dirty = true;
                    }

                    let qual_val = i18n.get(locale, settings.video.quality.i18n_key());
                    let (d, h) = draw_stepper_row(
                        ui,
                        "sv_qual",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step * 3.0), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.quality"),
                        qual_val,
                        row_cursor == 3,
                        accent,
                    );
                    if h {
                        row_cursor = 3;
                    }
                    if d != 0 {
                        settings.video.quality = if d > 0 {
                            settings.video.quality.next()
                        } else {
                            settings.video.quality.prev()
                        };
                        settings_dirty = true;
                    }

                    let (t, h) = draw_toggle_row(
                        ui,
                        "sv_showfps",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step * 4.0), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.show_fps"),
                        settings.video.show_fps,
                        on_lbl,
                        off_lbl,
                        row_cursor == 4,
                        accent,
                    );
                    if h {
                        row_cursor = 4;
                    }
                    if t {
                        settings.video.show_fps = !settings.video.show_fps;
                        settings_dirty = true;
                    }
                }
                1 => {
                    let row_h = 44.0;
                    let step = 52.0;
                    let (u, h) = draw_slider_row(
                        ui,
                        "sa_master",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.master_vol"),
                        settings.audio.master_volume as f32 / 100.0,
                        &format!("{}%", settings.audio.master_volume),
                        row_cursor == 0,
                        accent,
                    );
                    if h {
                        row_cursor = 0;
                    }
                    if let Some(v) = u {
                        let next_val = (v * 100.0).round() as u8;
                        if next_val != settings.audio.master_volume {
                            settings.audio.master_volume = next_val;
                            settings_slider_dirty = true;
                        }
                    }

                    let (u, h) = draw_slider_row(
                        ui,
                        "sa_sfx",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.sfx_vol"),
                        settings.audio.sfx_volume as f32 / 100.0,
                        &format!("{}%", settings.audio.sfx_volume),
                        row_cursor == 1,
                        accent,
                    );
                    if h {
                        row_cursor = 1;
                    }
                    if let Some(v) = u {
                        let next_val = (v * 100.0).round() as u8;
                        if next_val != settings.audio.sfx_volume {
                            settings.audio.sfx_volume = next_val;
                            settings_slider_dirty = true;
                        }
                    }

                    let (u, h) = draw_slider_row(
                        ui,
                        "sa_bgm",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step * 2.0), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.bgm_vol"),
                        settings.audio.bgm_volume as f32 / 100.0,
                        &format!("{}%", settings.audio.bgm_volume),
                        row_cursor == 2,
                        accent,
                    );
                    if h {
                        row_cursor = 2;
                    }
                    if let Some(v) = u {
                        let next_val = (v * 100.0).round() as u8;
                        if next_val != settings.audio.bgm_volume {
                            settings.audio.bgm_volume = next_val;
                            settings_slider_dirty = true;
                        }
                    }

                    let (u, h) = draw_slider_row(
                        ui,
                        "sa_ui",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step * 3.0), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.ui_vol"),
                        settings.audio.ui_volume as f32 / 100.0,
                        &format!("{}%", settings.audio.ui_volume),
                        row_cursor == 3,
                        accent,
                    );
                    if h {
                        row_cursor = 3;
                    }
                    if let Some(v) = u {
                        let next_val = (v * 100.0).round() as u8;
                        if next_val != settings.audio.ui_volume {
                            settings.audio.ui_volume = next_val;
                            settings_slider_dirty = true;
                        }
                    }

                    let (t, h) = draw_toggle_row(
                        ui,
                        "sa_mute",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step * 4.0), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.mute_unfocused"),
                        settings.audio.mute_unfocused,
                        on_lbl,
                        off_lbl,
                        row_cursor == 4,
                        accent,
                    );
                    if h {
                        row_cursor = 4;
                    }
                    if t {
                        settings.audio.mute_unfocused = !settings.audio.mute_unfocused;
                        settings_dirty = true;
                    }
                }
                2 => {
                    let row_h = 44.0;
                    let step = 52.0;
                    let (d, h) = draw_stepper_row(
                        ui,
                        "si_lang",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.language"),
                        &locale.as_code().to_uppercase(),
                        row_cursor == 0,
                        accent,
                    );
                    if h {
                        row_cursor = 0;
                    }
                    if d != 0 {
                        self.pending_actions.push(UiScreenAction::CycleLocale);
                        settings_dirty = true;
                    }

                    let hud_norm = ((settings.hud.hud_scale - 0.80) / 0.45).clamp(0.0, 1.0);
                    let (u, h) = draw_slider_row(
                        ui,
                        "si_scale",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.hud_scale"),
                        hud_norm,
                        &format!("{:.0}%", settings.hud.hud_scale * 100.0),
                        row_cursor == 1,
                        accent,
                    );
                    if h {
                        row_cursor = 1;
                    }
                    if let Some(v) = u {
                        let next_scale = 0.80 + v * 0.45;
                        if (next_scale - settings.hud.hud_scale).abs() >= 0.005 {
                            settings.hud.hud_scale = next_scale;
                            settings_slider_dirty = true;
                        }
                    }

                    let (t, h) = draw_toggle_row(
                        ui,
                        "si_hints",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step * 2.0), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.show_footer_hints"),
                        settings.hud.show_footer_hints,
                        on_lbl,
                        off_lbl,
                        row_cursor == 2,
                        accent,
                    );
                    if h {
                        row_cursor = 2;
                    }
                    if t {
                        settings.hud.show_footer_hints = !settings.hud.show_footer_hints;
                        settings_dirty = true;
                    }

                    let (u, h) = draw_slider_row(
                        ui,
                        "si_shake",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step * 3.0), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.camera_shake"),
                        settings.hud.camera_shake_intensity as f32 / 100.0,
                        &format!("{}%", settings.hud.camera_shake_intensity),
                        row_cursor == 3,
                        accent,
                    );
                    if h {
                        row_cursor = 3;
                    }
                    if let Some(v) = u {
                        let next_shake = (v * 100.0).round() as u8;
                        if next_shake != settings.hud.camera_shake_intensity {
                            settings.hud.camera_shake_intensity = next_shake;
                            settings_slider_dirty = true;
                        }
                    }

                    let (t, h) = draw_toggle_row(
                        ui,
                        "si_impact_frames",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + step * 4.0), Vec2::new(row_w, row_h)),
                        i18n.get(locale, "settings.impact_frames"),
                        settings.hud.impact_frames_enabled,
                        on_lbl,
                        off_lbl,
                        row_cursor == 4,
                        accent,
                    );
                    if h {
                        row_cursor = 4;
                    }
                    if t {
                        settings.hud.impact_frames_enabled = !settings.hud.impact_frames_enabled;
                        settings_dirty = true;
                    }
                }
                _ => {
                    let top_h = 32.0;
                    let half_w = (row_w - 12.0) * 0.5;
                    let sens_norm = ((controls.mouse_sensitivity - 0.1) / 2.9).clamp(0.0, 1.0);
                    let (u, h) = draw_slider_row(
                        ui,
                        "sc_sens",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top), Vec2::new(half_w, top_h)),
                        i18n.get(locale, "controls.mouse_sens"),
                        sens_norm,
                        &format!("{:.2}x", controls.mouse_sensitivity),
                        row_cursor == 0,
                        accent,
                    );
                    if h {
                        row_cursor = 0;
                    }
                    if let Some(v) = u {
                        let next_sens = 0.1 + v * 2.9;
                        if (next_sens - controls.mouse_sensitivity).abs() >= 0.005 {
                            controls.mouse_sensitivity = next_sens;
                            controls_slider_dirty = true;
                        }
                    }

                    let dz_norm = ((controls.gamepad_deadzone - 0.05) / 0.30).clamp(0.0, 1.0);
                    let (dzu, dzh) = draw_slider_row(
                        ui,
                        "sc_deadzone",
                        Rect::from_min_size(
                            Pos2::new(modal.min.x + 28.0 + half_w + 12.0, body_top),
                            Vec2::new(half_w, top_h),
                        ),
                        i18n.get(locale, "controls.deadzone"),
                        dz_norm,
                        &format!("{:.0}%", controls.gamepad_deadzone * 100.0),
                        false,
                        STAMINA_CYAN,
                    );
                    if dzh {
                        row_cursor = 0;
                    }
                    if let Some(v) = dzu {
                        let next_dz = (0.05 + v * 0.30).clamp(0.05, 0.35);
                        if (next_dz - controls.gamepad_deadzone).abs() >= 0.005 {
                            controls.gamepad_deadzone = next_dz;
                            controls_slider_dirty = true;
                        }
                    }

                    let (t, h) = draw_toggle_row(
                        ui,
                        "sc_invy",
                        Rect::from_min_size(Pos2::new(modal.min.x + 28.0, body_top + 38.0), Vec2::new(half_w, top_h)),
                        i18n.get(locale, "controls.invert_y"),
                        controls.invert_mouse_y,
                        on_lbl,
                        off_lbl,
                        row_cursor == 1,
                        accent,
                    );
                    if h {
                        row_cursor = 1;
                    }
                    if t {
                        controls.invert_mouse_y = !controls.invert_mouse_y;
                        controls_dirty = true;
                    }

                    let (rt, rh) = draw_toggle_row(
                        ui,
                        "sc_rumble",
                        Rect::from_min_size(
                            Pos2::new(modal.min.x + 28.0 + half_w + 12.0, body_top + 38.0),
                            Vec2::new(half_w, top_h),
                        ),
                        i18n.get(locale, "controls.rumble"),
                        controls.rumble_enabled,
                        on_lbl,
                        off_lbl,
                        false,
                        STAMINA_CYAN,
                    );
                    if rh {
                        row_cursor = 1;
                    }
                    if rt {
                        controls.rumble_enabled = !controls.rumble_enabled;
                        controls_dirty = true;
                    }

                    let bind_top = body_top + 76.0;
                    let bind_h = 28.0;
                    let bind_step = 32.0;
                    let kbm_w = (half_w - 88.0).max(160.0);
                    let pad_w = 82.0;
                    for (idx, act) in ControlAction::ALL.iter().enumerate() {
                        let col = idx % 2;
                        let row = idx / 2;
                        let x = modal.min.x + 28.0 + (col as f32) * (half_w + 12.0);
                        let y = bind_top + (row as f32) * bind_step;
                        let is_await = awaiting_rebind == Some(*act);
                        let lbl = if is_await {
                            i18n.get(locale, "controls.press_any").to_owned()
                        } else {
                            controls
                                .binding_for(*act)
                                .map(InputBinding::short_label)
                                .unwrap_or_else(|| "-".to_owned())
                        };
                        let (c, h) = draw_keybind_row(
                            ui,
                            &format!("sc_bind_{idx}"),
                            Rect::from_min_size(Pos2::new(x, y), Vec2::new(kbm_w, bind_h)),
                            i18n.get(locale, act.i18n_key()),
                            &lbl,
                            is_await,
                            row_cursor == idx + 2,
                            accent,
                        );
                        if h {
                            row_cursor = idx + 2;
                        }
                        if c {
                            self.awaiting_gamepad_rebind = None;
                            awaiting_rebind = Some(*act);
                        }

                        // Gamepad rebind button directly alongside each action
                        let gp_rect = Rect::from_min_size(
                            Pos2::new(x + kbm_w + 6.0, y),
                            Vec2::new(pad_w, bind_h),
                        );
                        let is_gp_await = self.awaiting_gamepad_rebind == Some(*act);
                        let gp_lbl = if is_gp_await {
                            i18n.get(locale, "controls.press_gamepad").to_owned()
                        } else {
                            controls
                                .gamepad_binding_for(*act)
                                .unwrap_or("-")
                                .to_owned()
                        };
                        let gp_resp = ui.interact(
                            gp_rect,
                            ui.make_persistent_id(format!("sc_gp_bind_{idx}")),
                            Sense::click(),
                        );
                        draw_chamfered_rect(
                            ui.painter(),
                            gp_rect,
                            4.0,
                            if is_gp_await {
                                with_alpha(STAMINA_CYAN, 40)
                            } else {
                                BG_PANEL_ELEVATED
                            },
                            Stroke::new(
                                1.0,
                                if is_gp_await || gp_resp.hovered() {
                                    STAMINA_CYAN
                                } else {
                                    HAIRLINE
                                },
                            ),
                        );
                        ui.painter().text(
                            gp_rect.center(),
                            Align2::CENTER_CENTER,
                            gp_lbl,
                            font_mono(9.5),
                            if is_gp_await { STAMINA_CYAN } else { TEXT_PRIMARY },
                        );
                        if gp_resp.clicked() {
                            awaiting_rebind = None;
                            self.awaiting_gamepad_rebind = Some(*act);
                        }
                    }

                    // Live Gamepad Calibration bar
                    let calib_rect = Rect::from_min_size(
                        Pos2::new(modal.min.x + 28.0, body_top + 306.0),
                        Vec2::new(row_w, 64.0),
                    );
                    draw_chamfered_rect(
                        ui.painter(),
                        calib_rect,
                        6.0,
                        BG_PANEL_ELEVATED,
                        Stroke::new(1.0, HAIRLINE),
                    );
                    let snap = &self.gamepad_snapshot;
                    let pad_title = snap
                        .connected_name
                        .as_deref()
                        .unwrap_or_else(|| i18n.get(locale, "controls.gamepad_none"));
                    ui.painter().text(
                        Pos2::new(calib_rect.min.x + 12.0, calib_rect.min.y + 10.0),
                        Align2::LEFT_TOP,
                        format!("{}: {}", i18n.get(locale, "controls.gamepad_calib"), pad_title),
                        font_mono(10.5),
                        if snap.connected_name.is_some() { STAMINA_CYAN } else { TEXT_MUTED },
                    );
                    let btn_str = if snap.pressed_buttons.is_empty() {
                        "-".to_owned()
                    } else {
                        snap.pressed_buttons.join(" + ")
                    };
                    ui.painter().text(
                        Pos2::new(calib_rect.min.x + 12.0, calib_rect.min.y + 34.0),
                        Align2::LEFT_TOP,
                        format!(
                            "L({:+.2},{:+.2}) R({:+.2},{:+.2}) · {}: {}",
                            snap.lx,
                            snap.ly,
                            snap.rx,
                            snap.ry,
                            i18n.get(locale, "controls.gamepad_buttons"),
                            btn_str
                        ),
                        font_mono(10.0),
                        TEXT_MUTED,
                    );

                    // Stick XY visual radar + deadzone ring
                    let pad_radar = Rect::from_min_size(
                        Pos2::new(calib_rect.max.x - 216.0, calib_rect.min.y + 6.0),
                        Vec2::new(52.0, 52.0),
                    );
                    ui.painter().rect_filled(pad_radar, 4.0, BG_PANEL);
                    ui.painter().rect_stroke(pad_radar, 4.0, Stroke::new(1.0, HAIRLINE), egui::StrokeKind::Inside);
                    let dz_r = controls.gamepad_deadzone.clamp(0.05, 0.35) * 24.0;
                    ui.painter().circle_stroke(pad_radar.center(), dz_r, Stroke::new(1.0, GUARD_AMBER));
                    let dot_x = pad_radar.center().x + snap.lx.clamp(-1.0, 1.0) * 22.0;
                    let dot_y = pad_radar.center().y - snap.ly.clamp(-1.0, 1.0) * 22.0;
                    ui.painter().circle_filled(Pos2::new(dot_x, dot_y), 4.0, STAMINA_CYAN);

                    let rumble_btn = Rect::from_min_size(
                        Pos2::new(calib_rect.max.x - 152.0, calib_rect.min.y + 14.0),
                        Vec2::new(138.0, 36.0),
                    );
                    let (rumble_click, _) = draw_menu_button(
                        ui,
                        "sc_test_rumble",
                        rumble_btn,
                        i18n.get(locale, "controls.test_rumble"),
                        None,
                        false,
                        0.0,
                        STAMINA_CYAN,
                    );
                    if rumble_click {
                        self.pending_actions.push(UiScreenAction::TestRumble);
                    }
                }
            }
                    });
            });

            let restore_rect = Rect::from_min_size(
                Pos2::new(modal.min.x + 28.0, modal.max.y - 54.0),
                Vec2::new(220.0, 38.0),
            );
            let (rest_click, _) = draw_menu_button(
                ui,
                "set_restore",
                restore_rect,
                i18n.get(locale, "settings.restore_defaults"),
                None,
                false,
                0.0,
                GUARD_AMBER,
            );
            if rest_click {
                settings.restore_defaults();
                controls.restore_defaults();
                awaiting_rebind = None;
                settings_dirty = true;
                controls_dirty = true;
            }

            let back_rect = Rect::from_min_size(
                Pos2::new(modal.max.x - 196.0, modal.max.y - 54.0),
                Vec2::new(168.0, 38.0),
            );
            let (back_click, _) = draw_menu_button(
                ui,
                "set_back",
                back_rect,
                i18n.get(locale, "nav.back"),
                None,
                true,
                1.0,
                accent,
            );
            if back_click {
                close_settings = true;
            }
        });

        if settings_dirty {
            self.pending_actions.push(UiScreenAction::SaveSettings);
        } else if settings_slider_dirty {
            self.pending_actions.push(UiScreenAction::SaveSettingsSilent);
        }
        if controls_dirty {
            self.pending_actions.push(UiScreenAction::SaveControls);
        } else if controls_slider_dirty {
            self.pending_actions.push(UiScreenAction::SaveControlsSilent);
        }
        if close_settings {
            if return_to_match {
                self.enter_screen(AppScreen::InMatch {
                    paused: true,
                    show_move_list: false,
                    move_list_player: 0,
                    pause_cursor: 2,
                });
            } else {
                self.enter_screen(AppScreen::MainMenu);
            }
        } else {
            self.screen = AppScreen::Settings {
                return_to_match,
                tab,
                row_cursor,
                awaiting_rebind,
            };
        }
    }
}

const fn settings_tab_row_count(tab: usize) -> usize {
    match tab {
        0 => 5,
        1 => 5,
        2 => 5,
        _ => 14,
    }
}

fn draw_kairos_meter_bar(
    painter: &egui::Painter,
    rect: Rect,
    meter: i32,
    label: &str,
    right_aligned: bool,
) {
    let meter = meter.clamp(0, 100) as u16;
    let step_ready = meter >= 25;
    let cancel_ready = meter >= 50;
    let frame_col = if cancel_ready {
        STAMINA_CYAN
    } else if step_ready {
        with_alpha(STAMINA_CYAN, 190)
    } else {
        HAIRLINE
    };
    painter.rect_filled(rect, 2.0, Color32::from_rgb(10, 14, 20));
    let seg_gap = 4.0;
    let seg_w = ((rect.width() - seg_gap) * 0.5).max(4.0);
    let seg_rects = if right_aligned {
        [
            Rect::from_min_size(Pos2::new(rect.max.x - seg_w, rect.min.y), Vec2::new(seg_w, rect.height())),
            Rect::from_min_size(rect.min, Vec2::new(seg_w, rect.height())),
        ]
    } else {
        [
            Rect::from_min_size(rect.min, Vec2::new(seg_w, rect.height())),
            Rect::from_min_size(Pos2::new(rect.min.x + seg_w + seg_gap, rect.min.y), Vec2::new(seg_w, rect.height())),
        ]
    };
    for (idx, seg_r) in seg_rects.iter().enumerate() {
        let low = (idx as u16) * 50;
        let frac = ((meter.saturating_sub(low)) as f32 / 50.0).clamp(0.0, 1.0);
        if frac > 0.0 {
            let fill_w = seg_r.width() * frac;
            let fill_rect = if right_aligned {
                Rect::from_min_size(Pos2::new(seg_r.max.x - fill_w, seg_r.min.y), Vec2::new(fill_w, seg_r.height()))
            } else {
                Rect::from_min_size(seg_r.min, Vec2::new(fill_w, seg_r.height()))
            };
            let seg_col = if idx == 0 && meter >= 50 {
                Color32::from_rgb(245, 250, 255)
            } else if idx == 1 && meter >= 100 {
                GUARD_AMBER
            } else {
                STAMINA_CYAN
            };
            painter.rect_filled(fill_rect, 1.0, seg_col);
        }
        painter.rect_stroke(*seg_r, 1.0, Stroke::new(1.0, frame_col), egui::StrokeKind::Inside);
    }
    // 25% Snap-Step threshold notch inside segment 0
    let notch_x = seg_rects[0].center().x;
    painter.line_segment(
        [Pos2::new(notch_x, rect.min.y), Pos2::new(notch_x, rect.max.y)],
        Stroke::new(1.0, with_alpha(TEXT_PRIMARY, 160)),
    );
    let align = if right_aligned {
        Align2::RIGHT_CENTER
    } else {
        Align2::LEFT_CENTER
    };
    let text_pos = if right_aligned {
        Pos2::new(rect.max.x - 6.0, rect.center().y)
    } else {
        Pos2::new(rect.min.x + 6.0, rect.center().y)
    };
    painter.text(
        text_pos,
        align,
        format!("{label} {meter}%"),
        font_mono(9.0),
        if cancel_ready { TEXT_DARK } else { TEXT_PRIMARY },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_flow_transitions_and_deltas_never_panic() {
        let pack = BaseModPack::load_default().expect("mods/base");
        let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
        let state = GameState::new(&cfg);
        let i18n = I18n::load_default().expect("locales");

        let mut flow = UiFlowState::new();
        assert_eq!(flow.screen, AppScreen::MainMenu);

        // MainMenu (Root) -> PlaySubmenu -> CharacterSelect -> Confirm x3 -> InMatch -> Pause
        flow.apply_nav_actions(&[NavAction::Confirm], &pack, "kuro", "kaze");
        assert_eq!(flow.main_menu_view, MainMenuView::PlaySubmenu);
        flow.apply_nav_actions(&[NavAction::Confirm], &pack, "kuro", "kaze");
        assert!(matches!(flow.screen, AppScreen::CharacterSelect { .. }));

        flow.apply_nav_actions(
            &[NavAction::Right, NavAction::Confirm, NavAction::Confirm, NavAction::Confirm],
            &pack,
            "kuro",
            "kaze",
        );
        assert!(matches!(
            flow.screen,
            AppScreen::InMatch { paused: false, .. }
        ));
        let actions = flow.drain_actions();
        assert!(actions.iter().any(|a| matches!(a, UiScreenAction::EnterMatch { .. })));

        flow.apply_nav_actions(&[NavAction::Pause], &pack, "kuro", "kaze");
        assert!(matches!(
            flow.screen,
            AppScreen::InMatch { paused: true, .. }
        ));

        // Render all 3 states through egui context and confirm clean TexturesDelta lifecycle.
        let ctx = egui::Context::default();
        crate::ui_theme::configure_theme_and_fonts(&ctx);
        let mut settings = AppSettings::default();
        let mut controls = ControlsConfig::default();
        flow.tournament_snapshot = Some(crate::tournament::TournamentState::generate(
            &["kuro", "kaze"],
            crate::tournament::BracketSize::Four,
            1,
            CpuDifficulty::Normal,
            0,
        ));
        for screen in [
            AppScreen::MainMenu,
            AppScreen::CharacterSelect {
                p1_idx: 0,
                p2_idx: 1,
                p1_ready: true,
                p2_ready: false,
                active_slot: 1,
            },
            AppScreen::TournamentSetup {
                size: crate::tournament::BracketSize::Four,
                human_slots: 1,
                difficulty: CpuDifficulty::Normal,
                cursor: 0,
            },
            AppScreen::TournamentBracket { cursor: 0 },
            AppScreen::Settings {
                return_to_match: false,
                tab: 3,
                row_cursor: 0,
                awaiting_rebind: None,
            },
            AppScreen::InMatch {
                paused: true,
                show_move_list: true,
                move_list_player: 0,
                pause_cursor: 1,
            },
        ] {
            flow.screen = screen;
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0)));
            let mut out = ctx.run_pass(raw, |ctx| {
                flow.draw(
                    ctx,
                    Locale::PtBr,
                    &i18n,
                    &pack,
                    &state,
                    "kuro",
                    "kaze",
                    SessionMode::Local,
                    0,
                    false,
                    &mut settings,
                    &mut controls,
                    120.0,
                );
            });
            out.textures_delta.clear();
        }
    }

    #[test]
    fn damage_trail_decays_smoothly_and_snaps_on_heal_reset() {
        let pack = BaseModPack::load_default().expect("mods/base");
        let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
        let mut state = GameState::new(&cfg);
        let mut flow = UiFlowState::new();

        state.fighters[0].hp = 500;
        flow.update_visuals(1.0 / 60.0, &state, 1000.0, 1000.0);
        assert!(flow.p1_hp_trail < 1.0 && flow.p1_hp_trail > 0.5);

        // Reset back to full HP snaps trail immediately to 1.0
        state.fighters[0].hp = 1000;
        flow.update_visuals(1.0 / 60.0, &state, 1000.0, 1000.0);
        assert!((flow.p1_hp_trail - 1.0).abs() < 1e-6);
    }

    #[test]
    fn all_locales_format_hud_victory_strings_without_unexpanded_placeholders() {
        let i18n = I18n::load_default().expect("locales");
        for loc in Locale::ALL {
            let score = i18n.format(
                loc,
                "hud.final_score",
                &[("p1_rounds", "2"), ("p2_rounds", "1")],
            );
            assert!(
                !score.contains('{') && !score.contains('}'),
                "unexpanded placeholder in hud.final_score for {:?}: {score}",
                loc
            );
            assert!(score.contains('2') && score.contains('1'));

            let p1w = i18n.format(loc, "hud.p1_wins", &[("fighter_name", "KURO")]);
            let p2w = i18n.format(loc, "hud.p2_wins", &[("fighter_name", "KAZE")]);
            let cpuw = i18n.format(loc, "hud.cpu_wins", &[("fighter_name", "KAZE")]);
            for s in [&p1w, &p2w, &cpuw] {
                assert!(!s.contains('{') && !s.contains('}'), "unexpanded placeholder: {s}");
            }
        }
    }

    #[test]
    fn main_menu_has_six_root_items_and_clean_submenus() {
        let pack = BaseModPack::load_default().expect("mods/base");
        let mut flow = UiFlowState::new();
        assert_eq!(MAIN_MENU_ROOT_COUNT, 6);
        assert_eq!(flow.main_menu_view, MainMenuView::Root);

        // Wrapping over 6 root items returns to cursor 0
        for _ in 0..MAIN_MENU_ROOT_COUNT {
            flow.apply_nav_actions(&[NavAction::Down], &pack, "kuro", "kaze");
        }
        assert_eq!(flow.main_cursor, 0);

        // Item 0 (Play) enters PlaySubmenu; Back returns to Root
        flow.apply_nav_actions(&[NavAction::Confirm], &pack, "kuro", "kaze");
        assert_eq!(flow.main_menu_view, MainMenuView::PlaySubmenu);
        flow.apply_nav_actions(&[NavAction::Back], &pack, "kuro", "kaze");
        assert_eq!(flow.main_menu_view, MainMenuView::Root);

        // Item 2 (Training) enters TrainingSubmenu; Back returns to Root
        flow.apply_nav_actions(&[NavAction::Down, NavAction::Down, NavAction::Confirm], &pack, "kuro", "kaze");
        assert_eq!(flow.main_menu_view, MainMenuView::TrainingSubmenu);
        flow.apply_nav_actions(&[NavAction::Back], &pack, "kuro", "kaze");
        assert_eq!(flow.main_menu_view, MainMenuView::Root);
    }

    #[test]
    fn main_menu_zones_never_overlap_across_resolutions() {
        let pack = BaseModPack::load_default().expect("mods/base");
        let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
        let state = GameState::new(&cfg);
        let i18n = I18n::load_default().expect("locales");
        let ctx = egui::Context::default();
        crate::ui_theme::configure_theme_and_fonts(&ctx);
        let mut settings = AppSettings::default();
        let mut controls = ControlsConfig::default();

        for (w, h) in [(1024.0_f32, 600.0_f32), (1280.0, 720.0), (1920.0, 1080.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            for show_fps in [false, true] {
                let zones = compute_main_menu_zones(screen, show_fps);
                assert!(zones.top_bar.max.y <= zones.content_area.min.y);
                assert!(zones.content_area.max.y <= zones.bottom_bar.min.y);
                if let Some(fps_rect) = zones.fps_rect {
                    assert!(zones.hints_rect.max.x <= fps_rect.min.x);
                    assert!(fps_rect.min.y >= zones.bottom_bar.min.y);
                    assert!(fps_rect.max.y <= zones.bottom_bar.max.y);
                }

                settings.video.show_fps = show_fps;
                let mut flow = UiFlowState::new();
                for view in [
                    MainMenuView::Root,
                    MainMenuView::PlaySubmenu,
                    MainMenuView::TrainingSubmenu,
                ] {
                    flow.main_menu_view = view;
                    let mut raw = egui::RawInput::default();
                    raw.screen_rect = Some(screen);
                    let mut out = ctx.run_pass(raw, |ctx| {
                        flow.draw(
                            ctx,
                            Locale::PtBr,
                            &i18n,
                            &pack,
                            &state,
                            "kuro",
                            "kaze",
                            SessionMode::Local,
                            0,
                            false,
                            &mut settings,
                            &mut controls,
                            120.0,
                        );
                    });
                    out.textures_delta.clear();
                }
            }
        }
    }

    #[test]
    fn main_menu_copy_contains_zero_engineering_jargon() {
        let i18n = I18n::load_default().expect("locales");
        let banned = [
            "I48F16",
            "BLAKE3",
            "60HZ",
            "ROLLBACK",
            "VFS",
            "WASMI",
            "P2P",
            "PORT //",
            "STATUS: OK",
            "CONTROLES DETECTADOS",
            "//",
        ];
        let keys = [
            "app.window_title",
            "menu.root_play",
            "menu.desc_root_play",
            "menu.root_online",
            "menu.desc_root_online",
            "menu.root_training",
            "menu.desc_root_training",
            "menu.root_replays",
            "menu.desc_root_replays",
            "menu.root_settings",
            "menu.desc_root_settings",
            "menu.root_quit",
            "menu.desc_root_quit",
            "menu.submenu_play_title",
            "menu.submenu_training_title",
            "menu.back_to_root",
            "menu.play_cpu",
            "menu.arcade",
            "menu.survival",
            "menu.combo_trials",
            "menu.watch_cpu",
            "menu.tournament",
            "menu.play_local",
            "menu.training_mode",
            "menu.tutorial",
            "menu.desc_0",
            "menu.desc_1",
            "menu.desc_2",
            "menu.desc_3",
            "menu.desc_4",
            "menu.desc_5",
            "menu.desc_6",
            "menu.desc_7",
            "menu.desc_8",
            "menu.desc_9",
            "menu.desc_arcade",
            "menu.desc_survival",
            "menu.desc_trials",
            "menu.desc_tutorial",
            "settings.subtitle",
        ];
        for loc in Locale::ALL {
            for k in keys {
                let txt = i18n.get(loc, k).to_uppercase();
                for bad in banned {
                    assert!(
                        !txt.contains(bad),
                        "forbidden jargon `{bad}` found in `{k}` ({:?}): {}",
                        loc,
                        i18n.get(loc, k)
                    );
                }
            }
        }
    }

    #[test]
    fn character_select_chips_and_center_cta_never_overlap_across_resolutions() {
        for (w, h) in [
            (854.0_f32, 480.0_f32),
            (1024.0, 600.0),
            (1280.0, 720.0),
            (1920.0, 1080.0),
        ] {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
            let layout = compute_char_select_layout(screen, 0.0);
            let left_card = Rect::from_min_size(
                Pos2::new(layout.left_card_x, layout.card_top),
                Vec2::new(layout.card_w, layout.card_h),
            );
            let right_card = Rect::from_min_size(
                Pos2::new(layout.right_card_x, layout.card_top),
                Vec2::new(layout.card_w, layout.card_h),
            );

            for (card, total_chips) in [(left_card, 4usize), (right_card, 5usize)] {
                let (chip_pad, chip_gap, chip_w, chip_y, _) =
                    compute_char_select_chip_metrics(card, total_chips);
                for ri in 0..total_chips {
                    let chip_rect = Rect::from_min_size(
                        Pos2::new(card.min.x + chip_pad + (ri as f32) * (chip_w + chip_gap), chip_y),
                        Vec2::new(chip_w, 34.0),
                    );
                    assert!(
                        chip_rect.min.x >= card.min.x && chip_rect.max.x <= card.max.x + 0.01,
                        "chip {ri}/{total_chips} overflowed card at {w}x{h}: {chip_rect:?} vs {card:?}"
                    );
                    assert!(
                        chip_rect.max.y <= card.max.y,
                        "chip {ri}/{total_chips} overflowed card bottom at {w}x{h}"
                    );
                }
            }

            let center_rects = [
                Rect::from_center_size(Pos2::new(layout.center_x, layout.arena_y), Vec2::new(layout.mid_box_w, 34.0)),
                Rect::from_center_size(Pos2::new(layout.center_x, layout.rules_y), Vec2::new(layout.mid_box_w, 34.0)),
                Rect::from_center_size(
                    Pos2::new(layout.center_x, layout.back_y),
                    Vec2::new((layout.cta_w * 0.72).min(layout.mid_box_w), 34.0),
                ),
                Rect::from_center_size(Pos2::new(layout.center_x, layout.cta_y), Vec2::new(layout.cta_w, 50.0)),
            ];
            for r in center_rects {
                assert!(
                    !r.intersects(left_card) && !r.intersects(right_card),
                    "center control {r:?} overlapped card at {w}x{h}: left={left_card:?}, right={right_card:?}"
                );
            }
            for pair in center_rects.windows(2) {
                assert!(
                    !pair[0].intersects(pair[1]),
                    "center controls overlapped vertically at {w}x{h}: {:?} vs {:?}",
                    pair[0],
                    pair[1]
                );
            }
        }
    }
}
