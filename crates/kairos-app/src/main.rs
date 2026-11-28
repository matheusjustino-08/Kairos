use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use kairos_app::i18n::{I18n, Locale};
use kairos_app::session::{SyncTestRunner, scripted_combat_inputs};
use kairos_math::Fix;
use kairos_mod::BaseModPack;
use kairos_render::WireframeRenderer;
use kairos_sim::{RawInput, SimConfig};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

const FIXED_DT: Duration = Duration::from_nanos(16_666_667);
const ROLLBACK_CHECK_DISTANCE: usize = 4;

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
    let runner = SyncTestRunner::new(cfg, ROLLBACK_CHECK_DISTANCE).unwrap_or_else(|err| {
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
        runner,
        pack,
        i18n,
        locale,
        pressed_keys: BTreeSet::new(),
        last_tick: Instant::now(),
        accumulator: Duration::ZERO,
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
    let cfg = SimConfig::from_base_pack(&pack).unwrap_or_else(|err| {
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
    pack: BaseModPack,
    i18n: I18n,
    locale: Locale,
    pressed_keys: BTreeSet<KeyCode>,
    last_tick: Instant,
    accumulator: Duration,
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

    fn sample_inputs(&self) -> [RawInput; 2] {
        let p1_faces_right = self.runner.state.fighters[0].facing.x >= Fix::ZERO;
        let mut p1 = RawInput::NONE;
        if self.pressed_keys.contains(&KeyCode::KeyW) {
            p1.set(RawInput::UP, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyS) {
            p1.set(RawInput::DOWN, true);
        }
        let (p1_fwd, p1_back) = if p1_faces_right {
            (KeyCode::KeyD, KeyCode::KeyA)
        } else {
            (KeyCode::KeyA, KeyCode::KeyD)
        };
        if self.pressed_keys.contains(&p1_fwd) {
            p1.set(RawInput::FORWARD, true);
        }
        if self.pressed_keys.contains(&p1_back) {
            p1.set(RawInput::BACK, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyJ)
            || self.pressed_keys.contains(&KeyCode::Space)
        {
            p1.set(RawInput::ATTACK_1, true);
        }

        let p2_faces_left = self.runner.state.fighters[1].facing.x <= Fix::ZERO;
        let mut p2 = RawInput::NONE;
        if self.pressed_keys.contains(&KeyCode::ArrowUp) {
            p2.set(RawInput::UP, true);
        }
        if self.pressed_keys.contains(&KeyCode::ArrowDown) {
            p2.set(RawInput::DOWN, true);
        }
        let (p2_fwd, p2_back) = if p2_faces_left {
            (KeyCode::ArrowLeft, KeyCode::ArrowRight)
        } else {
            (KeyCode::ArrowRight, KeyCode::ArrowLeft)
        };
        if self.pressed_keys.contains(&p2_fwd) {
            p2.set(RawInput::FORWARD, true);
        }
        if self.pressed_keys.contains(&p2_back) {
            p2.set(RawInput::BACK, true);
        }
        if self.pressed_keys.contains(&KeyCode::KeyK)
            || self.pressed_keys.contains(&KeyCode::Enter)
        {
            p2.set(RawInput::ATTACK_1, true);
        }

        [p1, p2]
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
        let renderer = WireframeRenderer::new(window.clone()).unwrap_or_else(|err| {
            panic!(
                "{}",
                self.i18n
                    .format(self.locale, "errors.renderer_init", &[("err", &err.to_string())])
            )
        });
        println!("{}", self.i18n.get(self.locale, "app.controls_hint"));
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
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    match event.state {
                        ElementState::Pressed => {
                            if code == KeyCode::Escape {
                                event_loop.exit();
                                return;
                            }
                            match code {
                                KeyCode::F1 => self.set_locale(Locale::En),
                                KeyCode::F2 => self.set_locale(Locale::PtBr),
                                KeyCode::F3 => self.set_locale(Locale::Es),
                                KeyCode::Tab => self.set_locale(self.locale.next()),
                                _ => {
                                    self.pressed_keys.insert(code);
                                }
                            }
                        }
                        ElementState::Released => {
                            self.pressed_keys.remove(&code);
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some(renderer) = &mut self.renderer
                    && let Err(err) = renderer.render(&self.runner.state, &self.runner.cfg)
                {
                    eprintln!(
                        "{}",
                        self.i18n
                            .format(self.locale, "errors.render_frame", &[("err", &err.to_string())])
                    );
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;
        self.accumulator += dt.min(Duration::from_millis(100));

        let mut steps = 0;
        while self.accumulator >= FIXED_DT && steps < 4 {
            let inputs = self.sample_inputs();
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
            self.accumulator -= FIXED_DT;
            steps += 1;
        }

        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
