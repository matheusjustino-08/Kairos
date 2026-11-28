#![forbid(unsafe_code)]
//! Deterministic 60Hz fighting game simulation for KAIROS.
//!
//! Strictly forbids `f32`/`f64`, `std::time`, `HashMap`, non-deterministic RNG,
//! and any rendering/window/audio dependencies.

pub mod arena;
pub mod input;
pub mod sim;
pub mod state;

pub use arena::{Arena2D, ArenaContact, ArenaError, MAX_ARENA_VERTS};
pub use input::{BUFFER_TOLERANCE_FRAMES, CleanInput, INPUT_BUFFER_CAPACITY, InputBuffer, RawInput};
pub use state::{
    CUSTOM_DATA_BYTES, Fighter, FighterSimStats, FighterState, GameState, SIM_EVENT_CAPACITY,
    SimEvent, SimEventKind, SimEventQueue, SimMoveData,
};

use kairos_mod::{BaseModPack, FighterStats, MoveDef};

/// Maximum moves registered in [`SimConfig`] during Phase 1.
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
    /// Builds a [`SimConfig`] strictly from the loaded [`BaseModPack`], with zero hardcoded values.
    pub fn from_base_pack(pack: &BaseModPack) -> Result<Self, ArenaError> {
        let arena = Arena2D::from_def(&pack.arena)?;
        let stats = fighter_stats_to_sim(&pack.stats);
        let jab = move_def_to_sim(&pack.jab);

        let mut moves = [jab; MAX_SIM_MOVES];
        moves[0] = jab;

        Ok(Self {
            arena,
            fighters: [stats, stats],
            moves,
            move_count: 1,
        })
    }
}

fn fighter_stats_to_sim(s: &FighterStats) -> FighterSimStats {
    FighterSimStats {
        max_hp: s.max_hp,
        walk_forward_speed: s.walk_forward_speed,
        walk_backward_speed: s.walk_backward_speed,
        sidestep_speed: s.sidestep_speed,
        sidestep_duration_frames: s.sidestep_duration_frames,
        pushbox_radius: s.pushbox_radius,
        pushbox_height: s.pushbox_height,
        hurtbox_radius: s.hurtbox_radius,
        hurtbox_bottom_y: s.hurtbox_bottom_y,
        hurtbox_top_y: s.hurtbox_top_y,
    }
}

fn move_def_to_sim(m: &MoveDef) -> SimMoveData {
    SimMoveData {
        startup_frames: m.startup_frames,
        active_frames: m.active_frames,
        recovery_frames: m.recovery_frames,
        damage: m.damage,
        chip_damage: m.chip_damage,
        hitstop_frames: m.hitstop_frames,
        hitstun_frames: m.hitstun_frames,
        blockstun_frames: m.blockstun_frames,
        pushback_on_hit: m.pushback_on_hit,
        pushback_on_block: m.pushback_on_block,
        height: m.height,
        homing: m.homing,
        high_crush: m.high_crush,
        low_crush: m.low_crush,
        hitbox_radius: m.hitbox_radius,
        hitbox_a: m.hitbox_a,
        hitbox_b: m.hitbox_b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_math::{Fix, Vec2Fix, Vec3Fix};

    fn load_base_config() -> SimConfig {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        SimConfig::from_base_pack(&pack).expect("base arena must validate")
    }

    #[test]
    fn jab_hits_and_applies_hitstop_hitstun_and_damage() {
        let cfg = load_base_config();
        let mut state = GameState::new(&cfg);

        // Walk P1 forward until inside jab range
        for _ in 0..20 {
            state.advance_frame(&cfg, [RawInput(RawInput::FORWARD), RawInput::NONE]);
        }
        assert!(state.fighters[0].pos.x > Fix::lit("-1.25"));

        let initial_hp = state.fighters[1].hp;
        // Press ATTACK_1 on P1
        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_1), RawInput::NONE]);
        assert!(matches!(
            state.fighters[0].state,
            FighterState::Attack {
                move_id: 0,
                elapsed: 0,
                ..
            }
        ));

        // Advance through startup (7 frames) until first active frame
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
        let cfg = load_base_config();
        let mut state = GameState::new(&cfg);

        // Walk P1 forward well inside jab range so walking back during startup stays in reach
        for _ in 0..25 {
            state.advance_frame(&cfg, [RawInput(RawInput::FORWARD), RawInput::NONE]);
        }
        let initial_hp = state.fighters[1].hp;

        // P1 attacks while P2 holds BACK to guard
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
        let cfg = load_base_config();
        let mut state = GameState::new(&cfg);

        // Walk P1 into jab range (~1.2m apart)
        for _ in 0..20 {
            state.advance_frame(&cfg, [RawInput(RawInput::FORWARD), RawInput::NONE]);
        }
        let initial_hp = state.fighters[1].hp;

        // P1 starts jab (homing = false -> tracking locks on frame 0); P2 immediately sidesteps UP.
        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_1), RawInput(RawInput::UP)]);
        assert!(state.fighters[0].tracking_locked);

        // Advance through full jab duration while P2 keeps sidestepping
        for _ in 0..22 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput(RawInput::UP)]);
        }

        // P2 moved laterally out of the locked jab hitbox and took zero damage
        assert_eq!(state.fighters[1].hp, initial_hp);
        assert!(state.fighters[1].pos.z.abs() > Fix::lit("0.5"));
    }

    #[test]
    fn wall_pushback_transfers_to_attacker_when_defender_cornered() {
        let cfg = load_base_config();
        let mut state = GameState::new(&cfg);

        // Position P2 against the +X wall and P1 just in front of P2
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

        // P2 stays pinned at wall; P1 gets pushed backward by transferred pushback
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
        let cfg = load_base_config();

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
        assert!(
            state_a.events.total_emitted() > 0,
            "simulation should have emitted real combat events"
        );
        assert!(
            state_a.fighters[0].hp < cfg.fighters[0].max_hp
                || state_a.fighters[1].hp < cfg.fighters[1].max_hp,
            "at least one hit should have landed during 1000 frames"
        );
    }
}
