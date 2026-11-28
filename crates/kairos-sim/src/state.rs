use kairos_math::{Capsule3D, Fix, Vec3Fix};
use serde::{Deserialize, Serialize};

use crate::arena::EdgeProp;
use crate::input::InputBuffer;

/// Fixed-size custom mod state buffer per fighter (4 KiB), keeping `GameState` flat & stateless for WASM.
pub const CUSTOM_DATA_BYTES: usize = 4096;
/// Fixed ring-buffer capacity for deterministic simulation events.
pub const SIM_EVENT_CAPACITY: usize = 32;
/// Maximum baked 60Hz root-motion frames stored flat inside each [`SimMoveData`].
pub const MAX_MOVE_FRAMES: usize = 128;

/// Hit height property used for guard/crush checks.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttackHeight {
    High,
    Mid,
    Low,
    SpecialMid,
}

/// Copy-only fighter configuration extracted from `FighterStats` at match startup.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FighterSimStats {
    pub max_hp: i32,
    pub walk_forward_speed: Fix,
    pub walk_backward_speed: Fix,
    pub sidestep_speed: Fix,
    pub sidestep_duration_frames: u16,
    pub pushbox_radius: Fix,
    pub pushbox_height: Fix,
    pub hurtbox_radius: Fix,
    pub hurtbox_bottom_y: Fix,
    pub hurtbox_top_y: Fix,
}

/// Copy-only move definition extracted from `MoveDef` + `baked_motion.bin` at match startup.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SimMoveData {
    pub startup_frames: u16,
    pub active_frames: u16,
    pub recovery_frames: u16,
    pub damage: i32,
    pub chip_damage: i32,
    pub hitstop_frames: u16,
    pub hitstun_frames: u16,
    pub blockstun_frames: u16,
    pub pushback_on_hit: Fix,
    pub pushback_on_block: Fix,
    pub height: AttackHeight,
    pub homing: bool,
    pub high_crush: bool,
    pub low_crush: bool,
    pub hitbox_radius: Fix,
    pub hitbox_a: Vec3Fix,
    pub hitbox_b: Vec3Fix,
    pub root_motion: [Vec3Fix; MAX_MOVE_FRAMES],
    pub root_motion_len: u16,
}

impl SimMoveData {
    #[inline]
    pub const fn total_frames(&self) -> u16 {
        self.startup_frames + self.active_frames + self.recovery_frames
    }

    /// Returns the deterministic local-space Root Motion delta (`x=forward, y=up, z=right`)
    /// baked at 60Hz for animation frame `frame_idx`, or zero if outside the baked slice.
    #[inline]
    pub fn root_motion_delta(&self, frame_idx: u16) -> Vec3Fix {
        if frame_idx < self.root_motion_len && (frame_idx as usize) < MAX_MOVE_FRAMES {
            self.root_motion[frame_idx as usize]
        } else {
            Vec3Fix::ZERO
        }
    }
}

/// Core fighter state machine.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FighterState {
    Idle,
    Walk {
        dir: i8,
    },
    Sidestep {
        dir: i8,
        remaining: u16,
    },
    Attack {
        move_id: u16,
        elapsed: u16,
        has_connected: bool,
    },
    Hitstun {
        remaining: u16,
    },
    Blockstun {
        remaining: u16,
    },
}

impl FighterState {
    #[inline]
    pub const fn is_neutral(self) -> bool {
        matches!(
            self,
            Self::Idle | Self::Walk { .. } | Self::Sidestep { .. }
        )
    }

    fn hash_into(self, hasher: &mut blake3::Hasher) {
        match self {
            Self::Idle => {
                hasher.update(&[0u8]);
            }
            Self::Walk { dir } => {
                hasher.update(&[1u8, dir as u8]);
            }
            Self::Sidestep { dir, remaining } => {
                hasher.update(&[2u8, dir as u8]);
                hasher.update(&remaining.to_le_bytes());
            }
            Self::Attack {
                move_id,
                elapsed,
                has_connected,
            } => {
                hasher.update(&[3u8]);
                hasher.update(&move_id.to_le_bytes());
                hasher.update(&elapsed.to_le_bytes());
                hasher.update(&[has_connected as u8]);
            }
            Self::Hitstun { remaining } => {
                hasher.update(&[4u8]);
                hasher.update(&remaining.to_le_bytes());
            }
            Self::Blockstun { remaining } => {
                hasher.update(&[5u8]);
                hasher.update(&remaining.to_le_bytes());
            }
        }
    }
}

/// Flat, rollback-safe fighter state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fighter {
    pub pos: Vec3Fix,
    pub facing: Vec3Fix,
    pub hp: i32,
    pub state: FighterState,
    pub tracking_locked: bool,
    pub input_buffer: InputBuffer,
    pub custom_data: [u8; CUSTOM_DATA_BYTES],
}

impl Fighter {
    pub fn new(pos: Vec3Fix, facing: Vec3Fix, max_hp: i32) -> Self {
        Self {
            pos,
            facing,
            hp: max_hp,
            state: FighterState::Idle,
            tracking_locked: false,
            input_buffer: InputBuffer::new(),
            custom_data: [0u8; CUSTOM_DATA_BYTES],
        }
    }

    /// Vertical pushbox capsule for body-to-body spacing and wall collision.
    pub fn pushbox_capsule(&self, stats: &FighterSimStats) -> Capsule3D {
        let r = stats.pushbox_radius;
        let a = self.pos + Vec3Fix::new(Fix::ZERO, r, Fix::ZERO);
        let top_y = (stats.pushbox_height - r).max(r);
        let b = self.pos + Vec3Fix::new(Fix::ZERO, top_y, Fix::ZERO);
        Capsule3D::new(a, b, r)
    }

    /// Vertical hurtbox capsule used for strike detection and wireframe visualization.
    pub fn hurtbox_capsule(&self, stats: &FighterSimStats) -> Capsule3D {
        let a = self.pos + Vec3Fix::new(Fix::ZERO, stats.hurtbox_bottom_y, Fix::ZERO);
        let b = self.pos + Vec3Fix::new(Fix::ZERO, stats.hurtbox_top_y, Fix::ZERO);
        Capsule3D::new(a, b, stats.hurtbox_radius)
    }

    /// World-space active hitbox capsule when the fighter is within the attack's active window.
    pub fn active_hitbox_capsule(&self, moves: &[SimMoveData]) -> Option<Capsule3D> {
        let FighterState::Attack {
            move_id, elapsed, ..
        } = self.state
        else {
            return None;
        };
        let mv = moves.get(move_id as usize)?;
        if elapsed < mv.startup_frames || elapsed >= mv.startup_frames + mv.active_frames {
            return None;
        }
        Some(self.local_hitbox_capsule(mv))
    }

    /// World-space hitbox capsule for `mv` regardless of whether the current frame is active
    /// (used by the in-game hitbox editor for live gizmo preview).
    pub fn local_hitbox_capsule(&self, mv: &SimMoveData) -> Capsule3D {
        let right = self.facing.perp_right_xz();
        let to_world = |local: Vec3Fix| -> Vec3Fix {
            self.pos + self.facing * local.x + Vec3Fix::UP * local.y + right * local.z
        };
        Capsule3D::new(
            to_world(mv.hitbox_a),
            to_world(mv.hitbox_b),
            mv.hitbox_radius,
        )
    }

    fn hash_into(&self, hasher: &mut blake3::Hasher) {
        hash_vec3(self.pos, hasher);
        hash_vec3(self.facing, hasher);
        hasher.update(&self.hp.to_le_bytes());
        self.state.hash_into(hasher);
        hasher.update(&[self.tracking_locked as u8]);
        self.input_buffer.hash_into(hasher);
        hasher.update(&self.custom_data);
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum SimEventKind {
    #[default]
    None,
    AttackStarted {
        player: u8,
        move_id: u16,
    },
    AttackHit {
        attacker: u8,
        defender: u8,
        move_id: u16,
        damage: i32,
    },
    AttackBlocked {
        attacker: u8,
        defender: u8,
        move_id: u16,
    },
    WallContact {
        player: u8,
        prop: EdgeProp,
    },
    RingOut {
        player: u8,
    },
}

impl SimEventKind {
    fn hash_into(self, hasher: &mut blake3::Hasher) {
        match self {
            Self::None => {
                hasher.update(&[0u8]);
            }
            Self::AttackStarted { player, move_id } => {
                hasher.update(&[1u8, player]);
                hasher.update(&move_id.to_le_bytes());
            }
            Self::AttackHit {
                attacker,
                defender,
                move_id,
                damage,
            } => {
                hasher.update(&[2u8, attacker, defender]);
                hasher.update(&move_id.to_le_bytes());
                hasher.update(&damage.to_le_bytes());
            }
            Self::AttackBlocked {
                attacker,
                defender,
                move_id,
            } => {
                hasher.update(&[3u8, attacker, defender]);
                hasher.update(&move_id.to_le_bytes());
            }
            Self::WallContact { player, prop } => {
                let prop_tag = match prop {
                    EdgeProp::WallSplat => 0u8,
                    EdgeProp::RingOut => 1u8,
                    EdgeProp::WallBreak => 2u8,
                };
                hasher.update(&[4u8, player, prop_tag]);
            }
            Self::RingOut { player } => {
                hasher.update(&[5u8, player]);
            }
        }
    }
}

/// Deterministic simulation event emitted for audio/VFX consumption with rollback deduplication.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct SimEvent {
    pub frame: u32,
    pub seq: u32,
    pub kind: SimEventKind,
    pub pos: Vec3Fix,
}

impl SimEvent {
    fn hash_into(self, hasher: &mut blake3::Hasher) {
        hasher.update(&self.frame.to_le_bytes());
        hasher.update(&self.seq.to_le_bytes());
        self.kind.hash_into(hasher);
        hash_vec3(self.pos, hasher);
    }
}

/// Fixed-capacity ring-buffer of simulation events stored directly inside [`GameState`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimEventQueue {
    events: [SimEvent; SIM_EVENT_CAPACITY],
    head: u8,
    count: u8,
    next_seq: u32,
}

impl Default for SimEventQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl SimEventQueue {
    pub const fn new() -> Self {
        Self {
            events: [SimEvent {
                frame: 0,
                seq: 0,
                kind: SimEventKind::None,
                pos: Vec3Fix::ZERO,
            }; SIM_EVENT_CAPACITY],
            head: 0,
            count: 0,
            next_seq: 0,
        }
    }

    pub fn push(&mut self, frame: u32, kind: SimEventKind, pos: Vec3Fix) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);

        let evt = SimEvent {
            frame,
            seq,
            kind,
            pos,
        };
        let tail = ((self.head as usize) + (self.count as usize)) % SIM_EVENT_CAPACITY;
        if (self.count as usize) == SIM_EVENT_CAPACITY {
            self.events[self.head as usize] = evt;
            self.head = ((self.head as usize + 1) % SIM_EVENT_CAPACITY) as u8;
        } else {
            self.events[tail] = evt;
            self.count += 1;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &SimEvent> {
        let head = self.head as usize;
        let count = self.count as usize;
        (0..count).map(move |i| &self.events[(head + i) % SIM_EVENT_CAPACITY])
    }

    pub fn total_emitted(&self) -> u32 {
        self.next_seq
    }

    fn hash_into(&self, hasher: &mut blake3::Hasher) {
        hasher.update(&[self.head, self.count]);
        hasher.update(&self.next_seq.to_le_bytes());
        for evt in &self.events {
            evt.hash_into(hasher);
        }
    }
}

/// Flat, rollback-friendly 60Hz game state. Contains zero heap allocations or floating-point values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub frame: u32,
    pub hitstop_remaining: u16,
    pub fighters: [Fighter; 2],
    pub events: SimEventQueue,
}

impl GameState {
    /// Computes a canonical deterministic BLAKE3 hash across every field of [`GameState`].
    pub fn blake3_hash(&self) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(&self.frame.to_le_bytes());
        hasher.update(&self.hitstop_remaining.to_le_bytes());
        self.fighters[0].hash_into(&mut hasher);
        self.fighters[1].hash_into(&mut hasher);
        self.events.hash_into(&mut hasher);
        *hasher.finalize().as_bytes()
    }

    /// Returns a 128-bit deterministic checksum suitable for GGRS `SyncTestSession` / P2P desync checks.
    pub fn blake3_checksum_u128(&self) -> u128 {
        let digest = self.blake3_hash();
        let mut bytes = [0u8; 16];
        bytes.copy_from_slice(&digest[..16]);
        u128::from_le_bytes(bytes)
    }
}

#[inline]
fn hash_vec3(v: Vec3Fix, hasher: &mut blake3::Hasher) {
    hasher.update(&v.x.to_bits().to_le_bytes());
    hasher.update(&v.y.to_bits().to_le_bytes());
    hasher.update(&v.z.to_bits().to_le_bytes());
}
