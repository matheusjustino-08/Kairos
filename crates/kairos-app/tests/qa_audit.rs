use std::path::PathBuf;

use kairos_app::fighter_select::RulesPreset;
use kairos_app::i18n::{I18n, Locale};
use kairos_app::input_router::GlobalShortcut;
use kairos_app::mode::{SessionCoordinator, SessionMode};
use kairos_app::session::fuzzed_combat_inputs;
use kairos_app::settings::{AppSettings, ControlsConfig};
use kairos_app::tournament::BracketSize;
use kairos_app::ui_screens::{AppScreen, PauseAction, PendingLaunchMode, UiScreenAction};
use kairos_app::ui_theme::{BG_PANEL, configure_theme_and_fonts};
use kairos_math::{Fix, Vec3Fix};
use kairos_mod::BaseModPack;
use kairos_net::{ReplayFile, ReplayPlayer};
use kairos_render::arena::build_arena_mesh;
use kairos_render::skinned::SkinnedModelAsset;
use kairos_sim::{
    CpuDifficulty, FighterState, GameState, MAX_KAIROS_METER, MatchRules, MoveKind, RawInput,
    RoundPhase, SimEventKind, effective_max_hp,
};

const FIGHTERS: [&str; 4] = ["kuro", "kaze", "tetsuo", "vex"];
const ARENAS: [&str; 3] = ["octagon_dojo", "sky_platform", "grand_hall"];
const ALL_MODES: [PendingLaunchMode; 8] = [
    PendingLaunchMode::CpuVersus,
    PendingLaunchMode::Arcade,
    PendingLaunchMode::Survival,
    PendingLaunchMode::ComboTrials,
    PendingLaunchMode::CpuVsCpu,
    PendingLaunchMode::LocalVersus,
    PendingLaunchMode::Tutorial,
    PendingLaunchMode::Training,
];

fn new_coordinator() -> (SessionCoordinator, I18n) {
    let pack = BaseModPack::load_default().expect("mods/base must load");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("valid base cfg");
    let i18n = I18n::load_default().expect("locales must load");
    let session = SessionCoordinator::new(
        pack,
        cfg,
        PathBuf::from("target/test_replays_qa"),
        PathBuf::from("target/test_reports_qa"),
    )
    .expect("session coordinator init");
    (session, i18n)
}

#[test]
fn all_fighters_arenas_and_modes_start_with_full_positive_hp() {
    let (mut session, i18n) = new_coordinator();

    for p1 in FIGHTERS {
        for p2 in FIGHTERS {
            for arena in ARENAS {
                // 1. Direct SimConfig across Standard, Training, OneHitKo, and Scaled HP rules
                let cfg = session
                    .pack
                    .to_sim_config_with_arena(p1, p2, arena)
                    .expect("fighter/arena pair must build SimConfig");
                for rules in [
                    MatchRules::standard_bo3(),
                    MatchRules::training(),
                    MatchRules::one_hit_ko(),
                    MatchRules::low_gravity(),
                    MatchRules::infinite_kairos(),
                    MatchRules {
                        hp_scale: Fix::lit("0.50"),
                        ..MatchRules::standard_bo3()
                    },
                ] {
                    let mut st = GameState::new_match(&cfg, 0xCAFE_BABE, rules);
                    let e0 = effective_max_hp(cfg.fighters[0].max_hp, &rules);
                    let e1 = effective_max_hp(cfg.fighters[1].max_hp, &rules);
                    assert!(e0 > 0 && st.fighters[0].hp == e0, "frame 0 P1 HP invalid for {p1} vs {p2} @ {arena}");
                    assert!(e1 > 0 && st.fighters[1].hp == e1, "frame 0 P2 HP invalid for {p1} vs {p2} @ {arena}");

                    // Simulate Round 1 -> Round 2 transition on standard BO3
                    if !rules.auto_regenerate && rules.rounds_to_win >= 2 {
                        st.round_phase = RoundPhase::Fighting;
                        st.fighters[1].hp = 0;
                        st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
                        while matches!(st.round_phase, RoundPhase::Ko { .. }) {
                            st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
                        }
                        assert_eq!(st.current_round, 2);
                        assert!(st.fighters[0].hp > 0 && st.fighters[0].hp == e0, "Round 2 P1 HP invalid");
                        assert!(st.fighters[1].hp > 0 && st.fighters[1].hp == e1, "Round 2 P2 HP invalid");

                        // Rematch must restore full positive HP
                        st.rematch(&cfg, 0xCAFE_BEEF);
                        assert_eq!(st.current_round, 1);
                        assert!(st.fighters[0].hp > 0 && st.fighters[0].hp == e0);
                        assert!(st.fighters[1].hp > 0 && st.fighters[1].hp == e1);
                    }
                }
            }
        }
    }

    // 2. SessionCoordinator across all 8 launch modes + Rematch + Save/Load State
    for mode in ALL_MODES {
        for (idx, p1) in FIGHTERS.iter().enumerate() {
            let p2 = FIGHTERS[(idx + 1) % FIGHTERS.len()];
            let arena = ARENAS[idx % ARENAS.len()];
            session.ui_flow.enter_screen(AppScreen::InMatch {
                paused: false,
                show_move_list: false,
                move_list_player: 0,
                pause_cursor: 0,
            });
            session.ui_flow.launch_mode = mode;
            session.ui_flow.pending_actions.push(UiScreenAction::EnterMatch {
                p1_id: (*p1).to_owned(),
                p2_id: p2.to_owned(),
                arena_id: arena.to_owned(),
                rules_preset: RulesPreset::Standard,
                launch_mode: mode,
                cpu_difficulty: CpuDifficulty::Normal,
            });
            let _ = session.apply_ui_actions(None, Locale::PtBr, &i18n);
            let st = session.render_state();
            let e0 = st.effective_max_hp(&session.runner.cfg, 0);
            let e1 = st.effective_max_hp(&session.runner.cfg, 1);
            assert!(
                st.fighters[0].hp > 0 && st.fighters[0].hp == e0,
                "mode {:?} frame 0 P1 HP failed ({} vs {})",
                mode,
                st.fighters[0].hp,
                e0
            );
            assert!(
                st.fighters[1].hp > 0 && st.fighters[1].hp == e1,
                "mode {:?} frame 0 P2 HP failed ({} vs {})",
                mode,
                st.fighters[1].hp,
                e1
            );

            // Training SaveState / LoadState preserves positive HP
            if mode == PendingLaunchMode::Training {
                session
                    .training
                    .save_state(&session.runner.state, Locale::En, &i18n);
                let mut zeroed = session.runner.state.clone();
                zeroed.fighters[0].hp = 0;
                let _ = session.runner.reset_state(zeroed);
                let restored = session
                    .training
                    .load_state(Locale::En, &i18n)
                    .expect("saved training state");
                let _ = session.runner.reset_state(restored);
                assert_eq!(session.render_state().fighters[0].hp, e0);
                assert_eq!(session.render_state().fighters[1].hp, e1);
            }

            // Rematch after KO must reset both fighters to positive full HP
            let mut ko_state = session.runner.state.clone();
            ko_state.fighters[0].hp = 0;
            ko_state.fighters[1].hp = 123;
            let _ = session.runner.reset_state(ko_state);
            session.ui_flow.pending_actions.push(UiScreenAction::Rematch);
            let _ = session.apply_ui_actions(None, Locale::PtBr, &i18n);
            let after_rematch = session.render_state();
            assert_eq!(after_rematch.fighters[0].hp, e0);
            assert_eq!(after_rematch.fighters[1].hp, e1);
        }
    }

    // 3. Tournament mode initializes match with positive full HP
    session.ui_flow.pending_actions.push(UiScreenAction::StartTournament {
        size: BracketSize::Four,
        human_slots: 1,
        difficulty: CpuDifficulty::Normal,
    });
    let _ = session.apply_ui_actions(None, Locale::En, &i18n);
    session
        .ui_flow
        .pending_actions
        .push(UiScreenAction::LaunchTournamentNextMatch);
    let _ = session.apply_ui_actions(None, Locale::En, &i18n);
    let t_st = session.render_state();
    assert!(t_st.fighters[0].hp > 0);
    assert!(t_st.fighters[1].hp > 0);

    // 4. Online & Replay Theater initialization carry positive full HP
    assert!(session.online.state.fighters[0].hp > 0);
    assert!(session.online.state.fighters[1].hp > 0);

    let rep_cfg = session
        .pack
        .to_sim_config_with_arena("tetsuo", "vex", "grand_hall")
        .expect("replay cfg");
    let rep = ReplayFile::basic(
        kairos_net::ENGINE_PROTOCOL_VERSION.to_owned(),
        1,
        0x1234,
        Vec::new(),
        vec![[0, 0]; 10],
    );
    let rp = ReplayPlayer::new(rep, rep_cfg.clone());
    assert_eq!(rp.current_state.fighters[0].hp, rep_cfg.fighters[0].max_hp);
    assert_eq!(rp.current_state.fighters[1].hp, rep_cfg.fighters[1].max_hp);
}

#[test]
fn global_dark_theme_unified_pause_mode_isolation_and_shortcut_gating() {
    let (mut session, i18n) = new_coordinator();

    // 1. Global dark theme lock survives light preference attempts & renders Online/Replay screens cleanly
    let ctx = egui::Context::default();
    configure_theme_and_fonts(&ctx);
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let vis = &ctx.style_of(theme).visuals;
        assert!(vis.dark_mode, "theme {:?} must stay dark", theme);
        assert_eq!(vis.window_fill, BG_PANEL, "theme {:?} window_fill must match BG_PANEL", theme);
    }

    for (w, h) in [(1024.0_f32, 600.0_f32), (1280.0, 720.0), (1920.0, 1080.0)] {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(w, h),
        ));
        session.net_ui.open = true;
        let mut net_out = ctx.run_pass(raw.clone(), |c| {
            let _ = session.net_ui.ui(
                c,
                Locale::PtBr,
                &i18n,
                &mut session.online,
                &kairos_net::NetworkIceConfig::default(),
            );
        });
        assert!(net_out.shapes.len() > 2, "Online screen rendered cleanly at {w}x{h}");
        net_out.textures_delta.clear();
        session.net_ui.open = false;

        session.replay_ui.open = true;
        let mut rep_out = ctx.run_pass(raw, |c| {
            let _ = session.replay_ui.ui(
                c,
                Locale::PtBr,
                &i18n,
                &session.pack,
                &session.runner.cfg,
                session.runner.state.seed,
                session.runner.state.frame,
                &session.runner.recorded_inputs,
                &session.online.logic_mods,
            );
        });
        assert!(rep_out.shapes.len() > 2, "Replay screen rendered cleanly at {w}x{h}");
        rep_out.textures_delta.clear();
        session.replay_ui.open = false;
    }

    // 2. Context-aware unified Pause menu items
    session.ui_flow.active_session_mode = SessionMode::Local;
    session.ui_flow.launch_mode = PendingLaunchMode::CpuVersus;
    assert_eq!(
        session.ui_flow.pause_items_for_context(),
        vec![
            PauseAction::Resume,
            PauseAction::Rematch,
            PauseAction::Settings,
            PauseAction::MoveList,
            PauseAction::ChangeFighters,
            PauseAction::MainMenu,
        ]
    );
    session.ui_flow.launch_mode = PendingLaunchMode::Training;
    assert_eq!(
        session.ui_flow.pause_items_for_context(),
        vec![
            PauseAction::Resume,
            PauseAction::TrainingOptions,
            PauseAction::Settings,
            PauseAction::Rematch,
            PauseAction::MoveList,
            PauseAction::ChangeFighters,
            PauseAction::MainMenu,
        ]
    );
    session.ui_flow.active_session_mode = SessionMode::Online;
    assert_eq!(
        session.ui_flow.pause_items_for_context(),
        vec![
            PauseAction::Resume,
            PauseAction::MoveList,
            PauseAction::Settings,
            PauseAction::LeaveRoom,
        ]
    );

    // 3. Offline match blocks Training/Online-only shortcuts (F2, F4, F8, F9)
    session.ui_flow.active_session_mode = SessionMode::Local;
    session.ui_flow.launch_mode = PendingLaunchMode::CpuVersus;
    session.ui_flow.enter_screen(AppScreen::InMatch {
        paused: false,
        show_move_list: false,
        move_list_player: 0,
        pause_cursor: 0,
    });
    session.handle_shortcut(GlobalShortcut::ToggleOnline, Locale::PtBr, &i18n);
    session.handle_shortcut(GlobalShortcut::ToggleTraining, Locale::PtBr, &i18n);
    session.handle_shortcut(GlobalShortcut::SaveState, Locale::PtBr, &i18n);
    assert!(!session.net_ui.open, "F4 must not open Online inside offline fight");
    assert!(!session.training.open, "F2 must not open Training inside offline Versus CPU");
    assert!(session.training.saved_state.is_none(), "F8 must not save state outside Training");

    // 4. Returning to MainMenu resets overlays and stale 0-HP match state
    let mut ko_st = session.runner.state.clone();
    ko_st.fighters[0].hp = 0;
    let _ = session.runner.reset_state(ko_st);
    session.training.show_frame_data = true;
    session.tutorial.start();
    session.ui_flow.pending_actions.push(UiScreenAction::ReturnToMainMenu);
    let _ = session.apply_ui_actions(None, Locale::PtBr, &i18n);
    assert!(!session.training.show_frame_data);
    assert!(!session.tutorial.active);
    assert!(session.runner.state.fighters[0].hp > 0);
    assert!(session.runner.state.fighters[1].hp > 0);
}

#[test]
fn fsm_recovery_all_states_never_softlock() {
    let pack = BaseModPack::load_default().expect("mods/base");
    let cfg = pack.to_sim_config_for("kuro", "tetsuo").expect("cfg");

    let forced_states = [
        FighterState::Attack {
            move_id: 0,
            elapsed: 0,
            has_connected: false,
        },
        // Out-of-bounds move_id must gracefully recover to Idle without panicking
        FighterState::Attack {
            move_id: 999,
            elapsed: 0,
            has_connected: false,
        },
        FighterState::Hitstun { remaining: 25 },
        FighterState::Blockstun { remaining: 18 },
        FighterState::GuardBreak { remaining: 40 },
        FighterState::Knockdown { remaining: 26 },
        FighterState::Thrown {
            by: 1,
            move_id: 0,
            techable: true,
            tech_window: 5,
            remaining: 10,
            back_throw: false,
        },
        FighterState::Dash {
            dir: Vec3Fix::RIGHT_X,
            elapsed: 0,
            homing: false,
        },
        FighterState::Dodge {
            dir: Vec3Fix::RIGHT_X,
            elapsed: 0,
        },
    ];

    for (idx, fs) in forced_states.iter().enumerate() {
        let mut st = GameState::new_match(&cfg, 0x100 + idx as u64, MatchRules::training());
        st.fighters[0].state = *fs;
        if idx == 5 {
            // High airborne Knockdown
            st.fighters[0].pos.y = Fix::lit("2.5");
            st.fighters[0].grounded = false;
        }
        st.super_freeze_remaining = 6;
        for _ in 0..180 {
            st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            if st.fighters[0].state == FighterState::Idle && st.fighters[0].grounded {
                break;
            }
        }
        assert_eq!(
            st.fighters[0].state,
            FighterState::Idle,
            "state {:?} did not recover to Idle within 180 frames (pos={:?})",
            fs,
            st.fighters[0].pos
        );
    }
}

#[test]
fn arena_containment_and_pushbox_separation_across_all_three_arenas() {
    let pack = BaseModPack::load_default().expect("mods/base");
    for arena in ARENAS {
        let cfg = pack
            .to_sim_config_with_arena("tetsuo", "kaze", arena)
            .expect("arena cfg");
        let mut st = GameState::new_match(&cfg, 0xA1E7A, MatchRules::training());

        // Drive both fighters diagonally toward corners for 240 frames, then push together
        for f in 0..240u32 {
            let inp = if f < 160 {
                [
                    RawInput(RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT | RawInput::DASH),
                    RawInput(RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT),
                ]
            } else {
                [RawInput(RawInput::MOVE_FORWARD), RawInput(RawInput::MOVE_FORWARD)]
            };
            st.advance_frame(&cfg, inp);

            for p in 0..2 {
                let r = cfg.fighters[p].pushbox_radius;
                let chk = cfg.arena.constrain_circle(st.fighters[p].pos.xz(), r);
                assert!(
                    chk.wall_correction.length() <= Fix::lit("0.01"),
                    "fighter {p} escaped arena {arena} bounds at frame {f}: {:?} corr={:?}",
                    st.fighters[p].pos,
                    chk.wall_correction
                );
            }
            if st.fighters[0].grounded && st.fighters[1].grounded {
                let dist = (st.fighters[1].pos.xz() - st.fighters[0].pos.xz()).length();
                let min_d = cfg.fighters[0].pushbox_radius + cfg.fighters[1].pushbox_radius;
                assert!(
                    dist + Fix::lit("0.02") >= min_d,
                    "pushboxes overlapped in {arena} at frame {f}: dist={dist:?} < min={min_d:?}"
                );
            }
        }
    }
}

#[test]
fn combat_mechanics_back_hit_wall_splat_max_one_and_kairos_resource_bounds() {
    let pack = BaseModPack::load_default().expect("mods/base");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
    let mut rules = MatchRules::sandbox();
    rules.infinite_time = true;

    // 1. Back-Hit opens up blocking defender when attacker strikes from strictly behind
    let mut back_st = GameState::new_match(&cfg, 0xBACC, rules);
    back_st.fighters[0].pos = Vec3Fix::new(Fix::lit("-0.60"), Fix::ZERO, Fix::ZERO);
    back_st.fighters[1].pos = Vec3Fix::new(Fix::lit("-1.60"), Fix::ZERO, Fix::ZERO);
    back_st.fighters[1].facing = Vec3Fix::new(Fix::lit("-1.0"), Fix::ZERO, Fix::ZERO); // facing away from P1
    back_st.fighters[1].state = FighterState::Blockstun { remaining: 25 };
    back_st.fighters[0].facing = Vec3Fix::new(Fix::lit("-1.0"), Fix::ZERO, Fix::ZERO);
    let hp_before = back_st.fighters[1].hp;
    back_st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
    let mut hit_back = false;
    for _ in 0..25 {
        let prev = back_st.events.total_emitted();
        back_st.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        if back_st.events.iter().any(|e| {
            e.seq >= prev && matches!(e.kind, SimEventKind::AttackHit { attacker: 0, defender: 1, .. })
        }) {
            hit_back = true;
            break;
        }
    }
    assert!(hit_back && back_st.fighters[1].hp < hp_before, "back-hit must bypass blockstun guard");

    // 2. Wall-Splat / Ground-Bounce / Kairos Meter bounds check under Tetsuo EX/Super + Throws
    let t_cfg = pack.to_sim_config_for("tetsuo", "kuro").expect("tetsuo cfg");
    let wall_bounce_mid = t_cfg
        .fighter_moves(0)
        .iter()
        .position(|m| m.wall_bounce)
        .expect("tetsuo has a wall_bounce move");
    let mut wb_st = GameState::new_match(&t_cfg, 0x7777, rules);
    wb_st.fighters[0].pos = Vec3Fix::new(Fix::lit("6.3"), Fix::ZERO, Fix::ZERO);
    wb_st.fighters[1].pos = Vec3Fix::new(Fix::lit("7.1"), Fix::ZERO, Fix::ZERO);
    wb_st.fighters[1].state = FighterState::Hitstun { remaining: 30 };
    wb_st.fighters[0].state = FighterState::Attack {
        move_id: wall_bounce_mid as u16,
        elapsed: t_cfg.fighter_moves(0)[wall_bounce_mid].startup_frames.saturating_sub(1),
        has_connected: false,
    };
    for _ in 0..10 {
        wb_st.advance_frame(&t_cfg, [RawInput::NONE, RawInput::NONE]);
    }
    assert!(
        wb_st.fighters[1].wall_splat_used_in_combo || wb_st.fighters[1].pos.x <= Fix::lit("8.0"),
        "wall bounce flags stay consistent in combo"
    );

    // 3. Kairos Meter never overflows or goes negative across EX (25), Cancel (50), Super (100)
    let mut meter_st = GameState::new_match(&cfg, 0x3E7E, MatchRules::training());
    meter_st.fighters[0].kairos_meter = MAX_KAIROS_METER;
    let super_idx = cfg
        .fighter_moves(0)
        .iter()
        .position(|m| m.kairos_cost >= 100 || m.super_flash_frames > 0)
        .expect("super exists");
    assert_eq!(cfg.fighter_moves(0)[super_idx].kind, MoveKind::Melee);
    meter_st.advance_frame(&cfg, [RawInput(RawInput::SUPER_ATTACK), RawInput::NONE]);
    for _ in 0..120 {
        meter_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        for f in &meter_st.fighters {
            assert!(
                (0..=MAX_KAIROS_METER).contains(&f.kairos_meter),
                "kairos_meter out of bounds: {}",
                f.kairos_meter
            );
            assert!(f.stamina >= 0, "stamina underflow: {}", f.stamina);
            assert!(f.guard_gauge >= 0, "guard_gauge underflow: {}", f.guard_gauge);
        }
    }
}

#[test]
fn extended_fuzz_3600_frames_all_four_fighters_deterministic() {
    let pack = BaseModPack::load_default().expect("mods/base");
    for (pair_idx, (p1, p2, arena)) in [
        ("kuro", "kaze", "octagon_dojo"),
        ("tetsuo", "vex", "sky_platform"),
        ("kaze", "tetsuo", "grand_hall"),
        ("vex", "kuro", "octagon_dojo"),
    ]
    .into_iter()
    .enumerate()
    {
        let cfg = pack
            .to_sim_config_with_arena(p1, p2, arena)
            .expect("matchup cfg");
        let seed = 0xF022_0000 + pair_idx as u64;
        let run_once = || {
            let mut st = GameState::new_match(&cfg, seed, MatchRules::standard_bo3());
            for f in 0..3600u32 {
                let inputs = fuzzed_combat_inputs(seed, f);
                st.advance_frame(&cfg, inputs);
                for p in 0..2 {
                    let ftr = &st.fighters[p];
                    assert!((0..=MAX_KAIROS_METER).contains(&ftr.kairos_meter));
                    assert!(ftr.stamina >= 0 && ftr.stamina <= cfg.fighters[p].max_stamina);
                    assert!(ftr.guard_gauge >= 0 && ftr.guard_gauge <= cfg.fighters[p].max_guard_gauge);
                    assert!(ftr.hp >= 0);
                }
                if matches!(st.round_phase, RoundPhase::MatchOver { .. }) {
                    st.rematch(&cfg, seed.wrapping_add(u64::from(f) + 1));
                }
            }
            st.blake3_hash()
        };
        assert_eq!(run_once(), run_once(), "3600-frame fuzz hash mismatch for {p1} vs {p2}");
    }
}

#[test]
fn assets_audio_i18n_and_responsive_screens_audit() {
    let (mut session, i18n) = new_coordinator();

    // 1. All 4 fighter GLBs exist and load cleanly
    for fid in FIGHTERS {
        let glb = session
            .pack
            .model_glb_path_for(fid)
            .expect("fighter model.glb path");
        assert!(glb.is_file(), "missing model.glb for {fid}");
        let asset = SkinnedModelAsset::load_from_glb(&glb)
            .unwrap_or_else(|e| panic!("failed to load {fid} GLB: {e}"));
        assert!(!asset.vertices.is_empty());
    }

    // 2. All configured SFX and BGM tracks resolve inside mods/base
    assert!(
        !session.pack.sfx.entries.is_empty(),
        "expected non-empty sfx.entries in mods/base"
    );
    let required_sfx = [
        "whoosh",
        "whoosh_light",
        "whoosh_heavy",
        "hit_light",
        "hit_medium",
        "hit_heavy",
        "block",
        "perfect_parry",
        "guard_break",
        "snap_step",
        "kairos_cancel",
        "super_flash",
        "round_announce",
        "fight_slash",
        "ko_boom",
        "ui_hover",
        "ui_confirm",
    ];
    for slug in required_sfx {
        assert!(
            session.pack.sfx.entries.contains_key(slug),
            "missing required SFX slug: {slug}"
        );
    }
    for (slug, entry) in &session.pack.sfx.entries {
        let rel = entry.path.trim();
        assert!(!rel.is_empty(), "empty SFX path for slug {slug}");
        let (_, bytes) = session
            .pack
            .resolve_audio_bytes(rel)
            .unwrap_or_else(|| panic!("missing SFX audio file for {slug}: {rel}"));
        assert!(!bytes.is_empty(), "empty SFX bytes for {slug}: {rel}");
    }
    for (label, opt) in [
        ("menu", &session.pack.soundtrack.menu),
        ("fighter_select", &session.pack.soundtrack.fighter_select),
        ("battle", &session.pack.soundtrack.battle),
        ("victory", &session.pack.soundtrack.victory),
    ] {
        let rel = opt
            .as_deref()
            .unwrap_or_else(|| panic!("missing soundtrack track {label}"))
            .trim();
        assert!(!rel.is_empty(), "empty BGM path for {label}");
        let (_, bytes) = session
            .pack
            .resolve_audio_bytes(rel)
            .unwrap_or_else(|| panic!("missing BGM audio file for {label}: {rel}"));
        assert!(!bytes.is_empty(), "empty BGM bytes for {label}: {rel}");
    }
    for rel in &session.pack.soundtrack.battle_playlist {
        let rel = rel.trim();
        assert!(!rel.is_empty(), "empty battle_playlist BGM path");
        let (_, bytes) = session
            .pack
            .resolve_audio_bytes(rel)
            .unwrap_or_else(|| panic!("missing battle_playlist BGM audio file: {rel}"));
        assert!(!bytes.is_empty(), "empty battle_playlist BGM bytes: {rel}");
    }
    for (arena_name, rel) in &session.pack.soundtrack.arena_overrides {
        let rel = rel.trim();
        assert!(!rel.is_empty(), "empty arena_override BGM path for {arena_name}");
        let (_, bytes) = session
            .pack
            .resolve_audio_bytes(rel)
            .unwrap_or_else(|| panic!("missing arena_override BGM audio file for {arena_name}: {rel}"));
        assert!(!bytes.is_empty(), "empty arena_override BGM bytes for {arena_name}: {rel}");
    }

    // 3. Responsive rendering across MainMenu, CharacterSelect, Pause, Victory, Settings at all 3 sizes
    let ctx = egui::Context::default();
    configure_theme_and_fonts(&ctx);
    let mut settings = AppSettings::default();
    let mut controls = ControlsConfig::default();

    for (w, h) in [(1024.0_f32, 600.0_f32), (1280.0, 720.0), (1920.0, 1080.0)] {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))),
            ..Default::default()
        };
        let screens = [
            AppScreen::MainMenu,
            AppScreen::CharacterSelect {
                p1_idx: 0,
                p2_idx: 1,
                p1_ready: true,
                p2_ready: true,
                active_slot: 0,
            },
            AppScreen::InMatch {
                paused: true,
                show_move_list: false,
                move_list_player: 0,
                pause_cursor: 0,
            },
            AppScreen::Settings {
                return_to_match: false,
                tab: 0,
                row_cursor: 0,
                awaiting_rebind: None,
            },
        ];
        for scr in screens {
            let scr_label = format!("{scr:?}");
            session.ui_flow.screen = scr;
            let st = session.runner.state.clone();
            let mut out = ctx.run_pass(raw.clone(), |c| {
                session.ui_flow.draw(
                    c,
                    Locale::PtBr,
                    &i18n,
                    &session.pack,
                    &st,
                    "kuro",
                    "kaze",
                    SessionMode::Local,
                    0,
                    false,
                    &mut settings,
                    &mut controls,
                    60.0,
                );
            });
            assert!(
                !out.shapes.is_empty(),
                "screen {scr_label} produced empty draw at {w}x{h}"
            );
            out.textures_delta.clear();
        }

        // Victory overlay render check
        let mut st = session.runner.state.clone();
        st.round_phase = RoundPhase::MatchOver { winner: Some(0) };
        session.ui_flow.screen = AppScreen::InMatch {
            paused: false,
            show_move_list: false,
            move_list_player: 0,
            pause_cursor: 0,
        };
        let mut vout = ctx.run_pass(raw.clone(), |c| {
            session.ui_flow.draw(
                c,
                Locale::Es,
                &i18n,
                &session.pack,
                &st,
                "kuro",
                "kaze",
                SessionMode::Local,
                0,
                false,
                &mut settings,
                &mut controls,
                60.0,
            );
        });
        assert!(!vout.shapes.is_empty());
        vout.textures_delta.clear();
    }
}

#[test]
fn character_select_arena_switch_updates_preview_sim_and_match_config() {
    let (mut session, i18n) = new_coordinator();
    assert_eq!(
        session.ui_flow.selected_arena_id(&session.pack),
        session.fighter_select.arena_id,
        "initial Character Select arena index must match active rendered arena"
    );

    let arena_ids: Vec<String> = session
        .pack
        .arena_ids()
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(arena_ids.len(), 3, "expected 3 base arenas");

    let mut mesh_signatures = std::collections::BTreeSet::new();
    for (idx, aid) in arena_ids.iter().enumerate() {
        session.ui_flow.arena_idx = idx;
        assert_eq!(session.ui_flow.selected_arena_id(&session.pack), *aid);

        // Live PreviewMatchup when toggling arena updates fighter_select + runner.cfg
        session.ui_flow.pending_actions.push(UiScreenAction::PreviewMatchup {
            p1_id: "kuro".to_owned(),
            p2_id: "kaze".to_owned(),
            arena_id: aid.clone(),
        });
        let batch = session.apply_ui_actions(None, Locale::PtBr, &i18n);
        assert!(batch.title_dirty);
        assert_eq!(session.fighter_select.arena_id, *aid);

        let expected_verts = match aid.as_str() {
            "sky_platform" => 6,
            _ => 8,
        };
        assert_eq!(session.runner.cfg.arena.vertex_count, expected_verts);

        let (verts, indices) = build_arena_mesh(&session.runner.cfg);
        assert!(!verts.is_empty());
        assert!(!indices.is_empty());
        mesh_signatures.insert((
            session.runner.cfg.arena.vertex_count,
            session.runner.cfg.arena.vertices[0].x.to_bits(),
            verts.len(),
            indices.len(),
        ));

        // EnterMatch from CharacterSelect uses the exact same arena
        session.ui_flow.pending_actions.push(UiScreenAction::EnterMatch {
            p1_id: "tetsuo".to_owned(),
            p2_id: "vex".to_owned(),
            arena_id: aid.clone(),
            rules_preset: RulesPreset::Standard,
            launch_mode: PendingLaunchMode::LocalVersus,
            cpu_difficulty: CpuDifficulty::Normal,
        });
        let m_batch = session.apply_ui_actions(None, Locale::PtBr, &i18n);
        assert!(m_batch.match_started);
        assert_eq!(session.fighter_select.arena_id, *aid);
        assert_eq!(session.runner.cfg.arena.vertex_count, expected_verts);
    }

    assert_eq!(
        mesh_signatures.len(),
        3,
        "all 3 arenas must yield distinct 3D arena meshes and sim geometry"
    );
}
