use kairos_math::Fix;
use kairos_mod::BaseModPack;
use kairos_sim::{GameState, MatchRules, RawInput, SimEventKind};

#[test]
fn base_roster_throws_command_grab_ex_and_super_are_loaded_and_deterministic() {
    let pack = BaseModPack::load_default().expect("mods/base must load");

    for fid in ["kuro", "kaze", "tetsuo", "vex"] {
        let fighter = pack.fighters.get(fid).expect("fighter exists");
        assert!(
            fighter.moves.len() <= kairos_sim::MAX_SIM_MOVES,
            "{fid} moves exceed MAX_SIM_MOVES"
        );
        assert!(
            fighter.triggers.len() <= kairos_sim::MAX_MOVE_TRIGGERS,
            "{fid} triggers exceed MAX_MOVE_TRIGGERS"
        );
        assert!(
            fighter.moves.iter().any(|m| m.kind == kairos_sim::MoveKind::Throw),
            "{fid} must have a Throw move"
        );
        assert!(
            fighter.moves.iter().any(|m| m.launcher && m.anti_air),
            "{fid} must have an anti-air launcher"
        );
        assert!(
            fighter.moves.iter().any(|m| m.ground_bounce),
            "{fid} must have a ground_bounce move"
        );
        assert!(
            fighter.moves.iter().any(|m| m.kairos_cost == 25),
            "{fid} must have a 25% EX special"
        );
        assert!(
            fighter.moves.iter().any(|m| m.kairos_cost == 100 && m.super_flash_frames >= 14),
            "{fid} must have a 100% Super with >=14f super flash"
        );
    }

    let cfg = pack.to_sim_config_for("tetsuo", "kuro").expect("tetsuo vs kuro config");
    let mut rules = MatchRules::standard_bo3();
    rules.intro_frames = 0;
    let mut a = GameState::new_match(&cfg, 4242, rules);
    let mut b = GameState::new_match(&cfg, 4242, rules);
    a.fighters[0].pos.x = Fix::lit("-0.45");
    a.fighters[1].pos.x = Fix::lit("0.45");
    b.fighters[0].pos.x = Fix::lit("-0.45");
    b.fighters[1].pos.x = Fix::lit("0.45");

    // Tetsuo Forward Dash + Throw performs untechable CommandGrab (titan_suplex)
    a.advance_frame(&cfg, [RawInput(RawInput::DASH | RawInput::MOVE_FORWARD), RawInput::NONE]);
    b.advance_frame(&cfg, [RawInput(RawInput::DASH | RawInput::MOVE_FORWARD), RawInput::NONE]);
    a.advance_frame(&cfg, [RawInput(RawInput::THROW), RawInput(RawInput::GUARD)]);
    b.advance_frame(&cfg, [RawInput(RawInput::THROW), RawInput(RawInput::GUARD)]);
    let mut saw_cmd_grab = false;
    for _ in 0..35 {
        let seq0 = a.events.total_emitted();
        a.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        b.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        if a.events.iter().any(|e| {
            e.seq >= seq0 && matches!(e.kind, SimEventKind::ThrowStarted { command_grab: true, .. })
        }) {
            saw_cmd_grab = true;
        }
    }
    assert!(
        saw_cmd_grab,
        "Tetsuo Dash+Throw must trigger CommandGrab; p0={:?} @ {:?}, p1={:?} @ {:?}, events={:?}",
        a.fighters[0].state,
        a.fighters[0].pos,
        a.fighters[1].state,
        a.fighters[1].pos,
        a.events.iter().map(|e| e.kind).collect::<Vec<_>>()
    );
    assert_eq!(a.blake3_hash(), b.blake3_hash());
}
