#![forbid(unsafe_code)]
//! Deterministic 60Hz 3D Arena Fighter simulation for KAIROS.
//!
//! Strictly forbids `f32`/`f64`, `std::time`, `HashMap`, non-deterministic RNG,
//! and any rendering/window/audio/mod-loading dependencies.

pub mod ai;
pub mod arena;
pub mod input;
pub mod script;
pub mod sim;
pub mod state;

pub use ai::{CpuController, CpuDifficulty, CpuFsmState, CpuIntent, CpuProfile};
pub use arena::{Arena2D, ArenaContact, ArenaError, EdgeProp, MAX_ARENA_VERTS};
pub use input::{
    BUFFER_TOLERANCE_FRAMES, CleanInput, INPUT_BUFFER_CAPACITY, InputBuffer, RawInput,
    TriggerButton,
};
pub use script::{NoopScriptHost, SimHook, SimScriptHost};
pub use state::{
    CUSTOM_DATA_BYTES, Fighter, FighterMatchStats, FighterMoveSet, FighterSimStats, FighterState,
    GameState, KAIROS_CANCEL_COST_MAIN, KAIROS_CANCEL_COST_STEP, KairosCancelKind,
    MAX_KAIROS_METER, MAX_MOVE_FRAMES, MAX_MOVE_TRIGGERS, MAX_PROJECTILES, MAX_SIM_MOVES,
    MOVE_TAG_LEN, MatchRules, MoveKind, MoveTrigger, PERFECT_PARRY_WINDOW_FRAMES, Projectile,
    RoundPhase, SIM_EVENT_CAPACITY, SimEvent, SimEventKind, SimEventQueue, SimMoveData,
    TriggerContext, effective_max_hp,
};

/// Immutable match configuration constructed from mod data before running simulation frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimConfig {
    pub arena: Arena2D,
    pub fighters: [FighterSimStats; 2],
    pub movesets: [FighterMoveSet; 2],
}

impl SimConfig {
    pub fn from_matchup(
        arena: Arena2D,
        fighters: [FighterSimStats; 2],
        movesets: [FighterMoveSet; 2],
    ) -> Self {
        Self {
            arena,
            fighters,
            movesets,
        }
    }

    /// Convenience builder mirroring one moveset across both players using default triggers.
    pub fn from_parts(
        arena: Arena2D,
        fighters: [FighterSimStats; 2],
        moves: Vec<SimMoveData>,
    ) -> Self {
        let moveset = FighterMoveSet::with_default_triggers(moves);
        Self {
            arena,
            fighters,
            movesets: [moveset.clone(), moveset],
        }
    }

    #[inline]
    pub fn fighter_moveset(&self, player: usize) -> &FighterMoveSet {
        &self.movesets[player.min(1)]
    }

    #[inline]
    pub fn fighter_moves(&self, player: usize) -> &[SimMoveData] {
        &self.fighter_moveset(player).moves
    }

    #[inline]
    pub fn fighter_move(&self, player: usize, move_id: u16) -> Option<&SimMoveData> {
        self.fighter_moves(player).get(move_id as usize)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use kairos_math::{Fix, Vec2Fix, Vec3Fix};

    pub(crate) fn fixture_config() -> SimConfig {
        let verts = [
            (Vec2Fix::new(Fix::lit("8.0"), Fix::lit("3.5")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("3.5"), Fix::lit("8.0")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("-3.5"), Fix::lit("8.0")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("-8.0"), Fix::lit("3.5")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("-8.0"), Fix::lit("-3.5")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("-3.5"), Fix::lit("-8.0")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("3.5"), Fix::lit("-8.0")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("8.0"), Fix::lit("-3.5")), EdgeProp::WallSplat),
        ];
        let arena = Arena2D::from_vertices(
            &verts,
            Vec2Fix::new(Fix::lit("-1.25"), Fix::ZERO),
            Vec2Fix::new(Fix::lit("1.25"), Fix::ZERO),
        )
        .expect("valid octagon arena");

        let stats = FighterSimStats {
            max_hp: 1000,
            max_stamina: 1000,
            stamina_regen_per_frame: 3,
            max_guard_gauge: 500,
            guard_regen_per_frame: 2,
            guard_break_stun_frames: 45,
            run_speed: Fix::lit("0.095"),
            jump_velocity: Fix::lit("0.22"),
            gravity: Fix::lit("0.015"),
            air_drift_accel: Fix::lit("0.012"),
            max_air_horizontal_speed: Fix::lit("0.095"),
            dash_speed: Fix::lit("0.22"),
            dash_duration_frames: 12,
            dash_cancel_frame: 4,
            dash_stamina_cost: 150,
            dodge_duration_frames: 18,
            dodge_invuln_frames: 10,
            dodge_speed: Fix::lit("0.14"),
            dodge_stamina_cost: 120,
            substitution_stamina_cost: 450,
            pushbox_radius: Fix::lit("0.35"),
            pushbox_height: Fix::lit("1.80"),
            hurtbox_radius: Fix::lit("0.28"),
            hurtbox_bottom_y: Fix::lit("0.10"),
            hurtbox_top_y: Fix::lit("1.75"),
        };

        let mut root_motion = [Vec3Fix::ZERO; MAX_MOVE_FRAMES];
        for item in root_motion.iter_mut().take(6) {
            item.x = Fix::lit("0.03");
        }

        let jab = SimMoveData {
            kind: MoveKind::Melee,
            air_ok: true,
            tracking_frames: 2,
            cancel_into_dash_on_hit: true,
            startup_frames: 7,
            active_frames: 3,
            recovery_frames: 12,
            damage: 80,
            chip_damage: 10,
            guard_damage: 180,
            stamina_cost: 0,
            hitstop_frames: 6,
            hitstun_frames: 18,
            blockstun_frames: 10,
            pushback_on_hit: Fix::lit("0.45"),
            pushback_on_block: Fix::lit("0.35"),
            launch_vel_y: Fix::ZERO,
            hitbox_radius: Fix::lit("0.18"),
            hitbox_a: Vec3Fix::new(Fix::lit("0.25"), Fix::lit("1.35"), Fix::ZERO),
            hitbox_b: Vec3Fix::new(Fix::lit("1.20"), Fix::lit("1.40"), Fix::ZERO),
            projectile_speed: Fix::ZERO,
            projectile_radius: Fix::ZERO,
            projectile_lifetime_frames: 0,
            projectile_spawn_offset: Vec3Fix::ZERO,
            root_motion,
            root_motion_len: 22,
            anim_tag: SimMoveData::encode_anim_tag("jab"),
            ..SimMoveData::default()
        };

        let energy_blast = SimMoveData {
            kind: MoveKind::Projectile,
            air_ok: true,
            tracking_frames: 5,
            cancel_into_dash_on_hit: false,
            startup_frames: 10,
            active_frames: 2,
            recovery_frames: 14,
            damage: 95,
            chip_damage: 15,
            guard_damage: 160,
            stamina_cost: 200,
            hitstop_frames: 4,
            hitstun_frames: 16,
            blockstun_frames: 10,
            pushback_on_hit: Fix::lit("0.55"),
            pushback_on_block: Fix::lit("0.40"),
            launch_vel_y: Fix::ZERO,
            hitbox_radius: Fix::ZERO,
            hitbox_a: Vec3Fix::ZERO,
            hitbox_b: Vec3Fix::ZERO,
            projectile_speed: Fix::lit("0.30"),
            projectile_radius: Fix::lit("0.22"),
            projectile_lifetime_frames: 90,
            projectile_spawn_offset: Vec3Fix::new(Fix::lit("0.75"), Fix::lit("1.25"), Fix::ZERO),
            root_motion: [Vec3Fix::ZERO; MAX_MOVE_FRAMES],
            root_motion_len: 0,
            anim_tag: SimMoveData::encode_anim_tag("energy_blast"),
            ..SimMoveData::default()
        };

        SimConfig::from_parts(arena, [stats, stats], vec![jab, energy_blast])
    }

    #[test]
    fn free_360_movement_and_jump_air_combat() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);

        // Diagonal 360 run (FORWARD + RIGHT) moves in both X and Z and faces movement dir.
        for _ in 0..8 {
            state.advance_frame(
                &cfg,
                [
                    RawInput(RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT),
                    RawInput::NONE,
                ],
            );
        }
        assert!(state.fighters[0].pos.x > Fix::lit("-1.25"));
        assert!(state.fighters[0].pos.z > Fix::ZERO);
        assert_eq!(state.fighters[0].state, FighterState::Run);

        // Jump launches upward and allows airborne attack before gravity lands fighter.
        state.advance_frame(&cfg, [RawInput(RawInput::JUMP), RawInput::NONE]);
        assert!(!state.fighters[0].grounded);
        assert!(state.fighters[0].pos.y > Fix::ZERO);

        state.advance_frame(
            &cfg,
            [
                RawInput(RawInput::ATTACK_LIGHT | RawInput::MOVE_RIGHT),
                RawInput::NONE,
            ],
        );
        assert!(matches!(state.fighters[0].state, FighterState::Attack { .. }));
        assert!(state.fighters[0].pos.y > Fix::ZERO);

        for _ in 0..45 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert!(state.fighters[0].grounded);
        assert_eq!(state.fighters[0].pos.y, Fix::ZERO);
    }

    #[test]
    fn dash_consumes_stamina_cancels_into_attack_and_respects_resource_cap() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);
        let initial_stamina = state.fighters[0].stamina;

        // Homing dash (no directional input) closes distance along lock_dir.
        state.advance_frame(&cfg, [RawInput(RawInput::DASH), RawInput::NONE]);
        assert!(matches!(
            state.fighters[0].state,
            FighterState::Dash { homing: true, .. }
        ));
        assert_eq!(
            state.fighters[0].stamina,
            initial_stamina - cfg.fighters[0].dash_stamina_cost
        );

        // Advance to dash_cancel_frame and cancel directly into light melee attack.
        for _ in 0..cfg.fighters[0].dash_cancel_frame {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        assert!(matches!(
            state.fighters[0].state,
            FighterState::Attack { move_id: 0, .. }
        ));
    }

    #[test]
    fn guard_gauge_breaks_under_pressure_and_dodge_evades() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);
        state.fighters[0].pos.x = Fix::lit("-0.35");
        state.fighters[1].pos.x = Fix::lit("0.55");
        state.fighters[1].guard_gauge = 150; // lower than jab guard_damage (180)

        state.advance_frame(
            &cfg,
            [RawInput(RawInput::ATTACK_LIGHT), RawInput(RawInput::GUARD)],
        );
        for _ in 0..10 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        }

        assert!(matches!(
            state.fighters[1].state,
            FighterState::GuardBreak { .. }
        ));
        assert_eq!(state.fighters[1].guard_gauge, 0);
        assert!(
            state
                .events
                .iter()
                .any(|e| matches!(e.kind, SimEventKind::GuardBroken { player: 1 }))
        );

        // Dodge grants temporary invulnerability frames then leaves punishable recovery.
        let mut dodge_state = GameState::new(&cfg);
        dodge_state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::DODGE)]);
        assert!(dodge_state.fighters[1].is_invulnerable(&cfg.fighters[1]));
        for _ in 0..cfg.fighters[1].dodge_invuln_frames {
            dodge_state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert!(!dodge_state.fighters[1].is_invulnerable(&cfg.fighters[1]));
        assert!(matches!(
            dodge_state.fighters[1].state,
            FighterState::Dodge { .. }
        ));
    }

    #[test]
    fn lateral_evade_beats_post_startup_tracking_lock() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);
        state.fighters[0].pos.x = Fix::lit("-0.50");
        state.fighters[1].pos.x = Fix::lit("0.55");

        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        // Wait past tracking_frames (2), then P2 dodges sideways cleanly.
        state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        for _ in 0..8 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::MOVE_RIGHT | RawInput::DASH)]);
        }
        assert_eq!(state.fighters[1].hp, cfg.fighters[1].max_hp);
    }

    #[test]
    fn projectile_3d_spawns_clashes_and_hits_cleanly() {
        let cfg = fixture_config();
        let mut hit_state = GameState::new(&cfg);
        hit_state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_PROJECTILE), RawInput::NONE]);
        for _ in 0..25 {
            hit_state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert_eq!(
            hit_state.fighters[1].hp,
            cfg.fighters[1].max_hp - cfg.movesets[0].moves[1].damage
        );

        // Symmetrical shots clash mid-arena
        let mut clash_state = GameState::new(&cfg);
        clash_state.advance_frame(
            &cfg,
            [
                RawInput(RawInput::ATTACK_PROJECTILE),
                RawInput(RawInput::ATTACK_PROJECTILE),
            ],
        );
        for _ in 0..20 {
            clash_state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert!(
            clash_state
                .events
                .iter()
                .any(|e| matches!(e.kind, SimEventKind::ProjectileClash { .. })),
            "opposing projectiles must clash deterministically"
        );
        assert_eq!(clash_state.fighters[0].hp, cfg.fighters[0].max_hp);
        assert_eq!(clash_state.fighters[1].hp, cfg.fighters[1].max_hp);
    }

    #[test]
    fn wall_pushback_transfers_to_attacker_when_defender_cornered() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);
        state.fighters[0].pos = Vec3Fix::new(Fix::lit("6.40"), Fix::ZERO, Fix::ZERO);
        state.fighters[1].pos = Vec3Fix::new(Fix::lit("7.55"), Fix::ZERO, Fix::ZERO);
        let p0_before = state.fighters[0].pos.x;

        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..10 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }

        assert!(
            state.fighters[0].pos.x < p0_before,
            "cornered defender must transfer leftover wall pushback onto attacker"
        );
    }

    #[test]
    fn determinism_1000_frames_360_arena_blake3_identical() {
        let cfg = fixture_config();
        let mut s1 = GameState::new(&cfg);
        let mut s2 = GameState::new(&cfg);

        for frame in 0..1000u32 {
            let p1 = match frame % 90 {
                0..=15 => RawInput(RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT),
                16 => RawInput(RawInput::JUMP),
                20 => RawInput(RawInput::ATTACK_LIGHT),
                45 => RawInput(RawInput::DASH),
                60 => RawInput(RawInput::ATTACK_PROJECTILE),
                _ => RawInput::NONE,
            };
            let p2 = match frame % 90 {
                0..=10 => RawInput(RawInput::MOVE_LEFT),
                18..=30 => RawInput(RawInput::GUARD),
                40 => RawInput(RawInput::DODGE),
                62 => RawInput(RawInput::ATTACK_PROJECTILE),
                _ => RawInput::NONE,
            };
            s1.advance_frame(&cfg, [p1, p2]);
            s2.advance_frame(&cfg, [p1, p2]);
        }

        assert_eq!(s1.frame, 1000);
        assert_eq!(s1.blake3_hash(), s2.blake3_hash());
        assert_eq!(s1, s2);
    }

    #[test]
    fn declarative_trigger_table_dispatches_ground_air_dash_combo_and_guard_break() {
        let mut cfg = fixture_config();
        let jab = cfg.movesets[0].moves[0];
        let mut air_kick = jab;
        air_kick.anim_tag = SimMoveData::encode_anim_tag("air_kick");
        let mut dash_lunge = jab;
        dash_lunge.anim_tag = SimMoveData::encode_anim_tag("dash_lunge");
        let mut combo_finisher = jab;
        combo_finisher.startup_frames = 5;
        combo_finisher.anim_tag = SimMoveData::encode_anim_tag("combo_finisher");
        let mut guard_break = jab;
        guard_break.guard_damage = 400;
        guard_break.anim_tag = SimMoveData::encode_anim_tag("guard_crusher");

        let moves = vec![
            jab,
            cfg.movesets[0].moves[1],
            air_kick,
            dash_lunge,
            combo_finisher,
            guard_break,
        ];

        let triggers = vec![
            MoveTrigger {
                button: TriggerButton::Light,
                context: TriggerContext::Ground,
                move_id: 0,
                from_move_id: None,
                priority: 10,
            },
            MoveTrigger {
                button: TriggerButton::Light,
                context: TriggerContext::Air,
                move_id: 2,
                from_move_id: None,
                priority: 10,
            },
            MoveTrigger {
                button: TriggerButton::Light,
                context: TriggerContext::Dash,
                move_id: 3,
                from_move_id: None,
                priority: 10,
            },
            MoveTrigger {
                button: TriggerButton::Light,
                context: TriggerContext::Combo,
                move_id: 4,
                from_move_id: Some(0),
                priority: 20,
            },
            MoveTrigger {
                button: TriggerButton::GuardBreak,
                context: TriggerContext::Ground,
                move_id: 5,
                from_move_id: None,
                priority: 10,
            },
        ];

        let ms = FighterMoveSet::new(moves, triggers);
        cfg.movesets = [ms.clone(), ms];

        // 1. Air context selects move 2
        let mut air_state = GameState::new(&cfg);
        air_state.advance_frame(&cfg, [RawInput(RawInput::JUMP), RawInput::NONE]);
        air_state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        assert!(matches!(
            air_state.fighters[0].state,
            FighterState::Attack { move_id: 2, .. }
        ));

        // 2. Dash context selects move 3 after dash_cancel_frame
        let mut dash_state = GameState::new(&cfg);
        dash_state.advance_frame(&cfg, [RawInput(RawInput::DASH), RawInput::NONE]);
        for _ in 0..cfg.fighters[0].dash_cancel_frame {
            dash_state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        dash_state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        assert!(matches!(
            dash_state.fighters[0].state,
            FighterState::Attack { move_id: 3, .. }
        ));

        // 3. GuardBreak button selects move 5
        let mut gb_state = GameState::new(&cfg);
        gb_state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_GUARD_BREAK), RawInput::NONE]);
        assert!(matches!(
            gb_state.fighters[0].state,
            FighterState::Attack { move_id: 5, .. }
        ));

        // 4. Combo follow-up on connect chains move 0 -> move 4 (buffered across hitstop)
        let mut combo_state = GameState::new(&cfg);
        combo_state.fighters[0].pos.x = Fix::lit("-0.35");
        combo_state.fighters[1].pos.x = Fix::lit("0.55");
        combo_state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..10 {
            combo_state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        combo_state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..4 {
            combo_state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert!(matches!(
            combo_state.fighters[0].state,
            FighterState::Attack { move_id: 4, .. }
        ));
    }

    #[test]
    fn ground_360_accel_decel_and_dash_momentum_carry_are_deterministic() {
        let cfg = fixture_config();
        let mut s = GameState::new(&cfg);

        // Frame 1 accelerate forward+right cleanly (smooth start < full speed on frame 1, reaches full speed quickly)
        s.advance_frame(
            &cfg,
            [
                RawInput(RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT),
                RawInput::NONE,
            ],
        );
        let speed_1 = Vec2Fix::new(s.fighters[0].vel.x, s.fighters[0].vel.z).length();
        assert!(speed_1 > Fix::ZERO && speed_1 < cfg.fighters[0].run_speed);

        for _ in 0..4 {
            s.advance_frame(
                &cfg,
                [
                    RawInput(RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT),
                    RawInput::NONE,
                ],
            );
        }
        let speed_5 = Vec2Fix::new(s.fighters[0].vel.x, s.fighters[0].vel.z).length();
        assert!((speed_5 - cfg.fighters[0].run_speed).abs() <= Fix::from_bits(4));

        // Release input -> crisp 2-frame friction stop rather than sliding forever
        s.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        let stop_1 = Vec2Fix::new(s.fighters[0].vel.x, s.fighters[0].vel.z).length();
        assert!(stop_1 > Fix::ZERO && stop_1 < speed_5);
        s.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        assert_eq!(s.fighters[0].vel.x, Fix::ZERO);
        assert_eq!(s.fighters[0].vel.z, Fix::ZERO);
    }

    #[test]
    fn freeze_aware_input_buffer_survives_hitstop_frames() {
        let cfg = fixture_config();
        let mut s = GameState::new(&cfg);
        s.hitstop_remaining = 8;

        // Player presses Jump on hitstop frame 2, then holds nothing for remaining 6 freeze frames.
        s.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        s.advance_frame(&cfg, [RawInput(RawInput::JUMP), RawInput::NONE]);
        for _ in 0..6 {
            s.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert_eq!(s.hitstop_remaining, 0);
        // Active tick only advances now — buffered jump must fire immediately without being eaten!
        s.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        assert!(
            matches!(s.fighters[0].state, FighterState::Jump),
            "jump pressed 6+ wall frames earlier during hitstop must trigger on first active frame"
        );
    }

    #[test]
    fn hitstop_scales_by_move_weight_and_guard_break() {
        let mut cfg = fixture_config();
        // Heavy launcher attack
        let mut heavy = cfg.movesets[0].moves[0];
        heavy.damage = 140;
        heavy.guard_damage = 280;
        heavy.hitstop_frames = 5;
        cfg.movesets[0].moves[0] = heavy;

        let mut heavy_hit = GameState::new(&cfg);
        heavy_hit.fighters[0].pos.x = Fix::lit("-0.35");
        heavy_hit.fighters[1].pos.x = Fix::lit("0.55");
        heavy_hit.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..8 {
            heavy_hit.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            if heavy_hit.hitstop_remaining > 0 {
                break;
            }
        }
        assert!(
            heavy_hit.hitstop_remaining >= 6,
            "heavy hit should scale hitstop into heavy range (7f -> 6f remaining after hit frame)"
        );

        let mut gb_hit = GameState::new(&cfg);
        gb_hit.fighters[0].pos.x = Fix::lit("-0.35");
        gb_hit.fighters[1].pos.x = Fix::lit("0.55");
        gb_hit.fighters[1].guard_gauge = 100;
        gb_hit.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput(RawInput::GUARD)]);
        for _ in 0..8 {
            gb_hit.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
            if gb_hit.hitstop_remaining > 0 {
                break;
            }
        }
        assert!(
            gb_hit.hitstop_remaining >= 9,
            "guard break should trigger >=10f dramatic freeze"
        );
    }

    #[test]
    fn per_hit_lunge_and_snap_step_close_gap_deterministically_without_skating() {
        let cfg = fixture_config();

        // 1. Snap-Step executes 12-16 frames with clean neutral stop (zero skating velocity)
        let mut step_st = GameState::new(&cfg);
        step_st.advance_frame(&cfg, [RawInput(RawInput::DASH), RawInput::NONE]);
        assert!(matches!(step_st.fighters[0].state, FighterState::Dash { .. }));
        let step_len = cfg.fighters[0].dash_duration_frames.clamp(12, 16);
        for _ in 0..step_len {
            step_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert_eq!(step_st.fighters[0].state, FighterState::Idle);
        assert_eq!(step_st.fighters[0].vel.x, Fix::ZERO);
        assert_eq!(step_st.fighters[0].vel.z, Fix::ZERO);

        // 2. Per-Hit Lunge: P1 at -1.00 and P2 at +1.10 (dist=2.10m > eff_reach 1.48m, <= 3.25m)
        // Lunge closes gap during startup so jab still connects cleanly without whiffing air.
        let mut lunge_st = GameState::new(&cfg);
        lunge_st.fighters[0].pos.x = Fix::lit("-1.00");
        lunge_st.fighters[1].pos.x = Fix::lit("1.10");
        lunge_st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..10 {
            lunge_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert!(
            lunge_st.fighters[1].hp < cfg.fighters[1].max_hp,
            "magnetic lunge inside engagement radius must close gap and land jab"
        );

        // 3. Outside engagement radius (>3.25m), attack must NOT magnet-teleport across arena
        let mut far_st = GameState::new(&cfg);
        far_st.fighters[0].pos.x = Fix::lit("-2.50");
        far_st.fighters[1].pos.x = Fix::lit("2.50");
        far_st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..10 {
            far_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert_eq!(far_st.fighters[1].hp, cfg.fighters[1].max_hp);
    }

    #[test]
    fn perfect_parry_within_5_frames_negates_posture_chip_pushback_and_grants_advantage() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);
        state.fighters[0].pos.x = Fix::lit("-0.35");
        state.fighters[1].pos.x = Fix::lit("0.55");
        let p2_start_x = state.fighters[1].pos.x;

        // Frame 0: P1 starts jab (startup = 7). P2 stays idle until frame 5 (2f before impact!).
        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..4 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        // Frames 5..7: P2 presses GUARD inside the 5-frame Perfect Parry window.
        for _ in 0..3 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        }

        assert_eq!(state.fighters[1].hp, cfg.fighters[1].max_hp, "zero chip damage on Perfect Parry");
        assert_eq!(state.fighters[1].posture, 0, "zero posture accumulation on Perfect Parry");
        assert_eq!(state.fighters[1].pos.x, p2_start_x, "zero pushback on Perfect Parry");
        assert_eq!(state.fighters[1].state, FighterState::Idle, "defender is immediately actionable");
        assert!(state.fighters[1].kairos_meter >= 35, "Perfect Parry awards Kairós meter");
        assert!(
            state
                .events
                .iter()
                .any(|e| matches!(e.kind, SimEventKind::PerfectParry { attacker: 0, defender: 1, .. })),
            "SimEventKind::PerfectParry must fire cleanly"
        );
        // After hitstop drains, P2 punishes P1 during recovery with huge frame advantage
        while state.hitstop_remaining > 0 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::ATTACK_LIGHT)]);
        }
        state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::ATTACK_LIGHT)]);
        assert!(matches!(state.fighters[1].state, FighterState::Attack { .. }));
        assert!(matches!(state.fighters[0].state, FighterState::Attack { .. }));
    }

    #[test]
    fn posture_accumulation_triggers_guard_break_and_regenerates_outside_pressure() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);
        state.fighters[0].pos.x = Fix::lit("-0.35");
        state.fighters[1].pos.x = Fix::lit("0.55");

        // Pre-block 8 frames so guard_frames > 5 (normal block, NOT Perfect Parry).
        state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        for _ in 0..6 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        }
        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput(RawInput::GUARD)]);
        for _ in 0..10 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        }

        assert!(
            state.fighters[1].posture > 0 && state.fighters[1].posture < cfg.fighters[1].max_guard_gauge,
            "normal block must build posture meter: posture={}",
            state.fighters[1].posture
        );
        let built_posture = state.fighters[1].posture;

        // Release guard outside pressure -> posture regenerates downward cleanly
        for _ in 0..20 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert!(
            state.fighters[1].posture < built_posture,
            "posture must decay outside pressure ({} < {})",
            state.fighters[1].posture,
            built_posture
        );

        // High posture + blocked hit overflows posture and triggers GuardBreak
        state.fighters[1].posture = cfg.fighters[1].max_guard_gauge - 100;
        state.fighters[1].guard_gauge = 100;
        state.fighters[0].pos.x = Fix::lit("-0.35");
        state.fighters[1].pos.x = Fix::lit("0.55");
        for _ in 0..6 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        }
        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput(RawInput::GUARD)]);
        for _ in 0..10 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        }
        assert!(matches!(state.fighters[1].state, FighterState::GuardBreak { .. }));
        assert_eq!(state.fighters[1].posture, cfg.fighters[1].max_guard_gauge);
    }

    #[test]
    fn kairos_cancel_dispatches_offensive_defensive_and_neutral_snap_step_modes() {
        let cfg = fixture_config();

        // 1. Neutral Snap-Step Cancel (25 meter)
        let mut neutral_st = GameState::new(&cfg);
        neutral_st.fighters[0].kairos_meter = 50;
        neutral_st.advance_frame(&cfg, [RawInput(RawInput::DASH), RawInput::NONE]);
        neutral_st.advance_frame(&cfg, [RawInput(RawInput::KAIROS_CANCEL), RawInput::NONE]);
        assert_eq!(neutral_st.fighters[0].state, FighterState::Idle);
        // Forward Snap-Step awards +4 meter (50 -> 54) and Neutral Kairós Cancel spends 25 (54 -> 29).
        assert_eq!(neutral_st.fighters[0].kairos_meter, 29);
        assert_eq!(neutral_st.fighters[0].vel.x, Fix::ZERO);
        assert!(neutral_st.events.iter().any(|e| matches!(
            e.kind,
            SimEventKind::KairosCancel {
                player: 0,
                kind: KairosCancelKind::Neutral
            }
        )));

        // 2. Offensive Kairós Cancel during hit/hitstop (50 meter)
        let mut off_st = GameState::new(&cfg);
        off_st.fighters[0].pos.x = Fix::lit("-0.35");
        off_st.fighters[1].pos.x = Fix::lit("0.55");
        off_st.fighters[0].kairos_meter = 60;
        off_st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..8 {
            off_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            if off_st.hitstop_remaining > 0 {
                break;
            }
        }
        off_st.advance_frame(&cfg, [RawInput(RawInput::KAIROS_CANCEL), RawInput::NONE]);
        assert_eq!(off_st.fighters[0].state, FighterState::Idle);
        assert!(off_st.fighters[0].kairos_meter < 60);
        assert!(off_st.events.iter().any(|e| matches!(
            e.kind,
            SimEventKind::KairosCancel {
                player: 0,
                kind: KairosCancelKind::Offensive
            }
        )));

        // 3. Defensive Guard Push Cancel out of Blockstun (50 meter)
        let mut def_st = GameState::new(&cfg);
        def_st.fighters[0].pos.x = Fix::lit("-0.35");
        def_st.fighters[1].pos.x = Fix::lit("0.55");
        def_st.fighters[1].kairos_meter = 60;
        let atk_start_x = def_st.fighters[0].pos.x;
        for _ in 0..6 {
            def_st.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        }
        def_st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput(RawInput::GUARD)]);
        for _ in 0..8 {
            def_st.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
            if matches!(def_st.fighters[1].state, FighterState::Blockstun { .. }) {
                break;
            }
        }
        assert!(matches!(def_st.fighters[1].state, FighterState::Blockstun { .. }));
        def_st.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::KAIROS_CANCEL)]);
        assert_eq!(def_st.fighters[1].state, FighterState::Idle);
        assert_eq!(def_st.fighters[1].kairos_meter, 10);
        assert!(
            def_st.fighters[0].pos.x < atk_start_x - Fix::lit("0.50"),
            "defensive Kairós Cancel must push attacker cleanly backward"
        );
        assert!(def_st.events.iter().any(|e| matches!(
            e.kind,
            SimEventKind::KairosCancel {
                player: 1,
                kind: KairosCancelKind::Defensive
            }
        )));
    }

    #[test]
    fn bo3_match_loop_transitions_intro_fighting_ko_round2_and_match_over_preserving_25pct_kairos() {
        let cfg = fixture_config();
        let mut rules = MatchRules::standard_bo3();
        rules.intro_frames = 10;
        rules.ko_frames = 8;
        rules.round_time_frames = 600;
        let mut st = GameState::new_match(&cfg, 0x1010, rules);
        assert_eq!(st.current_round, 1);
        assert_eq!(st.round_phase, RoundPhase::Intro { remaining_frames: 10 });
        assert!(st.events.iter().any(|e| matches!(e.kind, SimEventKind::RoundStart { round: 1 })));

        // During Intro, inputs must not move fighters or trigger attacks.
        for _ in 0..9 {
            st.advance_frame(&cfg, [RawInput(RawInput::FORWARD | RawInput::ATTACK_LIGHT), RawInput::NONE]);
            assert_eq!(st.fighters[0].state, FighterState::Idle);
        }
        assert_eq!(st.round_phase, RoundPhase::Intro { remaining_frames: 1 });
        st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        assert_eq!(st.round_phase, RoundPhase::Fighting);
        assert!(st.events.iter().any(|e| matches!(e.kind, SimEventKind::FightStart { round: 1 })));

        // Seed Kairós meter on both fighters, drop P2 to lethal HP and land a clean hit.
        st.fighters[0].kairos_meter = 80;
        st.fighters[1].kairos_meter = 40;
        st.fighters[0].pos.x = Fix::lit("-0.40");
        st.fighters[1].pos.x = Fix::lit("0.40");
        st.fighters[1].hp = 10;
        st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..16 {
            st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            if matches!(st.round_phase, RoundPhase::Ko { .. }) {
                break;
            }
        }
        assert!(matches!(
            st.round_phase,
            RoundPhase::Ko {
                winner: Some(0),
                time_over: false,
                ..
            }
        ));
        assert_eq!(st.p1_rounds, 1);
        assert_eq!(st.p2_rounds, 0);
        assert!(st.events.iter().any(|e| matches!(
            e.kind,
            SimEventKind::RoundKo {
                round: 1,
                winner: Some(0)
            }
        )));

        // Advance through KO duration into Round 2 intro -> 25% of Kairós carried over.
        let p1_expected_carry = st.fighters[0].kairos_meter / 4;
        let p2_expected_carry = st.fighters[1].kairos_meter / 4;
        for _ in 0..12 {
            st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            if st.current_round == 2 {
                break;
            }
        }
        assert_eq!(st.current_round, 2);
        assert_eq!(st.fighters[0].hp, cfg.fighters[0].max_hp);
        assert_eq!(st.fighters[1].hp, cfg.fighters[1].max_hp);
        assert_eq!(st.fighters[0].kairos_meter, p1_expected_carry);
        assert_eq!(st.fighters[1].kairos_meter, p2_expected_carry);

        // Complete Round 2 intro and award P1 second round win -> MatchOver.
        for _ in 0..12 {
            st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            if st.round_phase == RoundPhase::Fighting {
                break;
            }
        }
        assert_eq!(st.round_phase, RoundPhase::Fighting);
        st.fighters[0].pos.x = Fix::lit("-0.40");
        st.fighters[1].pos.x = Fix::lit("0.40");
        st.fighters[1].hp = 10;
        st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..32 {
            st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            if matches!(st.round_phase, RoundPhase::MatchOver { .. }) {
                break;
            }
        }
        assert_eq!(st.p1_rounds, 2);
        assert_eq!(st.round_phase, RoundPhase::MatchOver { winner: Some(0) });
        assert!(st.events.iter().any(|e| matches!(
            e.kind,
            SimEventKind::MatchOver {
                winner: Some(0),
                p1_rounds: 2,
                p2_rounds: 0
            }
        )));
    }

    #[test]
    fn time_over_awards_higher_hp_percentage_handles_draw_and_rematch_clears_residual_state() {
        let mut cfg = fixture_config();
        cfg.fighters[0].max_hp = 1000;
        cfg.fighters[1].max_hp = 800;
        let mut rules = MatchRules::standard_bo3();
        rules.intro_frames = 0;
        rules.ko_frames = 4;
        rules.round_time_frames = 3;

        // P2 has higher HP percentage (600/800 = 75%) vs P1 (700/1000 = 70%).
        let mut st = GameState::new_match(&cfg, 0x2020, rules);
        st.fighters[0].hp = 700;
        st.fighters[1].hp = 600;
        for _ in 0..3 {
            st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert!(matches!(
            st.round_phase,
            RoundPhase::Ko {
                winner: Some(1),
                time_over: true,
                ..
            }
        ));
        assert_eq!(st.p2_rounds, 1);

        // Draw case: equal percentage (500/1000 == 400/800) awards neither side.
        let mut draw_st = GameState::new_match(&cfg, 0x2021, rules);
        draw_st.fighters[0].hp = 500;
        draw_st.fighters[1].hp = 400;
        for _ in 0..3 {
            draw_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert!(matches!(
            draw_st.round_phase,
            RoundPhase::Ko {
                winner: None,
                time_over: true,
                ..
            }
        ));
        assert_eq!(draw_st.p1_rounds, 0);
        assert_eq!(draw_st.p2_rounds, 0);

        // Rematch clears rounds, stats, HP, and timer cleanly.
        st.match_stats[0].max_combo = 5;
        st.rematch(&cfg, 0x9999);
        assert_eq!(st.seed, 0x9999);
        assert_eq!(st.p1_rounds, 0);
        assert_eq!(st.p2_rounds, 0);
        assert_eq!(st.current_round, 1);
        assert_eq!(st.round_phase, RoundPhase::Fighting);
        assert_eq!(st.round_timer_frames, rules.round_time_frames);
        assert_eq!(st.match_stats, [FighterMatchStats::default(); 2]);
        assert_eq!(st.fighters[0].hp, cfg.fighters[0].max_hp);
    }

    #[test]
    fn anti_infinite_hitstun_decay_proration_gravity_scaling_and_forced_knockdown() {
        let mut cfg = fixture_config();
        cfg.fighters[1].max_hp = 50_000;
        // Rapid 1f startup, 1f active, 1f recovery launcher-jab to stress infinite loop protection.
        let mut loop_jab = cfg.movesets[0].moves[0];
        loop_jab.startup_frames = 1;
        loop_jab.active_frames = 1;
        loop_jab.recovery_frames = 1;
        loop_jab.damage = 100;
        loop_jab.hitstop_frames = 0;
        loop_jab.hitstun_frames = 30;
        loop_jab.pushback_on_hit = Fix::lit("0.04");
        loop_jab.launch_vel_y = Fix::ZERO;
        cfg.movesets[0].moves[0] = loop_jab;

        let mut rules = MatchRules::sandbox();
        rules.infinite_time = true;

        let run_spam = || -> (Vec<i32>, bool, bool, [u8; 32]) {
            let mut st = GameState::new_match(&cfg, 0xFACE_0001, rules);
            st.fighters[0].pos.x = Fix::lit("-0.45");
            st.fighters[1].pos.x = Fix::lit("0.45");
            let mut damages = Vec::new();
            let mut saw_knockdown = false;
            let mut saw_wakeup_invuln = false;
            for f in 0..240 {
                // Keep closing tiny distance artificially as in corner pressure loop.
                if (st.fighters[1].pos.x - st.fighters[0].pos.x) > Fix::lit("1.10") {
                    st.fighters[0].pos.x = st.fighters[1].pos.x - Fix::lit("0.85");
                }
                let p1_inp = if f % 2 == 0 {
                    RawInput(RawInput::ATTACK_LIGHT)
                } else {
                    RawInput::NONE
                };
                let prev_seq = st.events.total_emitted();
                st.advance_frame(&cfg, [p1_inp, RawInput::NONE]);
                for evt in st.events.iter() {
                    if evt.seq >= prev_seq
                        && let SimEventKind::AttackHit { damage, .. } = evt.kind
                    {
                        damages.push(damage);
                    }
                }
                if matches!(st.fighters[1].state, FighterState::Knockdown { .. }) {
                    saw_knockdown = true;
                }
                if st.fighters[1].wakeup_invuln_frames > 0 {
                    saw_wakeup_invuln = true;
                }
            }
            (damages, saw_knockdown, saw_wakeup_invuln, st.blake3_hash())
        };

        let (dmgs_a, kd_a, inv_a, hash_a) = run_spam();
        let (_, _, _, hash_b) = run_spam();
        assert_eq!(hash_a, hash_b, "determinism must hold identically");
        assert!(kd_a, "rapid loop must force hard knockdown");
        assert!(inv_a, "hard knockdown must grant wakeup invulnerability");
        assert!(dmgs_a.len() >= 10, "expected >=10 hits before forced knockdown");
        assert_eq!(dmgs_a[0], 100);
        assert!(dmgs_a[4] < dmgs_a[0], "hit 5 should be prorated: {:?}", dmgs_a);
        assert!(dmgs_a.iter().all(|&d| d >= 20), "proration floor is 20%: {:?}", dmgs_a);

        // Verify airborne gravity scaling drops juggled defender noticeably faster at higher combo hits.
        let mut air_low = GameState::new_match(&cfg, 0xFACE_0002, rules);
        air_low.fighters[1].grounded = false;
        air_low.fighters[1].pos.y = Fix::lit("2.0");
        air_low.fighters[1].combo_hits_taken = 0;
        let mut air_high = air_low.clone();
        air_high.fighters[1].combo_hits_taken = 6;
        air_low.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        air_high.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        assert!(
            air_high.fighters[1].vel.y < air_low.fighters[1].vel.y,
            "gravity scaling must accelerate fall speed on juggled defender"
        );

        // Rollback snapshot verification across 12 frames inside the decay/knockdown sequence.
        let mut live = GameState::new_match(&cfg, 0xFACE_0001, rules);
        live.fighters[0].pos.x = Fix::lit("-0.45");
        live.fighters[1].pos.x = Fix::lit("0.45");
        for _ in 0..60 {
            live.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        }
        let rollback_snap = live.clone();
        for f in 0..12 {
            let p1_inp = if f % 2 == 0 { RawInput(RawInput::ATTACK_LIGHT) } else { RawInput::NONE };
            live.advance_frame(&cfg, [p1_inp, RawInput::NONE]);
        }
        let mut resim = rollback_snap;
        for f in 0..12 {
            let p1_inp = if f % 2 == 0 { RawInput(RawInput::ATTACK_LIGHT) } else { RawInput::NONE };
            resim.advance_frame(&cfg, [p1_inp, RawInput::NONE]);
        }
        assert_eq!(live.blake3_hash(), resim.blake3_hash(), "zero desyncs after rollback");
    }

    #[test]
    fn cancel_routes_3d_tracking_cone_landing_recovery_and_parry_advantage() {
        let mut cfg = fixture_config();
        let jab = cfg.movesets[0].moves[0];
        let proj = cfg.movesets[0].moves[1];
        let mut heavy = jab;
        heavy.startup_frames = 12;
        heavy.active_frames = 4;
        heavy.recovery_frames = 18;
        heavy.damage = 130;
        heavy.guard_damage = 320;
        heavy.hitstun_frames = 26;
        heavy.blockstun_frames = 13;

        let triggers = vec![
            MoveTrigger {
                button: TriggerButton::GuardBreak,
                context: TriggerContext::Combo,
                move_id: 2,
                from_move_id: Some(0),
                priority: 29,
            },
            MoveTrigger {
                button: TriggerButton::Projectile,
                context: TriggerContext::Combo,
                move_id: 1,
                from_move_id: Some(0),
                priority: 27,
            },
            MoveTrigger {
                button: TriggerButton::Light,
                context: TriggerContext::Ground,
                move_id: 0,
                from_move_id: None,
                priority: 10,
            },
            MoveTrigger {
                button: TriggerButton::GuardBreak,
                context: TriggerContext::Ground,
                move_id: 2,
                from_move_id: None,
                priority: 10,
            },
            MoveTrigger {
                button: TriggerButton::Projectile,
                context: TriggerContext::Any,
                move_id: 1,
                from_move_id: None,
                priority: 10,
            },
        ];
        let ms = FighterMoveSet::new(vec![jab, proj, heavy], triggers);
        cfg.movesets = [ms.clone(), ms];

        // 1. Cancel Hit 1 -> Special (E) on block works cleanly
        let mut block_cancel = GameState::new(&cfg);
        block_cancel.fighters[0].pos.x = Fix::lit("-0.35");
        block_cancel.fighters[1].pos.x = Fix::lit("0.55");
        for _ in 0..7 {
            block_cancel.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        }
        block_cancel.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput(RawInput::GUARD)]);
        for _ in 0..8 {
            block_cancel.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        }
        block_cancel.advance_frame(&cfg, [RawInput(RawInput::ATTACK_PROJECTILE), RawInput(RawInput::GUARD)]);
        for _ in 0..4 {
            block_cancel.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::GUARD)]);
        }
        assert!(
            matches!(block_cancel.fighters[0].state, FighterState::Attack { move_id: 1, .. }),
            "Hit 1 must cancel into Special even on block: {:?}",
            block_cancel.fighters[0].state
        );

        // 2. Kairós Cancel out of connected attack can chain straight into Dash or Hit 1
        let mut kc = GameState::new(&cfg);
        kc.fighters[0].pos.x = Fix::lit("-0.35");
        kc.fighters[1].pos.x = Fix::lit("0.55");
        kc.fighters[0].kairos_meter = 60;
        kc.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        while kc.hitstop_remaining == 0 {
            kc.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        kc.advance_frame(&cfg, [RawInput(RawInput::KAIROS_CANCEL | RawInput::DASH), RawInput::NONE]);
        assert!(matches!(kc.fighters[0].state, FighterState::Dash { .. }));

        // 3. 3f landing recovery absorbs jump landing while keeping Guard & buffered inputs alive
        let mut land = GameState::new(&cfg);
        land.advance_frame(&cfg, [RawInput(RawInput::JUMP), RawInput::NONE]);
        for _ in 0..40 {
            land.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            if land.fighters[0].grounded {
                break;
            }
        }
        assert_eq!(land.fighters[0].landing_frames, 3);
        // Pressing attack on landing recovery frame 1 buffers and executes cleanly once 3f recovery completes
        land.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..4 {
            land.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert!(matches!(land.fighters[0].state, FighterState::Attack { .. }));
    }

    #[test]
    fn custom_match_rules_one_hit_ko_low_gravity_and_infinite_kairos_are_deterministic() {
        let cfg = fixture_config();

        // 1. One-Hit KO ends round on first unblocked hit
        let mut ko_rules = MatchRules::one_hit_ko();
        ko_rules.intro_frames = 0;
        let mut ko_st = GameState::new_match(&cfg, 77, ko_rules);
        assert_eq!(ko_st.fighters[0].hp, 1);
        assert_eq!(ko_st.fighters[1].hp, 1);
        ko_st.fighters[0].pos.x = Fix::lit("-0.35");
        ko_st.fighters[1].pos.x = Fix::lit("0.55");
        ko_st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..25 {
            ko_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert_eq!(ko_st.fighters[1].hp, 0);
        assert!(matches!(
            ko_st.round_phase,
            crate::state::RoundPhase::Ko { winner: Some(0), .. }
        ));

        // 2. Low Gravity keeps fighter airborne higher than default rules
        let mut norm_rules = MatchRules::standard_bo3();
        norm_rules.intro_frames = 0;
        let mut low_rules = MatchRules::low_gravity();
        low_rules.intro_frames = 0;
        let mut st_norm = GameState::new_match(&cfg, 99, norm_rules);
        let mut st_low = GameState::new_match(&cfg, 99, low_rules);
        st_norm.advance_frame(&cfg, [RawInput(RawInput::JUMP), RawInput::NONE]);
        st_low.advance_frame(&cfg, [RawInput(RawInput::JUMP), RawInput::NONE]);
        for _ in 0..16 {
            st_norm.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            st_low.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert!(st_low.fighters[0].pos.y > st_norm.fighters[0].pos.y);

        // 3. Infinite Kairós keeps meter pinned at MAX_KAIROS_METER and hashes stay distinct/deterministic
        let mut inf_rules = MatchRules::infinite_kairos();
        inf_rules.intro_frames = 0;
        let mut inf_a = GameState::new_match(&cfg, 123, inf_rules);
        let mut inf_b = GameState::new_match(&cfg, 123, inf_rules);
        assert_eq!(inf_a.fighters[0].kairos_meter, crate::state::MAX_KAIROS_METER);
        inf_a.advance_frame(&cfg, [RawInput(RawInput::DASH), RawInput::NONE]);
        inf_b.advance_frame(&cfg, [RawInput(RawInput::DASH), RawInput::NONE]);
        inf_a.advance_frame(&cfg, [RawInput(RawInput::KAIROS_CANCEL), RawInput::NONE]);
        inf_b.advance_frame(&cfg, [RawInput(RawInput::KAIROS_CANCEL), RawInput::NONE]);
        assert_eq!(inf_a.fighters[0].kairos_meter, crate::state::MAX_KAIROS_METER);
        assert_eq!(inf_a.blake3_hash(), inf_b.blake3_hash());
    }

    fn combat_fixture_config() -> SimConfig {
        let mut base = fixture_config();
        let mut moves = base.movesets[0].moves.clone();
        // index 2: Throw (6f startup, 3f active)
        moves.push(SimMoveData {
            kind: MoveKind::Throw,
            startup_frames: 6,
            active_frames: 3,
            recovery_frames: 18,
            damage: 115,
            hitstop_frames: 4,
            hitstun_frames: 24,
            pushback_on_hit: Fix::lit("1.80"),
            hitbox_radius: Fix::lit("0.28"),
            hitbox_a: Vec3Fix::new(Fix::lit("0.20"), Fix::lit("1.15"), Fix::ZERO),
            hitbox_b: Vec3Fix::new(Fix::lit("1.05"), Fix::lit("1.35"), Fix::ZERO),
            anim_tag: SimMoveData::encode_anim_tag("throw"),
            ..SimMoveData::default()
        });
        // index 3: CommandGrab (8f startup, 3f active)
        moves.push(SimMoveData {
            kind: MoveKind::CommandGrab,
            startup_frames: 8,
            active_frames: 3,
            recovery_frames: 24,
            damage: 190,
            hitstop_frames: 6,
            hitstun_frames: 28,
            pushback_on_hit: Fix::lit("2.00"),
            hitbox_radius: Fix::lit("0.30"),
            hitbox_a: Vec3Fix::new(Fix::lit("0.20"), Fix::lit("1.10"), Fix::ZERO),
            hitbox_b: Vec3Fix::new(Fix::lit("1.20"), Fix::lit("1.45"), Fix::ZERO),
            anim_tag: SimMoveData::encode_anim_tag("command_grab"),
            ..SimMoveData::default()
        });
        // index 4: Anti-air Launcher
        moves.push(SimMoveData {
            kind: MoveKind::Melee,
            launcher: true,
            anti_air: true,
            startup_frames: 6,
            active_frames: 4,
            recovery_frames: 14,
            damage: 95,
            guard_damage: 180,
            hitstop_frames: 5,
            hitstun_frames: 26,
            blockstun_frames: 12,
            pushback_on_hit: Fix::lit("0.30"),
            launch_vel_y: Fix::lit("0.22"),
            hitbox_radius: Fix::lit("0.30"),
            hitbox_a: Vec3Fix::new(Fix::lit("0.20"), Fix::lit("1.00"), Fix::ZERO),
            hitbox_b: Vec3Fix::new(Fix::lit("1.35"), Fix::lit("2.05"), Fix::ZERO),
            anim_tag: SimMoveData::encode_anim_tag("launcher"),
            ..SimMoveData::default()
        });
        // index 5: Ground-bounce strike
        moves.push(SimMoveData {
            kind: MoveKind::Melee,
            air_ok: true,
            ground_bounce: true,
            startup_frames: 6,
            active_frames: 4,
            recovery_frames: 14,
            damage: 90,
            guard_damage: 180,
            hitstop_frames: 5,
            hitstun_frames: 24,
            blockstun_frames: 12,
            pushback_on_hit: Fix::lit("0.35"),
            hitbox_radius: Fix::lit("0.30"),
            hitbox_a: Vec3Fix::new(Fix::lit("0.20"), Fix::lit("0.85"), Fix::ZERO),
            hitbox_b: Vec3Fix::new(Fix::lit("1.35"), Fix::lit("1.65"), Fix::ZERO),
            anim_tag: SimMoveData::encode_anim_tag("ground_bounce"),
            ..SimMoveData::default()
        });
        // index 6: EX Special (cost 25, armor 1, wall_bounce)
        moves.push(SimMoveData {
            kind: MoveKind::Melee,
            kairos_cost: crate::state::EX_SPECIAL_COST,
            armor_hits: 1,
            wall_bounce: true,
            startup_frames: 6,
            active_frames: 4,
            recovery_frames: 12,
            damage: 140,
            guard_damage: 250,
            hitstop_frames: 6,
            hitstun_frames: 24,
            blockstun_frames: 14,
            pushback_on_hit: Fix::lit("1.30"),
            hitbox_radius: Fix::lit("0.32"),
            hitbox_a: Vec3Fix::new(Fix::lit("0.20"), Fix::lit("1.05"), Fix::ZERO),
            hitbox_b: Vec3Fix::new(Fix::lit("1.50"), Fix::lit("1.45"), Fix::ZERO),
            anim_tag: SimMoveData::encode_anim_tag("ex_strike"),
            ..SimMoveData::default()
        });
        // index 7: Super (cost 100, super_flash_frames 14)
        moves.push(SimMoveData {
            kind: MoveKind::Melee,
            kairos_cost: crate::state::SUPER_ATTACK_COST,
            super_flash_frames: 14,
            wall_bounce: true,
            startup_frames: 5,
            active_frames: 6,
            recovery_frames: 18,
            damage: 280,
            guard_damage: 400,
            hitstop_frames: 9,
            hitstun_frames: 34,
            blockstun_frames: 18,
            pushback_on_hit: Fix::lit("1.40"),
            hitbox_radius: Fix::lit("0.34"),
            hitbox_a: Vec3Fix::new(Fix::lit("0.20"), Fix::lit("1.00"), Fix::ZERO),
            hitbox_b: Vec3Fix::new(Fix::lit("1.65"), Fix::lit("1.55"), Fix::ZERO),
            anim_tag: SimMoveData::encode_anim_tag("super_drive"),
            ..SimMoveData::default()
        });

        let trigs = vec![
            MoveTrigger {
                button: TriggerButton::Light,
                context: TriggerContext::Ground,
                move_id: 0,
                from_move_id: None,
                priority: 10,
            },
            MoveTrigger {
                button: TriggerButton::Projectile,
                context: TriggerContext::Any,
                move_id: 1,
                from_move_id: None,
                priority: 10,
            },
            MoveTrigger {
                button: TriggerButton::Throw,
                context: TriggerContext::Ground,
                move_id: 2,
                from_move_id: None,
                priority: 24,
            },
            MoveTrigger {
                button: TriggerButton::Throw,
                context: TriggerContext::Dash,
                move_id: 3,
                from_move_id: None,
                priority: 32,
            },
            MoveTrigger {
                button: TriggerButton::GuardBreak,
                context: TriggerContext::Ground,
                move_id: 4,
                from_move_id: None,
                priority: 18,
            },
            MoveTrigger {
                button: TriggerButton::GuardBreak,
                context: TriggerContext::Combo,
                move_id: 5,
                from_move_id: Some(4),
                priority: 32,
            },
            MoveTrigger {
                button: TriggerButton::GuardBreak,
                context: TriggerContext::Air,
                move_id: 5,
                from_move_id: None,
                priority: 22,
            },
            MoveTrigger {
                button: TriggerButton::ExSpecial,
                context: TriggerContext::Any,
                move_id: 6,
                from_move_id: None,
                priority: 35,
            },
            MoveTrigger {
                button: TriggerButton::Super,
                context: TriggerContext::Any,
                move_id: 7,
                from_move_id: None,
                priority: 40,
            },
        ];

        base.movesets[0] = FighterMoveSet::new(moves.clone(), trigs.clone());
        base.movesets[1] = FighterMoveSet::new(moves, trigs);
        base
    }

    #[test]
    fn throw_beats_guard_back_throw_wall_splats_and_7f_throw_tech_resets() {
        let cfg = combat_fixture_config();

        // 1. Conventional throw beats active guard and deals damage; twin run matches BLAKE3.
        let mut a = GameState::new(&cfg);
        let mut b = GameState::new(&cfg);
        a.fighters[0].pos.x = Fix::lit("-0.45");
        a.fighters[1].pos.x = Fix::lit("0.45");
        b.fighters[0].pos.x = Fix::lit("-0.45");
        b.fighters[1].pos.x = Fix::lit("0.45");

        let p2_guard = RawInput(RawInput::GUARD);
        a.advance_frame(&cfg, [RawInput(RawInput::THROW), p2_guard]);
        b.advance_frame(&cfg, [RawInput(RawInput::THROW), p2_guard]);
        let mut saw_completed = false;
        for _ in 0..30 {
            let seq0 = a.events.total_emitted();
            a.advance_frame(&cfg, [RawInput::NONE, p2_guard]);
            b.advance_frame(&cfg, [RawInput::NONE, p2_guard]);
            if a.events.iter().any(|e| {
                e.seq >= seq0
                    && matches!(
                        e.kind,
                        SimEventKind::ThrowCompleted {
                            attacker: 0,
                            defender: 1,
                            back_throw: false,
                            ..
                        }
                    )
            }) {
                saw_completed = true;
            }
        }
        assert!(saw_completed, "throw must bypass guard and complete");
        assert!(a.fighters[1].hp < 1000);
        assert_eq!(a.blake3_hash(), b.blake3_hash());

        // 2. Throw Tech within 7f window emits ThrowTech and avoids throw damage
        let mut tech_st = GameState::new(&cfg);
        tech_st.fighters[0].pos.x = Fix::lit("-0.45");
        tech_st.fighters[1].pos.x = Fix::lit("0.45");
        let hp_before = tech_st.fighters[1].hp;
        tech_st.advance_frame(&cfg, [RawInput(RawInput::THROW), RawInput::NONE]);
        let mut saw_started = false;
        let mut saw_tech = false;
        for _ in 0..20 {
            let p2_in = if saw_started {
                RawInput(RawInput::THROW)
            } else {
                RawInput::NONE
            };
            let seq0 = tech_st.events.total_emitted();
            tech_st.advance_frame(&cfg, [RawInput::NONE, p2_in]);
            if tech_st
                .events
                .iter()
                .any(|e| e.seq >= seq0 && matches!(e.kind, SimEventKind::ThrowStarted { .. }))
            {
                saw_started = true;
            }
            if tech_st
                .events
                .iter()
                .any(|e| e.seq >= seq0 && matches!(e.kind, SimEventKind::ThrowTech { .. }))
            {
                saw_tech = true;
                break;
            }
        }
        assert!(saw_tech, "pressing throw inside 7f tech window must trigger ThrowTech");
        assert_eq!(tech_st.fighters[1].hp, hp_before);

        // 3. Back-throw swaps sides and causes wall-splat near the arena edge
        let mut wall_st = GameState::new(&cfg);
        wall_st.fighters[0].pos.x = Fix::lit("-7.8");
        wall_st.fighters[1].pos.x = Fix::lit("-6.9");
        let mut saw_wall = false;
        let mut saw_back = false;
        wall_st.advance_frame(
            &cfg,
            [RawInput(RawInput::THROW | RawInput::MOVE_BACK), RawInput::NONE],
        );
        for _ in 0..25 {
            let seq0 = wall_st.events.total_emitted();
            wall_st.advance_frame(&cfg, [RawInput(RawInput::MOVE_BACK), RawInput::NONE]);
            if wall_st.events.iter().any(|e| {
                e.seq >= seq0
                    && matches!(e.kind, SimEventKind::ThrowCompleted { back_throw: true, .. })
            }) {
                saw_back = true;
            }
            if wall_st
                .events
                .iter()
                .any(|e| e.seq >= seq0 && matches!(e.kind, SimEventKind::WallContact { player: 1, .. }))
            {
                saw_wall = true;
            }
        }
        assert!(saw_back, "holding Back during throw must execute back_throw");
        assert!(saw_wall, "back-throw near boundary must trigger WallContact splat");
    }

    #[test]
    fn command_grab_ignores_throw_tech_and_whiffs_vs_jump_or_dodge() {
        let cfg = combat_fixture_config();

        // CommandGrab from Forward Dash + Throw beats P2 guarding, and pressing Throw after
        // ThrowStarted cannot Throw-Tech out of it.
        let mut grab_st = GameState::new(&cfg);
        grab_st.fighters[0].pos.x = Fix::lit("-0.55");
        grab_st.fighters[1].pos.x = Fix::lit("0.45");
        grab_st.advance_frame(&cfg, [RawInput(RawInput::DASH | RawInput::MOVE_FORWARD), RawInput(RawInput::GUARD)]);
        grab_st.advance_frame(&cfg, [RawInput(RawInput::THROW), RawInput(RawInput::GUARD)]);
        let mut saw_started = false;
        let mut completed = false;
        let mut teched = false;
        for _ in 0..35 {
            let p2_in = if saw_started {
                RawInput(RawInput::THROW)
            } else {
                RawInput(RawInput::GUARD)
            };
            let seq0 = grab_st.events.total_emitted();
            grab_st.advance_frame(&cfg, [RawInput::NONE, p2_in]);
            if grab_st
                .events
                .iter()
                .any(|e| e.seq >= seq0 && matches!(e.kind, SimEventKind::ThrowStarted { command_grab: true, .. }))
            {
                saw_started = true;
            }
            if grab_st
                .events
                .iter()
                .any(|e| e.seq >= seq0 && matches!(e.kind, SimEventKind::ThrowTech { .. }))
            {
                teched = true;
            }
            if grab_st
                .events
                .iter()
                .any(|e| e.seq >= seq0 && matches!(e.kind, SimEventKind::ThrowCompleted { attacker: 0, .. }))
            {
                completed = true;
            }
        }
        assert!(saw_started, "command grab must initiate throw");
        assert!(!teched, "command grab must ignore Throw Tech");
        assert!(completed, "command grab must connect deterministically");

        // Jump evades CommandGrab
        let mut evade_st = GameState::new(&cfg);
        evade_st.fighters[0].pos.x = Fix::lit("-0.55");
        evade_st.fighters[1].pos.x = Fix::lit("0.45");
        let hp_before = evade_st.fighters[1].hp;
        evade_st.advance_frame(&cfg, [RawInput(RawInput::DASH | RawInput::MOVE_FORWARD), RawInput(RawInput::JUMP)]);
        evade_st.advance_frame(&cfg, [RawInput(RawInput::THROW), RawInput::NONE]);
        for _ in 0..20 {
            evade_st.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert_eq!(evade_st.fighters[1].hp, hp_before, "airborne defender must avoid grounded command grab");
    }

    #[test]
    fn launcher_anti_air_ground_bounce_priority_and_trade_behave_deterministically() {
        let cfg = combat_fixture_config();

        // 1. Launcher + Ground Bounce once per combo
        let mut st = GameState::new(&cfg);
        st.fighters[0].pos.x = Fix::lit("-0.45");
        st.fighters[1].pos.x = Fix::lit("0.45");
        st.advance_frame(&cfg, [RawInput(RawInput::ATTACK_GUARD_BREAK), RawInput::NONE]);
        let mut saw_gb = 0u32;
        for f in 0..45 {
            let p1_in = if f == 8 {
                RawInput(RawInput::ATTACK_GUARD_BREAK)
            } else {
                RawInput::NONE
            };
            let seq0 = st.events.total_emitted();
            st.advance_frame(&cfg, [p1_in, RawInput::NONE]);
            saw_gb += st
                .events
                .iter()
                .filter(|e| e.seq >= seq0 && matches!(e.kind, SimEventKind::GroundBounce { player: 1 }))
                .count() as u32;
        }
        assert_eq!(saw_gb, 1, "combo must emit GroundBounce at most once");

        // 2. Priority Super (rank 4) beats Light (rank 1) cleanly on same-frame active hitboxes
        let mut prio = GameState::new(&cfg);
        prio.fighters[0].pos.x = Fix::lit("-0.45");
        prio.fighters[1].pos.x = Fix::lit("0.45");
        prio.fighters[0].kairos_meter = 100;
        prio.advance_frame(&cfg, [RawInput(RawInput::SUPER_ATTACK), RawInput::NONE]);
        for f in 0..25 {
            let p2_in = if f == 12 {
                RawInput(RawInput::ATTACK_LIGHT)
            } else {
                RawInput::NONE
            };
            prio.advance_frame(&cfg, [RawInput::NONE, p2_in]);
        }
        assert_eq!(prio.fighters[0].hp, 1000, "Super priority must win clash without taking P2 Light trade");
        assert!(prio.fighters[1].hp < 1000);

        // 3. Equal priority (Light vs Light) triggers Trade
        let mut trade = GameState::new(&cfg);
        trade.fighters[0].pos.x = Fix::lit("-0.45");
        trade.fighters[1].pos.x = Fix::lit("0.45");
        trade.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput(RawInput::ATTACK_LIGHT)]);
        let mut saw_trade = false;
        for _ in 0..15 {
            let seq0 = trade.events.total_emitted();
            trade.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            if trade
                .events
                .iter()
                .any(|e| e.seq >= seq0 && matches!(e.kind, SimEventKind::Trade { .. }))
            {
                saw_trade = true;
            }
        }
        assert!(saw_trade, "same-priority simultaneous hitboxes must trade");
        assert!(trade.fighters[0].hp < 1000 && trade.fighters[1].hp < 1000);
    }

    #[test]
    fn kairos_economy_25_50_100_super_freeze_and_round_carry() {
        let cfg = combat_fixture_config();
        let mut st = GameState::new(&cfg);
        st.fighters[0].pos.x = Fix::lit("-0.55");
        st.fighters[1].pos.x = Fix::lit("0.45");

        // Below 25 meter: EX is blocked
        st.fighters[0].kairos_meter = 24;
        let seq0 = st.events.total_emitted();
        st.advance_frame(&cfg, [RawInput(RawInput::EX_SPECIAL), RawInput::NONE]);
        assert!(!st
            .events
            .iter()
            .any(|e| e.seq >= seq0 && matches!(e.kind, SimEventKind::ExActivated { .. })));

        // Exactly 25 meter: EX fires and consumes 25
        st.fighters[0].kairos_meter = 25;
        let seq1 = st.events.total_emitted();
        st.advance_frame(&cfg, [RawInput(RawInput::EX_SPECIAL), RawInput::NONE]);
        assert!(st
            .events
            .iter()
            .any(|e| e.seq >= seq1 && matches!(e.kind, SimEventKind::ExActivated { player: 0, .. })));
        assert_eq!(st.fighters[0].kairos_meter, 0);

        // Super blocked at 99, fires at 100 with 14f super freeze and consumes 100
        let mut blocked_sup = GameState::new(&cfg);
        blocked_sup.fighters[0].pos.x = Fix::lit("-0.55");
        blocked_sup.fighters[1].pos.x = Fix::lit("0.45");
        blocked_sup.fighters[0].kairos_meter = 99;
        let seq2 = blocked_sup.events.total_emitted();
        blocked_sup.advance_frame(&cfg, [RawInput(RawInput::SUPER_ATTACK), RawInput::NONE]);
        assert!(!blocked_sup
            .events
            .iter()
            .any(|e| e.seq >= seq2 && matches!(e.kind, SimEventKind::SuperActivated { .. })));

        let mut sup_a = GameState::new(&cfg);
        let mut sup_b = GameState::new(&cfg);
        sup_a.fighters[0].pos.x = Fix::lit("-0.55");
        sup_a.fighters[1].pos.x = Fix::lit("0.45");
        sup_b.fighters[0].pos.x = Fix::lit("-0.55");
        sup_b.fighters[1].pos.x = Fix::lit("0.45");
        sup_a.fighters[0].kairos_meter = 100;
        sup_b.fighters[0].kairos_meter = 100;
        let seq3 = sup_a.events.total_emitted();
        sup_a.advance_frame(&cfg, [RawInput(RawInput::SUPER_ATTACK), RawInput::NONE]);
        sup_b.advance_frame(&cfg, [RawInput(RawInput::SUPER_ATTACK), RawInput::NONE]);
        assert!(sup_a.events.iter().any(|e| {
            e.seq >= seq3
                && matches!(
                    e.kind,
                    SimEventKind::SuperActivated {
                        player: 0,
                        flash_frames: 14,
                        ..
                    }
                )
        }));
        assert_eq!(sup_a.super_freeze_remaining, 14);
        assert_eq!(sup_a.fighters[0].kairos_meter, 0);
        for _ in 0..25 {
            sup_a.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
            sup_b.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }
        assert_eq!(sup_a.blake3_hash(), sup_b.blake3_hash());
    }
}
