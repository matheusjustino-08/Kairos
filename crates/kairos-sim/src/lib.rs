#![forbid(unsafe_code)]
//! Deterministic 60Hz fighting game simulation for KAIROS.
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
    AttackHeight, CUSTOM_DATA_BYTES, Fighter, FighterSimStats, FighterState, GameState,
    MAX_MOVE_FRAMES, SIM_EVENT_CAPACITY, SimEvent, SimEventKind, SimEventQueue, SimMoveData,
};

/// Maximum moves registered in [`SimConfig`] during Phase 1–2.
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
            (Vec2Fix::new(Fix::lit("6.0"), Fix::lit("2.5")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("2.5"), Fix::lit("6.0")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("-2.5"), Fix::lit("6.0")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("-6.0"), Fix::lit("2.5")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("-6.0"), Fix::lit("-2.5")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("-2.5"), Fix::lit("-6.0")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("2.5"), Fix::lit("-6.0")), EdgeProp::WallSplat),
            (Vec2Fix::new(Fix::lit("6.0"), Fix::lit("-2.5")), EdgeProp::WallSplat),
        ];
        let arena = Arena2D::from_vertices(
            &verts,
            Vec2Fix::new(Fix::lit("-1.25"), Fix::ZERO),
            Vec2Fix::new(Fix::lit("1.25"), Fix::ZERO),
        )
        .expect("valid octagon arena");

        let stats = FighterSimStats {
            max_hp: 1000,
            walk_forward_speed: Fix::lit("0.065"),
            walk_backward_speed: Fix::lit("0.050"),
            sidestep_speed: Fix::lit("0.075"),
            sidestep_duration_frames: 18,
            pushbox_radius: Fix::lit("0.35"),
            pushbox_height: Fix::lit("1.80"),
            hurtbox_radius: Fix::lit("0.28"),
            hurtbox_bottom_y: Fix::lit("0.10"),
            hurtbox_top_y: Fix::lit("1.75"),
        };

        let mut root_motion = [Vec3Fix::ZERO; MAX_MOVE_FRAMES];
        // Baked root motion lunge across startup frames 0..6
        for item in root_motion.iter_mut().take(6) {
            item.x = Fix::lit("0.03");
        }

        let jab = SimMoveData {
            startup_frames: 7,
            active_frames: 3,
            recovery_frames: 12,
            damage: 80,
            chip_damage: 0,
            hitstop_frames: 8,
            hitstun_frames: 17,
            blockstun_frames: 10,
            pushback_on_hit: Fix::lit("0.45"),
            pushback_on_block: Fix::lit("0.35"),
            height: AttackHeight::High,
            homing: false,
            high_crush: false,
            low_crush: false,
            hitbox_radius: Fix::lit("0.15"),
            hitbox_a: Vec3Fix::new(Fix::lit("0.25"), Fix::lit("1.35"), Fix::lit("0.10")),
            hitbox_b: Vec3Fix::new(Fix::lit("1.15"), Fix::lit("1.40"), Fix::lit("0.00")),
            root_motion,
            root_motion_len: 22,
        };

        SimConfig::from_parts(arena, [stats, stats], [jab; MAX_SIM_MOVES], 1)
    }

    #[test]
    fn jab_hits_and_applies_hitstop_hitstun_and_damage() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);

        for _ in 0..20 {
            state.advance_frame(&cfg, [RawInput(RawInput::FORWARD), RawInput::NONE]);
        }
        let pos_before_jab = state.fighters[0].pos.x;

        let initial_hp = state.fighters[1].hp;
        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_1), RawInput::NONE]);
        assert!(matches!(
            state.fighters[0].state,
            FighterState::Attack {
                move_id: 0,
                elapsed: 0,
                ..
            }
        ));
        // Root motion delta applied on frame 0
        assert_eq!(state.fighters[0].pos.x, pos_before_jab + Fix::lit("0.03"));

        for _ in 0..7 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }

        assert_eq!(state.fighters[1].hp, initial_hp - cfg.moves[0].damage);
        assert!(matches!(
            state.fighters[1].state,
            FighterState::Hitstun { .. }
        ));
        assert_eq!(state.hitstop_remaining, cfg.moves[0].hitstop_frames);
    }

    #[test]
    fn jab_blocked_applies_blockstun_and_zero_damage() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);

        for _ in 0..25 {
            state.advance_frame(&cfg, [RawInput(RawInput::FORWARD), RawInput::NONE]);
        }
        let initial_hp = state.fighters[1].hp;

        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_1), RawInput(RawInput::BACK)]);
        for _ in 0..7 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::BACK)]);
        }

        assert_eq!(state.fighters[1].hp, initial_hp);
        assert!(matches!(
            state.fighters[1].state,
            FighterState::Blockstun { .. }
        ));
        assert_eq!(state.hitstop_remaining, cfg.moves[0].hitstop_frames);
    }

    #[test]
    fn sidestep_evades_linear_jab_because_tracking_locks_on_startup() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);

        for _ in 0..20 {
            state.advance_frame(&cfg, [RawInput(RawInput::FORWARD), RawInput::NONE]);
        }
        let initial_hp = state.fighters[1].hp;

        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_1), RawInput(RawInput::UP)]);
        assert!(state.fighters[0].tracking_locked);

        for _ in 0..22 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::UP)]);
        }

        assert_eq!(state.fighters[1].hp, initial_hp);
        assert!(state.fighters[1].pos.z.abs() > Fix::lit("0.5"));
    }

    #[test]
    fn wall_pushback_transfers_to_attacker_when_defender_cornered() {
        let cfg = fixture_config();
        let mut state = GameState::new(&cfg);

        let p2_wall = cfg
            .arena
            .constrain_circle(Vec2Fix::new(Fix::lit("6.0"), Fix::ZERO), cfg.fighters[1].pushbox_radius);
        state.fighters[1].pos = Vec3Fix::from_xz(p2_wall.constrained_pos, Fix::ZERO);
        state.fighters[0].pos = Vec3Fix::new(
            p2_wall.constrained_pos.x - Fix::lit("1.10"),
            Fix::ZERO,
            Fix::ZERO,
        );

        let p1_x_before_hit = state.fighters[0].pos.x;
        let p2_x_before_hit = state.fighters[1].pos.x;

        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_1), RawInput::NONE]);
        for _ in 0..7 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }

        assert_eq!(state.fighters[1].pos.x, p2_x_before_hit);
        assert!(state.fighters[0].pos.x < p1_x_before_hit);
        assert!(
            state
                .events
                .iter()
                .any(|e| matches!(e.kind, SimEventKind::WallContact { player: 1, .. }))
        );
    }

    #[test]
    fn determinism_1000_frames_blake3_matches_identically() {
        let cfg = fixture_config();

        fn run_1000_frames(cfg: &SimConfig) -> ([u8; 32], GameState) {
            let mut state = GameState::new(cfg);
            for f in 0u32..1000 {
                let p1 = match f % 80 {
                    0..=14 => RawInput(RawInput::FORWARD),
                    15..=17 => RawInput(RawInput::ATTACK_1),
                    30..=42 => RawInput(RawInput::UP),
                    50..=60 => RawInput(RawInput::BACK),
                    65 => RawInput(RawInput::ATTACK_1),
                    _ => RawInput::NONE,
                };
                let p2 = match (f + 20) % 90 {
                    0..=10 => RawInput(RawInput::BACK),
                    11..=25 => RawInput(RawInput::DOWN),
                    40 => RawInput(RawInput::ATTACK_1),
                    60..=75 => RawInput(RawInput::FORWARD),
                    _ => RawInput::NONE,
                };
                state.advance_frame(cfg, [p1, p2]);
            }
            let hash = state.blake3_hash();
            (hash, state)
        }

        let (hash_a, state_a) = run_1000_frames(&cfg);
        let (hash_b, state_b) = run_1000_frames(&cfg);

        assert_eq!(hash_a, hash_b, "BLAKE3 hashes must be bit-for-bit identical");
        assert_eq!(state_a.frame, 1000);
        assert_eq!(state_a, state_b);
        assert!(state_a.events.total_emitted() > 0);
        assert!(
            state_a.fighters[0].hp < cfg.fighters[0].max_hp
                || state_a.fighters[1].hp < cfg.fighters[1].max_hp
        );
    }
}
