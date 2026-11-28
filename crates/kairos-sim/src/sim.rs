use kairos_math::{Fix, Vec2Fix, Vec3Fix};

use crate::SimConfig;
use crate::input::{CleanInput, RawInput};
use crate::state::{AttackHeight, Fighter, FighterState, GameState, SimEventKind, SimMoveData};

impl GameState {
    /// Initializes a new match from immutable mod-loaded [`SimConfig`].
    pub fn new(cfg: &SimConfig) -> Self {
        let p1_pos = Vec3Fix::from_xz(cfg.arena.p1_spawn, Fix::ZERO);
        let p2_pos = Vec3Fix::from_xz(cfg.arena.p2_spawn, Fix::ZERO);

        let p1_facing = (p2_pos - p1_pos).normalize_or(Vec3Fix::RIGHT_X);
        let p2_facing = (p1_pos - p2_pos).normalize_or(-Vec3Fix::RIGHT_X);

        Self {
            frame: 0,
            hitstop_remaining: 0,
            fighters: [
                Fighter::new(p1_pos, p1_facing, cfg.fighters[0].max_hp),
                Fighter::new(p2_pos, p2_facing, cfg.fighters[1].max_hp),
            ],
            events: Default::default(),
        }
    }

    /// Advances the deterministic 60Hz simulation by exactly one frame.
    pub fn advance_frame(&mut self, cfg: &SimConfig, raw_inputs: [RawInput; 2]) {
        let frame = self.frame;

        // 1. SOCD clean and push inputs into each fighter's 60-frame ring-buffer.
        let clean = [raw_inputs[0].clean_socd(), raw_inputs[1].clean_socd()];
        self.fighters[0].input_buffer.push(clean[0]);
        self.fighters[1].input_buffer.push(clean[1]);

        // 2. Hitstop freezes physics/timers while still capturing input buffers and advancing frame count.
        if self.hitstop_remaining > 0 {
            self.hitstop_remaining -= 1;
            self.frame += 1;
            return;
        }

        // 3. Dynamic orbital axis & startup tracking lock.
        self.update_orbital_tracking(cfg);

        // 4. Fighter state machine transitions and movement.
        for p in 0..2 {
            self.step_fighter_state_and_move(p, cfg, frame);
        }

        // 5. Pushbox resolution and convex 2D arena containment.
        self.resolve_pushboxes_and_arena(cfg, frame);

        // 6. Symmetrical hitbox vs hurtbox resolution + wall pushback transfer.
        self.resolve_combat(cfg, clean, frame);

        // 7. Advance simulation frame counter.
        self.frame += 1;
    }

    fn update_orbital_tracking(&mut self, cfg: &SimConfig) {
        let p0_pos = self.fighters[0].pos;
        let p1_pos = self.fighters[1].pos;

        let dir_0_to_1 = Vec3Fix::new(p1_pos.x - p0_pos.x, Fix::ZERO, p1_pos.z - p0_pos.z)
            .normalize_or(self.fighters[0].facing);
        let dir_1_to_0 = Vec3Fix::new(p0_pos.x - p1_pos.x, Fix::ZERO, p0_pos.z - p1_pos.z)
            .normalize_or(self.fighters[1].facing);
        let orbital_dirs = [dir_0_to_1, dir_1_to_0];

        for p in 0..2 {
            let f = &mut self.fighters[p];
            match f.state {
                FighterState::Idle
                | FighterState::Walk { .. }
                | FighterState::Sidestep { .. }
                | FighterState::Hitstun { .. }
                | FighterState::Blockstun { .. } => {
                    f.tracking_locked = false;
                    f.facing = orbital_dirs[p];
                }
                FighterState::Attack {
                    move_id, elapsed, ..
                } => {
                    let mv = &cfg.moves[move_id as usize];
                    if mv.homing && elapsed < mv.startup_frames {
                        f.tracking_locked = false;
                        f.facing = orbital_dirs[p];
                    } else {
                        f.tracking_locked = true;
                    }
                }
            }
        }
    }

    fn step_fighter_state_and_move(&mut self, p: usize, cfg: &SimConfig, frame: u32) {
        let stats = &cfg.fighters[p];
        let f = &mut self.fighters[p];

        // Advance active non-neutral timers first.
        match f.state {
            FighterState::Attack {
                move_id,
                elapsed,
                has_connected,
            } => {
                let mv = &cfg.moves[move_id as usize];
                let total = mv.total_frames();
                if elapsed + 1 >= total {
                    f.state = FighterState::Idle;
                    f.tracking_locked = false;
                } else {
                    let next_elapsed = elapsed + 1;
                    apply_baked_root_motion(f, mv, next_elapsed);
                    f.state = FighterState::Attack {
                        move_id,
                        elapsed: next_elapsed,
                        has_connected,
                    };
                    return;
                }
            }
            FighterState::Hitstun { remaining } => {
                if remaining == 0 {
                    f.state = FighterState::Idle;
                } else {
                    f.state = FighterState::Hitstun {
                        remaining: remaining - 1,
                    };
                    return;
                }
            }
            FighterState::Blockstun { remaining } => {
                if remaining == 0 {
                    f.state = FighterState::Idle;
                } else {
                    f.state = FighterState::Blockstun {
                        remaining: remaining - 1,
                    };
                    return;
                }
            }
            FighterState::Sidestep { dir, remaining } => {
                if remaining <= 1 {
                    f.state = FighterState::Idle;
                } else {
                    f.state = FighterState::Sidestep {
                        dir,
                        remaining: remaining - 1,
                    };
                }
            }
            FighterState::Idle | FighterState::Walk { .. } => {}
        }

        // Neutral states (Idle, Walk, Sidestep) can initiate buffered attacks.
        if f.state.is_neutral() && f.input_buffer.consume_buffered_attack(frame) {
            let move_id = 0u16; // Jab loaded from /mods/base/moves/jab.toml
            let mv = &cfg.moves[move_id as usize];
            apply_baked_root_motion(f, mv, 0);
            f.state = FighterState::Attack {
                move_id,
                elapsed: 0,
                has_connected: false,
            };
            f.tracking_locked = !mv.homing;
            self.events.push(
                frame,
                SimEventKind::AttackStarted {
                    player: p as u8,
                    move_id,
                },
                f.pos,
            );
            return;
        }

        // Continue existing sidestep movement if still active.
        if let FighterState::Sidestep { dir, .. } = f.state {
            let right = f.facing.perp_right_xz();
            f.pos += right * (Fix::from_num(dir) * stats.sidestep_speed);
            return;
        }

        // Otherwise evaluate movement from latest SOCD-cleaned input.
        let inp = f.input_buffer.latest();
        if inp.up() || inp.down() {
            let dir: i8 = if inp.up() { 1 } else { -1 };
            let right = f.facing.perp_right_xz();
            f.pos += right * (Fix::from_num(dir) * stats.sidestep_speed);
            f.state = FighterState::Sidestep {
                dir,
                remaining: stats.sidestep_duration_frames,
            };
        } else if inp.forward() {
            f.pos += f.facing * stats.walk_forward_speed;
            f.state = FighterState::Walk { dir: 1 };
        } else if inp.back() {
            f.pos -= f.facing * stats.walk_backward_speed;
            f.state = FighterState::Walk { dir: -1 };
        } else {
            f.state = FighterState::Idle;
        }
    }

    fn resolve_pushboxes_and_arena(&mut self, cfg: &SimConfig, frame: u32) {
        self.separate_pushboxes(cfg);

        for p in 0..2 {
            let radius = cfg.fighters[p].pushbox_radius;
            let contact = cfg.arena.constrain_circle(self.fighters[p].pos.xz(), radius);
            self.fighters[p].pos.x = contact.constrained_pos.x;
            self.fighters[p].pos.z = contact.constrained_pos.z;
            if contact.ring_out {
                self.events.push(
                    frame,
                    SimEventKind::RingOut { player: p as u8 },
                    self.fighters[p].pos,
                );
            }
        }

        // Second pushbox pass + clamp in case wall containment pushed fighters into overlap.
        self.separate_pushboxes(cfg);
        for p in 0..2 {
            let radius = cfg.fighters[p].pushbox_radius;
            let contact = cfg.arena.constrain_circle(self.fighters[p].pos.xz(), radius);
            self.fighters[p].pos.x = contact.constrained_pos.x;
            self.fighters[p].pos.z = contact.constrained_pos.z;
        }
    }

    fn separate_pushboxes(&mut self, cfg: &SimConfig) {
        let min_dist = cfg.fighters[0].pushbox_radius + cfg.fighters[1].pushbox_radius;
        let delta = self.fighters[1].pos.xz() - self.fighters[0].pos.xz();
        let dist = delta.length();
        if dist >= min_dist {
            return;
        }

        let normal = if dist == Fix::ZERO {
            Vec2Fix::UNIT_X
        } else {
            delta.normalize_or(Vec2Fix::UNIT_X)
        };

        let overlap = min_dist - dist;
        let half_push = overlap / Fix::from_num(2);
        let push_vec = normal * half_push;

        self.fighters[0].pos.x -= push_vec.x;
        self.fighters[0].pos.z -= push_vec.z;
        self.fighters[1].pos.x += push_vec.x;
        self.fighters[1].pos.z += push_vec.z;
    }

    fn resolve_combat(&mut self, cfg: &SimConfig, clean: [CleanInput; 2], frame: u32) {
        #[derive(Copy, Clone)]
        struct PendingHit {
            move_id: u16,
            blocked: bool,
            contact_point: Vec3Fix,
        }

        let moves = &cfg.moves[..cfg.move_count];
        let hurtboxes = [
            self.fighters[0].hurtbox_capsule(&cfg.fighters[0]),
            self.fighters[1].hurtbox_capsule(&cfg.fighters[1]),
        ];

        // Evaluate both directions symmetrically before mutating either fighter.
        let mut pending: [Option<PendingHit>; 2] = [None, None];
        for atk_idx in 0..2 {
            let def_idx = 1 - atk_idx;
            let FighterState::Attack {
                move_id,
                has_connected,
                ..
            } = self.fighters[atk_idx].state
            else {
                continue;
            };
            if has_connected {
                continue;
            }
            let Some(hitbox) = self.fighters[atk_idx].active_hitbox_capsule(moves) else {
                continue;
            };

            let mv = &moves[move_id as usize];
            if is_crushed(mv.height, &self.fighters[def_idx].state, moves) {
                continue;
            }

            if let Some(collision) = hitbox.collide(&hurtboxes[def_idx]) {
                let is_blocking = can_block(&self.fighters[def_idx].state, clean[def_idx]);
                pending[atk_idx] = Some(PendingHit {
                    move_id,
                    blocked: is_blocking,
                    contact_point: collision.contact_point,
                });
            }
        }

        let mut max_hitstop = 0u16;
        for atk_idx in 0..2 {
            let Some(hit) = pending[atk_idx] else {
                continue;
            };
            let def_idx = 1 - atk_idx;
            let mv = &moves[hit.move_id as usize];

            if let FighterState::Attack {
                ref mut has_connected,
                ..
            } = self.fighters[atk_idx].state
            {
                *has_connected = true;
            }

            max_hitstop = max_hitstop.max(mv.hitstop_frames);

            let pushback_mag = if hit.blocked {
                let chip = mv.chip_damage;
                self.fighters[def_idx].hp = (self.fighters[def_idx].hp - chip).max(0);
                self.fighters[def_idx].state = FighterState::Blockstun {
                    remaining: mv.blockstun_frames,
                };
                self.events.push(
                    frame,
                    SimEventKind::AttackBlocked {
                        attacker: atk_idx as u8,
                        defender: def_idx as u8,
                        move_id: hit.move_id,
                    },
                    hit.contact_point,
                );
                mv.pushback_on_block
            } else {
                self.fighters[def_idx].hp = (self.fighters[def_idx].hp - mv.damage).max(0);
                self.fighters[def_idx].state = FighterState::Hitstun {
                    remaining: mv.hitstun_frames,
                };
                self.events.push(
                    frame,
                    SimEventKind::AttackHit {
                        attacker: atk_idx as u8,
                        defender: def_idx as u8,
                        move_id: hit.move_id,
                        damage: mv.damage,
                    },
                    hit.contact_point,
                );
                mv.pushback_on_hit
            };

            self.apply_pushback_with_wall_transfer(cfg, atk_idx, def_idx, pushback_mag, frame);
        }

        if max_hitstop > 0 {
            self.hitstop_remaining = self.hitstop_remaining.max(max_hitstop);
        }
    }

    /// Applies horizontal pushback to the defender along `(def.pos - atk.pos)` and transfers
    /// any fraction blocked by the convex arena wall back onto the attacker.
    fn apply_pushback_with_wall_transfer(
        &mut self,
        cfg: &SimConfig,
        atk_idx: usize,
        def_idx: usize,
        pushback: Fix,
        frame: u32,
    ) {
        if pushback <= Fix::ZERO {
            return;
        }

        let push_dir = (self.fighters[def_idx].pos.xz() - self.fighters[atk_idx].pos.xz())
            .normalize_or(self.fighters[atk_idx].facing.xz());
        let desired_def_pos = self.fighters[def_idx].pos.xz() + push_dir * pushback;

        let def_radius = cfg.fighters[def_idx].pushbox_radius;
        let def_contact = cfg.arena.constrain_circle(desired_def_pos, def_radius);
        self.fighters[def_idx].pos.x = def_contact.constrained_pos.x;
        self.fighters[def_idx].pos.z = def_contact.constrained_pos.z;

        // If the defender hit a wall, transfer the absorbed pushback onto the attacker.
        if def_contact.wall_correction != Vec2Fix::ZERO {
            if let Some((_, prop)) = def_contact.touched_edge {
                self.events.push(
                    frame,
                    SimEventKind::WallContact {
                        player: def_idx as u8,
                        prop,
                    },
                    self.fighters[def_idx].pos,
                );
            }
            let transferred_pos = self.fighters[atk_idx].pos.xz() + def_contact.wall_correction;
            let atk_radius = cfg.fighters[atk_idx].pushbox_radius;
            let atk_contact = cfg.arena.constrain_circle(transferred_pos, atk_radius);
            self.fighters[atk_idx].pos.x = atk_contact.constrained_pos.x;
            self.fighters[atk_idx].pos.z = atk_contact.constrained_pos.z;
        }
    }
}

#[inline]
fn apply_baked_root_motion(f: &mut Fighter, mv: &SimMoveData, frame_idx: u16) {
    let delta = mv.root_motion_delta(frame_idx);
    if delta == Vec3Fix::ZERO {
        return;
    }
    let right = f.facing.perp_right_xz();
    let world_delta = f.facing * delta.x + Vec3Fix::UP * delta.y + right * delta.z;
    f.pos.x += world_delta.x;
    f.pos.z += world_delta.z;
}

#[inline]
fn can_block(state: &FighterState, input: CleanInput) -> bool {
    if !input.back() {
        return false;
    }
    matches!(
        state,
        FighterState::Idle | FighterState::Walk { dir: -1 } | FighterState::Blockstun { .. }
    )
}

#[inline]
fn is_crushed(height: AttackHeight, def_state: &FighterState, moves: &[SimMoveData]) -> bool {
    let FighterState::Attack { move_id, .. } = def_state else {
        return false;
    };
    let Some(def_move) = moves.get(*move_id as usize) else {
        return false;
    };
    match height {
        AttackHeight::High => def_move.high_crush,
        AttackHeight::Low => def_move.low_crush,
        AttackHeight::Mid | AttackHeight::SpecialMid => false,
    }
}
