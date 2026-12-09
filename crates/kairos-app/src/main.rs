#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use kairos_app::audio::{AudioEngine, BgmCue, SfxId};
use kairos_app::egui_bridge::EguiBridge;
use kairos_app::i18n::{I18n, Locale};
use kairos_app::input_router::{InputRouter, NavAction};
use kairos_app::mode::{SessionCoordinator, SessionMode, ShortcutOutcome, UiActionBatch};
use kairos_app::session::{
    SyncTestRunner, fuzzed_combat_inputs, scripted_combat_inputs,
};
use kairos_app::settings::{
    AppSettings, AudioChannel, ControlsConfig, DEFAULT_CONTROLS_PATH, DEFAULT_SETTINGS_PATH,
    WindowMode,
};
use kairos_app::training::TrainingUiAction;
use kairos_app::ui_screens::{AppScreen, DiagnosticsOverlayData, UiScreenAction};
use kairos_mod::{BaseModPack, KairosUri, ModProfile, ModVfs, default_profiles_dir, sanitize_profile_name};
use kairos_render::WireframeRenderer;
use kairos_render::camera::{CameraMode, RenderInterp, fix_to_f32, vec3_fix_to_glam};
use kairos_render::glam;
use kairos_sim::{GameState, SimConfig};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowAttributes, WindowId};

const FIXED_DT: Duration = Duration::from_nanos(16_666_667);
const FIXED_DT_SECS: f32 = 1.0 / 60.0;
const MAX_FRAME_DT: Duration = Duration::from_millis(50);
const MAX_SIM_STEPS_PER_FRAME: usize = 2;
const ROLLBACK_CHECK_DISTANCE: usize = 4;
const HOT_RELOAD_DEBOUNCE: Duration = Duration::from_millis(150);

#[derive(Copy, Clone, Debug, Default)]
struct VisualFrameSnapshots {
    prev_pos: [glam::Vec3; 2],
    curr_pos: [glam::Vec3; 2],
    prev_yaw: [f32; 2],
    curr_yaw: [f32; 2],
    last_frame: Option<u32>,
}

impl VisualFrameSnapshots {
    fn from_state(state: &GameState) -> Self {
        let mut s = Self::default();
        s.snap_to_state(state);
        s
    }

    fn snap_to_state(&mut self, state: &GameState) {
        let (pos, yaw) = extract_pos_yaw(state);
        self.prev_pos = pos;
        self.curr_pos = pos;
        self.prev_yaw = yaw;
        self.curr_yaw = yaw;
        self.last_frame = Some(state.frame);
    }

    fn push_after_step(&mut self, state: &GameState) {
        let (pos, yaw) = extract_pos_yaw(state);
        if self.last_frame == Some(state.frame.saturating_sub(1)) && state.frame > 0 {
            self.prev_pos = self.curr_pos;
            self.prev_yaw = self.curr_yaw;
            self.curr_pos = pos;
            self.curr_yaw = yaw;
        } else {
            self.prev_pos = pos;
            self.curr_pos = pos;
            self.prev_yaw = yaw;
            self.curr_yaw = yaw;
        }
        self.last_frame = Some(state.frame);
    }

    fn sync_or_interpolate(&mut self, state: &GameState, alpha: f32) -> RenderInterp {
        let (pos, yaw) = extract_pos_yaw(state);
        if self.last_frame != Some(state.frame) {
            self.prev_pos = pos;
            self.curr_pos = pos;
            self.prev_yaw = yaw;
            self.curr_yaw = yaw;
            self.last_frame = Some(state.frame);
        }
        let a = alpha.clamp(0.0, 1.0);
        RenderInterp {
            alpha: a,
            fighter_pos: [
                self.prev_pos[0].lerp(self.curr_pos[0], a),
                self.prev_pos[1].lerp(self.curr_pos[1], a),
            ],
            fighter_yaw: [
                lerp_angle_rad(self.prev_yaw[0], self.curr_yaw[0], a),
                lerp_angle_rad(self.prev_yaw[1], self.curr_yaw[1], a),
            ],
        }
    }
}

fn extract_pos_yaw(state: &GameState) -> ([glam::Vec3; 2], [f32; 2]) {
    let yaw_of = |idx: usize| {
        let fx = fix_to_f32(state.fighters[idx].facing.x);
        let fz = fix_to_f32(state.fighters[idx].facing.z);
        if fx * fx + fz * fz > 1e-6 {
            fz.atan2(fx)
        } else {
            0.0
        }
    };
    (
        [
            vec3_fix_to_glam(state.fighters[0].pos),
            vec3_fix_to_glam(state.fighters[1].pos),
        ],
        [yaw_of(0), yaw_of(1)],
    )
}

#[inline]
fn lerp_angle_rad(a: f32, b: f32, t: f32) -> f32 {
    let mut diff = (b - a).rem_euclid(std::f32::consts::TAU);
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    a + diff * t
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let has_cli_lang = args
        .iter()
        .any(|a| a == "--lang" || a.starts_with("--lang="));
    let mut settings = AppSettings::load_or_default(Path::new(DEFAULT_SETTINGS_PATH));
    let controls = ControlsConfig::load_or_default(Path::new(DEFAULT_CONTROLS_PATH));
    let mut locale = Locale::detect_from_args_or_env(&args);
    if !has_cli_lang {
        locale = Locale::from_tag(&settings.hud.language);
    } else {
        settings.hud.language = locale.as_code().to_owned();
    }
    let i18n = I18n::load_default().unwrap_or_else(|_| I18n::emergency_en());

    if args.iter().any(|a| a == "--headless-check") {
        let frames = args
            .windows(2)
            .find(|w| w[0] == "--headless-check")
            .and_then(|w| w[1].parse::<u32>().ok())
            .unwrap_or(1200);
        let fuzz = args.iter().any(|a| a == "--fuzz");
        let hash_only = args.iter().any(|a| a == "--hash-only");
        let seed = parse_u64_flag(&args, "--seed").unwrap_or(0x4B41_4952_4F53_0001);
        let expect_hash = parse_str_flag(&args, "--expect-hash");
        run_headless_check(frames, fuzz, seed, hash_only, expect_hash.as_deref(), locale, &i18n);
        return;
    }

    kairos_app::crash::install_crash_hook(PathBuf::from("logs"));
    let profile_flag = parse_str_flag(&args, "--profile");
    let mod_flag = parse_str_flag(&args, "--mod");
    let mode_flag = parse_str_flag(&args, "--mode");
    let fighter_flag = parse_str_flag(&args, "--fighter");
    let uri_flag = parse_str_flag(&args, "--uri");
    let user_flag = parse_str_flag(&args, "--user");
    let gui_smoke_frames = args
        .windows(2)
        .find(|w| w[0] == "--gui-smoke-frames")
        .and_then(|w| w[1].parse::<u32>().ok())
        .or_else(|| {
            args.iter()
                .find_map(|a| a.strip_prefix("--gui-smoke-frames="))
                .and_then(|v| v.parse::<u32>().ok())
        });

    let (pack, cfg) = load_mod_and_config(locale, &i18n, profile_flag.as_deref(), mod_flag.as_deref());
    let mut session = SessionCoordinator::new(
        pack,
        cfg,
        PathBuf::from("replays"),
        PathBuf::from("reports"),
    )
    .unwrap_or_else(|err| {
        panic!(
            "{}",
            i18n.format(locale, "errors.synctest_init", &[("err", &err.to_string())])
        )
    });

    if let Some(fighter) = fighter_flag.as_deref().map(str::trim).filter(|s| !s.is_empty())
        && session.pack.fighter_ids().iter().any(|&id| id == fighter)
    {
        session.fighter_select.p1_id = fighter.to_owned();
        if let Ok(updated_cfg) = session.pack.to_sim_config_with_arena(
            &session.fighter_select.p1_id,
            &session.fighter_select.p2_id,
            &session.fighter_select.arena_id,
        ) {
            session.runner.cfg = updated_cfg.clone();
            session.online.cfg = updated_cfg;
        }
    }

    if let Some(mode_str) = mode_flag.as_deref().map(str::trim) {
        let launch_mode = match mode_str.to_ascii_lowercase().as_str() {
            "training" | "treino" => Some(kairos_app::ui_screens::PendingLaunchMode::Training),
            "versus" | "cpu" => Some(kairos_app::ui_screens::PendingLaunchMode::CpuVersus),
            "arcade" => Some(kairos_app::ui_screens::PendingLaunchMode::Arcade),
            "survival" => Some(kairos_app::ui_screens::PendingLaunchMode::Survival),
            "trials" | "combo_trials" => Some(kairos_app::ui_screens::PendingLaunchMode::ComboTrials),
            _ => None,
        };
        if let Some(launch_mode) = launch_mode {
            session.ui_flow.launch_mode = launch_mode;
            session.ui_flow.pending_actions.push(
                kairos_app::ui_screens::UiScreenAction::EnterMatch {
                    p1_id: session.fighter_select.p1_id.clone(),
                    p2_id: session.fighter_select.p2_id.clone(),
                    arena_id: session.fighter_select.arena_id.clone(),
                    rules_preset: session.fighter_select.rules_preset,
                    launch_mode,
                    cpu_difficulty: session.ui_flow.cpu_difficulty,
                },
            );
            session.ui_flow.enter_screen(AppScreen::InMatch {
                paused: false,
                show_move_list: false,
                move_list_player: 0,
                pause_cursor: 0,
            });
            let _ = session.apply_ui_actions(None, locale, &i18n);
        }
    }

    if let Some(user) = user_flag.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        session.ui_flow.user_tag = Some(user.to_owned());
        session.net_ui.player_name = user.to_owned();
    }

    if let Some(raw_uri) = uri_flag {
        match KairosUri::parse(&raw_uri) {
            Ok(KairosUri::JoinRoom { room_code }) => {
                session.net_ui.room_code = room_code;
                session.net_ui.open = true;
            }
            Ok(KairosUri::Mod { mod_id }) => {
                session.net_ui.open = true;
                session.net_ui.status_banner =
                    Some(i18n.format(locale, "net.uri_mod_notice", &[("mod_id", &mod_id)]));
            }
            Err(err) => {
                eprintln!("Invalid --uri argument '{raw_uri}': {err}");
            }
        }
    }

    let event_loop = EventLoop::new().unwrap_or_else(|err| {
        panic!(
            "{}",
            i18n.format(locale, "errors.event_loop_init", &[("err", &err.to_string())])
        )
    });
    event_loop.set_control_flow(ControlFlow::Poll);

    let telemetry = kairos_app::telemetry::TelemetryClient::new(
        settings.telemetry_enabled && gui_smoke_frames.is_none(),
        &settings.network.signaling_url,
        locale.as_code(),
    );
    telemetry.emit(
        "game_start",
        serde_json::json!({
            "profile": profile_flag.as_deref().unwrap_or("default"),
            "mods_count": session.online.logic_mods.len(),
        }),
    );

    let initial_visual = VisualFrameSnapshots::from_state(session.render_state());
    let applied_window_mode = settings.video.window_mode;
    let mut audio = AudioEngine::new();
    audio.load_pack_audio(&session.pack, Some(&session.fighter_select.p1_id));
    let mut app = KairosApp {
        window: None,
        renderer: None,
        audio,
        egui: EguiBridge::new(),
        input: InputRouter::new(),
        session,
        telemetry,
        visual_snapshots: initial_visual,
        settings,
        controls,
        applied_window_mode,
        window_focused: true,
        cursor_grabbed: false,
        cursor_locked_native: false,
        raw_mouse_seen: false,
        last_cursor_pos: None,
        was_in_active_combat: false,
        last_ui_focus_sig: (0, 0, 0),
        i18n,
        locale,
        last_tick: Instant::now(),
        last_render_instant: Instant::now(),
        fps_ema: 60.0,
        ko_slowmo_timer: 0.0,
        accumulator: Duration::ZERO,
        should_exit: false,
        smoke_frames_remaining: gui_smoke_frames,
    };

    if let Err(err) = event_loop.run_app(&mut app) {
        panic!(
            "{}",
            app.i18n.format(
                app.locale,
                "errors.event_loop_run",
                &[("err", &err.to_string())]
            )
        );
    }
}

fn load_mod_and_config(
    locale: Locale,
    i18n: &I18n,
    profile_name: Option<&str>,
    mod_dir: Option<&str>,
) -> (BaseModPack, SimConfig) {
    let pack = if let Some(dir) = mod_dir.map(str::trim).filter(|s| !s.is_empty()) {
        let mod_path = PathBuf::from(dir);
        let base_path = Path::new("mods/base");
        let overlay_dirs: Vec<&Path> = if mod_path == base_path || !base_path.is_dir() {
            vec![mod_path.as_path()]
        } else {
            vec![base_path, mod_path.as_path()]
        };
        if let Ok(vfs) = ModVfs::from_mod_dirs(&overlay_dirs)
            && let Ok(mounted) = BaseModPack::load_from_vfs(&vfs, &kairos_mod::BudgetConfig::default())
        {
            mounted
        } else if let Ok(vfs) = ModVfs::from_mod_dirs(&[mod_path.as_path()])
            && let Ok(mounted) = BaseModPack::load_from_vfs(&vfs, &kairos_mod::BudgetConfig::default())
        {
            mounted
        } else {
            BaseModPack::load_default().unwrap_or_else(|err| {
                panic!(
                    "{}",
                    i18n.format(locale, "errors.mod_load", &[("err", &err.to_string())])
                )
            })
        }
    } else if let Some(name) = profile_name {
        let slug = sanitize_profile_name(name).unwrap_or_else(|_| "default".to_owned());
        let profile_path = default_profiles_dir(Path::new(".")).join(format!("{slug}.toml"));
        if let Ok(prof) = ModProfile::load(&profile_path) {
            let dirs = prof.active_mod_dirs(Path::new("."));
            let dir_refs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
            if !dir_refs.is_empty()
                && let Ok(vfs) = ModVfs::from_mod_dirs(&dir_refs)
                && let Ok(mounted) = BaseModPack::load_from_vfs(&vfs, &kairos_mod::BudgetConfig::default())
            {
                mounted
            } else {
                BaseModPack::load_default().unwrap_or_else(|err| {
                    panic!(
                        "{}",
                        i18n.format(locale, "errors.mod_load", &[("err", &err.to_string())])
                    )
                })
            }
        } else {
            BaseModPack::load_default().unwrap_or_else(|err| {
                panic!(
                    "{}",
                    i18n.format(locale, "errors.mod_load", &[("err", &err.to_string())])
                )
            })
        }
    } else {
        BaseModPack::load_default().unwrap_or_else(|err| {
            panic!(
                "{}",
                i18n.format(locale, "errors.mod_load", &[("err", &err.to_string())])
            )
        })
    };
    let p1 = pack
        .fighter_ids()
        .into_iter()
        .find(|&id| id == "kuro")
        .unwrap_or(pack.stats.fighter_id.as_str())
        .to_owned();
    let p2 = pack
        .fighter_ids()
        .into_iter()
        .find(|&id| id == "kaze")
        .unwrap_or(&p1)
        .to_owned();
    let cfg = pack.to_sim_config_for(&p1, &p2).unwrap_or_else(|err| {
        panic!(
            "{}",
            i18n.format(locale, "errors.arena_invalid", &[("err", &err.to_string())])
        )
    });
    (pack, cfg)
}

fn parse_str_flag(args: &[String], flag: &str) -> Option<String> {
    if let Some(val) = args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone()) {
        return Some(val);
    }
    let prefix = format!("{flag}=");
    args.iter()
        .find_map(|a| a.strip_prefix(&prefix).map(str::to_owned))
}

fn parse_u64_flag(args: &[String], flag: &str) -> Option<u64> {
    let raw = parse_str_flag(args, flag)?;
    if let Some(hex) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        raw.parse::<u64>().ok()
    }
}

fn run_headless_check(
    frames: u32,
    fuzz: bool,
    seed: u64,
    hash_only: bool,
    expect_hash: Option<&str>,
    locale: Locale,
    i18n: &I18n,
) {
    let (pack, default_cfg) = load_mod_and_config(locale, i18n, None, None);
    let cfg = if fuzz {
        default_cfg
    } else {
        // Non-fuzz default keeps mirror Kuro benchmark for deterministic baseline check
        pack.to_sim_config().unwrap_or(default_cfg)
    };
    let mut runner = SyncTestRunner::new_with_seed(cfg, seed, ROLLBACK_CHECK_DISTANCE)
        .unwrap_or_else(|err| {
            panic!(
                "{}",
                i18n.format(locale, "errors.synctest_init", &[("err", &err.to_string())])
            )
        });

    for f in 0..frames {
        let inputs = if fuzz {
            fuzzed_combat_inputs(seed, f)
        } else {
            scripted_combat_inputs(f)
        };
        runner.step(inputs).unwrap_or_else(|err| {
            panic!(
                "{}",
                i18n.format(locale, "errors.desync_detected", &[("err", &err.to_string())])
            )
        });
    }

    let hash = runner.state.blake3_hash();
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();

    if let Some(expected) = expect_hash
        && !expected.eq_ignore_ascii_case(&hex)
    {
        eprintln!(
            "{}",
            i18n.format(
                locale,
                "errors.hash_mismatch",
                &[("expected", expected), ("actual", &hex)]
            )
        );
        std::process::exit(1);
    }

    if hash_only {
        println!("{hex}");
    } else {
        let msg = i18n.format(
            locale,
            "status.synctest_ok",
            &[
                ("frames", &runner.state.frame.to_string()),
                ("check_distance", &ROLLBACK_CHECK_DISTANCE.to_string()),
                ("rollbacks", &runner.total_rollbacks.to_string()),
                ("unique_events", &runner.total_unique_events.to_string()),
                ("blake3", &hex),
            ],
        );
        println!("{msg}");
    }
}

struct KairosApp {
    window: Option<Arc<Window>>,
    renderer: Option<WireframeRenderer>,
    audio: AudioEngine,
    egui: EguiBridge,
    input: InputRouter,
    session: SessionCoordinator,
    telemetry: kairos_app::telemetry::TelemetryClient,
    visual_snapshots: VisualFrameSnapshots,
    settings: AppSettings,
    controls: ControlsConfig,
    applied_window_mode: WindowMode,
    window_focused: bool,
    cursor_grabbed: bool,
    cursor_locked_native: bool,
    raw_mouse_seen: bool,
    last_cursor_pos: Option<(f64, f64)>,
    was_in_active_combat: bool,
    last_ui_focus_sig: (u8, usize, usize),
    i18n: I18n,
    locale: Locale,
    last_tick: Instant,
    last_render_instant: Instant,
    fps_ema: f32,
    ko_slowmo_timer: f32,
    accumulator: Duration,
    should_exit: bool,
    smoke_frames_remaining: Option<u32>,
}

impl KairosApp {
    fn observe_telemetry(&mut self, events: &[kairos_sim::SimEvent]) {
        let mode_label = match self.session.active_mode() {
            SessionMode::Online => "online",
            SessionMode::Spectating => "spectate",
            SessionMode::Replay => "replay",
            SessionMode::ReplayTakeover => "replay_takeover",
            SessionMode::Local => {
                if self.session.training.show_frame_data {
                    "training"
                } else {
                    "local"
                }
            }
        };
        self.telemetry.observe_sim_events(
            events,
            &self.session.fighter_select.p1_id,
            &self.session.fighter_select.p2_id,
            &self.session.fighter_select.arena_id,
            mode_label,
        );
    }

    fn ui_focus_signature(&self) -> (u8, usize, usize) {
        match self.session.ui_flow.screen {
            AppScreen::MainMenu => (
                1,
                self.session.ui_flow.main_cursor,
                (self.session.ui_flow.main_menu_view as usize) * 16 + self.session.ui_flow.sub_cursor,
            ),
            AppScreen::CharacterSelect {
                p1_idx,
                p2_idx,
                active_slot,
                ..
            } => (2, p1_idx * 100 + p2_idx, active_slot),
            AppScreen::TournamentSetup { cursor, .. } => (6, cursor, 0),
            AppScreen::TournamentBracket { cursor } => (7, cursor, 0),
            AppScreen::Settings {
                tab, row_cursor, ..
            } => (3, tab, row_cursor),
            AppScreen::InMatch {
                paused: true,
                pause_cursor,
                move_list_player,
                show_move_list,
            } => (
                4,
                pause_cursor + if show_move_list { 100 } else { 0 },
                move_list_player,
            ),
            AppScreen::InMatch { paused: false, .. } => {
                if self.session.ui_flow.victory_active {
                    (5, self.session.ui_flow.victory_cursor, 0)
                } else {
                    (0, 0, 0)
                }
            }
        }
    }
    #[inline]
    fn is_in_active_combat(&self) -> bool {
        !self.session.ui_flow.is_menu_or_paused()
            && !self.session.technical_overlay_open()
            && self.session.active_mode() != SessionMode::Spectating
            && !self.session.is_watch_only()
    }

    #[inline]
    fn local_player_index(&self) -> usize {
        if self.session.active_mode() == SessionMode::Online {
            self.session.online.local_player_index()
        } else {
            0
        }
    }

    fn sync_cursor_grab(&mut self) {
        let active_combat = self.is_in_active_combat();
        if !self.was_in_active_combat && active_combat {
            self.egui.release_all_inputs();
            self.last_cursor_pos = None;
        } else if self.was_in_active_combat && !active_combat {
            self.input.clear_combat();
            self.last_cursor_pos = None;
        }
        self.was_in_active_combat = active_combat;

        let should_grab = self.window_focused && active_combat;
        let Some(window) = &self.window else {
            return;
        };
        if !should_grab {
            if self.cursor_grabbed || !active_combat {
                let _ = window.set_cursor_grab(CursorGrabMode::None);
                window.set_cursor_visible(true);
                self.cursor_locked_native = false;
                self.cursor_grabbed = false;
            }
            return;
        }
        window.set_cursor_visible(false);
        if self.cursor_grabbed {
            return;
        }
        let locked = window.set_cursor_grab(CursorGrabMode::Locked).is_ok();
        let grabbed = locked || window.set_cursor_grab(CursorGrabMode::Confined).is_ok();
        self.cursor_locked_native = locked;
        self.cursor_grabbed = grabbed;
    }

    fn apply_video_settings(&mut self) {
        if let Some(renderer) = &mut self.renderer {
            renderer.set_vsync(self.settings.video.vsync);
        }
        if self.applied_window_mode != self.settings.video.window_mode
            && let Some(window) = &self.window
        {
            match self.settings.video.window_mode {
                WindowMode::Windowed => window.set_fullscreen(None),
                WindowMode::BorderlessFullscreen => {
                    window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                }
                WindowMode::Fullscreen => {
                    let exclusive = window
                        .current_monitor()
                        .and_then(|m| m.video_modes().next())
                        .map(Fullscreen::Exclusive);
                    window.set_fullscreen(exclusive.or(Some(Fullscreen::Borderless(None))));
                }
            }
            self.applied_window_mode = self.settings.video.window_mode;
        }
    }

    fn reload_pack_audio(&mut self) {
        self.audio.load_pack_audio(
            &self.session.pack,
            Some(&self.session.fighter_select.p1_id),
        );
    }

    fn current_bgm_cue(&self) -> BgmCue {
        match self.session.ui_flow.screen {
            AppScreen::InMatch { .. } => {
                if self.session.ui_flow.victory_active {
                    BgmCue::Victory
                } else {
                    BgmCue::Battle {
                        arena_id: self
                            .session
                            .pack
                            .arena_def(&self.session.fighter_select.arena_id)
                            .map(|a| a.name.clone())
                            .unwrap_or_else(|| self.session.fighter_select.arena_id.clone()),
                        fighter_id: Some(self.session.fighter_select.p1_id.clone()),
                        round_seed: self.session.render_state().seed,
                    }
                }
            }
            AppScreen::CharacterSelect { .. } => BgmCue::FighterSelect,
            _ => BgmCue::Menu,
        }
    }

    fn handle_ui_batch(&mut self, batch: UiActionBatch) {
        let mut played_confirm = false;
        match batch.outcome {
            ShortcutOutcome::CycleLocale => {
                self.set_locale(self.locale.next());
                let _ = self
                    .settings
                    .save_to_path(std::path::Path::new(DEFAULT_SETTINGS_PATH));
                played_confirm = true;
            }
            ShortcutOutcome::Exit => self.should_exit = true,
            ShortcutOutcome::None => {}
        }
        if batch.save_settings {
            self.apply_video_settings();
            let _ = self
                .settings
                .save_to_path(std::path::Path::new(DEFAULT_SETTINGS_PATH));
            played_confirm = true;
        } else if batch.save_settings_silent {
            let _ = self
                .settings
                .save_to_path(std::path::Path::new(DEFAULT_SETTINGS_PATH));
        }
        if let Some(best) = batch.survival_best_streak
            && best > self.settings.survival_best_streak
        {
            self.settings.survival_best_streak = best;
            let _ = self
                .settings
                .save_to_path(std::path::Path::new(DEFAULT_SETTINGS_PATH));
        }
        if batch.save_controls {
            let _ = self
                .controls
                .save_to_path(std::path::Path::new(DEFAULT_CONTROLS_PATH));
            played_confirm = true;
        } else if batch.save_controls_silent {
            let _ = self
                .controls
                .save_to_path(std::path::Path::new(DEFAULT_CONTROLS_PATH));
        }
        if batch.test_rumble {
            self.input.test_rumble(0);
            played_confirm = true;
        }
        if batch.audio_reload {
            self.reload_pack_audio();
        }
        if batch.match_started {
            self.ko_slowmo_timer = 0.0;
            let local_idx = self.local_player_index();
            let state = self.session.render_state();
            self.input.reset_camera_for_match(state, local_idx);
            self.visual_snapshots.snap_to_state(state);
            if let Some(renderer) = &mut self.renderer {
                renderer.camera.snap();
            }
            played_confirm = true;
        } else if batch.title_dirty {
            self.visual_snapshots
                .snap_to_state(self.session.render_state());
        }
        if played_confirm {
            self.audio.play_sfx(
                SfxId::UiConfirm,
                AudioChannel::Ui,
                &self.settings.audio,
                self.window_focused,
                1.0,
            );
        }
        if batch.title_dirty && let Some(window) = &self.window {
            window.set_title(&self.window_title());
        }
    }
    fn window_title(&self) -> String {
        let code = self.locale.as_code();
        let p1_name = self
            .session
            .pack
            .fighter_display_name_for(&self.session.fighter_select.p1_id, code);
        let p2_name = self
            .session
            .pack
            .fighter_display_name_for(&self.session.fighter_select.p2_id, code);
        let arena_name = self.session.pack.arena_display_name(code);
        self.i18n.format(
            self.locale,
            "app.window_title",
            &[
                ("p1", p1_name),
                ("p2", p2_name),
                ("arena", arena_name),
                ("rollback", &ROLLBACK_CHECK_DISTANCE.to_string()),
                ("lang", code),
            ],
        )
    }

    fn set_locale(&mut self, locale: Locale) {
        if self.locale == locale {
            return;
        }
        self.locale = locale;
        self.settings.hud.language = locale.as_code().to_owned();
        if let Some(window) = &self.window {
            window.set_title(&self.window_title());
        }
        println!(
            "{}",
            self.i18n.format(
                self.locale,
                "app.locale_switched",
                &[("lang", self.locale.as_code())]
            )
        );
    }

    fn render_redraw(&mut self) {
        kairos_app::crash::update_crash_context(
            format!("{:?}", self.session.ui_flow.screen),
            format!("{:?}", self.session.active_mode()),
            self.session.render_state().frame,
        );
        let now = Instant::now();
        let render_dt = now
            .saturating_duration_since(self.last_render_instant)
            .as_secs_f32();
        self.last_render_instant = now;
        if render_dt > 0.0001 && render_dt < 0.5 {
            let inst_fps = 1.0 / render_dt;
            self.fps_ema = self.fps_ema * 0.90 + inst_fps * 0.10;
        }

        let online_locked = self.session.is_online_locked();
        if online_locked {
            self.session.editor.open = false;
            self.session.training.open = false;
            self.session.replay_ui.open = false;
            self.session.fighter_select.open = false;
        }

        let mut requested_locale = None;
        let mut sync_sim_config = false;
        let mut apply_matchup = false;
        let mut training_action = TrainingUiAction::None;

        let surface_ready = self
            .renderer
            .as_ref()
            .is_some_and(WireframeRenderer::is_surface_ready);

        let local_idx = self.local_player_index();
        let diag_open = self.session.diagnostics_open;
        let diag_paused = self.session.ui_flow.is_menu_or_paused();
        let diag_focus = self.window_focused;
        let diag_grab = self.cursor_grabbed;
        let diag_locked = self.cursor_locked_native;
        let diag_wants_ptr = self.egui.wants_pointer_input();
        let diag_wants_kb = self.egui.wants_keyboard_input();
        let diag_raw_delta = self.input.last_raw_mouse_delta;
        let diag_yaw_deg = self.input.camera_yaw_deg();
        let diag_pitch_deg = self.input.camera_pitch_deg();
        let diag_wasd = self.input.held_wasd(&self.controls);
        let (diag_p1_raw, diag_anim_track) = if diag_open {
            let st = self.session.render_state();
            let raw = self
                .input
                .sample_inputs_for_state(&self.controls, st, local_idx)[0];
            let track = if let Some(renderer) = &self.renderer {
                renderer.active_anim_track(0, &st.fighters[0], &self.session.runner.cfg, st.frame)
            } else {
                format!("{:?}", st.fighters[0].state)
            };
            (raw, track)
        } else {
            (kairos_sim::RawInput::NONE, String::new())
        };

        let mut egui_frame = if let Some(window) = self.window.as_ref() {
            let locale = self.locale;
            let i18n = &self.i18n;
            let session = &mut self.session;
            let active_mode = session.active_mode();
            let tech_open = session.technical_overlay_open();
            let in_match_now = matches!(session.ui_flow.screen, AppScreen::InMatch { .. });
            let gamepad_count = self.input.connected_gamepad_count();
            session.ui_flow.gamepad_snapshot = self.input.gamepad_live_snapshot(0);
            let state_snapshot = session.render_state().clone();
            let logic_mods_snapshot = session.online.logic_mods.clone();
            let mut show_capsules = self
                .renderer
                .as_ref()
                .map(|r| r.show_debug_capsules)
                .unwrap_or(false);

            let frame = self.egui.run_frame(window, surface_ready, |ctx| {
                let p1_id = session.fighter_select.p1_id.clone();
                let p2_id = session.fighter_select.p2_id.clone();
                session.ui_flow.draw(
                    ctx,
                    locale,
                    i18n,
                    &session.pack,
                    &state_snapshot,
                    &p1_id,
                    &p2_id,
                    active_mode,
                    gamepad_count,
                    tech_open,
                    &mut self.settings,
                    &mut self.controls,
                    self.fps_ema,
                );

                if session.net_ui.ui(ctx, locale, i18n, &mut session.online, &self.settings.network) {
                    session.ui_flow.pending_actions.push(UiScreenAction::ReturnToMainMenu);
                    session.ui_flow.enter_screen(AppScreen::MainMenu);
                }
                if let Some((room_code, extra_dirs)) = session.net_ui.downloaded_mods_ready.take() {
                    let mut mount_dirs = vec![session.pack.root_dir.clone()];
                    for d in extra_dirs {
                        if !mount_dirs.contains(&d) {
                            mount_dirs.push(d);
                        }
                    }
                    let dir_refs: Vec<&Path> = mount_dirs.iter().map(PathBuf::as_path).collect();
                    if let Ok(vfs) = ModVfs::from_mod_dirs(&dir_refs)
                        && let Ok(new_pack) =
                            BaseModPack::load_from_vfs(&vfs, &kairos_mod::BudgetConfig::default())
                    {
                        if let Ok((new_hash, new_mods)) =
                            kairos_net::compute_logic_mods_hash(&dir_refs)
                        {
                            session.online.logic_hash = new_hash;
                            session.online.logic_mods = new_mods;
                        }
                        if let Ok(new_cfg) = new_pack.to_sim_config() {
                            session.online.cfg = new_cfg.clone();
                            session.runner.cfg = new_cfg;
                        }
                        session.pack = new_pack;
                        let mut net_cfg = self.settings.network.clone();
                        net_cfg.signaling_url = session.net_ui.signaling_url.trim().to_owned();
                        session.online.connect_with_network_config(
                            &room_code,
                            session.runner.state.seed,
                            &net_cfg,
                        );
                    }
                }
                if !online_locked {
                    let ed_out = session.editor.ui(
                        ctx,
                        locale,
                        i18n,
                        state_snapshot.frame,
                        &mut session.pack,
                        &mut show_capsules,
                    );
                    requested_locale = ed_out.requested_locale;
                    sync_sim_config = ed_out.sync_sim_config;

                    if session.replay_ui.ui(
                        ctx,
                        locale,
                        i18n,
                        &session.pack,
                        &session.runner.cfg,
                        state_snapshot.seed,
                        state_snapshot.frame,
                        &session.runner.recorded_inputs,
                        &logic_mods_snapshot,
                    ) {
                        session.ui_flow.pending_actions.push(UiScreenAction::ReturnToMainMenu);
                        session.ui_flow.enter_screen(AppScreen::MainMenu);
                    }

                    apply_matchup = session.fighter_select.ui(
                        ctx,
                        locale,
                        i18n,
                        &session.pack,
                        online_locked,
                    );
                }

                training_action = session.training.ui(
                    ctx,
                    locale,
                    i18n,
                    &state_snapshot,
                    &session.runner.cfg,
                    in_match_now,
                    online_locked,
                );

                session.tutorial.draw_hud(ctx, locale, i18n);

                if diag_open {
                    let diag = DiagnosticsOverlayData {
                        session_mode: active_mode,
                        paused: diag_paused,
                        window_focused: diag_focus,
                        cursor_grabbed: diag_grab,
                        cursor_locked_native: diag_locked,
                        egui_wants_pointer: diag_wants_ptr,
                        egui_wants_kb: diag_wants_kb,
                        raw_mouse_delta: diag_raw_delta,
                        camera_yaw_deg: diag_yaw_deg,
                        camera_pitch_deg: diag_pitch_deg,
                        held_wasd: diag_wasd,
                        p1_raw: diag_p1_raw,
                        state: &state_snapshot,
                        cfg: &session.runner.cfg,
                        p1_anim_track: &diag_anim_track,
                    };
                    session
                        .ui_flow
                        .draw_diagnostics_overlay(ctx, locale, i18n, &diag);
                }
            });

            if let Some(renderer) = &mut self.renderer {
                renderer.online_visual_lock = online_locked;
                let replay_dbg = matches!(
                    active_mode,
                    SessionMode::Replay | SessionMode::ReplayTakeover
                ) && session.replay_ui.show_debug_overlay;
                renderer.show_debug_capsules =
                    (show_capsules || session.training.debug_pro_open || replay_dbg)
                        && !online_locked;
                renderer.debug_flags = if online_locked {
                    kairos_render::DebugRenderFlags::default()
                } else {
                    session.training.debug_flags
                };
            }
            frame
        } else {
            None
        };

        if let Some(new_loc) = requested_locale {
            self.set_locale(new_loc);
        }
        if apply_matchup {
            self.session
                .apply_fighter_matchup(self.renderer.as_mut(), self.locale, &self.i18n);
            self.reload_pack_audio();
            let st = self.session.render_state();
            self.input.reset_camera_for_match(st, local_idx);
            self.visual_snapshots.snap_to_state(st);
            if let Some(renderer) = &mut self.renderer {
                renderer.camera.snap();
            }
            if let Some(window) = &self.window {
                window.set_title(&self.window_title());
            }
        } else if sync_sim_config
            && let Ok(new_cfg) = self.session.pack.to_sim_config_with_arena(
                &self.session.fighter_select.p1_id,
                &self.session.fighter_select.p2_id,
                &self.session.fighter_select.arena_id,
            )
        {
            self.session.runner.cfg = new_cfg.clone();
            self.session.online.cfg = new_cfg;
        }
        self.session
            .apply_training_action(training_action, self.locale, &self.i18n);

        let ui_batch =
            self.session
                .apply_ui_actions(self.renderer.as_mut(), self.locale, &self.i18n);
        self.handle_ui_batch(ui_batch);

        if let Some(renderer) = &mut self.renderer {
            renderer.set_camera_mode(self.session.camera_mode());
            renderer.camera.world_yaw_rad = Some(self.input.camera_yaw_offset_rad());
            renderer.camera.world_pitch_rad = self.input.camera_pitch_offset_rad();
            renderer.camera.user_pitch_offset_rad = self.input.soft_pitch_offset_deg.to_radians();
            renderer.camera.lock_on_assist = self.input.lock_on_active;
            renderer.camera.shake_scale = self.settings.hud.shake_scale();
            renderer.impact_frames_enabled = self.settings.hud.impact_frames_enabled;
            renderer.vfx.density = self.settings.video.quality.vfx_density();
            renderer.visuals = self.session.pack.visuals.clone();
            let surface_size = renderer.surface_size();
            let overlay = egui_frame
                .as_mut()
                .and_then(|f| self.egui.paint_payload(f, surface_size));
            let render_state = self.session.render_state();
            let sim_running = self
                .session
                .ui_flow
                .should_step_simulation(self.session.active_mode())
                && !self.session.editor.paused
                && !self.session.editor.preview_mode
                && render_state.hitstop_remaining == 0;
            let alpha = if sim_running {
                (self.accumulator.as_secs_f32() / FIXED_DT_SECS).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let interp = self.visual_snapshots.sync_or_interpolate(render_state, alpha);
            if let Err(err) = renderer.render_frame_interpolated(
                render_state,
                interp,
                &self.session.runner.cfg,
                self.session.preview_hitbox,
                overlay,
            ) {
                eprintln!(
                    "{}",
                    self.i18n.format(
                        self.locale,
                        "errors.render_frame",
                        &[("err", &err.to_string())]
                    )
                );
            }
        }
        if let Some(frame) = egui_frame {
            frame.discard();
        }
    }
}

impl ApplicationHandler for KairosApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = WindowAttributes::default().with_title(self.window_title());
        let window = Arc::new(event_loop.create_window(attrs).unwrap_or_else(|err| {
            panic!(
                "{}",
                self.i18n
                    .format(self.locale, "errors.window_create", &[("err", &err.to_string())])
            )
        }));
        let mut renderer = WireframeRenderer::new(window.clone()).unwrap_or_else(|err| {
            panic!(
                "{}",
                self.i18n
                    .format(self.locale, "errors.renderer_init", &[("err", &err.to_string())])
            )
        });

        renderer.set_camera_mode(CameraMode::BehindShoulder { player_index: 0 });
        for (slot, fid) in [
            &self.session.fighter_select.p1_id,
            &self.session.fighter_select.p2_id,
        ]
        .into_iter()
        .enumerate()
        {
            if let Some(glb_path) = self.session.pack.model_glb_path_for(fid)
                && glb_path.is_file()
                && let Err(err) = renderer.reload_fighter_model(slot, &glb_path)
            {
                eprintln!(
                    "{}",
                    self.i18n.format(
                        self.locale,
                        "errors.model_reload_err",
                        &[("err", &err.to_string())]
                    )
                );
            }
        }

        renderer.apply_vfx_config(
            self.session
                .pack
                .effective_vfx_for(Some(&self.session.fighter_select.p1_id)),
        );
        self.egui.init(&window, &renderer);
        renderer.set_vsync(self.settings.video.vsync);
        self.session.start_watcher();

        println!(
            "{}",
            self.i18n.format(
                self.locale,
                "app.controls_hint",
                &[("lang", self.locale.as_code())]
            )
        );
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.applied_window_mode = WindowMode::Windowed;
        self.apply_video_settings();
        self.last_tick = Instant::now();
        self.last_render_instant = Instant::now();
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            self.raw_mouse_seen = true;
            let camera_active = self.window_focused && self.is_in_active_combat();
            self.input
                .handle_mouse_motion(dx, dy, &self.controls, camera_active);
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let active_combat_now = self.is_in_active_combat();
        let is_release_event = matches!(
            event,
            WindowEvent::MouseInput {
                state: winit::event::ElementState::Released,
                ..
            } | WindowEvent::CursorLeft { .. }
        ) || matches!(
            &event,
            WindowEvent::KeyboardInput { event: key_ev, .. }
                if key_ev.state == winit::event::ElementState::Released
        );
        let forward_to_egui = !active_combat_now
            || is_release_event
            || matches!(
                event,
                WindowEvent::Resized(_)
                    | WindowEvent::ScaleFactorChanged { .. }
                    | WindowEvent::ThemeChanged(_)
                    | WindowEvent::Focused(_)
                    | WindowEvent::CloseRequested
                    | WindowEvent::RedrawRequested
                    | WindowEvent::ModifiersChanged(_)
            );
        if forward_to_egui && let Some(window) = &self.window {
            self.egui.on_window_event(window, &event);
        }

        match event {
            WindowEvent::CloseRequested => {
                self.session.save_session_replay_once(self.locale, &self.i18n);
                event_loop.exit();
            }
            WindowEvent::Focused(focused) => {
                self.window_focused = focused;
                if !focused {
                    self.input.clear();
                    self.last_cursor_pos = None;
                }
                self.sync_cursor_grab();
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.window_focused
                    && active_combat_now
                    && !self.raw_mouse_seen
                    && !self.cursor_locked_native
                {
                    if let Some((lx, ly)) = self.last_cursor_pos {
                        self.input.handle_mouse_motion(
                            position.x - lx,
                            position.y - ly,
                            &self.controls,
                            true,
                        );
                    }
                    if self.cursor_grabbed
                        && let Some(window) = &self.window
                    {
                        let size = window.inner_size();
                        let w = size.width as f64;
                        let h = size.height as f64;
                        let margin = 32.0;
                        if w > 96.0
                            && h > 96.0
                            && (position.x < margin
                                || position.x > w - margin
                                || position.y < margin
                                || position.y > h - margin)
                        {
                            let (cx, cy) = (w * 0.5, h * 0.5);
                            if window
                                .set_cursor_position(PhysicalPosition::new(cx, cy))
                                .is_ok()
                            {
                                self.last_cursor_pos = Some((cx, cy));
                                return;
                            }
                        }
                    }
                    self.last_cursor_pos = Some((position.x, position.y));
                } else {
                    self.last_cursor_pos = Some((position.x, position.y));
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let in_active_combat = !self.session.ui_flow.is_menu_or_paused()
                    && (!self.session.technical_overlay_open() || !self.egui.wants_pointer_input());
                if in_active_combat
                    && state == winit::event::ElementState::Pressed
                    && button == winit::event::MouseButton::Left
                    && !self.cursor_grabbed
                {
                    self.sync_cursor_grab();
                }
                self.input.set_awaiting_capture(self.session.ui_flow.is_awaiting_rebind());
                self.input
                    .handle_mouse_button(button, state, &self.controls, in_active_combat);
                if let Some(binding) = self.input.take_captured_binding() {
                    self.session
                        .ui_flow
                        .apply_captured_binding(binding, &mut self.controls);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let menu_mode = self.session.ui_flow.is_menu_or_paused()
                    && !self.session.technical_overlay_open();
                let egui_wants_kb = if active_combat_now {
                    false
                } else {
                    self.egui.wants_keyboard_input()
                };
                self.input.set_awaiting_capture(self.session.ui_flow.is_awaiting_rebind());
                if let PhysicalKey::Code(code) = event.physical_key {
                    if (self.session.active_mode() == SessionMode::Spectating
                        || self.session.is_watch_only())
                        && event.state == winit::event::ElementState::Pressed
                        && !egui_wants_kb
                    {
                        match code {
                            winit::keyboard::KeyCode::Digit1 => {
                                let cam = CameraMode::BehindShoulder { player_index: 0 };
                                if self.session.active_mode() == SessionMode::Spectating {
                                    self.session.spectator_camera = cam;
                                } else {
                                    self.session.watch_camera = cam;
                                }
                                return;
                            }
                            winit::keyboard::KeyCode::Digit2 => {
                                let cam = CameraMode::BehindShoulder { player_index: 1 };
                                if self.session.active_mode() == SessionMode::Spectating {
                                    self.session.spectator_camera = cam;
                                } else {
                                    self.session.watch_camera = cam;
                                }
                                return;
                            }
                            winit::keyboard::KeyCode::Digit3 => {
                                if self.session.active_mode() == SessionMode::Spectating {
                                    self.session.spectator_camera = CameraMode::Broadcast;
                                } else {
                                    self.session.watch_camera = CameraMode::Broadcast;
                                }
                                return;
                            }
                            winit::keyboard::KeyCode::Escape
                                if self.session.active_mode() == SessionMode::Spectating =>
                            {
                                self.session.leave_spectator_mode();
                                return;
                            }
                            _ => {}
                        }
                    }
                    if let Some(shortcut) = self.input.handle_key_with_mode(
                        code,
                        event.state,
                        egui_wants_kb,
                        menu_mode,
                    )
                {
                    match self.session.handle_shortcut(shortcut, self.locale, &self.i18n) {
                        ShortcutOutcome::Exit => event_loop.exit(),
                        ShortcutOutcome::CycleLocale => {
                            self.set_locale(self.locale.next());
                            let _ = self
                                .settings
                                .save_to_path(std::path::Path::new(DEFAULT_SETTINGS_PATH));
                        }
                        ShortcutOutcome::None => {}
                    }
                }
                }
                if let Some(binding) = self.input.take_captured_binding() {
                    self.session
                        .ui_flow
                        .apply_captured_binding(binding, &mut self.controls);
                }
            }
            WindowEvent::RedrawRequested => self.render_redraw(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.should_exit {
            event_loop.exit();
            return;
        }
        if let Some(rem) = self.smoke_frames_remaining {
            if rem == 0 {
                println!("KAIROS GUI SMOKE OK");
                self.should_exit = true;
                event_loop.exit();
                return;
            }
            self.smoke_frames_remaining = Some(rem - 1);
            if rem == 18 {
                self.session
                    .ui_flow
                    .sync_arena_idx(&self.session.pack, &self.session.fighter_select.arena_id);
                self.session.ui_flow.open_character_select(
                    &self.session.pack,
                    &self.session.fighter_select.p1_id,
                    &self.session.fighter_select.p2_id,
                    kairos_app::ui_screens::PendingLaunchMode::CpuVersus,
                );
            } else if rem == 12 {
                self.session.ui_flow.screen = AppScreen::TournamentSetup {
                    size: kairos_app::tournament::BracketSize::Four,
                    human_slots: 1,
                    difficulty: kairos_sim::CpuDifficulty::Normal,
                    cursor: 0,
                };
            } else if rem == 6 {
                self.session.ui_flow.screen = AppScreen::InMatch {
                    paused: false,
                    show_move_list: false,
                    move_list_player: 0,
                    pause_cursor: 0,
                };
            }
        }
        let now = Instant::now();
        self.session.poll_watcher(now);

        if let Some((toml_chg, glb_chg, since)) = self.session.pending_reload
            && now.saturating_duration_since(since) >= HOT_RELOAD_DEBOUNCE
        {
            self.session.pending_reload = None;
            let title_dirty = self.session.process_hot_reload(
                toml_chg,
                glb_chg,
                self.renderer.as_mut(),
                self.locale,
                &self.i18n,
            );
            if title_dirty {
                self.reload_pack_audio();
                if let Some(window) = &self.window {
                    window.set_title(&self.window_title());
                }
            }
        }

        let dt = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;
        let dt_secs = dt.as_secs_f32().min(0.05);

        let menu_mode = self.session.ui_flow.is_menu_or_paused()
            && !self.session.technical_overlay_open();
        self.input
            .set_awaiting_gamepad_capture(self.session.ui_flow.is_awaiting_gamepad_rebind());
        self.input.poll_gamepads(menu_mode);
        if let Some(btn) = self.input.take_captured_gamepad_button() {
            self.session
                .ui_flow
                .apply_captured_gamepad_binding(btn, &mut self.controls);
            let _ = self
                .controls
                .save_to_path(std::path::Path::new(DEFAULT_CONTROLS_PATH));
        }
        let nav_actions = self.input.drain_nav_actions();
        if !nav_actions.is_empty() {
            if nav_actions.iter().any(|a| matches!(a, NavAction::Confirm)) {
                self.audio.play_sfx(
                    SfxId::UiConfirm,
                    AudioChannel::Ui,
                    &self.settings.audio,
                    self.window_focused,
                    1.0,
                );
            } else if nav_actions.iter().any(|a| {
                matches!(
                    a,
                    NavAction::Up
                        | NavAction::Down
                        | NavAction::Left
                        | NavAction::Right
                        | NavAction::Secondary
                        | NavAction::Back
                        | NavAction::Pause
                )
            }) {
                self.audio.play_sfx(
                    SfxId::UiHover,
                    AudioChannel::Ui,
                    &self.settings.audio,
                    self.window_focused,
                    1.0,
                );
            }
            let p1_id = self.session.fighter_select.p1_id.clone();
            let p2_id = self.session.fighter_select.p2_id.clone();
            let filtered_nav: Vec<NavAction> = nav_actions
                .iter()
                .copied()
                .filter(|act| {
                    if matches!(act, NavAction::Back | NavAction::Pause)
                        && self.session.handle_overlay_back_if_open()
                    {
                        return false;
                    }
                    true
                })
                .collect();
            self.session
                .ui_flow
                .apply_nav_actions(&filtered_nav, &self.session.pack, &p1_id, &p2_id);
        }

        let focus_sig = self.ui_focus_signature();
        if focus_sig != self.last_ui_focus_sig {
            if focus_sig.0 != 0 && self.last_ui_focus_sig.0 == focus_sig.0 && nav_actions.is_empty()
            {
                self.audio.play_sfx(
                    SfxId::UiHover,
                    AudioChannel::Ui,
                    &self.settings.audio,
                    self.window_focused,
                    1.0,
                );
            }
            self.last_ui_focus_sig = focus_sig;
        }

        let ui_batch =
            self.session
                .apply_ui_actions(self.renderer.as_mut(), self.locale, &self.i18n);
        self.handle_ui_batch(ui_batch);
        if self.should_exit {
            event_loop.exit();
            return;
        }

        let active_rules = self.session.render_state().rules;
        let p1_base_hp = self
            .session
            .pack
            .fighter_pack(&self.session.fighter_select.p1_id)
            .map(|fp| fp.stats.max_hp)
            .unwrap_or(1000);
        let p2_base_hp = self
            .session
            .pack
            .fighter_pack(&self.session.fighter_select.p2_id)
            .map(|fp| fp.stats.max_hp)
            .unwrap_or(1000);
        let p1_max_hp = kairos_sim::effective_max_hp(p1_base_hp, &active_rules) as f32;
        let p2_max_hp = kairos_sim::effective_max_hp(p2_base_hp, &active_rules) as f32;
        self.session.ui_flow.cam_soft_lock = self.input.lock_on_active;
        self.session
            .update_ui_visuals(dt_secs, p1_max_hp, p2_max_hp);
        let cue = self.current_bgm_cue();
        self.audio
            .update_bgm(&cue, &self.settings.audio, self.window_focused);
        self.sync_cursor_grab();

        let local_idx = self.local_player_index();
        if self.is_in_active_combat() {
            self.input.apply_lock_on_follow(
                self.session.render_state(),
                local_idx,
                dt_secs,
            );
        }

        if !self
            .session
            .ui_flow
            .should_step_simulation(self.session.active_mode())
        {
            self.accumulator = Duration::ZERO;
        } else if matches!(
            self.session.active_mode(),
            SessionMode::Online | SessionMode::Spectating
        ) {
            self.accumulator += dt.min(MAX_FRAME_DT);
            let mut steps = 0;
            while self.accumulator >= FIXED_DT && steps < MAX_SIM_STEPS_PER_FRAME {
                let inputs = self.input.sample_inputs_for_state_and_consume(
                    &self.controls,
                    self.session.render_state(),
                    local_idx,
                );
                let events = self
                    .session
                    .step_simulation_one_frame(inputs, self.locale, &self.i18n);
                self.visual_snapshots
                    .push_after_step(self.session.render_state());
                self.session.ui_flow.ingest_sim_events(&events);
                self.observe_telemetry(&events);
                self.audio.ingest_sim_events_with_cfg(
                    &events,
                    Some(&self.session.runner.cfg),
                    &self.settings.audio,
                    self.window_focused,
                );
                if let Some(renderer) = &mut self.renderer {
                    renderer.ingest_sim_events(&events);
                }
                self.accumulator -= FIXED_DT;
                steps += 1;
            }
            if steps >= MAX_SIM_STEPS_PER_FRAME && self.accumulator > FIXED_DT {
                self.accumulator = FIXED_DT;
            }
        } else {
            if self.session.editor.step_back_requested {
                self.session.editor.step_back_requested = false;
                self.session.editor.preview_mode = false;
                let _ = self.session.runner.step_back_one_frame();
                self.visual_snapshots
                    .snap_to_state(self.session.render_state());
            }

            self.session.preview_hitbox = self
                .session
                .editor
                .apply_preview_pose(&mut self.session.runner.state, &self.session.runner.cfg);

            if self.session.editor.preview_mode {
                self.accumulator = Duration::ZERO;
            } else if self.session.editor.step_forward_requested
                || (self.session.training.frame_step_paused && self.session.training.frame_step_one)
            {
                self.session.editor.step_forward_requested = false;
                self.session.training.frame_step_one = false;
                self.accumulator = Duration::ZERO;
                let inputs = self.input.sample_inputs_for_state_and_consume(
                    &self.controls,
                    self.session.render_state(),
                    local_idx,
                );
                let events = self
                    .session
                    .step_simulation_one_frame(inputs, self.locale, &self.i18n);
                self.visual_snapshots
                    .push_after_step(self.session.render_state());
                self.session.ui_flow.ingest_sim_events(&events);
                self.observe_telemetry(&events);
                self.audio.ingest_sim_events_with_cfg(
                    &events,
                    Some(&self.session.runner.cfg),
                    &self.settings.audio,
                    self.window_focused,
                );
                if let Some(renderer) = &mut self.renderer {
                    renderer.ingest_sim_events(&events);
                }
            } else if self.session.editor.paused || self.session.training.frame_step_paused {
                self.accumulator = Duration::ZERO;
            } else {
                let speed_scale = if matches!(
                    self.session.active_mode(),
                    SessionMode::Replay | SessionMode::ReplayTakeover
                ) {
                    self.session.replay_ui.playback_speed.clamp(0.25, 2.0)
                } else {
                    self.session.training.slow_mo_scale.clamp(0.25, 1.0)
                };
                let effective_dt = if self.ko_slowmo_timer > 0.0 {
                    self.ko_slowmo_timer = (self.ko_slowmo_timer - dt_secs).max(0.0);
                    dt.min(MAX_FRAME_DT).mul_f32(0.35 * speed_scale)
                } else {
                    dt.min(MAX_FRAME_DT).mul_f32(speed_scale)
                };
                self.accumulator += effective_dt;
                let mut steps = 0;
                while self.accumulator >= FIXED_DT && steps < MAX_SIM_STEPS_PER_FRAME {
                    let inputs = self.input.sample_inputs_for_state_and_consume(
                        &self.controls,
                        self.session.render_state(),
                        local_idx,
                    );
                    let events = self
                        .session
                        .step_simulation_one_frame(inputs, self.locale, &self.i18n);
                    self.visual_snapshots
                        .push_after_step(self.session.render_state());
                    if events.iter().any(|e| {
                        matches!(
                            e.kind,
                            kairos_sim::SimEventKind::RoundKo { .. }
                                | kairos_sim::SimEventKind::TimeOver { .. }
                        )
                    }) {
                        self.ko_slowmo_timer = 0.80;
                    }
                    if self.controls.rumble_enabled && self.window_focused {
                        for ev in &events {
                            match ev.kind {
                                kairos_sim::SimEventKind::RoundKo { .. } => {
                                    self.input.trigger_rumble(1.0, 320);
                                }
                                kairos_sim::SimEventKind::GuardBroken { .. } => {
                                    self.input.trigger_rumble(0.85, 220);
                                }
                                kairos_sim::SimEventKind::PerfectParry { .. } => {
                                    self.input.trigger_rumble(0.65, 130);
                                }
                                kairos_sim::SimEventKind::AttackHit { damage, .. }
                                    if damage >= 90 =>
                                {
                                    self.input.trigger_rumble(0.70, 150);
                                }
                                _ => {}
                            }
                        }
                    }
                    self.session.ui_flow.ingest_sim_events(&events);
                    self.observe_telemetry(&events);
                    self.audio.ingest_sim_events_with_cfg(
                        &events,
                        Some(&self.session.runner.cfg),
                        &self.settings.audio,
                        self.window_focused,
                    );
                    if let Some(renderer) = &mut self.renderer {
                        renderer.ingest_sim_events(&events);
                    }
                    self.accumulator -= FIXED_DT;
                    steps += 1;
                }
                if steps >= MAX_SIM_STEPS_PER_FRAME && self.accumulator > FIXED_DT {
                    self.accumulator = FIXED_DT;
                }
            }
        }

        let should_render = match self.settings.video.fps_limit.frame_interval() {
            Some(interval) => now.saturating_duration_since(self.last_render_instant) >= interval,
            None => true,
        };
        if should_render && let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
