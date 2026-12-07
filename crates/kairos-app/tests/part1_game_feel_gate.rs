use kairos_app::i18n::{I18n, Locale};
use kairos_app::input_router::InputRouter;
use kairos_app::settings::{ControlAction, ControlsConfig, InputBinding};
use kairos_math::Fix;
use kairos_mod::BaseModPack;
use kairos_render::camera::{ArenaCamera, CameraMode, RenderInterp, vec3_fix_to_glam};
use kairos_sim::{
    CpuController, CpuDifficulty, CpuIntent, FighterState, GameState, RawInput, SimEventKind,
};
use winit::event::{ElementState, MouseButton};
use winit::keyboard::KeyCode;

#[test]
fn gate_1_anti_flight_air_dash_max_one_per_jump_and_zero_height_gain() {
    let pack = BaseModPack::load_default().expect("mods/base");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");

    // Baseline pure jump height
    let mut base = GameState::new(&cfg);
    base.advance_frame(&cfg, [RawInput(RawInput::JUMP), RawInput::NONE]);
    let mut baseline_peak_y = base.fighters[0].pos.y;
    for _ in 0..80 {
        base.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        baseline_peak_y = baseline_peak_y.max(base.fighters[0].pos.y);
    }

    // Now jump and spam Shift (DASH) for 120 frames in the air
    let mut state = GameState::new(&cfg);
    state.advance_frame(&cfg, [RawInput(RawInput::JUMP), RawInput::NONE]);
    assert!(!state.fighters[0].grounded);

    let mut air_dash_count = 0usize;
    let mut peak_with_dash_y = state.fighters[0].pos.y;
    let mut touched_ground = false;
    for frame in 0..120u32 {
        let press = if frame % 2 == 0 {
            RawInput(RawInput::DASH | RawInput::MOVE_RIGHT)
        } else {
            RawInput(RawInput::MOVE_RIGHT)
        };
        let was_grounded = state.fighters[0].grounded;
        let prev_events = state.events.iter().count();
        state.advance_frame(&cfg, [press, RawInput::NONE]);
        if !was_grounded {
            assert!(
                state.fighters[0].air_dashes_used <= 1,
                "air_dashes_used must never exceed 1 while airborne"
            );
            for evt in state.events.iter().skip(prev_events) {
                if matches!(evt.kind, SimEventKind::DashStarted { player: 0, .. }) {
                    air_dash_count += 1;
                }
            }
        }
        peak_with_dash_y = peak_with_dash_y.max(state.fighters[0].pos.y);
        if frame > 5 && state.fighters[0].grounded {
            touched_ground = true;
            assert_eq!(state.fighters[0].pos.y, Fix::ZERO);
            assert_eq!(
                state.fighters[0].air_dashes_used, 0,
                "air_dashes_used must reset cleanly on ground contact"
            );
            break;
        }
    }

    assert!(
        air_dash_count <= 1,
        "at most 1 Air Snap-Step allowed per jump, got {air_dash_count}"
    );
    assert!(
        peak_with_dash_y <= baseline_peak_y + Fix::lit("0.01"),
        "air dash must gain zero vertical height: dash_peak={peak_with_dash_y}, base_peak={baseline_peak_y}"
    );
    assert!(touched_ground, "fighter must return to ground within 120 frames");
}

#[test]
fn gate_2_full_three_hit_lmb_combo_connects_from_engagement_distance() {
    let pack = BaseModPack::load_default().expect("mods/base");
    for (p1, p2) in [("kuro", "kaze"), ("kaze", "kuro")] {
        let cfg = pack.to_sim_config_for(p1, p2).expect("cfg");
        let mut state = GameState::new(&cfg);
        state.fighters[0].pos.x = Fix::lit("-0.55");
        state.fighters[1].pos.x = Fix::lit("0.55");

        let mut hit_count = 0usize;
        let mut last_seq = 0u32;
        let mut need_press = true;
        for step in 0..90u32 {
            let inp = if need_press {
                need_press = false;
                RawInput(RawInput::ATTACK_LIGHT | RawInput::MOVE_FORWARD)
            } else {
                RawInput(RawInput::MOVE_FORWARD)
            };
            state.advance_frame(&cfg, [inp, RawInput::NONE]);
            for evt in state.events.iter() {
                if evt.seq > last_seq {
                    last_seq = evt.seq;
                    if matches!(evt.kind, SimEventKind::AttackHit { attacker: 0, .. }) {
                        hit_count += 1;
                        if hit_count < 3 {
                            need_press = true;
                        }
                    }
                }
            }
            if hit_count >= 3 {
                break;
            }
            let _ = step;
        }

        assert!(
            hit_count >= 3 && state.match_stats[0].max_combo >= 3,
            "{p1} LMB->LMB->LMB full 3-hit combo must connect (hits={hit_count}, max_combo={})",
            state.match_stats[0].max_combo
        );
    }
}

#[test]
fn gate_3_input_buffer_fires_next_hit_when_pressed_during_hitstop() {
    let pack = BaseModPack::load_default().expect("mods/base");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
    let mut state = GameState::new(&cfg);
    state.fighters[0].pos.x = Fix::lit("-0.45");
    state.fighters[1].pos.x = Fix::lit("0.45");

    // Start Hit 1 (jab)
    state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
    let mut entered_hitstop = false;
    for _ in 0..12 {
        state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        if state.hitstop_remaining > 0 {
            entered_hitstop = true;
            break;
        }
    }
    assert!(entered_hitstop, "Hit 1 must trigger hitstop");

    // Press Hit 2 strictly DURING hitstop, then release all buttons
    state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
    let mut combo_hit_2_started = false;
    for _ in 0..20 {
        state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        if matches!(
            state.fighters[0].state,
            FighterState::Attack { move_id, .. } if move_id != 0
        ) {
            combo_hit_2_started = true;
            break;
        }
    }
    assert!(
        combo_hit_2_started,
        "LMB buffered during hitstop must trigger Hit 2 automatically once hitstop ends"
    );
}

#[test]
fn gate_4_streamlined_controls_map_and_trigger_exact_actions() {
    let controls = ControlsConfig::default();
    assert_eq!(controls.bindings.len(), 13);
    for legacy in [KeyCode::KeyZ, KeyCode::KeyX, KeyCode::KeyC, KeyCode::KeyV] {
        let legacy_bind = InputBinding::from_key_code(legacy).unwrap();
        assert!(
            !controls.bindings.values().any(|b| b == &legacy_bind),
            "redundant legacy key {:?} must not appear in defaults",
            legacy
        );
    }

    assert_eq!(controls.binding_for(ControlAction::AttackLight), Some(&InputBinding::Mouse("Left".into())));
    assert_eq!(controls.binding_for(ControlAction::Guard), Some(&InputBinding::Mouse("Right".into())));
    assert_eq!(controls.binding_for(ControlAction::SkillGuardBreak), Some(&InputBinding::Key("KeyF".into())));
    assert_eq!(controls.binding_for(ControlAction::SkillProjectile), Some(&InputBinding::Key("KeyE".into())));
    assert_eq!(controls.binding_for(ControlAction::KairosCancel), Some(&InputBinding::Key("KeyQ".into())));
    assert_eq!(controls.binding_for(ControlAction::Throw), Some(&InputBinding::Key("KeyG".into())));
    assert_eq!(controls.binding_for(ControlAction::Dash), Some(&InputBinding::Key("ShiftLeft".into())));
    assert_eq!(controls.binding_for(ControlAction::Jump), Some(&InputBinding::Key("Space".into())));
    assert_eq!(controls.binding_for(ControlAction::LockOnToggle), Some(&InputBinding::Key("Tab".into())));

    let mut router = InputRouter::new();
    router.handle_mouse_button(MouseButton::Left, ElementState::Pressed, &controls, true);
    router.handle_mouse_button(MouseButton::Right, ElementState::Pressed, &controls, true);
    router.handle_key_with_mode(KeyCode::KeyF, ElementState::Pressed, false, false);
    router.handle_key_with_mode(KeyCode::KeyE, ElementState::Pressed, false, false);
    router.handle_key_with_mode(KeyCode::KeyQ, ElementState::Pressed, false, false);
    router.handle_key_with_mode(KeyCode::ShiftLeft, ElementState::Pressed, false, false);
    router.handle_key_with_mode(KeyCode::Space, ElementState::Pressed, false, false);
    let was_locked = router.lock_on_active;
    router.handle_key_with_mode(KeyCode::Tab, ElementState::Pressed, false, false);
    assert_ne!(router.lock_on_active, was_locked, "Tab must toggle Soft Lock-on / Free 360");

    let [p1, _] = router.sample_inputs_with_controls(&controls);
    assert!(p1.has(RawInput::ATTACK_LIGHT));
    assert!(p1.has(RawInput::GUARD));
    assert!(p1.has(RawInput::ATTACK_GUARD_BREAK));
    assert!(p1.has(RawInput::ATTACK_PROJECTILE));
    assert!(p1.has(RawInput::KAIROS_CANCEL));
    assert!(p1.has(RawInput::DASH));
    assert!(p1.has(RawInput::JUMP));
}

#[test]
fn gate_5_camera_cross_up_never_jumps_more_than_15_degrees_in_one_frame() {
    let pack = BaseModPack::load_default().expect("mods/base");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
    let mut state = GameState::new(&cfg);
    state.fighters[0].pos.x = Fix::lit("-1.8");
    state.fighters[1].pos.x = Fix::ZERO;
    state.fighters[1].pos.z = Fix::lit("0.20");

    let mut router = InputRouter::new();
    router.reset_camera_for_match(&state, 0);
    let mut cam = ArenaCamera::default();
    let dt = 1.0_f32 / 60.0;
    let mut prev_yaw = router.camera_yaw_deg();

    // Run P1 cleanly past P2 through dist < 1.1m cross-up zone
    for step in 0..80 {
        state.fighters[0].pos.x = Fix::lit("-1.8") + Fix::lit("0.045") * Fix::from_num(step);
        state.frame = step as u32;
        router.apply_lock_on_follow(&state, 0, dt);
        let interp = RenderInterp {
            alpha: 1.0,
            fighter_pos: [
                vec3_fix_to_glam(state.fighters[0].pos),
                vec3_fix_to_glam(state.fighters[1].pos),
            ],
            fighter_yaw: [0.0, std::f32::consts::PI],
        };
        cam.mode = CameraMode::BehindShoulder { player_index: 0 };
        cam.world_yaw_rad = Some(router.camera_yaw_deg().to_radians());
        cam.world_pitch_rad = router.camera_pitch_deg().to_radians();
        cam.lock_on_assist = router.lock_on_active;
        let (_, eye) = cam.update_and_view_proj_interpolated(
            &state,
            interp,
            16.0 / 9.0,
            dt,
        );
        assert!(eye.y >= 0.60, "camera clipped into floor at y={}", eye.y);

        let cur_yaw = router.camera_yaw_deg();
        let mut delta = (cur_yaw - prev_yaw).rem_euclid(360.0);
        if delta > 180.0 {
            delta -= 360.0;
        }
        assert!(
            delta.abs() <= 15.0,
            "camera jumped {:.2}° in a single frame during cross-up",
            delta.abs()
        );
        prev_yaw = cur_yaw;
    }
}

#[test]
fn gate_6_cpu_controller_honors_intent_commitment_and_determinism() {
    let pack = BaseModPack::load_default().expect("mods/base");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
    let _ = I18n::load_default().expect("locales");
    let _ = Locale::En;

    let run = || {
        let mut state = GameState::new_with_seed(&cfg, 0xFACE_2026);
        let mut cpu0 = CpuController::new(0, CpuDifficulty::Normal, true);
        let mut cpu1 = CpuController::new(1, CpuDifficulty::Hard, false);
        let mut non_reactive_flips = 0usize;
        let mut last_intent = cpu0.intent;
        let mut streak = 0u16;
        let mut short_non_reactive_flips = 0usize;
        let mut last_kuro_proj_frame: Option<u32> = None;

        for f in 0..600u32 {
            let i0 = cpu0.decide_input(&state, &cfg);
            let i1 = cpu1.decide_input(&state, &cfg);
            if cpu0.intent != last_intent {
                if streak > 0
                    && streak < 15
                    && !matches!(last_intent, CpuIntent::GuardHold | CpuIntent::ComboAttempt)
                    && !matches!(cpu0.intent, CpuIntent::GuardHold | CpuIntent::ComboAttempt)
                {
                    short_non_reactive_flips += 1;
                }
                non_reactive_flips += 1;
                last_intent = cpu0.intent;
                streak = 1;
            } else {
                streak += 1;
            }

            if i0.has(RawInput::ATTACK_PROJECTILE) {
                if let Some(prev_f) = last_kuro_proj_frame {
                    assert!(
                        f - prev_f >= 90,
                        "CPU threw consecutive projectiles only {} frames apart",
                        f - prev_f
                    );
                }
                last_kuro_proj_frame = Some(f);
            }
            state.advance_frame(&cfg, [i0, i1]);
        }
        assert!(non_reactive_flips > 0);
        assert_eq!(
            short_non_reactive_flips, 0,
            "CPU must commit non-reactive movement/pause intents for >=15 frames"
        );
        state.blake3_hash()
    };

    let h1 = run();
    let h2 = run();
    assert_eq!(h1, h2, "CpuController vs CpuController must be 100% deterministic");
}

#[test]
fn gate_7_cancel_tree_frame_advantage_and_kuro_kaze_identity() {
    use kairos_app::training::TrainingState;

    let pack = BaseModPack::load_default().expect("mods/base");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");

    // 1. Practical identity separation between Kuro (heavier zoner/reach) and Kaze (faster rushdown)
    assert!(
        cfg.movesets[1].moves[0].startup_frames < cfg.movesets[0].moves[0].startup_frames,
        "Kaze light must start up faster than Kuro"
    );
    assert!(cfg.fighters[1].dash_duration_frames < cfg.fighters[0].dash_duration_frames);
    assert!(cfg.fighters[0].max_hp > cfg.fighters[1].max_hp);
    assert!(cfg.movesets[0].moves[0].damage > cfg.movesets[1].moves[0].damage);

    // 2. Kuro Hit 1 is positive on hit (+4) and strictly safe on block (-1)
    let measure_adv = |p1: &str, p2: &str, guard_after_preblock: bool| -> i32 {
        let mcfg = pack.to_sim_config_for(p1, p2).expect("cfg");
        let mut st = GameState::new(&mcfg);
        st.fighters[0].pos.x = Fix::lit("-0.42");
        st.fighters[1].pos.x = Fix::lit("0.42");
        let mut tr = TrainingState::new();
        if guard_after_preblock {
            for _ in 0..7 {
                st.advance_frame(&mcfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
            }
        }
        let p2_in = if guard_after_preblock {
            RawInput(RawInput::GUARD)
        } else {
            RawInput::NONE
        };
        st.advance_frame(&mcfg, [RawInput(RawInput::ATTACK_LIGHT), p2_in]);
        for _ in 0..30 {
            st.advance_frame(&mcfg, [RawInput::NONE, p2_in]);
            tr.observe_frame(&st, &mcfg);
        }
        tr.last_frame_advantage_p1
    };

    let kuro_hit = measure_adv("kuro", "kaze", false);
    let kuro_blk = measure_adv("kuro", "kaze", true);
    let kaze_hit = measure_adv("kaze", "kuro", false);
    let kaze_blk = measure_adv("kaze", "kuro", true);
    assert!(kuro_hit >= 3 && kuro_hit <= 5, "Kuro Hit 1 on hit expected +3..+5, got {kuro_hit}");
    assert!((-2..=-1).contains(&kuro_blk), "Kuro Hit 1 on block expected -1..-2, got {kuro_blk}");
    assert!(kaze_hit >= 3 && kaze_hit <= 5, "Kaze Hit 1 on hit expected +3..+5, got {kaze_hit}");
    assert!((-2..=-1).contains(&kaze_blk), "Kaze Hit 1 on block expected -1..-2, got {kaze_blk}");

    // 3. Perfect Parry grants >= +6/+7 frames immediate advantage to the defender
    let mut parry_st = GameState::new(&cfg);
    parry_st.fighters[0].pos.x = Fix::lit("-0.42");
    parry_st.fighters[1].pos.x = Fix::lit("0.42");
    // Kuro jab startup is 6f; Kaze raises Guard on frame 4 (2f before impact -> guard_frames = 3 <= 5)
    parry_st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
    for _ in 0..3 {
        parry_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
    }
    for _ in 0..5 {
        parry_st.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
    }
    while parry_st.hitstop_remaining > 0 {
        parry_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
    }
    let rem_atk = TrainingState::remaining_action_frames(&parry_st.fighters[0], &cfg, 0);
    assert!(
        rem_atk >= 6,
        "Perfect Parry must lock parried attacker in >=6 recovery frames (rem={rem_atk})"
    );
    // Kaze punishes cleanly with 4f jab before Kuro recovers
    parry_st.advance_frame(&cfg, [RawInput(RawInput::GUARD), RawInput(RawInput::ATTACK_LIGHT)]);
    for _ in 0..6 {
        parry_st.advance_frame(&cfg, [RawInput(RawInput::GUARD), RawInput::NONE]);
    }
    assert!(
        parry_st.fighters[0].hp < cfg.fighters[0].max_hp,
        "Perfect Parry punish must hit before attacker can guard"
    );

    // 4. Cancel route Hit 1 -> Hit 2 -> Special (E) connects on Kuro
    let mut cancel_st = GameState::new(&cfg);
    cancel_st.fighters[0].pos.x = Fix::lit("-0.42");
    cancel_st.fighters[1].pos.x = Fix::lit("0.42");
    cancel_st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
    for _ in 0..8 {
        cancel_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
    }
    cancel_st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
    for _ in 0..14 {
        cancel_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
    }
    cancel_st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_PROJECTILE), RawInput::NONE]);
    let mut saw_special = false;
    for _ in 0..20 {
        cancel_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        if cancel_st
            .events
            .iter()
            .any(|e| matches!(e.kind, SimEventKind::ProjectileSpawned { owner: 0, .. }))
        {
            saw_special = true;
            break;
        }
    }
    assert!(saw_special, "Hit 1 -> Hit 2 -> Special (E) must fire cleanly on Kuro");
}
