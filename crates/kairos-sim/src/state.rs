use kairos_math::{Capsule3D, Fix, Vec3Fix};
use serde::{Deserialize, Serialize};

use crate::arena::EdgeProp;
use crate::input::{InputBuffer, TriggerButton};

/// Fixed-size custom mod state buffer per fighter (4 KiB), keeping `GameState` flat & stateless for WASM.
pub const CUSTOM_DATA_BYTES: usize = 4096;
/// Fixed ring-buffer capacity for deterministic simulation events.
pub const SIM_EVENT_CAPACITY: usize = 64;
/// Maximum baked 60Hz root-motion frames stored flat inside each [`SimMoveData`].
pub const MAX_MOVE_FRAMES: usize = 128;
/// Maximum simultaneous 3D projectiles stored flat inside [`GameState`].
pub const MAX_PROJECTILES: usize = 8;
/// Maximum moves registered per fighter in [`FighterMoveSet`].
pub const MAX_SIM_MOVES: usize = 16;
/// Maximum declarative move trigger entries per fighter in [`FighterMoveSet`].
pub const MAX_MOVE_TRIGGERS: usize = 32;
/// Fixed-length ASCII buffer storing the animation clip name for each move.
pub const MOVE_TAG_LEN: usize = 24;
/// Maximum universal Kairós meter capacity.
pub const MAX_KAIROS_METER: i32 = 100;
/// Kairós meter cost for EX Specials.
pub const EX_SPECIAL_COST: i32 = 25;
/// Kairós meter cost for Offensive and Defensive (Guard Push) cancels.
pub const KAIROS_CANCEL_COST_MAIN: i32 = 50;
/// Kairós meter cost for Neutral Snap-Step cancels.
pub const KAIROS_CANCEL_COST_STEP: i32 = 25;
/// Kairós meter cost for Super Attacks.
pub const SUPER_ATTACK_COST: i32 = 100;
/// Deterministic Throw Tech window in frames after throw contact.
pub const THROW_TECH_WINDOW_FRAMES: u8 = 7;
/// Fresh guard activation window (in frames) granting a risk-free Perfect Parry.
pub const PERFECT_PARRY_WINDOW_FRAMES: u16 = 5;
/// Maximum consecutive unblocked hits before forced hard knockdown ends the combo.
pub const MAX_COMBO_HITS_BEFORE_KNOCKDOWN: u16 = 10;
/// Maximum fixed-point combo decay accumulation before forced hard knockdown.
pub const COMBO_DECAY_KNOCKDOWN_LIMIT: Fix = Fix::lit("1.20");
/// Frames a knocked-down fighter remains grounded/unable to act before rising.
pub const KNOCKDOWN_FRAMES: u16 = 26;
/// Wakeup invulnerability frames granted upon rising cleanly from hard knockdown.
pub const WAKEUP_INVULN_FRAMES: u16 = 12;

/// Contextual flavor of the universal Kairós Cancel button.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KairosCancelKind {
    Offensive,
    Defensive,
    Neutral,
}

/// Kind of attack move in the 3D Arena Fighter core.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MoveKind {
    Melee,
    Projectile,
    Throw,
    CommandGrab,
}

/// Copy-only fighter configuration extracted from `FighterStats` at match startup.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FighterSimStats {
    pub max_hp: i32,
    pub max_stamina: i32,
    pub stamina_regen_per_frame: i32,
    pub max_guard_gauge: i32,
    pub guard_regen_per_frame: i32,
    pub guard_break_stun_frames: u16,
    pub run_speed: Fix,
    pub jump_velocity: Fix,
    pub gravity: Fix,
    pub air_drift_accel: Fix,
    pub max_air_horizontal_speed: Fix,
    pub dash_speed: Fix,
    pub dash_duration_frames: u16,
    pub dash_cancel_frame: u16,
    pub dash_stamina_cost: i32,
    pub dodge_duration_frames: u16,
    pub dodge_invuln_frames: u16,
    pub dodge_speed: Fix,
    pub dodge_stamina_cost: i32,
    pub substitution_stamina_cost: i32,
    pub pushbox_radius: Fix,
    pub pushbox_height: Fix,
    pub hurtbox_radius: Fix,
    pub hurtbox_bottom_y: Fix,
    pub hurtbox_top_y: Fix,
}

/// Copy-only move definition extracted from `MoveDef` + `baked_motion.bin` at match startup.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SimMoveData {
    pub kind: MoveKind,
    pub air_ok: bool,
    pub tracking_frames: u16,
    pub cancel_into_dash_on_hit: bool,
    pub startup_frames: u16,
    pub active_frames: u16,
    pub recovery_frames: u16,
    pub damage: i32,
    pub chip_damage: i32,
    pub guard_damage: i32,
    pub stamina_cost: i32,
    pub hitstop_frames: u16,
    pub hitstun_frames: u16,
    pub blockstun_frames: u16,
    pub pushback_on_hit: Fix,
    pub pushback_on_block: Fix,
    pub launch_vel_y: Fix,
    pub hitbox_radius: Fix,
    pub hitbox_a: Vec3Fix,
    pub hitbox_b: Vec3Fix,
    pub projectile_speed: Fix,
    pub projectile_radius: Fix,
    pub projectile_lifetime_frames: u16,
    pub projectile_spawn_offset: Vec3Fix,
    pub launcher: bool,
    pub anti_air: bool,
    pub ground_bounce: bool,
    pub kairos_cost: i32,
    pub super_flash_frames: u16,
    pub armor_hits: u8,
    pub wall_bounce: bool,
    pub dual_projectile: bool,
    pub root_motion: [Vec3Fix; MAX_MOVE_FRAMES],
    pub root_motion_len: u16,
    pub anim_tag: [u8; MOVE_TAG_LEN],
}

impl Default for SimMoveData {
    fn default() -> Self {
        Self {
            kind: MoveKind::Melee,
            air_ok: false,
            tracking_frames: 0,
            cancel_into_dash_on_hit: false,
            startup_frames: 1,
            active_frames: 1,
            recovery_frames: 1,
            damage: 0,
            chip_damage: 0,
            guard_damage: 0,
            stamina_cost: 0,
            hitstop_frames: 0,
            hitstun_frames: 0,
            blockstun_frames: 0,
            pushback_on_hit: Fix::ZERO,
            pushback_on_block: Fix::ZERO,
            launch_vel_y: Fix::ZERO,
            hitbox_radius: Fix::ZERO,
            hitbox_a: Vec3Fix::ZERO,
            hitbox_b: Vec3Fix::ZERO,
            projectile_speed: Fix::ZERO,
            projectile_radius: Fix::ZERO,
            projectile_lifetime_frames: 0,
            projectile_spawn_offset: Vec3Fix::ZERO,
            launcher: false,
            anti_air: false,
            ground_bounce: false,
            kairos_cost: 0,
            super_flash_frames: 0,
            armor_hits: 0,
            wall_bounce: false,
            dual_projectile: false,
            root_motion: [Vec3Fix::ZERO; MAX_MOVE_FRAMES],
            root_motion_len: 0,
            anim_tag: [0u8; MOVE_TAG_LEN],
        }
    }
}

impl SimMoveData {
    #[inline]
    pub const fn total_frames(&self) -> u16 {
        self.startup_frames + self.active_frames + self.recovery_frames
    }

    /// Deterministic attack clash priority (`4`=Super, `3`=Heavy/EX, `2`=Medium, `1`=Light).
    #[inline]
    pub const fn priority_rank(&self) -> u8 {
        if self.kairos_cost >= SUPER_ATTACK_COST || self.super_flash_frames > 0 {
            4
        } else if self.kairos_cost >= EX_SPECIAL_COST
            || self.damage >= 110
            || self.guard_damage >= 220
        {
            3
        } else if self.damage >= 85 {
            2
        } else {
            1
        }
    }

    /// Encodes up to `MOVE_TAG_LEN` UTF-8/ASCII bytes of an animation clip tag.
    pub fn encode_anim_tag(name: &str) -> [u8; MOVE_TAG_LEN] {
        let mut buf = [0u8; MOVE_TAG_LEN];
        let bytes = name.as_bytes();
        let len = bytes.len().min(MOVE_TAG_LEN);
        buf[..len].copy_from_slice(&bytes[..len]);
        buf
    }

    /// Returns the move's animation clip name (trimmed at the first NUL byte), if present.
    pub fn anim_name(&self) -> &str {
        let len = self
            .anim_tag
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(MOVE_TAG_LEN);
        core::str::from_utf8(&self.anim_tag[..len]).unwrap_or("")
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

/// Execution context condition for a declarative [`MoveTrigger`].
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TriggerContext {
    #[default]
    Any,
    Ground,
    Air,
    Dash,
    Combo,
}

/// Declarative entry mapping a player input button + fighter context to a move index.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MoveTrigger {
    pub button: TriggerButton,
    pub context: TriggerContext,
    pub move_id: u16,
    pub from_move_id: Option<u16>,
    pub priority: u8,
}

impl Default for MoveTrigger {
    fn default() -> Self {
        Self {
            button: TriggerButton::Light,
            context: TriggerContext::Any,
            move_id: 0,
            from_move_id: None,
            priority: 0,
        }
    }
}

/// Per-fighter move table and declarative trigger bindings stored immutably inside `SimConfig`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FighterMoveSet {
    pub moves: Vec<SimMoveData>,
    pub triggers: Vec<MoveTrigger>,
}

impl FighterMoveSet {
    /// Builds a validated moveset with triggers sorted deterministically by descending priority.
    pub fn new(moves: Vec<SimMoveData>, mut triggers: Vec<MoveTrigger>) -> Self {
        triggers.sort_by(|a, b| b.priority.cmp(&a.priority));
        Self { moves, triggers }
    }

    /// Generates fallback declarative triggers from `MoveKind` when a mod omits `triggers.toml`.
    pub fn with_default_triggers(moves: Vec<SimMoveData>) -> Self {
        let mut triggers = Vec::new();
        let mut has_light = false;
        let mut has_proj = false;
        let mut has_throw = false;
        let mut has_ex = false;
        let mut has_super = false;

        for (idx, mv) in moves.iter().enumerate() {
            if mv.kairos_cost >= SUPER_ATTACK_COST && !has_super {
                triggers.push(MoveTrigger {
                    button: TriggerButton::Super,
                    context: TriggerContext::Any,
                    move_id: idx as u16,
                    from_move_id: None,
                    priority: 50,
                });
                has_super = true;
                continue;
            }
            if mv.kairos_cost >= EX_SPECIAL_COST && !has_ex {
                triggers.push(MoveTrigger {
                    button: TriggerButton::ExSpecial,
                    context: TriggerContext::Any,
                    move_id: idx as u16,
                    from_move_id: None,
                    priority: 40,
                });
                has_ex = true;
                continue;
            }
            match mv.kind {
                MoveKind::Melee if !has_light => {
                    triggers.push(MoveTrigger {
                        button: TriggerButton::Light,
                        context: TriggerContext::Any,
                        move_id: idx as u16,
                        from_move_id: None,
                        priority: 10,
                    });
                    has_light = true;
                }
                MoveKind::Projectile if !has_proj => {
                    triggers.push(MoveTrigger {
                        button: TriggerButton::Projectile,
                        context: TriggerContext::Any,
                        move_id: idx as u16,
                        from_move_id: None,
                        priority: 10,
                    });
                    has_proj = true;
                }
                MoveKind::Throw | MoveKind::CommandGrab if !has_throw => {
                    triggers.push(MoveTrigger {
                        button: TriggerButton::Throw,
                        context: TriggerContext::Ground,
                        move_id: idx as u16,
                        from_move_id: None,
                        priority: 35,
                    });
                    has_throw = true;
                }
                _ => {}
            }
        }

        Self::new(moves, triggers)
    }
}

/// Core 3D Arena Fighter state machine.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FighterState {
    Idle,
    Run,
    Jump,
    Dash {
        dir: Vec3Fix,
        elapsed: u16,
        homing: bool,
    },
    Guard,
    Dodge {
        dir: Vec3Fix,
        elapsed: u16,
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
    GuardBreak {
        remaining: u16,
    },
    Knockdown {
        remaining: u16,
    },
    Thrown {
        by: u8,
        move_id: u16,
        techable: bool,
        tech_window: u8,
        remaining: u16,
        back_throw: bool,
    },
}

impl FighterState {
    #[inline]
    pub const fn is_neutral(self) -> bool {
        matches!(self, Self::Idle | Self::Run | Self::Jump)
    }

    fn hash_into(self, hasher: &mut blake3::Hasher) {
        match self {
            Self::Idle => {
                hasher.update(&[0u8]);
            }
            Self::Run => {
                hasher.update(&[1u8]);
            }
            Self::Jump => {
                hasher.update(&[2u8]);
            }
            Self::Dash {
                dir,
                elapsed,
                homing,
            } => {
                hasher.update(&[3u8]);
                hash_vec3(dir, hasher);
                hasher.update(&elapsed.to_le_bytes());
                hasher.update(&[homing as u8]);
            }
            Self::Guard => {
                hasher.update(&[4u8]);
            }
            Self::Dodge { dir, elapsed } => {
                hasher.update(&[5u8]);
                hash_vec3(dir, hasher);
                hasher.update(&elapsed.to_le_bytes());
            }
            Self::Attack {
                move_id,
                elapsed,
                has_connected,
            } => {
                hasher.update(&[6u8]);
                hasher.update(&move_id.to_le_bytes());
                hasher.update(&elapsed.to_le_bytes());
                hasher.update(&[has_connected as u8]);
            }
            Self::Hitstun { remaining } => {
                hasher.update(&[7u8]);
                hasher.update(&remaining.to_le_bytes());
            }
            Self::Blockstun { remaining } => {
                hasher.update(&[8u8]);
                hasher.update(&remaining.to_le_bytes());
            }
            Self::GuardBreak { remaining } => {
                hasher.update(&[9u8]);
                hasher.update(&remaining.to_le_bytes());
            }
            Self::Knockdown { remaining } => {
                hasher.update(&[10u8]);
                hasher.update(&remaining.to_le_bytes());
            }
            Self::Thrown {
                by,
                move_id,
                techable,
                tech_window,
                remaining,
                back_throw,
            } => {
                hasher.update(&[11u8, by, techable as u8, tech_window, back_throw as u8]);
                hasher.update(&move_id.to_le_bytes());
                hasher.update(&remaining.to_le_bytes());
            }
        }
    }
}

/// Flat, rollback-safe fighter state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fighter {
    pub pos: Vec3Fix,
    pub vel: Vec3Fix,
    pub facing: Vec3Fix,
    pub lock_dir: Vec3Fix,
    pub hp: i32,
    pub stamina: i32,
    pub guard_gauge: i32,
    pub posture: i32,
    pub guard_frames: u16,
    pub kairos_meter: i32,
    pub grounded: bool,
    pub air_dashes_used: u8,
    pub landing_frames: u8,
    pub dash_cooldown_frames: u16,
    pub combo_hits_taken: u16,
    pub combo_decay_accum: Fix,
    pub ground_bounce_used_in_combo: bool,
    pub pending_ground_bounce: bool,
    pub wall_splat_used_in_combo: bool,
    pub armor_remaining: u8,
    pub wakeup_invuln_frames: u16,
    pub state: FighterState,
    pub tracking_locked: bool,
    pub input_buffer: InputBuffer,
    pub custom_data: [u8; CUSTOM_DATA_BYTES],
}

impl Fighter {
    pub fn new(pos: Vec3Fix, facing: Vec3Fix, stats: &FighterSimStats) -> Self {
        Self {
            pos,
            vel: Vec3Fix::ZERO,
            facing,
            lock_dir: facing,
            hp: stats.max_hp.max(1),
            stamina: stats.max_stamina.max(1),
            guard_gauge: stats.max_guard_gauge.max(1),
            posture: 0,
            guard_frames: 0,
            kairos_meter: 0,
            grounded: true,
            air_dashes_used: 0,
            landing_frames: 0,
            dash_cooldown_frames: 0,
            combo_hits_taken: 0,
            combo_decay_accum: Fix::ZERO,
            ground_bounce_used_in_combo: false,
            pending_ground_bounce: false,
            wall_splat_used_in_combo: false,
            armor_remaining: 0,
            wakeup_invuln_frames: 0,
            state: FighterState::Idle,
            tracking_locked: false,
            input_buffer: InputBuffer::new(),
            custom_data: [0u8; CUSTOM_DATA_BYTES],
        }
    }

    #[inline]
    pub fn is_invulnerable(&self, stats: &FighterSimStats) -> bool {
        if self.wakeup_invuln_frames > 0
            || matches!(
                self.state,
                FighterState::Knockdown { .. } | FighterState::Thrown { .. }
            )
        {
            return true;
        }
        match self.state {
            FighterState::Dodge { elapsed, .. } => elapsed < stats.dodge_invuln_frames,
            FighterState::Dash {
                elapsed,
                homing: false,
                ..
            } => elapsed < 3,
            _ => false,
        }
    }

    /// Vertical pushbox capsule in 3D space (respects jumping height `self.pos.y`).
    pub fn pushbox_capsule(&self, stats: &FighterSimStats) -> Capsule3D {
        let r = stats.pushbox_radius;
        let a = self.pos + Vec3Fix::new(Fix::ZERO, r, Fix::ZERO);
        let top_y = (stats.pushbox_height - r).max(r);
        let b = self.pos + Vec3Fix::new(Fix::ZERO, top_y, Fix::ZERO);
        Capsule3D::new(a, b, r)
    }

    /// Vertical hurtbox capsule used for strike/projectile detection and debug wireframe visualization.
    pub fn hurtbox_capsule(&self, stats: &FighterSimStats) -> Capsule3D {
        let a = self.pos + Vec3Fix::new(Fix::ZERO, stats.hurtbox_bottom_y, Fix::ZERO);
        let b = self.pos + Vec3Fix::new(Fix::ZERO, stats.hurtbox_top_y, Fix::ZERO);
        Capsule3D::new(a, b, stats.hurtbox_radius)
    }

    /// World-space active melee hitbox capsule when the fighter is within active frames.
    pub fn active_hitbox_capsule(&self, moves: &[SimMoveData]) -> Option<Capsule3D> {
        let FighterState::Attack {
            move_id, elapsed, ..
        } = self.state
        else {
            return None;
        };
        let mv = moves.get(move_id as usize)?;
        if !matches!(
            mv.kind,
            MoveKind::Melee | MoveKind::Throw | MoveKind::CommandGrab
        ) {
            return None;
        }
        if elapsed < mv.startup_frames || elapsed >= mv.startup_frames + mv.active_frames {
            return None;
        }
        Some(self.local_hitbox_capsule(mv))
    }

    /// World-space hitbox capsule for `mv` regardless of whether the current frame is active.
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
        hash_vec3(self.vel, hasher);
        hash_vec3(self.facing, hasher);
        hash_vec3(self.lock_dir, hasher);
        hasher.update(&self.hp.to_le_bytes());
        hasher.update(&self.stamina.to_le_bytes());
        hasher.update(&self.guard_gauge.to_le_bytes());
        hasher.update(&self.posture.to_le_bytes());
        hasher.update(&self.guard_frames.to_le_bytes());
        hasher.update(&self.kairos_meter.to_le_bytes());
        hasher.update(&[self.grounded as u8, self.air_dashes_used, self.landing_frames]);
        hasher.update(&self.dash_cooldown_frames.to_le_bytes());
        hasher.update(&self.combo_hits_taken.to_le_bytes());
        hasher.update(&self.combo_decay_accum.to_bits().to_le_bytes());
        hasher.update(&[
            self.ground_bounce_used_in_combo as u8,
            self.pending_ground_bounce as u8,
            self.wall_splat_used_in_combo as u8,
            self.armor_remaining,
        ]);
        hasher.update(&self.wakeup_invuln_frames.to_le_bytes());
        self.state.hash_into(hasher);
        hasher.update(&[self.tracking_locked as u8]);
        self.input_buffer.hash_into(hasher);
        hasher.update(&self.custom_data);
    }
}

/// Flat fixed-point 3D projectile stored inline inside [`GameState`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct Projectile {
    pub active: bool,
    pub id: u32,
    pub owner: u8,
    pub move_id: u16,
    pub pos: Vec3Fix,
    pub vel: Vec3Fix,
    pub radius: Fix,
    pub damage: i32,
    pub chip_damage: i32,
    pub guard_damage: i32,
    pub hitstop_frames: u16,
    pub hitstun_frames: u16,
    pub blockstun_frames: u16,
    pub pushback_on_hit: Fix,
    pub pushback_on_block: Fix,
    pub remaining_frames: u16,
}

impl Projectile {
    fn hash_into(self, hasher: &mut blake3::Hasher) {
        hasher.update(&[self.active as u8, self.owner]);
        hasher.update(&self.id.to_le_bytes());
        hasher.update(&self.move_id.to_le_bytes());
        hash_vec3(self.pos, hasher);
        hash_vec3(self.vel, hasher);
        hasher.update(&self.radius.to_bits().to_le_bytes());
        hasher.update(&self.damage.to_le_bytes());
        hasher.update(&self.chip_damage.to_le_bytes());
        hasher.update(&self.guard_damage.to_le_bytes());
        hasher.update(&self.hitstop_frames.to_le_bytes());
        hasher.update(&self.hitstun_frames.to_le_bytes());
        hasher.update(&self.blockstun_frames.to_le_bytes());
        hasher.update(&self.pushback_on_hit.to_bits().to_le_bytes());
        hasher.update(&self.pushback_on_block.to_bits().to_le_bytes());
        hasher.update(&self.remaining_frames.to_le_bytes());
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
    DashStarted {
        player: u8,
        homing: bool,
    },
    DodgeStarted {
        player: u8,
        substitution: bool,
    },
    GuardBroken {
        player: u8,
    },
    ProjectileSpawned {
        owner: u8,
        proj_id: u32,
    },
    ProjectileClash {
        proj_a: u32,
        proj_b: u32,
    },
    ModCustom {
        player: u8,
        code: u32,
        payload: i32,
    },
    PerfectParry {
        attacker: u8,
        defender: u8,
        move_id: u16,
    },
    KairosCancel {
        player: u8,
        kind: KairosCancelKind,
    },
    RoundStart {
        round: u8,
    },
    FightStart {
        round: u8,
    },
    RoundKo {
        round: u8,
        winner: Option<u8>,
    },
    TimeOver {
        round: u8,
        winner: Option<u8>,
    },
    MatchOver {
        winner: Option<u8>,
        p1_rounds: u8,
        p2_rounds: u8,
    },
    ThrowStarted {
        attacker: u8,
        defender: u8,
        move_id: u16,
        command_grab: bool,
    },
    ThrowTech {
        p1: u8,
        p2: u8,
    },
    ThrowCompleted {
        attacker: u8,
        defender: u8,
        move_id: u16,
        damage: i32,
        back_throw: bool,
    },
    GroundBounce {
        player: u8,
    },
    Trade {
        p1_move: u16,
        p2_move: u16,
        p1_damage: i32,
        p2_damage: i32,
    },
    ExActivated {
        player: u8,
        move_id: u16,
    },
    SuperActivated {
        player: u8,
        move_id: u16,
        flash_frames: u16,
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
            Self::DashStarted { player, homing } => {
                hasher.update(&[6u8, player, homing as u8]);
            }
            Self::DodgeStarted {
                player,
                substitution,
            } => {
                hasher.update(&[7u8, player, substitution as u8]);
            }
            Self::GuardBroken { player } => {
                hasher.update(&[8u8, player]);
            }
            Self::ProjectileSpawned { owner, proj_id } => {
                hasher.update(&[9u8, owner]);
                hasher.update(&proj_id.to_le_bytes());
            }
            Self::ProjectileClash { proj_a, proj_b } => {
                hasher.update(&[10u8]);
                hasher.update(&proj_a.to_le_bytes());
                hasher.update(&proj_b.to_le_bytes());
            }
            Self::ModCustom {
                player,
                code,
                payload,
            } => {
                hasher.update(&[11u8, player]);
                hasher.update(&code.to_le_bytes());
                hasher.update(&payload.to_le_bytes());
            }
            Self::PerfectParry {
                attacker,
                defender,
                move_id,
            } => {
                hasher.update(&[12u8, attacker, defender]);
                hasher.update(&move_id.to_le_bytes());
            }
            Self::KairosCancel { player, kind } => {
                let tag = match kind {
                    KairosCancelKind::Offensive => 0u8,
                    KairosCancelKind::Defensive => 1u8,
                    KairosCancelKind::Neutral => 2u8,
                };
                hasher.update(&[13u8, player, tag]);
            }
            Self::RoundStart { round } => {
                hasher.update(&[14u8, round]);
            }
            Self::FightStart { round } => {
                hasher.update(&[15u8, round]);
            }
            Self::RoundKo { round, winner } => {
                hasher.update(&[16u8, round, winner.unwrap_or(255)]);
            }
            Self::TimeOver { round, winner } => {
                hasher.update(&[17u8, round, winner.unwrap_or(255)]);
            }
            Self::MatchOver {
                winner,
                p1_rounds,
                p2_rounds,
            } => {
                hasher.update(&[18u8, winner.unwrap_or(255), p1_rounds, p2_rounds]);
            }
            Self::ThrowStarted {
                attacker,
                defender,
                move_id,
                command_grab,
            } => {
                hasher.update(&[19u8, attacker, defender, command_grab as u8]);
                hasher.update(&move_id.to_le_bytes());
            }
            Self::ThrowTech { p1, p2 } => {
                hasher.update(&[20u8, p1, p2]);
            }
            Self::ThrowCompleted {
                attacker,
                defender,
                move_id,
                damage,
                back_throw,
            } => {
                hasher.update(&[21u8, attacker, defender, back_throw as u8]);
                hasher.update(&move_id.to_le_bytes());
                hasher.update(&damage.to_le_bytes());
            }
            Self::GroundBounce { player } => {
                hasher.update(&[22u8, player]);
            }
            Self::Trade {
                p1_move,
                p2_move,
                p1_damage,
                p2_damage,
            } => {
                hasher.update(&[23u8]);
                hasher.update(&p1_move.to_le_bytes());
                hasher.update(&p2_move.to_le_bytes());
                hasher.update(&p1_damage.to_le_bytes());
                hasher.update(&p2_damage.to_le_bytes());
            }
            Self::ExActivated { player, move_id } => {
                hasher.update(&[24u8, player]);
                hasher.update(&move_id.to_le_bytes());
            }
            Self::SuperActivated {
                player,
                move_id,
                flash_frames,
            } => {
                hasher.update(&[25u8, player]);
                hasher.update(&move_id.to_le_bytes());
                hasher.update(&flash_frames.to_le_bytes());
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

/// Authoritative phase of the active round / Best-of-3 match loop inside [`GameState`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RoundPhase {
    Intro { remaining_frames: u16 },
    Fighting,
    Ko { remaining_frames: u16, winner: Option<u8>, time_over: bool },
    MatchOver { winner: Option<u8> },
}

impl RoundPhase {
    fn hash_into(self, hasher: &mut blake3::Hasher) {
        match self {
            Self::Intro { remaining_frames } => {
                hasher.update(&[0u8]);
                hasher.update(&remaining_frames.to_le_bytes());
            }
            Self::Fighting => {
                hasher.update(&[1u8]);
            }
            Self::Ko {
                remaining_frames,
                winner,
                time_over,
            } => {
                hasher.update(&[2u8, winner.unwrap_or(255), time_over as u8]);
                hasher.update(&remaining_frames.to_le_bytes());
            }
            Self::MatchOver { winner } => {
                hasher.update(&[3u8, winner.unwrap_or(255)]);
            }
        }
    }
}

/// Deterministic match ruleset (rounds, timer, intro/KO durations, training infinite flags,
/// and optional `rules.toml` / preset modifiers in fixed-point `I48F16`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MatchRules {
    pub rounds_to_win: u8,
    pub round_time_frames: u16,
    pub intro_frames: u16,
    pub ko_frames: u16,
    pub infinite_time: bool,
    pub auto_regenerate: bool,
    pub one_hit_ko: bool,
    pub hp_scale: Fix,
    pub damage_scale: Fix,
    pub gravity_scale: Fix,
    pub infinite_kairos: bool,
}

impl MatchRules {
    /// Immediate-fighting sandbox rules used for isolated simulation tests.
    pub const fn sandbox() -> Self {
        Self {
            rounds_to_win: 2,
            round_time_frames: 5940,
            intro_frames: 0,
            ko_frames: 120,
            infinite_time: true,
            auto_regenerate: false,
            one_hit_ko: false,
            hp_scale: Fix::ONE,
            damage_scale: Fix::ONE,
            gravity_scale: Fix::ONE,
            infinite_kairos: false,
        }
    }

    /// Standard Best-of-3 (First to 2) tournament match rules with 99-second rounds.
    pub const fn standard_bo3() -> Self {
        Self {
            rounds_to_win: 2,
            round_time_frames: 5940,
            intro_frames: 90,
            ko_frames: 120,
            infinite_time: false,
            auto_regenerate: false,
            one_hit_ko: false,
            hp_scale: Fix::ONE,
            damage_scale: Fix::ONE,
            gravity_scale: Fix::ONE,
            infinite_kairos: false,
        }
    }

    /// Endless training ruleset with infinite time and automatic post-KO/neutral regeneration.
    pub const fn training() -> Self {
        Self {
            rounds_to_win: 2,
            round_time_frames: 5940,
            intro_frames: 0,
            ko_frames: 45,
            infinite_time: true,
            auto_regenerate: true,
            one_hit_ko: false,
            hp_scale: Fix::ONE,
            damage_scale: Fix::ONE,
            gravity_scale: Fix::ONE,
            infinite_kairos: false,
        }
    }

    /// Instant-KO Best-of-3 rules preset (`hp = 1`, any clean hit ends the round).
    pub const fn one_hit_ko() -> Self {
        Self {
            one_hit_ko: true,
            ..Self::standard_bo3()
        }
    }

    /// Low-gravity Best-of-3 rules preset (`gravity_scale = 0.55`).
    pub const fn low_gravity() -> Self {
        Self {
            gravity_scale: Fix::lit("0.55"),
            ..Self::standard_bo3()
        }
    }

    /// Infinite Kairós meter Best-of-3 rules preset (`kairos_meter` pinned at 100).
    pub const fn infinite_kairos() -> Self {
        Self {
            infinite_kairos: true,
            ..Self::standard_bo3()
        }
    }

    fn hash_into(self, hasher: &mut blake3::Hasher) {
        hasher.update(&[
            self.rounds_to_win,
            self.infinite_time as u8,
            self.auto_regenerate as u8,
            self.one_hit_ko as u8,
            self.infinite_kairos as u8,
        ]);
        hasher.update(&self.round_time_frames.to_le_bytes());
        hasher.update(&self.intro_frames.to_le_bytes());
        hasher.update(&self.ko_frames.to_le_bytes());
        hasher.update(&self.hp_scale.to_bits().to_le_bytes());
        hasher.update(&self.damage_scale.to_bits().to_le_bytes());
        hasher.update(&self.gravity_scale.to_bits().to_le_bytes());
    }
}

impl Default for MatchRules {
    fn default() -> Self {
        Self::sandbox()
    }
}

/// Computes effective max HP under [`MatchRules`] (`OneHitKo` -> `1`, `hp_scale`, clamped `>= 1`).
#[inline]
pub fn effective_max_hp(base_max_hp: i32, rules: &MatchRules) -> i32 {
    if rules.one_hit_ko {
        1
    } else if rules.hp_scale != Fix::ONE {
        (Fix::from_num(base_max_hp.max(1)) * rules.hp_scale)
            .to_num::<i32>()
            .max(1)
    } else {
        base_max_hp.max(1)
    }
}

/// Deterministic per-fighter combat metrics displayed on the Victory Summary screen.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct FighterMatchStats {
    pub perfect_parries: u16,
    pub kairos_cancels: u16,
    pub current_combo: u16,
    pub max_combo: u16,
}

impl FighterMatchStats {
    fn hash_into(self, hasher: &mut blake3::Hasher) {
        hasher.update(&self.perfect_parries.to_le_bytes());
        hasher.update(&self.kairos_cancels.to_le_bytes());
        hasher.update(&self.current_combo.to_le_bytes());
        hasher.update(&self.max_combo.to_le_bytes());
    }
}

/// Flat, rollback-friendly 60Hz game state. Contains zero heap allocations or floating-point values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameState {
    pub seed: u64,
    pub frame: u32,
    pub active_tick: u32,
    pub hitstop_remaining: u16,
    pub super_freeze_remaining: u16,
    pub super_freeze_owner: u8,
    pub rules: MatchRules,
    pub round_phase: RoundPhase,
    pub round_timer_frames: u16,
    pub p1_rounds: u8,
    pub p2_rounds: u8,
    pub current_round: u8,
    pub match_stats: [FighterMatchStats; 2],
    pub idle_regen_ticks: [u16; 2],
    pub fighters: [Fighter; 2],
    pub projectiles: [Projectile; MAX_PROJECTILES],
    pub next_projectile_id: u32,
    pub events: SimEventQueue,
}

impl GameState {
    /// Computes a canonical deterministic BLAKE3 hash across every field of [`GameState`].
    pub fn blake3_hash(&self) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(&self.seed.to_le_bytes());
        hasher.update(&self.frame.to_le_bytes());
        hasher.update(&self.active_tick.to_le_bytes());
        hasher.update(&self.hitstop_remaining.to_le_bytes());
        hasher.update(&self.super_freeze_remaining.to_le_bytes());
        hasher.update(&[self.super_freeze_owner]);
        self.rules.hash_into(&mut hasher);
        self.round_phase.hash_into(&mut hasher);
        hasher.update(&self.round_timer_frames.to_le_bytes());
        hasher.update(&[self.p1_rounds, self.p2_rounds, self.current_round]);
        self.match_stats[0].hash_into(&mut hasher);
        self.match_stats[1].hash_into(&mut hasher);
        hasher.update(&self.idle_regen_ticks[0].to_le_bytes());
        hasher.update(&self.idle_regen_ticks[1].to_le_bytes());
        self.fighters[0].hash_into(&mut hasher);
        self.fighters[1].hash_into(&mut hasher);
        for p in &self.projectiles {
            p.hash_into(&mut hasher);
        }
        hasher.update(&self.next_projectile_id.to_le_bytes());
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
