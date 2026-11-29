use std::path::PathBuf;

use kairos_app::i18n::{I18n, Locale};
use kairos_app::input_router::{InputRouter, NavAction};
use kairos_app::mode::SessionCoordinator;
use kairos_app::settings::ControlsConfig;
use kairos_app::ui_screens::{AppScreen, PendingLaunchMode};
use kairos_math::Fix;
use kairos_mod::BaseModPack;
use kairos_render::camera::ArenaCamera;
use kairos_sim::{FighterState, SimEventKind};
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
