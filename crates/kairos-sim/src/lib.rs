#![forbid(unsafe_code)]
//! Deterministic 60Hz 3D Arena Fighter simulation for KAIROS.
//!
//! Strictly forbids `f32`/`f64`, `std::time`, `HashMap`, non-deterministic RNG,
//! and any rendering/window/audio/mod-loading dependencies.

pub mod arena;
pub mod input;
pub mod sim;
pub mod state;

pub use arena::{Arena2D, ArenaContact, ArenaError, EdgeProp, MAX_ARENA_VERTS};
pub use input::{BUFFER_TOLERANCE_FRAMES, CleanInput, INPUT_BUFFER_CAPACITY, InputBuffer, RawInput};
pub use state::{
    CUSTOM_DATA_BYTES, Fighter, FighterSimStats, FighterState, GameState, MAX_MOVE_FRAMES,
    MAX_PROJECTILES, MoveKind, Projectile, SIM_EVENT_CAPACITY, SimEvent, SimEventKind,
    SimEventQueue, SimMoveData,
};

/// Maximum moves registered per character in [`SimConfig`] during Phase 1–2.
pub const MAX_SIM_MOVES: usize = 8;

/// Immutable match configuration constructed from mod data before running simulation frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimConfig {
    pub arena: Arena2D,
    pub fighters: [FighterSimStats; 2],
    pub moves: [SimMoveData; MAX_SIM_MOVES],
    pub move_count: usize,
}

impl SimConfig {
    pub fn from_parts(
        arena: Arena2D,
        fighters: [FighterSimStats; 2],
        moves: [SimMoveData; MAX_SIM_MOVES],
        move_count: usize,
    ) -> Self {
        Self {
            arena,
            fighters,
            moves,
            move_count,
        }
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
        };

        SimConfig::from_parts(
            arena,
            [stats, stats],
            [
                jab,
                energy_blast,
                jab,
                jab,
                jab,
                jab,
                jab,
                jab,
            ],
            2,
        )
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
            cfg.fighters[1].max_hp - cfg.moves[1].damage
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
}
