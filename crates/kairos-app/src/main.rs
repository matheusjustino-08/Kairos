use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kairos_app::egui_bridge::EguiBridge;
use kairos_app::i18n::{I18n, Locale};
use kairos_app::input_router::InputRouter;
use kairos_app::mode::{SessionCoordinator, SessionMode, ShortcutOutcome};
use kairos_app::session::{
    SyncTestRunner, fuzzed_combat_inputs, scripted_combat_inputs,
};
use kairos_app::training::TrainingUiAction;
use kairos_mod::BaseModPack;
use kairos_render::WireframeRenderer;
use kairos_render::camera::CameraMode;
use kairos_sim::SimConfig;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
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
        let fuzz = args.iter().any(|a| a == "--fuzz");
        let hash_only = args.iter().any(|a| a == "--hash-only");
        let seed = parse_u64_flag(&args, "--seed").unwrap_or(0x4B41_4952_4F53_0001);
        let expect_hash = parse_str_flag(&args, "--expect-hash");
        run_headless_check(frames, fuzz, seed, hash_only, expect_hash.as_deref(), locale, &i18n);
        return;
    }

    let (pack, cfg) = load_mod_and_config(locale, &i18n);
    let session = SessionCoordinator::new(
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
        egui: EguiBridge::new(),
        input: InputRouter::new(),
        session,
        i18n,
        locale,
        last_tick: Instant::now(),
        accumulator: Duration::ZERO,
        should_exit: false,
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
    let (pack, default_cfg) = load_mod_and_config(locale, i18n);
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
    egui: EguiBridge,
    input: InputRouter,
    session: SessionCoordinator,
    i18n: I18n,
    locale: Locale,
    last_tick: Instant,
    accumulator: Duration,
    should_exit: bool,
}

impl KairosApp {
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

        let mut egui_frame = if let Some(window) = self.window.as_ref() {
            let locale = self.locale;
            let i18n = &self.i18n;
            let session = &mut self.session;
            let active_mode = session.active_mode();
            let tech_open = session.technical_overlay_open();
            let gamepad_count = self.input.connected_gamepad_count();
            let state_snapshot = session.render_state().clone();
            let logic_mods_snapshot = session.online.logic_mods.clone();
            let cfg_ref = &session.runner.cfg;
            let recorded_ref = &session.runner.recorded_inputs;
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
                );

                session.net_ui.ui(ctx, locale, i18n, &mut session.online);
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

                    session.replay_ui.ui(
                        ctx,
                        locale,
                        i18n,
                        cfg_ref,
                        state_snapshot.seed,
                        state_snapshot.frame,
                        recorded_ref,
                        &logic_mods_snapshot,
                    );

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
                    cfg_ref,
                    online_locked,
                );
            });

            if let Some(renderer) = &mut self.renderer {
                renderer.online_visual_lock = online_locked;
                renderer.show_debug_capsules = show_capsules && !online_locked;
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
            if let Some(window) = &self.window {
                window.set_title(&self.window_title());
            }
        } else if sync_sim_config
            && let Ok(new_cfg) = self.session.pack.to_sim_config_for(
                &self.session.fighter_select.p1_id,
                &self.session.fighter_select.p2_id,
            )
        {
            self.session.runner.cfg = new_cfg.clone();
            self.session.online.cfg = new_cfg;
        }
        self.session
            .apply_training_action(training_action, self.locale, &self.i18n);

        let (ui_outcome, ui_title_dirty) =
            self.session
                .apply_ui_actions(self.renderer.as_mut(), self.locale, &self.i18n);
        match ui_outcome {
            ShortcutOutcome::CycleLocale => self.set_locale(self.locale.next()),
            ShortcutOutcome::Exit => self.should_exit = true,
            ShortcutOutcome::None => {}
        }
        if ui_title_dirty && let Some(window) = &self.window {
            window.set_title(&self.window_title());
        }

        if let Some(renderer) = &mut self.renderer {
            renderer.set_camera_mode(self.session.camera_mode());
            let surface_size = renderer.surface_size();
            let overlay = egui_frame
                .as_mut()
                .and_then(|f| self.egui.paint_payload(f, surface_size));
            let render_state = self.session.render_state();
            if let Err(err) = renderer.render_frame(
                render_state,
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

        self.egui.init(&window, &renderer);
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
        self.last_tick = Instant::now();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let Some(window) = &self.window {
            self.egui.on_window_event(window, &event);
        }

        match event {
            WindowEvent::CloseRequested => {
                self.session.save_session_replay_once(self.locale, &self.i18n);
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let menu_mode = self.session.ui_flow.is_menu_or_paused()
                    && !self.session.technical_overlay_open();
                if let PhysicalKey::Code(code) = event.physical_key
                    && let Some(shortcut) = self.input.handle_key_with_mode(
                        code,
                        event.state,
                        self.egui.wants_keyboard_input(),
                        menu_mode,
                    )
                {
                    match self.session.handle_shortcut(shortcut, self.locale, &self.i18n) {
                        ShortcutOutcome::Exit => event_loop.exit(),
                        ShortcutOutcome::CycleLocale => self.set_locale(self.locale.next()),
                        ShortcutOutcome::None => {}
                    }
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
            if title_dirty && let Some(window) = &self.window {
                window.set_title(&self.window_title());
            }
        }

        let dt = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;
        let dt_secs = dt.as_secs_f32().min(0.05);

        let menu_mode = self.session.ui_flow.is_menu_or_paused()
            && !self.session.technical_overlay_open();
        self.input.poll_gamepads(menu_mode);
        let nav_actions = self.input.drain_nav_actions();
        if !nav_actions.is_empty() {
            let p1_id = self.session.fighter_select.p1_id.clone();
            let p2_id = self.session.fighter_select.p2_id.clone();
            self.session
                .ui_flow
                .apply_nav_actions(&nav_actions, &self.session.pack, &p1_id, &p2_id);
        }

        let p1_max_hp = self
            .session
            .pack
            .fighter_pack(&self.session.fighter_select.p1_id)
            .map(|fp| fp.stats.max_hp as f32)
            .unwrap_or(1000.0);
        let p2_max_hp = self
            .session
            .pack
            .fighter_pack(&self.session.fighter_select.p2_id)
            .map(|fp| fp.stats.max_hp as f32)
            .unwrap_or(1000.0);
        let state_ref = self.session.render_state().clone();
        self.session
            .ui_flow
            .update_visuals(dt_secs, &state_ref, p1_max_hp, p2_max_hp);

        let (ui_outcome, ui_title_dirty) =
            self.session
                .apply_ui_actions(self.renderer.as_mut(), self.locale, &self.i18n);
        match ui_outcome {
            ShortcutOutcome::CycleLocale => self.set_locale(self.locale.next()),
            ShortcutOutcome::Exit => {
                event_loop.exit();
                return;
            }
            ShortcutOutcome::None => {}
        }
        if ui_title_dirty && let Some(window) = &self.window {
            window.set_title(&self.window_title());
        }

        if !self
            .session
            .ui_flow
            .should_step_simulation(self.session.active_mode())
        {
            self.accumulator = Duration::ZERO;
        } else if self.session.active_mode() == SessionMode::Online {
            self.accumulator += dt.min(Duration::from_millis(100));
            let mut steps = 0;
            while self.accumulator >= FIXED_DT && steps < 4 {
                let inputs = self.input.sample_inputs();
                self.session
                    .step_simulation_one_frame(inputs, self.locale, &self.i18n);
                self.accumulator -= FIXED_DT;
                steps += 1;
            }
        } else {
            if self.session.editor.step_back_requested {
                self.session.editor.step_back_requested = false;
                self.session.editor.preview_mode = false;
                let _ = self.session.runner.step_back_one_frame();
            }

            self.session.preview_hitbox = self
                .session
                .editor
                .apply_preview_pose(&mut self.session.runner.state, &self.session.runner.cfg);

            if self.session.editor.preview_mode {
                self.accumulator = Duration::ZERO;
            } else if self.session.editor.step_forward_requested {
                self.session.editor.step_forward_requested = false;
                self.accumulator = Duration::ZERO;
                let inputs = self.input.sample_inputs();
                self.session
                    .step_simulation_one_frame(inputs, self.locale, &self.i18n);
            } else if self.session.editor.paused {
                self.accumulator = Duration::ZERO;
            } else {
                self.accumulator += dt.min(Duration::from_millis(100));
                let mut steps = 0;
                while self.accumulator >= FIXED_DT && steps < 4 {
                    let inputs = self.input.sample_inputs();
                    self.session
                        .step_simulation_one_frame(inputs, self.locale, &self.i18n);
                    self.accumulator -= FIXED_DT;
                    steps += 1;
                }
            }
        }

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
