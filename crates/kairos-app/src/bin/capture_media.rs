//! Headless offscreen 3D + egui media capture tool for KAIROS press kit & website showcase.
//! Generates:
//! - `docs/press_kit/01_combat_octagon_dojo.png` (1280x720)
//! - `docs/press_kit/02_combat_sky_platform.png` (1280x720)
//! - `docs/press_kit/03_combat_grand_hall.png` (1280x720)
//! - `docs/press_kit/04_training_framedata.png` (1280x720)
//! - `docs/press_kit/05_character_select.png` (1280x720)
//! - `target/media_reel/frame_0000.png..frame_0149.png` (960x540 @ 20fps gameplay reel source)

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use kairos_app::fighter_select::RulesPreset;
use kairos_app::i18n::{I18n, Locale};
use kairos_app::mode::SessionCoordinator;
use kairos_app::settings::{AppSettings, ControlsConfig};
use kairos_app::ui_screens::{AppScreen, PendingLaunchMode, UiScreenAction};
use kairos_app::ui_theme;
use kairos_mod::BaseModPack;
use kairos_render::camera::{CameraMode, RenderInterp};
use kairos_render::vfx::VfxSystem;
use kairos_render::{DebugRenderFlags, EguiPaintPayload, WireframeRenderer};
use kairos_sim::{CpuController, CpuDifficulty, CpuProfile, FighterState, RoundPhase, SimEventKind};

const FULL_W: u32 = 1280;
const FULL_H: u32 = 720;
const REEL_W: u32 = 960;
const REEL_H: u32 = 540;
const SIM_DT: f32 = 1.0 / 60.0;

struct CaptureRig {
    renderer: WireframeRenderer,
    ctx: egui::Context,
    egui_renderer: egui_wgpu::Renderer,
    width: u32,
    height: u32,
    time_secs: f64,
}

impl CaptureRig {
    fn new(width: u32, height: u32) -> Self {
        let renderer = WireframeRenderer::new_headless(width, height)
            .expect("headless GPU adapter/device required for media capture");
        let ctx = egui::Context::default();
        ui_theme::configure_theme_and_fonts(&ctx);
        let egui_renderer = egui_wgpu::Renderer::new(
            renderer.device(),
            renderer.surface_format(),
            egui_wgpu::RendererOptions::default(),
        );
        Self {
            renderer,
            ctx,
            egui_renderer,
            width,
            height,
            time_secs: 0.0,
        }
    }

    fn render_rgba(
        &mut self,
        session: &mut SessionCoordinator,
        locale: Locale,
        i18n: &I18n,
        settings: &mut AppSettings,
        controls: &mut ControlsConfig,
        show_training_hud: bool,
        dt: f32,
    ) -> Vec<u8> {
        let screen_rect = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(self.width as f32, self.height as f32),
        );
        let raw_input = egui::RawInput {
            screen_rect: Some(screen_rect),
            time: Some(self.time_secs),
            ..Default::default()
        };
        self.time_secs += dt as f64;

        let p1_id = session.fighter_select.p1_id.clone();
        let p2_id = session.fighter_select.p2_id.clone();
        let state_snapshot = session.render_state().clone();
        let active_mode = session.active_mode();
        let cfg = session.runner.cfg.clone();
        let in_match_now = matches!(session.ui_flow.screen, AppScreen::InMatch { .. });

        let mut full_output = self.ctx.run_pass(raw_input, |ctx| {
            session.ui_flow.draw(
                ctx,
                locale,
                i18n,
                &session.pack,
                &state_snapshot,
                &p1_id,
                &p2_id,
                active_mode,
                0,
                false,
                settings,
                controls,
                60.0,
            );
            if show_training_hud {
                let _ = session.training.ui(
                    ctx,
                    locale,
                    i18n,
                    &state_snapshot,
                    &cfg,
                    in_match_now,
                    false,
                );
            }
        });

        let primitives = self
            .ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        let overlay = EguiPaintPayload {
            renderer: &mut self.egui_renderer,
            primitives: &primitives,
            textures_delta: &mut full_output.textures_delta,
            screen_descriptor: egui_wgpu::ScreenDescriptor {
                size_in_pixels: [self.width, self.height],
                pixels_per_point: full_output.pixels_per_point,
            },
        };

        let interp = RenderInterp::from_state(&state_snapshot);
        let rgba = self
            .renderer
            .render_to_rgba8(&state_snapshot, interp, &cfg, None, Some(overlay), dt)
            .expect("headless RGBA8 render must succeed");
        full_output.textures_delta.clear();
        rgba
    }

    fn capture_png(
        &mut self,
        path: &Path,
        session: &mut SessionCoordinator,
        locale: Locale,
        i18n: &I18n,
        settings: &mut AppSettings,
        controls: &mut ControlsConfig,
        show_training_hud: bool,
        dt: f32,
    ) {
        let rgba = self.render_rgba(
            session,
            locale,
            i18n,
            settings,
            controls,
            show_training_hud,
            dt,
        );
        write_png_rgba8(path, self.width, self.height, &rgba);
    }

    fn warmup_ui(
        &mut self,
        session: &mut SessionCoordinator,
        locale: Locale,
        i18n: &I18n,
        settings: &mut AppSettings,
        controls: &mut ControlsConfig,
        show_training_hud: bool,
        frames: usize,
    ) {
        for _ in 0..frames {
            let _ = self.render_rgba(
                session,
                locale,
                i18n,
                settings,
                controls,
                show_training_hud,
                SIM_DT,
            );
        }
    }
}

fn write_png_rgba8(path: &Path, width: u32, height: u32, rgba: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create media output dir");
    }
    let file = File::create(path).expect("create PNG output file");
    let w = BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("write PNG header");
    writer.write_image_data(rgba).expect("write PNG data");
}

fn build_session(pack: &BaseModPack, temp_dir: &Path) -> SessionCoordinator {
    let cfg = pack
        .to_sim_config_with_arena("kuro", "kaze", "octagon_dojo")
        .expect("default sim config");
    let mut session = SessionCoordinator::new(
        pack.clone(),
        cfg,
        temp_dir.to_path_buf(),
        temp_dir.to_path_buf(),
    )
    .expect("create SessionCoordinator");
    session.match_replay_saved = true;
    session
}

#[allow(clippy::too_many_arguments)]
fn configure_match(
    session: &mut SessionCoordinator,
    renderer: &mut WireframeRenderer,
    locale: Locale,
    i18n: &I18n,
    p1: &str,
    p2: &str,
    arena: &str,
    camera_mode: CameraMode,
    launch_mode: PendingLaunchMode,
    p1_profile: CpuProfile,
    p2_profile: CpuProfile,
    show_capsules: bool,
) -> (CpuController, CpuController) {
    session.ui_flow.cpu_profile = p2_profile;
    session.ui_flow.pending_actions.push(UiScreenAction::EnterMatch {
        p1_id: p1.to_owned(),
        p2_id: p2.to_owned(),
        arena_id: arena.to_owned(),
        rules_preset: RulesPreset::Standard,
        launch_mode,
        cpu_difficulty: CpuDifficulty::Hard,
    });
    session.ui_flow.enter_screen(AppScreen::InMatch {
        paused: false,
        show_move_list: false,
        move_list_player: 0,
        pause_cursor: 0,
    });
    let _ = session.apply_ui_actions(Some(renderer), locale, i18n);

    // Clear stale VFX sparks before configuring the new match.
    renderer.vfx = VfxSystem::new();
    renderer.apply_vfx_config(session.pack.effective_vfx_for(Some(p1)));

    // Keep watch-mode footer disabled on session; feed local CpuControllers cleanly.
    session.cpu_p1_enabled = false;
    session.cpu_enabled = false;
    session.watch_camera = camera_mode;

    renderer.set_camera_mode(camera_mode);
    renderer.camera.snap();
    renderer.visuals = session.pack.visuals.clone();
    renderer.vfx.density = 1.0;
    renderer.impact_frames_enabled = true;
    renderer.camera.shake_scale = 1.0;
    renderer.show_debug_capsules = show_capsules;
    renderer.debug_flags = if show_capsules {
        DebugRenderFlags::all()
    } else {
        DebugRenderFlags::off()
    };

    let cpu_p1 = CpuController::new(0, CpuDifficulty::Hard, p1 == "kuro" || p1 == "vex")
        .with_profile(p1_profile);
    let cpu_p2 = CpuController::new(1, CpuDifficulty::Hard, p2 == "kuro" || p2 == "vex")
        .with_profile(p2_profile);
    (cpu_p1, cpu_p2)
}

#[inline]
fn fighter_xz_distance(session: &SessionCoordinator) -> f32 {
    let p0 = session.runner.state.fighters[0].pos;
    let p1 = session.runner.state.fighters[1].pos;
    let dx = (p1.x.to_bits() - p0.x.to_bits()) as f32 / 65536.0;
    let dz = (p1.z.to_bits() - p0.z.to_bits()) as f32 / 65536.0;
    (dx * dx + dz * dz).sqrt()
}

/// Steps both fighters deterministically until we hit a visually separated, active combat frame
/// without solid hitstop hit-flash tinting, warming up camera & VFX along the way.
#[allow(clippy::too_many_arguments)]
fn step_to_dramatic_frame(
    rig: &mut CaptureRig,
    session: &mut SessionCoordinator,
    cpu_p1: &mut CpuController,
    cpu_p2: &mut CpuController,
    locale: Locale,
    i18n: &I18n,
    settings: &mut AppSettings,
    controls: &mut ControlsConfig,
    show_training_hud: bool,
    min_fighting_frames: u32,
    min_dist_xz: f32,
    max_steps: u32,
) {
    let mut fighting_frames = 0u32;
    let mut recent_action_spark = 0u32;

    for _step in 0..max_steps {
        let in0 = cpu_p1.decide_input(&session.runner.state, &session.runner.cfg);
        let in1 = cpu_p2.decide_input(&session.runner.state, &session.runner.cfg);
        let events = session.step_simulation_one_frame([in0, in1], locale, i18n);
        rig.renderer.ingest_sim_events(&events);
        let p1_max = session.runner.cfg.fighters[0].max_hp;
        let p2_max = session.runner.cfg.fighters[1].max_hp;
        session.update_ui_visuals(SIM_DT, p1_max as f32, p2_max as f32);

        if session.runner.state.round_phase == RoundPhase::Fighting {
            fighting_frames += 1;
        }
        if events.iter().any(|e| {
            matches!(
                e.kind,
                SimEventKind::AttackHit { .. }
                    | SimEventKind::AttackBlocked { .. }
                    | SimEventKind::PerfectParry { .. }
                    | SimEventKind::GuardBroken { .. }
                    | SimEventKind::KairosCancel { .. }
                    | SimEventKind::ExActivated { .. }
                    | SimEventKind::SuperActivated { .. }
                    | SimEventKind::ProjectileSpawned { .. }
            )
        }) {
            recent_action_spark = 12;
        } else {
            recent_action_spark = recent_action_spark.saturating_sub(1);
        }

        if fighting_frames >= min_fighting_frames.saturating_sub(16) {
            let _ = rig.render_rgba(
                session,
                locale,
                i18n,
                settings,
                controls,
                show_training_hud,
                SIM_DT,
            );
        }

        let st = &session.runner.state;
        let dist_xz = fighter_xz_distance(session);
        let clean_spacing = dist_xz >= min_dist_xz && dist_xz <= 3.25;
        let active_pose = matches!(
            st.fighters[0].state,
            FighterState::Attack { .. } | FighterState::Run | FighterState::Jump | FighterState::Guard
        ) || matches!(
            st.fighters[1].state,
            FighterState::Attack { .. } | FighterState::Run | FighterState::Jump | FighterState::Guard
        ) || !st.projectiles.is_empty();
        let no_flash_tint = !matches!(
            st.fighters[0].state,
            FighterState::Hitstun { .. }
                | FighterState::GuardBreak { .. }
                | FighterState::Knockdown { .. }
                | FighterState::Dodge { .. }
                | FighterState::Dash { .. }
        ) && !matches!(
            st.fighters[1].state,
            FighterState::Hitstun { .. }
                | FighterState::GuardBreak { .. }
                | FighterState::Knockdown { .. }
                | FighterState::Dodge { .. }
                | FighterState::Dash { .. }
        );
        let traded_damage = st.fighters[0].hp < p1_max || st.fighters[1].hp < p2_max;

        if fighting_frames >= min_fighting_frames
            && st.hitstop_remaining == 0
            && clean_spacing
            && active_pose
            && no_flash_tint
            && traded_damage
            && recent_action_spark > 0
        {
            return;
        }
    }

    rig.warmup_ui(session, locale, i18n, settings, controls, show_training_hud, 4);
}

fn main() {
    let pack = BaseModPack::load_default().expect("load mods/base");
    let i18n = I18n::load_default().expect("load assets/i18n");
    let locale = Locale::En;
    let mut settings = AppSettings::default();
    let mut controls = ControlsConfig::default();

    let temp_dir = std::env::temp_dir().join("kairos_capture_media");
    let press_kit_dir = PathBuf::from("docs/press_kit");
    let reel_dir = PathBuf::from("target/media_reel");
    fs::create_dir_all(&press_kit_dir).expect("create docs/press_kit");
    fs::create_dir_all(&reel_dir).expect("create target/media_reel");

    // 1. Capture 5 full-HD (1280x720) press kit screenshots.
    let mut rig = CaptureRig::new(FULL_W, FULL_H);
    let mut session = build_session(&pack, &temp_dir);

    // 01: Kuro vs Kaze @ Octagon Dojo (Broadcast, clean silhouette & active strike)
    let (mut p1, mut p2) = configure_match(
        &mut session,
        &mut rig.renderer,
        locale,
        &i18n,
        "kuro",
        "kaze",
        "octagon_dojo",
        CameraMode::Broadcast,
        PendingLaunchMode::LocalVersus,
        CpuProfile::Aggressive,
        CpuProfile::Technical,
        false,
    );
    step_to_dramatic_frame(
        &mut rig,
        &mut session,
        &mut p1,
        &mut p2,
        locale,
        &i18n,
        &mut settings,
        &mut controls,
        false,
        150,
        1.75,
        560,
    );
    rig.capture_png(
        &press_kit_dir.join("01_combat_octagon_dojo.png"),
        &mut session,
        locale,
        &i18n,
        &mut settings,
        &mut controls,
        false,
        SIM_DT,
    );
    println!("wrote docs/press_kit/01_combat_octagon_dojo.png");

    // 02: Tetsuo vs Vex @ Sky Platform (Broadcast)
    let (mut p1, mut p2) = configure_match(
        &mut session,
        &mut rig.renderer,
        locale,
        &i18n,
        "tetsuo",
        "vex",
        "sky_platform",
        CameraMode::Broadcast,
        PendingLaunchMode::LocalVersus,
        CpuProfile::Aggressive,
        CpuProfile::Zoner,
        false,
    );
    step_to_dramatic_frame(
        &mut rig,
        &mut session,
        &mut p1,
        &mut p2,
        locale,
        &i18n,
        &mut settings,
        &mut controls,
        false,
        130,
        1.75,
        560,
    );
    rig.capture_png(
        &press_kit_dir.join("02_combat_sky_platform.png"),
        &mut session,
        locale,
        &i18n,
        &mut settings,
        &mut controls,
        false,
        SIM_DT,
    );
    println!("wrote docs/press_kit/02_combat_sky_platform.png");

    // 03: Kuro vs Tetsuo @ Grand Hall (BehindShoulder P1 3rd-person cam, wide spacing)
    let (mut p1, mut p2) = configure_match(
        &mut session,
        &mut rig.renderer,
        locale,
        &i18n,
        "kuro",
        "tetsuo",
        "grand_hall",
        CameraMode::BehindShoulder { player_index: 0 },
        PendingLaunchMode::LocalVersus,
        CpuProfile::Balanced,
        CpuProfile::Aggressive,
        false,
    );
    step_to_dramatic_frame(
        &mut rig,
        &mut session,
        &mut p1,
        &mut p2,
        locale,
        &i18n,
        &mut settings,
        &mut controls,
        false,
        125,
        2.05,
        560,
    );
    rig.capture_png(
        &press_kit_dir.join("03_combat_grand_hall.png"),
        &mut session,
        locale,
        &i18n,
        &mut settings,
        &mut controls,
        false,
        SIM_DT,
    );
    println!("wrote docs/press_kit/03_combat_grand_hall.png");

    // 04: Kaze vs Vex @ Octagon Dojo (Training Frame Data + Capsules + Hitboxes)
    let (mut p1, mut p2) = configure_match(
        &mut session,
        &mut rig.renderer,
        locale,
        &i18n,
        "kaze",
        "vex",
        "octagon_dojo",
        CameraMode::Broadcast,
        PendingLaunchMode::Training,
        CpuProfile::Aggressive,
        CpuProfile::Technical,
        true,
    );
    session.training.show_frame_data = true;
    session.training.debug_pro_open = false;
    step_to_dramatic_frame(
        &mut rig,
        &mut session,
        &mut p1,
        &mut p2,
        locale,
        &i18n,
        &mut settings,
        &mut controls,
        true,
        105,
        1.65,
        460,
    );
    rig.capture_png(
        &press_kit_dir.join("04_training_framedata.png"),
        &mut session,
        locale,
        &i18n,
        &mut settings,
        &mut controls,
        true,
        SIM_DT,
    );
    println!("wrote docs/press_kit/04_training_framedata.png");

    // 05: Character Select screen (Kuro vs Kaze in Octagon Dojo, zero stale VFX)
    let (_p1, _p2) = configure_match(
        &mut session,
        &mut rig.renderer,
        locale,
        &i18n,
        "kuro",
        "kaze",
        "octagon_dojo",
        CameraMode::Broadcast,
        PendingLaunchMode::CpuVersus,
        CpuProfile::Balanced,
        CpuProfile::Balanced,
        false,
    );
    session.ui_flow.sync_arena_idx(&session.pack, "octagon_dojo");
    session
        .ui_flow
        .open_character_select(&session.pack, "kuro", "kaze", PendingLaunchMode::CpuVersus);
    rig.warmup_ui(&mut session, locale, &i18n, &mut settings, &mut controls, false, 6);
    rig.capture_png(
        &press_kit_dir.join("05_character_select.png"),
        &mut session,
        locale,
        &i18n,
        &mut settings,
        &mut controls,
        false,
        SIM_DT,
    );
    println!("wrote docs/press_kit/05_character_select.png");

    // 2. Capture 150 reel frames (960x540 @ 20 fps, stepping 3 sim ticks per captured frame = 60Hz real-time)
    let mut reel_rig = CaptureRig::new(REEL_W, REEL_H);
    let mut reel_session = build_session(&pack, &temp_dir);
    let clips = [
        ("kuro", "kaze", "octagon_dojo", CameraMode::Broadcast, 95u32),
        ("tetsuo", "vex", "sky_platform", CameraMode::Broadcast, 85u32),
        (
            "kuro",
            "tetsuo",
            "grand_hall",
            CameraMode::BehindShoulder { player_index: 0 },
            85u32,
        ),
    ];

    let mut frame_idx = 0usize;
    for (p1_id, p2_id, arena, cam, pre_roll_fight_frames) in clips {
        let (mut cpu1, mut cpu2) = configure_match(
            &mut reel_session,
            &mut reel_rig.renderer,
            locale,
            &i18n,
            p1_id,
            p2_id,
            arena,
            cam,
            PendingLaunchMode::LocalVersus,
            CpuProfile::Aggressive,
            CpuProfile::Aggressive,
            false,
        );
        let mut fight_ticks = 0u32;
        for _ in 0..360 {
            let in0 = cpu1.decide_input(&reel_session.runner.state, &reel_session.runner.cfg);
            let in1 = cpu2.decide_input(&reel_session.runner.state, &reel_session.runner.cfg);
            let events = reel_session.step_simulation_one_frame([in0, in1], locale, &i18n);
            reel_rig.renderer.ingest_sim_events(&events);
            let p1_max = reel_session.runner.cfg.fighters[0].max_hp as f32;
            let p2_max = reel_session.runner.cfg.fighters[1].max_hp as f32;
            reel_session.update_ui_visuals(SIM_DT, p1_max, p2_max);
            if reel_session.runner.state.round_phase == RoundPhase::Fighting {
                fight_ticks += 1;
            }
            if fight_ticks >= pre_roll_fight_frames {
                break;
            }
        }
        reel_rig.warmup_ui(
            &mut reel_session,
            locale,
            &i18n,
            &mut settings,
            &mut controls,
            false,
            4,
        );

        for _clip_frame in 0..50 {
            for _sub in 0..3 {
                let in0 = cpu1.decide_input(&reel_session.runner.state, &reel_session.runner.cfg);
                let in1 = cpu2.decide_input(&reel_session.runner.state, &reel_session.runner.cfg);
                let events = reel_session.step_simulation_one_frame([in0, in1], locale, &i18n);
                reel_rig.renderer.ingest_sim_events(&events);
                let p1_max = reel_session.runner.cfg.fighters[0].max_hp as f32;
                let p2_max = reel_session.runner.cfg.fighters[1].max_hp as f32;
                reel_session.update_ui_visuals(SIM_DT, p1_max, p2_max);
                reel_rig.renderer.vfx.update(SIM_DT, &reel_session.runner.state);
            }
            let frame_path = reel_dir.join(format!("frame_{frame_idx:04}.png"));
            reel_rig.capture_png(
                &frame_path,
                &mut reel_session,
                locale,
                &i18n,
                &mut settings,
                &mut controls,
                false,
                SIM_DT * 3.0,
            );
            frame_idx += 1;
        }
    }

    println!("wrote {frame_idx} reel frames to target/media_reel/");
}
