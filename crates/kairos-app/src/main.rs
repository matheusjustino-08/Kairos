use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kairos_app::editor::EditorState;
use kairos_app::i18n::{I18n, Locale};
use kairos_app::net_ui::OnlineUiState;
use kairos_app::replay_ui::{ReplayUiState, auto_save_replay_file};
use kairos_app::session::{SyncTestRunner, scripted_combat_inputs};
use kairos_app::training::{TrainingState, TrainingUiAction};
use kairos_math::Capsule3D;
use kairos_mod::{BaseModPack, BudgetConfig, ModWatcher};
use kairos_net::{
    DesyncReportInput, ENGINE_PROTOCOL_VERSION, OnlineSessionManager, compute_logic_mods_hash,
    export_desync_report, is_online_anticheat_locked,
};
use kairos_render::camera::CameraMode;
use kairos_render::{EguiPaintPayload, WireframeRenderer};
use kairos_sim::{RawInput, SimConfig};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

const FIXED_DT: Duration = Duration::from_nanos(16_666_667);
const ROLLBACK_CHECK_DISTANCE: usize = 4;
const HOT_RELOAD_DEBOUNCE: Duration = Duration::from_millis(150);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let locale = Locale::detect_from_args_or_env(&args);
    let i18n = I18n::load_default().unwrap_or_else(|_| I18n::emergency_en());

    if args.iter().any(|a| a == "--headless-check") {
        let frames = args
            .windows(2)
            .find(|w| w[0] == "--headless-check")
            .and_then(|w| w[1].parse::<u32>().ok())
            .unwrap_or(1200);
        run_headless_check(frames, locale, &i18n);
        return;
    }

    let (pack, cfg) = load_mod_and_config(locale, &i18n);
    let (logic_hash, logic_mods) = compute_logic_mods_hash(&[pack.root_dir.as_path()])
        .unwrap_or(([0u8; 32], Vec::new()));
    let runner = SyncTestRunner::new(cfg.clone(), ROLLBACK_CHECK_DISTANCE).unwrap_or_else(|err| {
        panic!(
            "{}",
            i18n.format(locale, "errors.synctest_init", &[("err", &err.to_string())])
        )
    });
    let initial_seed = runner.state.seed;
    let online = OnlineSessionManager::new(cfg, initial_seed, logic_hash, logic_mods);

    let event_loop = EventLoop::new().unwrap_or_else(|err| {
        panic!(
            "{}",
            i18n.format(locale, "errors.event_loop_init", &[("err", &err.to_string())])
        )
    });
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut app = KairosApp {
        window: None,
        renderer: None,
        runner,
        online,
        net_ui: OnlineUiState::new(),
        replay_ui: ReplayUiState::new(PathBuf::from("replays"), PathBuf::from("reports")),
        pack,
        i18n,
        locale,
        pressed_keys: BTreeSet::new(),
        last_tick: Instant::now(),
        accumulator: Duration::ZERO,
        egui_ctx: egui::Context::default(),
        egui_state: None,
        egui_renderer: None,
        editor: EditorState::new(),
        training: TrainingState::new(),
        watcher: None,
        pending_reload: None,
        preview_hitbox: None,
        saved_on_exit: false,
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

fn load_mod_and_config(locale: Locale, i18n: &I18n) -> (BaseModPack, SimConfig) {
    let pack = BaseModPack::load_default().unwrap_or_else(|err| {
        panic!(
            "{}",
            i18n.format(locale, "errors.mod_load", &[("err", &err.to_string())])
        )
    });
    let cfg = pack.to_sim_config().unwrap_or_else(|err| {
        panic!(
            "{}",
            i18n.format(locale, "errors.arena_invalid", &[("err", &err.to_string())])
        )
    });
    (pack, cfg)
}

fn run_headless_check(frames: u32, locale: Locale, i18n: &I18n) {
    let (_pack, cfg) = load_mod_and_config(locale, i18n);
    let mut runner = SyncTestRunner::new(cfg, ROLLBACK_CHECK_DISTANCE).unwrap_or_else(|err| {
        panic!(
            "{}",
            i18n.format(locale, "errors.synctest_init", &[("err", &err.to_string())])
        )
    });

    for f in 0..frames {
        let inputs = scripted_combat_inputs(f);
        runner.step(inputs).unwrap_or_else(|err| {
            panic!(
                "{}",
                i18n.format(locale, "errors.desync_detected", &[("err", &err.to_string())])
            )
        });
    }

    let hash = runner.state.blake3_hash();
    let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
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

struct KairosApp {
    window: Option<Arc<Window>>,
    renderer: Option<WireframeRenderer>,
    runner: SyncTestRunner,
    online: OnlineSessionManager,
    net_ui: OnlineUiState,
    replay_ui: ReplayUiState,
    pack: BaseModPack,
    i18n: I18n,
    locale: Locale,
    pressed_keys: BTreeSet<KeyCode>,
    last_tick: Instant,
    accumulator: Duration,
    egui_ctx: egui::Context,
    egui_state: Option<egui_winit::State>,
    egui_renderer: Option<egui_wgpu::Renderer>,
    editor: EditorState,
    training: TrainingState,
    watcher: Option<ModWatcher>,
    pending_reload: Option<(bool, bool, Instant)>,
    preview_hitbox: Option<Capsule3D>,
    saved_on_exit: bool,
}

impl KairosApp {
    fn window_title(&self) -> String {
        let code = self.locale.as_code();
        let fighter_name = self.pack.fighter_display_name(code);
        let arena_name = self.pack.arena_display_name(code);
        self.i18n.format(
            self.locale,
            "app.window_title",
            &[
                ("p1", fighter_name),
                ("p2", fighter_name),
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
        if let Some(window) = &self.window {
            window.set_title(&self.window_title());
        }
        println!(
            "{}",
            self.i18n
                .format(self.locale, "app.locale_switched", &[("lang", self.locale.as_code())])
        );
    }

    fn save_session_replay_once(&mut self) {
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
        ) {
            println!(
                "{}",
                self.i18n.format(
                    self.locale,
                    "replay.saved_auto",
                    &[("path", &path.display().to_string())]
                )
            );
        }
    }

    fn sample_inputs(&self) -> [RawInput; 2] {
        let mut p1 = RawInput::NONE;
        if self.pressed_keys.contains(&KeyCode::KeyW) {
            p1.set(RawInput::MOVE_FORWARD, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyS) {
            p1.set(RawInput::MOVE_BACK, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyA) {
            p1.set(RawInput::MOVE_LEFT, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyD) {
            p1.set(RawInput::MOVE_RIGHT, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyJ) {
            p1.set(RawInput::ATTACK_LIGHT, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyU) {
            p1.set(RawInput::ATTACK_PROJECTILE, true);
        }
        if self.pressed_keys.contains(&KeyCode::Space) {
            p1.set(RawInput::JUMP, true);
        }
        if self.pressed_keys.contains(&KeyCode::ShiftLeft) {
            p1.set(RawInput::DASH, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyL) {
            p1.set(RawInput::GUARD, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyO) {
            p1.set(RawInput::DODGE, true);
        }

        let mut p2 = RawInput::NONE;
        if self.pressed_keys.contains(&KeyCode::ArrowUp) {
            p2.set(RawInput::MOVE_FORWARD, true);
        }
        if self.pressed_keys.contains(&KeyCode::ArrowDown) {
            p2.set(RawInput::MOVE_BACK, true);
        }
        if self.pressed_keys.contains(&KeyCode::ArrowLeft) {
            p2.set(RawInput::MOVE_LEFT, true);
        }
        if self.pressed_keys.contains(&KeyCode::ArrowRight) {
            p2.set(RawInput::MOVE_RIGHT, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyK) {
            p2.set(RawInput::ATTACK_LIGHT, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyI) {
            p2.set(RawInput::ATTACK_PROJECTILE, true);
        }
        if self.pressed_keys.contains(&KeyCode::Numpad0)
            || self.pressed_keys.contains(&KeyCode::Enter)
        {
            p2.set(RawInput::JUMP, true);
        }
        if self.pressed_keys.contains(&KeyCode::ShiftRight) {
            p2.set(RawInput::DASH, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyM) {
            p2.set(RawInput::GUARD, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyP) {
            p2.set(RawInput::DODGE, true);
        }

        [p1, p2]
    }

    fn process_hot_reload(&mut self, toml_changed: bool, glb_changed: bool) {
        if toml_changed {
            match BaseModPack::load_from_dir(&self.pack.root_dir) {
                Ok(new_pack) => match new_pack.to_sim_config() {
                    Ok(cfg) => {
                        self.pack = new_pack;
                        self.runner.cfg = cfg.clone();
                        self.online.cfg = cfg;
                        if let Ok((h, mods)) =
                            compute_logic_mods_hash(&[self.pack.root_dir.as_path()])
                        {
                            self.online.logic_hash = h;
                            self.online.logic_mods = mods;
                        }
                        if let Some(window) = &self.window {
                            window.set_title(&self.window_title());
                        }
                        let msg = self.i18n.get(self.locale, "app.hot_reloaded_toml").to_owned();
                        self.editor.status_msg = Some(msg.clone());
                        println!("{msg}");
                    }
                    Err(err) => {
                        let msg = self.i18n.format(
                            self.locale,
                            "errors.arena_invalid",
                            &[("err", &err.to_string())],
                        );
                        self.editor.status_msg = Some(msg.clone());
                        eprintln!("{msg}");
                    }
                },
                Err(err) => {
                    let msg = self.i18n.format(
                        self.locale,
                        "errors.mod_load",
                        &[("err", &err.to_string())],
                    );
                    self.editor.status_msg = Some(msg.clone());
                    eprintln!("{msg}");
                }
            }
        }

        if glb_changed {
            match self.pack.rebake_model(&BudgetConfig::default()) {
                Ok(_) => {
                    if let Ok(cfg) = self.pack.to_sim_config() {
                        self.runner.cfg = cfg.clone();
                        self.online.cfg = cfg;
                    }
                    if let Ok((h, mods)) = compute_logic_mods_hash(&[self.pack.root_dir.as_path()])
                    {
                        self.online.logic_hash = h;
                        self.online.logic_mods = mods;
                    }
                    let glb_path = self.pack.model_glb_path();
                    if let Some(renderer) = &mut self.renderer
                        && let Err(err) = renderer.reload_model(&glb_path)
                    {
                        let msg = self.i18n.format(
                            self.locale,
                            "errors.model_reload_err",
                            &[("err", &err.to_string())],
                        );
                        self.editor.status_msg = Some(msg.clone());
                        eprintln!("{msg}");
                        return;
                    }
                    let msg = self.i18n.get(self.locale, "app.hot_reloaded_glb").to_owned();
                    self.editor.status_msg = Some(msg.clone());
                    println!("{msg}");
                }
                Err(err) => {
                    let msg = self.i18n.format(
                        self.locale,
                        "errors.bake_err",
                        &[("err", &err.to_string())],
                    );
                    self.editor.status_msg = Some(msg.clone());
                    eprintln!("{msg}");
                }
            }
        }
    }

    fn step_simulation_one_frame(&mut self) {
        if self.online.is_active() {
            let local_p1 = self.sample_inputs()[0];
            let _ = self.online.poll_and_step(local_p1);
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
            return;
        }

        if self.replay_ui.player.is_some() {
            let human = self.sample_inputs()[0];
            if let Some(player) = &mut self.replay_ui.player {
                if player.takeover.is_some() {
                    player.step_takeover(human);
                } else {
                    player.step_playback();
                }
            }
            return;
        }

        let mut inputs = self.sample_inputs();
        inputs[1] = self.training.resolve_p2_input(inputs[1]);
        self.runner.step(inputs).unwrap_or_else(|err| {
            panic!(
                "{}",
                self.i18n.format(
                    self.locale,
                    "errors.desync_detected",
                    &[("err", &err.to_string())]
                )
            )
        });
        self.training
            .observe_frame(&self.runner.state, &self.runner.cfg);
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
        let glb_path = self.pack.model_glb_path();
        if glb_path.is_file()
            && let Err(err) = renderer.reload_model(&glb_path)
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

        let egui_state = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(
            renderer.device(),
            renderer.surface_format(),
            egui_wgpu::RendererOptions::default(),
        );

        let watch_root = self
            .pack
            .root_dir
            .parent()
            .unwrap_or(&self.pack.root_dir);
        self.watcher = ModWatcher::new(watch_root).ok();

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
        self.egui_state = Some(egui_state);
        self.egui_renderer = Some(egui_renderer);
        self.last_tick = Instant::now();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let (Some(window), Some(egui_state)) = (&self.window, &mut self.egui_state) {
            let _ = egui_state.on_window_event(window, &event);
        }

        match event {
            WindowEvent::CloseRequested => {
                self.save_session_replay_once();
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    match event.state {
                        ElementState::Pressed => {
                            let online_locked = is_online_anticheat_locked(self.online.is_active());
                            match code {
                                KeyCode::Escape => {
                                    self.save_session_replay_once();
                                    event_loop.exit();
                                    return;
                                }
                                KeyCode::F1 => {
                                    if !online_locked {
                                        self.editor.open = !self.editor.open;
                                    }
                                    return;
                                }
                                KeyCode::F2 => {
                                    if !online_locked {
                                        self.training.open = !self.training.open;
                                    }
                                    return;
                                }
                                KeyCode::F3 => {
                                    if !online_locked {
                                        self.replay_ui.open = !self.replay_ui.open;
                                    }
                                    return;
                                }
                                KeyCode::F4 => {
                                    self.net_ui.open = !self.net_ui.open;
                                    return;
                                }
                                KeyCode::F5 => {
                                    if !online_locked {
                                        self.training.save_state(
                                            &self.runner.state,
                                            self.locale,
                                            &self.i18n,
                                        );
                                    }
                                    return;
                                }
                                KeyCode::F6 => {
                                    if !online_locked {
                                        if let Some(player) = &mut self.replay_ui.player
                                            && player.return_to_paused_frame()
                                        {
                                            return;
                                        }
                                        if let Some(restored) =
                                            self.training.load_state(self.locale, &self.i18n)
                                        {
                                            let _ = self.runner.reset_state(restored);
                                        }
                                    }
                                    return;
                                }
                                KeyCode::F7 => {
                                    if !online_locked {
                                        self.training.toggle_record();
                                    }
                                    return;
                                }
                                KeyCode::F8 => {
                                    if !online_locked {
                                        self.training.toggle_playback();
                                    }
                                    return;
                                }
                                KeyCode::F9 | KeyCode::Tab => {
                                    self.set_locale(self.locale.next());
                                    return;
                                }
                                _ => {}
                            }

                            if !self.egui_ctx.egui_wants_keyboard_input() {
                                self.pressed_keys.insert(code);
                            }
                        }
                        ElementState::Released => {
                            self.pressed_keys.remove(&code);
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let online_locked = is_online_anticheat_locked(self.online.is_active());
                if online_locked {
                    self.editor.open = false;
                    self.training.open = false;
                    self.replay_ui.open = false;
                }

                let mut requested_locale = None;
                let mut sync_sim_config = false;
                let mut training_action = TrainingUiAction::None;

                let paint_data = if let (Some(window), Some(egui_state)) =
                    (&self.window, &mut self.egui_state)
                {
                    let raw_input = egui_state.take_egui_input(window);
                    let locale = self.locale;
                    let i18n = &self.i18n;
                    let editor = &mut self.editor;
                    let training = &mut self.training;
                    let net_ui = &mut self.net_ui;
                    let replay_ui = &mut self.replay_ui;
                    let online = &mut self.online;
                    let pack = &mut self.pack;
                    let state_snapshot = if online.is_active() {
                        online.state.clone()
                    } else if let Some(ref p) = replay_ui.player {
                        p.current_state.clone()
                    } else {
                        self.runner.state.clone()
                    };
                    let logic_mods_snapshot = online.logic_mods.clone();
                    let cfg_ref = &self.runner.cfg;
                    let recorded_ref = &self.runner.recorded_inputs;
                    let mut show_capsules = self
                        .renderer
                        .as_ref()
                        .map(|r| r.show_debug_capsules)
                        .unwrap_or(false);

                    let full_output = self.egui_ctx.run_pass(raw_input, |ctx| {
                        net_ui.ui(ctx, locale, i18n, online);
                        if !online_locked {
                            let ed_out = editor.ui(
                                ctx,
                                locale,
                                i18n,
                                state_snapshot.frame,
                                pack,
                                &mut show_capsules,
                            );
                            requested_locale = ed_out.requested_locale;
                            sync_sim_config = ed_out.sync_sim_config;

                            replay_ui.ui(
                                ctx,
                                locale,
                                i18n,
                                cfg_ref,
                                state_snapshot.seed,
                                state_snapshot.frame,
                                recorded_ref,
                                &logic_mods_snapshot,
                            );
                        }

                        training_action = training.ui(
                            ctx,
                            locale,
                            i18n,
                            &state_snapshot,
                            cfg_ref,
                            online_locked,
                        );
                    });

                    if let Some(renderer) = &mut self.renderer {
                        renderer.online_visual_lock = online_locked;
                        renderer.show_debug_capsules = show_capsules && !online_locked;
                    }
                    egui_state.handle_platform_output(window, full_output.platform_output);
                    let primitives = self
                        .egui_ctx
                        .tessellate(full_output.shapes, full_output.pixels_per_point);
                    Some((primitives, full_output.textures_delta, full_output.pixels_per_point))
                } else {
                    None
                };

                if let Some(new_loc) = requested_locale {
                    self.set_locale(new_loc);
                }
                if sync_sim_config && let Ok(new_cfg) = self.pack.to_sim_config() {
                    self.runner.cfg = new_cfg.clone();
                    self.online.cfg = new_cfg;
                }
                if !online_locked {
                    match training_action {
                        TrainingUiAction::SaveState => {
                            self.training
                                .save_state(&self.runner.state, self.locale, &self.i18n);
                        }
                        TrainingUiAction::LoadState => {
                            if let Some(restored) = self.training.load_state(self.locale, &self.i18n) {
                                let _ = self.runner.reset_state(restored);
                            }
                        }
                        TrainingUiAction::None => {}
                    }
                }

                if let (Some(renderer), Some(egui_renderer), Some((primitives, textures_delta, ppp))) =
                    (&mut self.renderer, &mut self.egui_renderer, paint_data)
                {
                    if self.online.is_active() {
                        renderer.set_camera_mode(CameraMode::BehindShoulder {
                            player_index: self.online.local_player_index(),
                        });
                    } else if self.replay_ui.player.is_some() {
                        renderer.set_camera_mode(self.replay_ui.camera_mode());
                    } else {
                        renderer.set_camera_mode(CameraMode::BehindShoulder { player_index: 0 });
                    }

                    let render_state = if self.online.is_active() {
                        &self.online.state
                    } else if let Some(ref p) = self.replay_ui.player {
                        &p.current_state
                    } else {
                        &self.runner.state
                    };

                    let screen_descriptor = egui_wgpu::ScreenDescriptor {
                        size_in_pixels: renderer.surface_size(),
                        pixels_per_point: ppp,
                    };
                    let overlay = EguiPaintPayload {
                        renderer: egui_renderer,
                        primitives: &primitives,
                        textures_delta: &textures_delta,
                        screen_descriptor,
                    };
                    if let Err(err) = renderer.render_frame(
                        render_state,
                        &self.runner.cfg,
                        self.preview_hitbox,
                        Some(overlay),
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
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        let now = Instant::now();

        if !self.online.is_active()
            && let Some(watcher) = &self.watcher
        {
            let (toml_chg, glb_chg) = watcher.poll_changes();
            if toml_chg || glb_chg {
                let (prev_toml, prev_glb, _) = self.pending_reload.unwrap_or((false, false, now));
                self.pending_reload = Some((prev_toml || toml_chg, prev_glb || glb_chg, now));
            }
        }

        if let Some((toml_chg, glb_chg, since)) = self.pending_reload
            && now.saturating_duration_since(since) >= HOT_RELOAD_DEBOUNCE
        {
            self.pending_reload = None;
            self.process_hot_reload(toml_chg, glb_chg);
        }

        let dt = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;

        if self.online.is_active() {
            self.accumulator += dt.min(Duration::from_millis(100));
            let mut steps = 0;
            while self.accumulator >= FIXED_DT && steps < 4 {
                self.step_simulation_one_frame();
                self.accumulator -= FIXED_DT;
                steps += 1;
            }
        } else {
            if self.editor.step_back_requested {
                self.editor.step_back_requested = false;
                self.editor.preview_mode = false;
                let _ = self.runner.step_back_one_frame();
            }

            if self.editor.preview_mode {
                self.accumulator = Duration::ZERO;
                self.preview_hitbox = self
                    .editor
                    .apply_preview_pose(&mut self.runner.state, &self.runner.cfg);
            } else {
                self.preview_hitbox = self
                    .editor
                    .apply_preview_pose(&mut self.runner.state, &self.runner.cfg);

                if self.editor.step_forward_requested {
                    self.editor.step_forward_requested = false;
                    self.accumulator = Duration::ZERO;
                    self.step_simulation_one_frame();
                } else if self.editor.paused {
                    self.accumulator = Duration::ZERO;
                } else {
                    self.accumulator += dt.min(Duration::from_millis(100));
                    let mut steps = 0;
                    while self.accumulator >= FIXED_DT && steps < 4 {
                        self.step_simulation_one_frame();
                        self.accumulator -= FIXED_DT;
                        steps += 1;
                    }
                }
            }
        }

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
