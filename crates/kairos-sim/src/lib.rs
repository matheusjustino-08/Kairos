#![forbid(unsafe_code)]
//! Deterministic 60Hz 3D Arena Fighter simulation for KAIROS.
//!
//! Strictly forbids `f32`/`f64`, `std::time`, `HashMap`, non-deterministic RNG,
//! and any rendering/window/audio/mod-loading dependencies.

pub mod arena;
pub mod input;
pub mod script;
pub mod sim;
pub mod state;

pub use arena::{Arena2D, ArenaContact, ArenaError, EdgeProp, MAX_ARENA_VERTS};
pub use input::{
    BUFFER_TOLERANCE_FRAMES, CleanInput, INPUT_BUFFER_CAPACITY, InputBuffer, RawInput,
    TriggerButton,
};
pub use script::{NoopScriptHost, SimHook, SimScriptHost};
pub use state::{
    CUSTOM_DATA_BYTES, Fighter, FighterMoveSet, FighterSimStats, FighterState, GameState,
    MAX_MOVE_FRAMES, MAX_MOVE_TRIGGERS, MAX_PROJECTILES, MAX_SIM_MOVES, MOVE_TAG_LEN, MoveKind,
    MoveTrigger, Projectile, SIM_EVENT_CAPACITY, SimEvent, SimEventKind, SimEventQueue,
    SimMoveData, TriggerContext,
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
mod tests {
    use super::*;
    use kairos_math::{Fix, Vec2Fix, Vec3Fix};

    fn fixture_config() -> SimConfig {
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
}
