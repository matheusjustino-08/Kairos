use std::path::PathBuf;

use kairos_app::egui_bridge::EguiBridge;
use kairos_app::i18n::{I18n, Locale};
use kairos_app::input_router::{GlobalShortcut, InputRouter, NavAction};
use kairos_app::mode::{SessionCoordinator, SessionMode};
use kairos_app::settings::{AppSettings, ControlsConfig};
use kairos_app::ui_screens::{AppScreen, DiagnosticsOverlayData, PendingLaunchMode};
use kairos_math::Fix;
use kairos_mod::{BaseModPack, generate_base_humanoid_glb};
use kairos_render::camera::ArenaCamera;
use kairos_render::skinned::{SkinnedModelAsset, fallback_anim_track_name};
use kairos_sim::{FighterState, RawInput, SimEventKind};
use winit::event::{ElementState, MouseButton};
use winit::keyboard::KeyCode;

fn make_in_match_coordinator() -> (SessionCoordinator, I18n, ControlsConfig) {
    let pack = BaseModPack::load_default().expect("mods/base must load");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("valid cfg");
    let i18n = I18n::load_default().expect("locales");
    let mut session = SessionCoordinator::new(
        pack,
        cfg,
        PathBuf::from("target/test_replays"),
        PathBuf::from("target/test_reports"),
    )
    .expect("session init");

    // Navigate MainMenu -> CharacterSelect -> Start Fight (Kuro vs Kaze)
    session.ui_flow.open_character_select(
        &session.pack,
        "kuro",
        "kaze",
        PendingLaunchMode::LocalVersus,
    );
    session.ui_flow.apply_nav_actions(
        &[NavAction::Confirm, NavAction::Confirm, NavAction::Confirm],
        &session.pack,
        "kuro",
        "kaze",
    );
    let _ = session.apply_ui_actions(None, Locale::En, &i18n);
    assert!(matches!(
        session.ui_flow.screen,
        AppScreen::InMatch { paused: false, .. }
    ));

    while matches!(session.render_state().round_phase, kairos_sim::RoundPhase::Intro { .. }) {
        session.step_simulation_one_frame([RawInput::NONE, RawInput::NONE], Locale::En, &i18n);
    }

    (session, i18n, ControlsConfig::default())
}

#[test]
fn wasd_keys_displace_p1_fighter_across_360_axes_through_input_router() {
    let (mut session, i18n, controls) = make_in_match_coordinator();
    let mut router = InputRouter::new();

    // 1. Hold W (MOVE_FORWARD toward P2 along +X at spawn)
    let start_pos = session.render_state().fighters[0].pos;
    router.handle_key_with_mode(KeyCode::KeyW, ElementState::Pressed, false, false);
    for _ in 0..8 {
        let inputs = router.sample_inputs_and_consume(&controls);
        session.step_simulation_one_frame(inputs, Locale::En, &i18n);
    }
    router.handle_key_with_mode(KeyCode::KeyW, ElementState::Released, false, false);
    let after_w = session.render_state().fighters[0].pos;
    assert!(
        after_w.x > start_pos.x + Fix::lit("0.15"),
        "expected W to advance P1 towards +X: start={:?} after_w={:?}",
        start_pos,
        after_w
    );

    // 2. Hold D (MOVE_RIGHT along +Z perpendicular right)
    router.handle_key_with_mode(KeyCode::KeyD, ElementState::Pressed, false, false);
    for _ in 0..8 {
        let inputs = router.sample_inputs_and_consume(&controls);
        session.step_simulation_one_frame(inputs, Locale::En, &i18n);
    }
    router.handle_key_with_mode(KeyCode::KeyD, ElementState::Released, false, false);
    let after_d = session.render_state().fighters[0].pos;
    assert!(
        after_d.z > after_w.z + Fix::lit("0.15"),
        "expected D to strafe P1 right (+Z): after_w={:?} after_d={:?}",
        after_w,
        after_d
    );

    // 3. Hold A (MOVE_LEFT back along -Z) and S (MOVE_BACK away along -X)
    router.handle_key_with_mode(KeyCode::KeyA, ElementState::Pressed, false, false);
    for _ in 0..8 {
        let inputs = router.sample_inputs_and_consume(&controls);
        session.step_simulation_one_frame(inputs, Locale::En, &i18n);
    }
    router.handle_key_with_mode(KeyCode::KeyA, ElementState::Released, false, false);
    let after_a = session.render_state().fighters[0].pos;
    assert!(
        after_a.z < after_d.z - Fix::lit("0.10"),
        "expected A to strafe P1 left (-Z): after_d={:?} after_a={:?}",
        after_d,
        after_a
    );

    router.handle_key_with_mode(KeyCode::KeyS, ElementState::Pressed, false, false);
    for _ in 0..8 {
        let inputs = router.sample_inputs_and_consume(&controls);
        session.step_simulation_one_frame(inputs, Locale::En, &i18n);
    }
    let after_s = session.render_state().fighters[0].pos;
    assert!(
        after_s.x < after_a.x - Fix::lit("0.10"),
        "expected S to retreat P1 (-X): after_a={:?} after_s={:?}",
        after_a,
        after_s
    );
}

#[test]
fn lmb_attack_transitions_to_attack_and_hits_p2_in_range() {
    let (mut session, i18n, controls) = make_in_match_coordinator();
    let mut router = InputRouter::new();
    let p2_initial_hp = session.render_state().fighters[1].hp;

    // Close distance using W until within melee reach (~1.4m)
    router.handle_key_with_mode(KeyCode::KeyW, ElementState::Pressed, false, false);
    for _ in 0..16 {
        let inputs = router.sample_inputs_and_consume(&controls);
        session.step_simulation_one_frame(inputs, Locale::En, &i18n);
    }
    router.handle_key_with_mode(KeyCode::KeyW, ElementState::Released, false, false);

    // Quick LMB press + release (simulating a single fast mouse click between 60Hz ticks)
    router.handle_mouse_button(MouseButton::Left, ElementState::Pressed, &controls, true);
    router.handle_mouse_button(MouseButton::Left, ElementState::Released, &controls, true);

    let inputs = router.sample_inputs_and_consume(&controls);
    let mut all_events = session.step_simulation_one_frame(inputs, Locale::En, &i18n);
    assert!(
        matches!(session.render_state().fighters[0].state, FighterState::Attack { .. }),
        "expected LMB click to start Attack state, got {:?}",
        session.render_state().fighters[0].state
    );

    for _ in 0..15 {
        let step_in = router.sample_inputs_and_consume(&controls);
        all_events.extend(session.step_simulation_one_frame(step_in, Locale::En, &i18n));
    }

    assert!(
        session.render_state().fighters[1].hp < p2_initial_hp,
        "expected LMB jab to connect and deal damage to P2 (hp={} vs initial={})",
        session.render_state().fighters[1].hp,
        p2_initial_hp
    );
    assert!(
        all_events
            .iter()
            .any(|e| matches!(e.kind, SimEventKind::AttackHit { attacker: 0, defender: 1, .. })),
        "expected AttackHit event from P1 -> P2"
    );
}

#[test]
fn mouse_motion_updates_arena_camera_only_when_unpaused_in_match() {
    let (mut session, i18n, controls) = make_in_match_coordinator();
    let mut router = InputRouter::new();
    let mut camera = ArenaCamera::new();
    let aspect = 16.0 / 9.0;

    let (vp_initial, eye_initial) = camera.update_and_view_proj_dt(session.render_state(), aspect, 1.0 / 60.0);

    // Unpaused active InMatch: raw MouseMotion updates yaw/pitch & ArenaCamera output
    let active_camera = !session.ui_flow.is_menu_or_paused() && !session.technical_overlay_open();
    assert!(active_camera);
    router.handle_mouse_motion(120.0, -45.0, &controls, active_camera);
    let yaw_after_move = router.camera_yaw_offset_rad();
    let pitch_after_move = router.camera_pitch_offset_rad();
    assert!(yaw_after_move.abs() > 0.05);
    assert!(pitch_after_move.abs() > 0.01);

    camera.user_yaw_offset_rad = yaw_after_move;
    camera.user_pitch_offset_rad = pitch_after_move;
    let (vp_rotated, eye_rotated) = camera.update_and_view_proj_dt(session.render_state(), aspect, 1.0 / 60.0);
    assert_ne!(vp_initial, vp_rotated);
    assert!((eye_rotated - eye_initial).length() > 0.01);

    // Pause the match: MouseMotion must NOT rotate camera yaw/pitch
    session
        .ui_flow
        .apply_nav_actions(&[NavAction::Pause], &session.pack, "kuro", "kaze");
    let _ = session.apply_ui_actions(None, Locale::En, &i18n);
    assert!(session.ui_flow.is_menu_or_paused());

    let paused_camera_active = !session.ui_flow.is_menu_or_paused() && !session.technical_overlay_open();
    assert!(!paused_camera_active);
    router.handle_mouse_motion(-200.0, 90.0, &controls, paused_camera_active);
    assert_eq!(router.camera_yaw_offset_rad(), yaw_after_move);
    assert_eq!(router.camera_pitch_offset_rad(), pitch_after_move);
}

#[test]
fn menu_to_match_mouse_click_releases_egui_pointer_and_allows_lmb_attacks() {
    let (mut session, i18n, controls) = make_in_match_coordinator();
    let mut router = InputRouter::new();
    let mut settings = AppSettings::default();
    let mut ctrl_mut = controls.clone();
    session
        .ui_flow
        .open_character_select(&session.pack, "kuro", "kaze", PendingLaunchMode::LocalVersus);

    let ctx = egui::Context::default();
    let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let start_btn_pos = egui::pos2(640.0, 720.0 - 102.0);

    // 0. Warm-up frame so egui registers CharacterSelect button hitboxes
    let warm_raw = egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(0.0),
        ..Default::default()
    };
    let st_warm = session.render_state().clone();
    let mut out0 = ctx.run_pass(warm_raw, |ui_ctx| {
        session.ui_flow.draw(
            ui_ctx,
            Locale::En,
            &i18n,
            &session.pack,
            &st_warm,
            "kuro",
            "kaze",
            SessionMode::Local,
            0,
            false,
            &mut settings,
            &mut ctrl_mut,
            60.0,
        );
    });
    out0.textures_delta.clear();

    // 0b. Move pointer onto "Start Fight" CTA
    let mut hover_raw = egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(0.016),
        ..Default::default()
    };
    hover_raw.events.push(egui::Event::PointerMoved(start_btn_pos));
    let mut out_hover = ctx.run_pass(hover_raw, |ui_ctx| {
        session.ui_flow.draw(
            ui_ctx,
            Locale::En,
            &i18n,
            &session.pack,
            &st_warm,
            "kuro",
            "kaze",
            SessionMode::Local,
            0,
            false,
            &mut settings,
            &mut ctrl_mut,
            60.0,
        );
    });
    out_hover.textures_delta.clear();

    // 1. Click "Start Fight" CTA in CharacterSelect via mouse press inside egui
    let mut raw_press = egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(0.032),
        ..Default::default()
    };
    raw_press.events.push(egui::Event::PointerButton {
        pos: start_btn_pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    let st_snap = session.render_state().clone();
    let mut out1 = ctx.run_pass(raw_press, |ui_ctx| {
        session.ui_flow.draw(
            ui_ctx,
            Locale::En,
            &i18n,
            &session.pack,
            &st_snap,
            "kuro",
            "kaze",
            SessionMode::Local,
            0,
            false,
            &mut settings,
            &mut ctrl_mut,
            60.0,
        );
    });
    out1.textures_delta.clear();

    // Pointer is still marked pressed if release happens after transitioning to InMatch.
    raw_press_release_transition(&ctx, &mut session, &i18n, &mut settings, &mut ctrl_mut, screen_rect);
    assert!(
        !ctx.egui_wants_pointer_input(),
        "egui wants_pointer_input must never stay stuck true after clicking Start Fight"
    );

    // Advance past standard Bo3 Round Intro countdown before active combat attacks begin.
    for _ in 0..120 {
        if matches!(session.render_state().round_phase, kairos_sim::RoundPhase::Fighting) {
            break;
        }
        session.step_simulation_one_frame([RawInput::NONE, RawInput::NONE], Locale::En, &i18n);
    }
    assert_eq!(
        session.render_state().round_phase,
        kairos_sim::RoundPhase::Fighting
    );

    // Next LMB click fires Attack immediately in active combat
    router.handle_mouse_button(MouseButton::Left, ElementState::Pressed, &controls, true);
    let inputs = router.sample_inputs_for_state_and_consume(&controls, session.render_state(), 0);
    session.step_simulation_one_frame(inputs, Locale::En, &i18n);
    assert!(matches!(
        session.render_state().fighters[0].state,
        FighterState::Attack { .. }
    ));
}

fn raw_press_release_transition(
    ctx: &egui::Context,
    session: &mut SessionCoordinator,
    i18n: &I18n,
    settings: &mut AppSettings,
    controls: &mut ControlsConfig,
    screen_rect: egui::Rect,
) {
    let start_btn_pos = egui::pos2(640.0, 720.0 - 102.0);
    let mut raw_rel = egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(0.048),
        ..Default::default()
    };
    raw_rel.events.push(egui::Event::PointerButton {
        pos: start_btn_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    let st_snap = session.render_state().clone();
    let mut out = ctx.run_pass(raw_rel, |ui_ctx| {
        session.ui_flow.draw(
            ui_ctx,
            Locale::En,
            i18n,
            &session.pack,
            &st_snap,
            "kuro",
            "kaze",
            SessionMode::Local,
            0,
            false,
            settings,
            controls,
            60.0,
        );
    });
    out.textures_delta.clear();
    let _ = session.apply_ui_actions(None, Locale::En, i18n);
    assert!(matches!(
        session.ui_flow.screen,
        AppScreen::InMatch { paused: false, .. }
    ));

    // Simulate main.rs sync_cursor_grab releasing focus/inputs cleanly upon combat entry
    ctx.memory_mut(|mem| mem.surrender_focus(egui::Id::NULL));
    let mut raw_combat = egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(0.064),
        ..Default::default()
    };
    raw_combat
        .events
        .extend(EguiBridge::synthetic_release_events());
    let st_snap2 = session.render_state().clone();
    let mut out2 = ctx.run_pass(raw_combat, |ui_ctx| {
        session.ui_flow.draw(
            ui_ctx,
            Locale::En,
            i18n,
            &session.pack,
            &st_snap2,
            "kuro",
            "kaze",
            SessionMode::Local,
            0,
            false,
            settings,
            controls,
            60.0,
        );
    });
    out2.textures_delta.clear();
}

#[test]
fn training_mode_launch_enables_active_combat_camera_and_hud_immediately() {
    let pack = BaseModPack::load_default().expect("mods/base must load");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("valid cfg");
    let i18n = I18n::load_default().expect("locales");
    let mut session = SessionCoordinator::new(
        pack,
        cfg,
        PathBuf::from("target/test_replays"),
        PathBuf::from("target/test_reports"),
    )
    .expect("session init");

    session.ui_flow.open_character_select(
        &session.pack,
        "kuro",
        "kaze",
        PendingLaunchMode::Training,
    );
    // Only 2 confirms required in Training (P2 starts ready)
    session.ui_flow.apply_nav_actions(
        &[NavAction::Confirm, NavAction::Confirm],
        &session.pack,
        "kuro",
        "kaze",
    );
    let batch = session.apply_ui_actions(None, Locale::En, &i18n);
    assert!(batch.match_started);
    assert!(matches!(
        session.ui_flow.screen,
        AppScreen::InMatch { paused: false, .. }
    ));
    assert!(
        !session.technical_overlay_open(),
        "Training mode entry must keep technical_overlay_open false so camera/mouse/attacks stay active"
    );
    assert!(!session.training.open);
    assert!(session.training.show_frame_data);

    let mut router = InputRouter::new();
    let controls = ControlsConfig::default();
    router.reset_camera_for_match(session.render_state(), 0);
    router.handle_mouse_motion(100.0, 20.0, &controls, true);
    assert!(router.camera_yaw_deg() > 1.0);
}

#[test]
fn camera_relative_wasd_moves_along_all_four_camera_quadrants_and_across_opponent() {
    let (mut session, i18n, controls) = make_in_match_coordinator();
    let mut router = InputRouter::new();

    // Test 4 camera yaw angles (0, 90, 180, 270 deg)
    let f2f = |v: Fix| (v.to_bits() as f32) / 65536.0;
    for &yaw_deg in &[0.0_f32, 90.0_f32, 180.0_f32, 270.0_f32] {
        let _ = session.apply_fighter_matchup(None, Locale::En, &i18n);
        router.free_cam_yaw_offset_deg = yaw_deg;
        let rad = yaw_deg.to_radians();
        let cam_fwd = (rad.cos(), rad.sin());
        let cam_right = (-rad.sin(), rad.cos());

        let cases: [(KeyCode, f32, f32, &str); 4] = [
            (KeyCode::KeyW, cam_fwd.0, cam_fwd.1, "W (+cam_fwd)"),
            (KeyCode::KeyS, -cam_fwd.0, -cam_fwd.1, "S (-cam_fwd)"),
            (KeyCode::KeyD, cam_right.0, cam_right.1, "D (+cam_right)"),
            (KeyCode::KeyA, -cam_right.0, -cam_right.1, "A (-cam_right)"),
        ];

        for (key, exp_x, exp_z, label) in cases {
            let start = session.render_state().fighters[0].pos;
            router.handle_key_with_mode(key, ElementState::Pressed, false, false);
            for _ in 0..6 {
                let st = session.render_state().clone();
                let inp = router.sample_inputs_for_state_and_consume(&controls, &st, 0);
                session.step_simulation_one_frame(inp, Locale::En, &i18n);
            }
            router.handle_key_with_mode(key, ElementState::Released, false, false);
            let end = session.render_state().fighters[0].pos;
            let dx = f2f(end.x - start.x);
            let dz = f2f(end.z - start.z);
            let along = dx * exp_x + dz * exp_z;
            assert!(
                along > 0.12,
                "yaw={yaw_deg}° {label}: expected positive motion along ({exp_x:.2},{exp_z:.2}), delta=({dx:.3},{dz:.3})"
            );
        }
    }

    // Crossing past P2 flips lock_dir (-X), yet W with camera facing +X (0 deg) must still advance +X
    let mut crossed = session.render_state().clone();
    crossed.fighters[0].pos.x = Fix::lit("3.0");
    crossed.fighters[0].pos.z = Fix::ZERO;
    crossed.fighters[1].pos.x = Fix::lit("1.25");
    crossed.fighters[1].pos.z = Fix::ZERO;
    let _ = session.runner.reset_state(crossed);
    router.free_cam_yaw_offset_deg = 0.0;
    router.handle_key_with_mode(KeyCode::KeyW, ElementState::Pressed, false, false);
    for _ in 0..6 {
        let st = session.render_state().clone();
        let inp = router.sample_inputs_for_state_and_consume(&controls, &st, 0);
        session.step_simulation_one_frame(inp, Locale::En, &i18n);
    }
    router.handle_key_with_mode(KeyCode::KeyW, ElementState::Released, false, false);
    assert!(
        session.render_state().fighters[0].pos.x > Fix::lit("3.15"),
        "crossing P2 must not invert camera-relative W"
    );

    // Wait for release deceleration -> FighterState::Idle & zero velocity
    for _ in 0..10 {
        let st = session.render_state().clone();
        let inp = router.sample_inputs_for_state_and_consume(&controls, &st, 0);
        session.step_simulation_one_frame(inp, Locale::En, &i18n);
    }
    assert_eq!(session.render_state().fighters[0].vel.x, Fix::ZERO);
    assert_eq!(session.render_state().fighters[0].vel.z, Fix::ZERO);
    assert_eq!(session.render_state().fighters[0].state, FighterState::Idle);
}

#[test]
fn continuous_360_mouse_yaw_pitch_clamp_and_escape_pause_flow() {
    let (mut session, i18n, controls) = make_in_match_coordinator();
    let mut router = InputRouter::new();
    let mut camera = ArenaCamera::new();
    let aspect = 16.0 / 9.0;

    // Default Soft Lock-on clamps mouse yaw/pitch offset cleanly; Tab switches to Free 360° orbit
    assert!(router.lock_on_active);
    router.handle_key_with_mode(KeyCode::Tab, ElementState::Pressed, false, false);
    router.handle_key_with_mode(KeyCode::Tab, ElementState::Released, false, false);
    assert!(!router.lock_on_active, "Tab must toggle to Free Camera 360°");

    // Continuous yaw past 45 deg and across 360 wrap without jumping or clamping
    for _ in 0..20 {
        router.handle_mouse_motion(150.0, 0.0, &controls, true);
    }
    let full_yaw = router.camera_yaw_deg();
    assert!(
        (0.0..360.0).contains(&full_yaw) && full_yaw > 45.0,
        "yaw must wrap smoothly across 360 deg without ±45 clamp, got {full_yaw}"
    );

    // Extreme pitch checks (-20..+55 deg limits)
    router.handle_mouse_motion(0.0, -5000.0, &controls, true);
    assert!((router.camera_pitch_deg() - (-20.0)).abs() < 1e-4);
    let (_, eye_up_look) = {
        camera.lock_on_assist = false;
        camera.world_yaw_rad = Some(router.camera_yaw_offset_rad());
        camera.world_pitch_rad = router.camera_pitch_offset_rad();
        camera.snap();
        camera.update_and_view_proj_dt(session.render_state(), aspect, 1.0 / 60.0)
    };

    router.handle_mouse_motion(0.0, 5000.0, &controls, true);
    assert!((router.camera_pitch_deg() - 55.0).abs() < 1e-4);
    let (vp_down, eye_down_look) = {
        camera.lock_on_assist = false;
        camera.world_yaw_rad = Some(router.camera_yaw_offset_rad());
        camera.world_pitch_rad = router.camera_pitch_offset_rad();
        camera.snap();
        camera.update_and_view_proj_dt(session.render_state(), aspect, 1.0 / 60.0)
    };
    assert!(eye_down_look.y > eye_up_look.y + 2.0);
    assert_ne!(vp_down.to_cols_array_2d(), [[0.0; 4]; 4]);

    // Esc pauses match
    router.handle_key_with_mode(KeyCode::Escape, ElementState::Pressed, false, false);
    let navs = router.drain_nav_actions();
    assert_eq!(navs, vec![NavAction::Pause]);
    session
        .ui_flow
        .apply_nav_actions(&navs, &session.pack, "kuro", "kaze");
    let _ = session.apply_ui_actions(None, Locale::En, &i18n);
    assert!(session.ui_flow.is_menu_or_paused());
}

#[test]
fn full_combat_kit_and_gpu_skin_model_matrix_translation() {
    let (mut session, i18n, controls) = make_in_match_coordinator();
    let mut router = InputRouter::new();
    let p2_start_hp = session.render_state().fighters[1].hp;

    // 1. Walk into range with W, press LMB twice -> 2-hit combo damages P2, triggers Hitstop & Hitstun
    router.handle_key_with_mode(KeyCode::KeyW, ElementState::Pressed, false, false);
    for _ in 0..16 {
        let st = session.render_state().clone();
        let inp = router.sample_inputs_for_state_and_consume(&controls, &st, 0);
        session.step_simulation_one_frame(inp, Locale::En, &i18n);
    }
    router.handle_key_with_mode(KeyCode::KeyW, ElementState::Released, false, false);

    router.handle_mouse_button(MouseButton::Left, ElementState::Pressed, &controls, true);
    router.handle_mouse_button(MouseButton::Left, ElementState::Released, &controls, true);
    let mut saw_hitstop = false;
    let mut saw_hitstun = false;
    for f in 0..24 {
        if f == 12 {
            router.handle_mouse_button(MouseButton::Left, ElementState::Pressed, &controls, true);
            router.handle_mouse_button(MouseButton::Left, ElementState::Released, &controls, true);
        }
        let st = session.render_state().clone();
        let inp = router.sample_inputs_for_state_and_consume(&controls, &st, 0);
        session.step_simulation_one_frame(inp, Locale::En, &i18n);
        let after = session.render_state();
        if after.hitstop_remaining > 0 {
            saw_hitstop = true;
        }
        if matches!(after.fighters[1].state, FighterState::Hitstun { .. }) {
            saw_hitstun = true;
        }
    }
    assert!(session.render_state().fighters[1].hp < p2_start_hp);
    assert!(saw_hitstop, "jab connection must inflict Hitstop");
    assert!(saw_hitstun, "jab connection must inflict Hitstun on P2");

    // Verify F3 Debug Pro & F12 CycleLocale shortcuts and telemetry diagnostics lines
    let sc_dbg = router.handle_key_with_mode(KeyCode::F3, ElementState::Pressed, false, false);
    assert_eq!(sc_dbg, Some(GlobalShortcut::ToggleDebugPro));
    session.handle_shortcut(GlobalShortcut::ToggleDebugPro, Locale::En, &i18n);
    assert!(session.training.debug_pro_open);
    let sc_lang = router.handle_key_with_mode(KeyCode::F12, ElementState::Pressed, false, false);
    assert_eq!(sc_lang, Some(GlobalShortcut::CycleLocale));
    let track = fallback_anim_track_name(&session.render_state().fighters[0], &session.runner.cfg, 0);
    let diag = DiagnosticsOverlayData {
        session_mode: SessionMode::Local,
        paused: false,
        window_focused: true,
        cursor_grabbed: true,
        cursor_locked_native: true,
        egui_wants_pointer: false,
        egui_wants_kb: false,
        raw_mouse_delta: router.last_raw_mouse_delta,
        camera_yaw_deg: router.camera_yaw_deg(),
        camera_pitch_deg: router.camera_pitch_deg(),
        held_wasd: router.held_wasd(&controls),
        p1_raw: RawInput::NONE,
        state: session.render_state(),
        cfg: &session.runner.cfg,
        p1_anim_track: &track,
    };
    assert_eq!(diag.lines().len(), 7);

    // 2. RMB Guard, Space Jump, Shift Dash, E Special/Projectile, F GuardBreak, Q KairosCancel
    let _ = session.apply_fighter_matchup(None, Locale::En, &i18n);
    router.clear_combat();
    router.handle_mouse_button(MouseButton::Right, ElementState::Pressed, &controls, true);
    let inp_guard = router.sample_inputs_for_state_and_consume(&controls, session.render_state(), 0);
    session.step_simulation_one_frame(inp_guard, Locale::En, &i18n);
    assert_eq!(session.render_state().fighters[0].state, FighterState::Guard);
    router.handle_mouse_button(MouseButton::Right, ElementState::Released, &controls, true);
    session.step_simulation_one_frame([RawInput::NONE, RawInput::NONE], Locale::En, &i18n);

    router.handle_key_with_mode(KeyCode::Space, ElementState::Pressed, false, false);
    router.handle_key_with_mode(KeyCode::Space, ElementState::Released, false, false);
    let inp_jump = router.sample_inputs_for_state_and_consume(&controls, session.render_state(), 0);
    session.step_simulation_one_frame(inp_jump, Locale::En, &i18n);
    assert!(session.render_state().fighters[0].pos.y > Fix::ZERO);

    let _ = session.apply_fighter_matchup(None, Locale::En, &i18n);
    router.handle_key_with_mode(KeyCode::ShiftLeft, ElementState::Pressed, false, false);
    router.handle_key_with_mode(KeyCode::ShiftLeft, ElementState::Released, false, false);
    let inp_dash = router.sample_inputs_for_state_and_consume(&controls, session.render_state(), 0);
    session.step_simulation_one_frame(inp_dash, Locale::En, &i18n);
    assert!(matches!(session.render_state().fighters[0].state, FighterState::Dash { .. }));

    let _ = session.apply_fighter_matchup(None, Locale::En, &i18n);
    router.handle_key_with_mode(KeyCode::KeyE, ElementState::Pressed, false, false);
    router.handle_key_with_mode(KeyCode::KeyE, ElementState::Released, false, false);
    let mut saw_projectile = false;
    for _ in 0..14 {
        let st = session.render_state().clone();
        let inp = router.sample_inputs_for_state_and_consume(&controls, &st, 0);
        session.step_simulation_one_frame(inp, Locale::En, &i18n);
        if session.render_state().projectiles.iter().any(|p| p.active) {
            saw_projectile = true;
        }
    }
    assert!(saw_projectile, "E key must spawn Kuro's active projectile");

    let _ = session.apply_fighter_matchup(None, Locale::En, &i18n);
    router.handle_key_with_mode(KeyCode::KeyF, ElementState::Pressed, false, false);
    router.handle_key_with_mode(KeyCode::KeyF, ElementState::Released, false, false);
    let inp_gb = router.sample_inputs_for_state_and_consume(&controls, session.render_state(), 0);
    session.step_simulation_one_frame(inp_gb, Locale::En, &i18n);
    assert!(matches!(session.render_state().fighters[0].state, FighterState::Attack { .. }));

    let _ = session.apply_fighter_matchup(None, Locale::En, &i18n);
    router.handle_key_with_mode(KeyCode::KeyQ, ElementState::Pressed, false, false);
    router.handle_key_with_mode(KeyCode::KeyQ, ElementState::Released, false, false);
    let inp_q = router.sample_inputs_for_state_and_consume(&controls, session.render_state(), 0);
    assert!(inp_q[0].has(RawInput::KAIROS_CANCEL));

    // 3. GPU Skinned Model matrix translates by fighter.pos with w_axis.w == 1.0
    let asset = SkinnedModelAsset::from_glb_bytes(&generate_base_humanoid_glb()).expect("valid glb");
    let f0 = &session.render_state().fighters[0];
    let uni = asset.build_skin_uniform(f0, &session.runner.cfg, session.render_state().frame, 0);
    let fx = (f0.pos.x.to_bits() as f32) / 65536.0;
    let fy = (f0.pos.y.to_bits() as f32) / 65536.0;
    let fz = (f0.pos.z.to_bits() as f32) / 65536.0;
    assert!((uni.model[3][0] - fx).abs() < 1e-4);
    assert!((uni.model[3][1] - fy).abs() < 1e-4);
    assert!((uni.model[3][2] - fz).abs() < 1e-4);
    assert!((uni.model[3][3] - 1.0).abs() < 1e-5);
}

#[test]
fn full_rc_v01_navigation_cpu_pause_settings_ko_rematch_flow() {
    let pack = BaseModPack::load_default().expect("mods/base must load");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("valid cfg");
    let i18n = I18n::load_default().expect("locales");
    let mut session = SessionCoordinator::new(
        pack,
        cfg,
        PathBuf::from("target/test_replays"),
        PathBuf::from("target/test_reports"),
    )
    .expect("session init");

    // 1. MainMenu (cursor 0 = Play) -> PlaySubmenu (cursor 0 = Versus CPU) -> CharacterSelect
    assert_eq!(session.ui_flow.screen, AppScreen::MainMenu);
    assert_eq!(session.ui_flow.main_cursor, 0);
    session.ui_flow.apply_nav_actions(
        &[NavAction::Confirm],
        &session.pack,
        "kuro",
        "kaze",
    );
    assert_eq!(
        session.ui_flow.main_menu_view,
        kairos_app::ui_screens::MainMenuView::PlaySubmenu
    );
    session.ui_flow.apply_nav_actions(
        &[NavAction::Confirm],
        &session.pack,
        "kuro",
        "kaze",
    );
    assert!(matches!(
        session.ui_flow.screen,
        AppScreen::CharacterSelect { .. }
    ));

    // 2. Select CPU Difficulty Hard, lock P1 (kuro) + P2 (kaze), start Best-of-3 match
    session.ui_flow.cpu_difficulty = kairos_sim::CpuDifficulty::Hard;
    session.ui_flow.apply_nav_actions(
        &[NavAction::Confirm, NavAction::Confirm, NavAction::Confirm],
        &session.pack,
        "kuro",
        "kaze",
    );
    let _ = session.apply_ui_actions(None, Locale::En, &i18n);
    assert!(matches!(
        session.ui_flow.screen,
        AppScreen::InMatch { paused: false, .. }
    ));
    assert!(session.cpu_enabled);

    // 3. Step past Round 1 Intro -> Fighting, step 10 frames with deterministic Hard CPU active
    while matches!(session.render_state().round_phase, kairos_sim::RoundPhase::Intro { .. }) {
        let events = session.step_simulation_one_frame([RawInput::NONE, RawInput::NONE], Locale::En, &i18n);
        session.ui_flow.ingest_sim_events(&events);
    }
    assert_eq!(session.render_state().round_phase, kairos_sim::RoundPhase::Fighting);
    for _ in 0..10 {
        let events = session.step_simulation_one_frame([RawInput::NONE, RawInput::NONE], Locale::En, &i18n);
        session.ui_flow.ingest_sim_events(&events);
    }

    // 4. Pause -> Settings (pause_cursor = 2) -> Back -> Resume
    session.ui_flow.apply_nav_actions(&[NavAction::Pause], &session.pack, "kuro", "kaze");
    assert!(matches!(
        session.ui_flow.screen,
        AppScreen::InMatch { paused: true, .. }
    ));
    session.ui_flow.apply_nav_actions(
        &[NavAction::Down, NavAction::Down, NavAction::Confirm],
        &session.pack,
        "kuro",
        "kaze",
    );
    assert!(matches!(
        session.ui_flow.screen,
        AppScreen::Settings {
            return_to_match: true,
            ..
        }
    ));
    session.ui_flow.apply_nav_actions(&[NavAction::Back], &session.pack, "kuro", "kaze");
    assert!(matches!(
        session.ui_flow.screen,
        AppScreen::InMatch { paused: true, .. }
    ));
    session.ui_flow.apply_nav_actions(&[NavAction::Pause], &session.pack, "kuro", "kaze");
    assert!(matches!(
        session.ui_flow.screen,
        AppScreen::InMatch { paused: false, .. }
    ));

    // 5. Force Round 1 KO and Round 2 KO to reach MatchOver (Best of 3)
    // Use `reset_state` so GGRS SyncTestSession's rollback buffer adopts the state mutation cleanly.
    let mut st1 = session.runner.state.clone();
    st1.fighters[1].hp = 0;
    session.runner.reset_state(st1).expect("reset round 1 KO state");
    for _ in 0..240 {
        let events = session.step_simulation_one_frame([RawInput::NONE, RawInput::NONE], Locale::En, &i18n);
        session.ui_flow.ingest_sim_events(&events);
        if session.render_state().current_round == 2
            && session.render_state().round_phase == kairos_sim::RoundPhase::Fighting
        {
            break;
        }
    }
    assert_eq!(session.render_state().current_round, 2);
    assert_eq!(session.render_state().round_phase, kairos_sim::RoundPhase::Fighting);
    assert_eq!(session.render_state().p1_rounds, 1);

    let mut st2 = session.runner.state.clone();
    st2.fighters[1].hp = 0;
    session.runner.reset_state(st2).expect("reset round 2 KO state");
    for _ in 0..240 {
        let events = session.step_simulation_one_frame([RawInput::NONE, RawInput::NONE], Locale::En, &i18n);
        session.ui_flow.ingest_sim_events(&events);
        if matches!(session.render_state().round_phase, kairos_sim::RoundPhase::MatchOver { .. }) {
            break;
        }
    }
    assert_eq!(
        session.render_state().round_phase,
        kairos_sim::RoundPhase::MatchOver { winner: Some(0) }
    );
    assert_eq!(session.render_state().p1_rounds, 2);

    // 6. Victory Summary must activate and release OS cursor grab (`is_menu_or_paused() == true`)
    let st_snap = session.render_state().clone();
    session.ui_flow.update_visuals(1.0 / 60.0, &st_snap, 1000.0, 1000.0);
    assert!(session.ui_flow.victory_active);
    assert!(session.ui_flow.is_menu_or_paused());

    // 7. Rematch resets rounds, timer, and clears victory state
    session.ui_flow.victory_cursor = 0;
    session.ui_flow.apply_nav_actions(&[NavAction::Confirm], &session.pack, "kuro", "kaze");
    let _ = session.apply_ui_actions(None, Locale::En, &i18n);
    assert_eq!(session.render_state().p1_rounds, 0);
    assert_eq!(session.render_state().p2_rounds, 0);
    assert_eq!(session.render_state().current_round, 1);
    assert!(!session.ui_flow.victory_active);

    // 8. Pause and exit back to MainMenu (`pause_cursor = 5`)
    session.ui_flow.apply_nav_actions(&[NavAction::Pause], &session.pack, "kuro", "kaze");
    if let AppScreen::InMatch { pause_cursor, .. } = &mut session.ui_flow.screen {
        *pause_cursor = 5;
    }
    session.ui_flow.apply_nav_actions(&[NavAction::Confirm], &session.pack, "kuro", "kaze");
    assert_eq!(session.ui_flow.screen, AppScreen::MainMenu);
}
