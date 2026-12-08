use kairos_math::{Capsule3D, Fix, Vec2Fix, Vec3Fix, cos_deg, sin_deg};

use crate::SimConfig;
use crate::arena::EdgeProp;
use crate::input::{CleanInput, RawInput, TriggerButton};
use crate::script::{NoopScriptHost, SimHook, SimScriptHost};
use crate::state::{
    COMBO_DECAY_KNOCKDOWN_LIMIT, EX_SPECIAL_COST, Fighter, FighterMatchStats, FighterMoveSet,
    FighterSimStats, FighterState, GameState, KAIROS_CANCEL_COST_MAIN, KAIROS_CANCEL_COST_STEP,
    KNOCKDOWN_FRAMES, KairosCancelKind, MAX_COMBO_HITS_BEFORE_KNOCKDOWN, MAX_KAIROS_METER,
    MAX_PROJECTILES, MatchRules, MoveKind, PERFECT_PARRY_WINDOW_FRAMES, Projectile, RoundPhase,
    SUPER_ATTACK_COST, SimEventKind, SimEventQueue, SimMoveData, THROW_TECH_WINDOW_FRAMES,
    TriggerContext, WAKEUP_INVULN_FRAMES, effective_max_hp,
};

const ENGAGEMENT_RADIUS: Fix = Fix::lit("3.25");
const MAX_LUNGE_GAP: Fix = Fix::lit("0.90");

struct StrikePayload {
    atk_idx: usize,
    def_idx: usize,
    move_id: u16,
    priority_rank: u8,
    damage: i32,
    chip_damage: i32,
    guard_damage: i32,
    hitstun_frames: u16,
    blockstun_frames: u16,
    pushback_on_hit: Fix,
    pushback_on_block: Fix,
    launch_vel_y: Fix,
    ground_bounce: bool,
    wall_bounce: bool,
    contact_point: Vec3Fix,
}

impl GameState {
    /// Initializes a new match with a default seed from mod-loaded [`SimConfig`].
    pub fn new(cfg: &SimConfig) -> Self {
        Self::new_with_seed(cfg, 0x4B41_4952_4F53_0001)
    }

    /// Initializes a new match with an explicit deterministic `seed` and sandbox rules.
    pub fn new_with_seed(cfg: &SimConfig, seed: u64) -> Self {
        Self::new_match(cfg, seed, MatchRules::sandbox())
    }

    /// Initializes a new match with explicit [`MatchRules`] (e.g. Best-of-3, Training, or Sandbox).
    pub fn new_match(cfg: &SimConfig, seed: u64, rules: MatchRules) -> Self {
        let p1_pos = Vec3Fix::from_xz(cfg.arena.p1_spawn, Fix::ZERO);
        let p2_pos = Vec3Fix::from_xz(cfg.arena.p2_spawn, Fix::ZERO);

        let p1_facing = (p2_pos - p1_pos).normalize_or(Vec3Fix::RIGHT_X);
        let p2_facing = (p1_pos - p2_pos).normalize_or(-Vec3Fix::RIGHT_X);

        let round_phase = if rules.intro_frames > 0 {
            RoundPhase::Intro {
                remaining_frames: rules.intro_frames,
            }
        } else {
            RoundPhase::Fighting
        };

        let mut state = Self {
            seed,
            frame: 0,
            active_tick: 0,
            hitstop_remaining: 0,
            super_freeze_remaining: 0,
            super_freeze_owner: 0,
            rules,
            round_phase,
            round_timer_frames: rules.round_time_frames,
            p1_rounds: 0,
            p2_rounds: 0,
            current_round: 1,
            match_stats: [FighterMatchStats::default(); 2],
            idle_regen_ticks: [0, 0],
            fighters: [
                init_fighter_for_rules(p1_pos, p1_facing, &cfg.fighters[0], &rules),
                init_fighter_for_rules(p2_pos, p2_facing, &cfg.fighters[1], &rules),
            ],
            projectiles: [Projectile::default(); MAX_PROJECTILES],
            next_projectile_id: 1,
            events: SimEventQueue::new(),
        };

        if rules.intro_frames > 0 {
            state
                .events
                .push(0, SimEventKind::RoundStart { round: 1 }, Vec3Fix::ZERO);
        }
        state
    }

    /// Resets the match cleanly for a rematch while preserving the current [`MatchRules`].
    pub fn rematch(&mut self, cfg: &SimConfig, seed: u64) {
        *self = Self::new_match(cfg, seed, self.rules);
    }

    /// Returns the effective maximum HP for `player` under the active [`MatchRules`].
    #[inline]
    pub fn effective_max_hp(&self, cfg: &SimConfig, player: usize) -> i32 {
        effective_max_hp(cfg.fighters[player.min(1)].max_hp, &self.rules)
    }

    /// Advances the deterministic 60Hz 3D Arena Fighter simulation by exactly one frame.
    pub fn advance_frame(&mut self, cfg: &SimConfig, raw_inputs: [RawInput; 2]) {
        let mut noop = NoopScriptHost;
        self.advance_frame_with_host(cfg, raw_inputs, &mut noop);
    }

    /// Advances one deterministic 60Hz frame while dispatching stateless mod hooks
    /// (`OnMoveStart`, `OnHit`, `OnTick`) to `host`.
    pub fn advance_frame_with_host(
        &mut self,
        cfg: &SimConfig,
        raw_inputs: [RawInput; 2],
        host: &mut dyn SimScriptHost,
    ) {
        let frame = self.frame;
        let active_tick = self.active_tick;

        let grav_scale = self.rules.gravity_scale;
        match self.round_phase {
            RoundPhase::MatchOver { .. } => {
                for p in 0..2 {
                    step_air_gravity_only(&mut self.fighters[p], &cfg.fighters[p], grav_scale);
                }
                self.frame += 1;
                return;
            }
            RoundPhase::Intro { remaining_frames } => {
                for p in 0..2 {
                    step_air_gravity_only(&mut self.fighters[p], &cfg.fighters[p], grav_scale);
                }
                let next_rem = remaining_frames.saturating_sub(1);
                if next_rem == 0 {
                    self.round_phase = RoundPhase::Fighting;
                    self.events.push(
                        frame,
                        SimEventKind::FightStart {
                            round: self.current_round,
                        },
                        Vec3Fix::ZERO,
                    );
                } else {
                    self.round_phase = RoundPhase::Intro {
                        remaining_frames: next_rem,
                    };
                }
                self.frame += 1;
                return;
            }
            RoundPhase::Ko {
                remaining_frames,
                winner,
                ..
            } => {
                self.projectiles = [Projectile::default(); MAX_PROJECTILES];
                for p in 0..2 {
                    self.fighters[p].vel.x = Fix::ZERO;
                    self.fighters[p].vel.z = Fix::ZERO;
                    step_air_gravity_only(&mut self.fighters[p], &cfg.fighters[p], grav_scale);
                }
                let next_rem = remaining_frames.saturating_sub(1);
                if next_rem == 0 {
                    let target = self.rules.rounds_to_win.max(1);
                    if self.p1_rounds >= target || self.p2_rounds >= target {
                        let match_winner = if self.p1_rounds > self.p2_rounds {
                            Some(0u8)
                        } else if self.p2_rounds > self.p1_rounds {
                            Some(1u8)
                        } else {
                            winner
                        };
                        self.round_phase = RoundPhase::MatchOver {
                            winner: match_winner,
                        };
                        self.events.push(
                            frame,
                            SimEventKind::MatchOver {
                                winner: match_winner,
                                p1_rounds: self.p1_rounds,
                                p2_rounds: self.p2_rounds,
                            },
                            Vec3Fix::ZERO,
                        );
                    } else {
                        self.start_next_round(cfg, frame);
                    }
                } else {
                    self.round_phase = RoundPhase::Ko {
                        remaining_frames: next_rem,
                        winner,
                        time_over: matches!(
                            self.round_phase,
                            RoundPhase::Ko {
                                time_over: true,
                                ..
                            }
                        ),
                    };
                }
                self.frame += 1;
                return;
            }
            RoundPhase::Fighting => {}
        }

        // 1. SOCD clean and push inputs into each fighter's freeze-aware 60-frame ring-buffer.
        let clean = [raw_inputs[0].clean_socd(), raw_inputs[1].clean_socd()];
        self.fighters[0].input_buffer.push_at_tick(clean[0], active_tick);
        self.fighters[1].input_buffer.push_at_tick(clean[1], active_tick);

        // 1.5 Super Flash Freeze pauses combat physics/timers for dramatic focus while preserving buffered inputs.
        if self.super_freeze_remaining > 0 {
            self.super_freeze_remaining -= 1;
            self.frame += 1;
            return;
        }

        // 2. Hitstop freezes physics/timers while keeping input buffers non-expiring (`active_tick` paused).
        //    Offensive Kairós Cancel and Defensive Guard Push remain responsive even during hitstop freeze.
        if self.hitstop_remaining > 0 {
            let bases = self.update_lock_bases(cfg);
            for p in 0..2 {
                let _ = self.try_process_kairos_cancel(p, cfg, bases[p].0, frame, active_tick, true);
            }
            if self.hitstop_remaining > 0 {
                self.hitstop_remaining -= 1;
            }
            self.frame += 1;
            return;
        }

        // 3. Dynamic lock-on basis (per-fighter forward & right XZ vectors toward opponent).
        let bases = self.update_lock_bases(cfg);

        // 4. Snapshot opponent positions/facings for symmetric Substitution & Projectile aiming.
        let opp_snapshots = [
            (self.fighters[1].pos, self.fighters[1].facing),
            (self.fighters[0].pos, self.fighters[0].facing),
        ];

        // 5. Fighter state machine transitions, resources, dashes, air physics, and projectile spawns.
        let prev_events_len = self.events.total_emitted();
        for p in 0..2 {
            let (lock_dir, lock_right) = bases[p];
            self.step_fighter_state_and_move(
                p,
                cfg,
                lock_dir,
                lock_right,
                opp_snapshots[p],
                frame,
                active_tick,
            );
        }

        // Collect any AttackStarted hooks emitted during step_fighter_state_and_move.
        let mut started_moves: [Option<u16>; 2] = [None, None];
        for evt in self.events.iter() {
            if evt.seq >= prev_events_len
                && evt.frame == frame
                && let SimEventKind::AttackStarted { player, move_id } = evt.kind
            {
                started_moves[player as usize] = Some(move_id);
            }
        }
        for (p, move_opt) in started_moves.into_iter().enumerate() {
            if let Some(move_id) = move_opt {
                host.on_hook(p, SimHook::OnMoveStart { move_id }, self, cfg);
            }
        }

        // 6. 3D pushbox resolution (jump-over aware) and convex 2D arena containment.
        self.resolve_pushboxes_and_arena(cfg, frame);

        // 7. Symmetrical melee + 3D projectile combat resolution.
        let pre_combat_seq = self.events.total_emitted();
        self.resolve_melee_combat(cfg, frame);
        self.step_and_resolve_projectiles(cfg, frame);

        let mut hit_hooks: [Option<(u8, u16, i32)>; 2] = [None, None];
        for evt in self.events.iter() {
            if evt.seq >= pre_combat_seq
                && evt.frame == frame
                && let SimEventKind::AttackHit {
                    attacker,
                    defender,
                    move_id,
                    damage,
                } = evt.kind
            {
                hit_hooks[attacker as usize] = Some((defender, move_id, damage));
            }
        }
        for (p, hit_opt) in hit_hooks.into_iter().enumerate() {
            if let Some((defender, move_id, damage)) = hit_opt {
                host.on_hook(
                    p,
                    SimHook::OnHit {
                        defender,
                        move_id,
                        damage,
                    },
                    self,
                    cfg,
                );
            }
        }

        // Reset active combo streak, decay & bounce tracking cleanly once defender leaves Hitstun / Knockdown.
        for p in 0..2 {
            if !matches!(
                self.fighters[p].state,
                FighterState::Hitstun { .. } | FighterState::Knockdown { .. }
            ) {
                self.fighters[p].combo_hits_taken = 0;
                self.fighters[p].combo_decay_accum = Fix::ZERO;
                self.fighters[p].ground_bounce_used_in_combo = false;
                self.fighters[p].pending_ground_bounce = false;
                self.fighters[p].wall_splat_used_in_combo = false;
                self.match_stats[1 - p].current_combo = 0;
            }
        }

        // 8. Per-fighter stateless OnTick hook + infinite Kairós rule enforcement.
        for p in 0..2 {
            host.on_hook(p, SimHook::OnTick, self, cfg);
        }
        if self.rules.infinite_kairos {
            self.fighters[0].kairos_meter = MAX_KAIROS_METER;
            self.fighters[1].kairos_meter = MAX_KAIROS_METER;
        }

        // 9. Round end / timer / Training regeneration.
        self.step_round_rules(cfg, frame);

        // 10. Advance simulation active tick and frame counter.
        self.active_tick += 1;
        self.frame += 1;
    }

    fn start_next_round(&mut self, cfg: &SimConfig, frame: u32) {
        let p1_pos = Vec3Fix::from_xz(cfg.arena.p1_spawn, Fix::ZERO);
        let p2_pos = Vec3Fix::from_xz(cfg.arena.p2_spawn, Fix::ZERO);
        let p1_facing = (p2_pos - p1_pos).normalize_or(Vec3Fix::RIGHT_X);
        let p2_facing = (p1_pos - p2_pos).normalize_or(-Vec3Fix::RIGHT_X);

        let kairos_carry = if self.rules.infinite_kairos {
            [MAX_KAIROS_METER, MAX_KAIROS_METER]
        } else {
            [
                (self.fighters[0].kairos_meter / 4).min(MAX_KAIROS_METER),
                (self.fighters[1].kairos_meter / 4).min(MAX_KAIROS_METER),
            ]
        };

        self.fighters[0] = init_fighter_for_rules(p1_pos, p1_facing, &cfg.fighters[0], &self.rules);
        self.fighters[1] = init_fighter_for_rules(p2_pos, p2_facing, &cfg.fighters[1], &self.rules);
        self.fighters[0].kairos_meter = kairos_carry[0];
        self.fighters[1].kairos_meter = kairos_carry[1];
        self.projectiles = [Projectile::default(); MAX_PROJECTILES];
        self.hitstop_remaining = 0;
        self.super_freeze_remaining = 0;
        self.super_freeze_owner = 0;
        self.idle_regen_ticks = [0, 0];
        self.current_round = self.current_round.saturating_add(1);
        self.round_timer_frames = self.rules.round_time_frames;

        if self.rules.intro_frames > 0 {
            self.round_phase = RoundPhase::Intro {
                remaining_frames: self.rules.intro_frames,
            };
            self.events.push(
                frame,
                SimEventKind::RoundStart {
                    round: self.current_round,
                },
                Vec3Fix::ZERO,
            );
        } else {
            self.round_phase = RoundPhase::Fighting;
            self.events.push(
                frame,
                SimEventKind::FightStart {
                    round: self.current_round,
                },
                Vec3Fix::ZERO,
            );
        }
    }

    fn step_round_rules(&mut self, cfg: &SimConfig, frame: u32) {
        if self.rules.auto_regenerate {
            for p in 0..2 {
                let eff_max_hp = effective_max_hp(cfg.fighters[p].max_hp, &self.rules);
                if self.fighters[p].hp <= 0 {
                    self.fighters[p].hp = eff_max_hp;
                    self.fighters[p].guard_gauge = cfg.fighters[p].max_guard_gauge.max(1);
                    self.fighters[p].posture = 0;
                    self.idle_regen_ticks[p] = 0;
                    continue;
                }
                let neutral_me = matches!(self.fighters[p].state, FighterState::Idle | FighterState::Run);
                let safe_opp = matches!(
                    self.fighters[1 - p].state,
                    FighterState::Idle | FighterState::Run | FighterState::Guard
                );
                if neutral_me && safe_opp {
                    self.idle_regen_ticks[p] = self.idle_regen_ticks[p].saturating_add(1);
                    if self.idle_regen_ticks[p] >= 90 {
                        self.fighters[p].hp = (self.fighters[p].hp + 20).min(eff_max_hp);
                    }
                } else {
                    self.idle_regen_ticks[p] = 0;
                }
            }
            return;
        }

        let p1_dead = self.fighters[0].hp <= 0;
        let p2_dead = self.fighters[1].hp <= 0;
        if p1_dead || p2_dead {
            let winner = match (p1_dead, p2_dead) {
                (false, true) => {
                    self.p1_rounds = self.p1_rounds.saturating_add(1);
                    Some(0u8)
                }
                (true, false) => {
                    self.p2_rounds = self.p2_rounds.saturating_add(1);
                    Some(1u8)
                }
                _ => None,
            };
            self.round_phase = RoundPhase::Ko {
                remaining_frames: self.rules.ko_frames.max(1),
                winner,
                time_over: false,
            };
            self.events.push(
                frame,
                SimEventKind::RoundKo {
                    round: self.current_round,
                    winner,
                },
                Vec3Fix::ZERO,
            );
            return;
        }

        if !self.rules.infinite_time {
            self.round_timer_frames = self.round_timer_frames.saturating_sub(1);
            if self.round_timer_frames == 0 {
                let p1_max = effective_max_hp(cfg.fighters[0].max_hp, &self.rules) as u64;
                let p2_max = effective_max_hp(cfg.fighters[1].max_hp, &self.rules) as u64;
                let p1_pct = (self.fighters[0].hp.max(0) as u64) * p2_max;
                let p2_pct = (self.fighters[1].hp.max(0) as u64) * p1_max;
                let winner = if p1_pct > p2_pct {
                    self.p1_rounds = self.p1_rounds.saturating_add(1);
                    Some(0u8)
                } else if p2_pct > p1_pct {
                    self.p2_rounds = self.p2_rounds.saturating_add(1);
                    Some(1u8)
                } else {
                    None
                };
                self.round_phase = RoundPhase::Ko {
                    remaining_frames: self.rules.ko_frames.max(1),
                    winner,
                    time_over: true,
                };
                self.events.push(
                    frame,
                    SimEventKind::TimeOver {
                        round: self.current_round,
                        winner,
                    },
                    Vec3Fix::ZERO,
                );
            }
        }
    }

    /// Applies an immediate deterministic fixed-point velocity impulse to `player`.
    pub fn apply_fighter_impulse(&mut self, player: usize, delta_vel: Vec3Fix) {
        if let Some(f) = self.fighters.get_mut(player) {
            f.vel += delta_vel;
            if delta_vel.y > Fix::ZERO {
                f.grounded = false;
                if f.state.is_neutral() {
                    f.state = FighterState::Jump;
                }
            }
        }
    }

    /// Spawns a deterministic 3D projectile from a stateless mod script using fixed-point math.
    pub fn spawn_script_projectile(
        &mut self,
        owner_idx: usize,
        offset: Vec3Fix,
        speed: Fix,
        radius: Fix,
        damage: i32,
        lifetime_frames: u16,
    ) -> u32 {
        let owner = owner_idx.min(1);
        let Some(slot) = self.projectiles.iter().position(|pr| !pr.active) else {
            return 0;
        };
        let pos = self.fighters[owner].pos;
        let facing = self.fighters[owner].facing;
        let opp_pos = self.fighters[1 - owner].pos;
        let right = facing.perp_right_xz();
        let spawn_pos = pos + facing * offset.x + Vec3Fix::UP * offset.y + right * offset.z;
        let aim_target = opp_pos + Vec3Fix::UP * Fix::lit("1.10");
        let dir = (aim_target - spawn_pos).normalize_or(facing);
        let id = self.next_projectile_id;
        self.next_projectile_id = self.next_projectile_id.wrapping_add(1);

        self.projectiles[slot] = Projectile {
            active: true,
            id,
            owner: owner as u8,
            move_id: 0,
            pos: spawn_pos,
            vel: dir * speed,
            radius: radius.max(Fix::lit("0.05")),
            damage: damage.max(0),
            chip_damage: (damage / 6).max(0),
            guard_damage: (damage * 2).max(10),
            hitstop_frames: 4,
            hitstun_frames: 14,
            blockstun_frames: 8,
            pushback_on_hit: Fix::lit("0.40"),
            pushback_on_block: Fix::lit("0.25"),
            remaining_frames: lifetime_frames.max(1),
        };

        self.events.push(
            self.frame,
            SimEventKind::ProjectileSpawned {
                owner: owner as u8,
                proj_id: id,
            },
            spawn_pos,
        );
        id
    }

    /// Emits a deterministic custom mod event (`SimEventKind::ModCustom`).
    pub fn emit_mod_event(&mut self, player: usize, code: u32, payload: i32) {
        let idx = player.min(1);
        let pos = self.fighters[idx].pos;
        self.events.push(
            self.frame,
            SimEventKind::ModCustom {
                player: idx as u8,
                code,
                payload,
            },
            pos,
        );
    }

    fn update_lock_bases(&mut self, cfg: &SimConfig) -> [(Vec3Fix, Vec3Fix); 2] {
        let p0_xz = Vec3Fix::new(
            self.fighters[0].pos.x,
            Fix::ZERO,
            self.fighters[0].pos.z,
        );
        let p1_xz = Vec3Fix::new(
            self.fighters[1].pos.x,
            Fix::ZERO,
            self.fighters[1].pos.z,
        );

        let dir_0_to_1 = (p1_xz - p0_xz).normalize_or(self.fighters[0].lock_dir);
        let dir_1_to_0 = (p0_xz - p1_xz).normalize_or(self.fighters[1].lock_dir);
        let dirs = [dir_0_to_1, dir_1_to_0];

        for p in 0..2 {
            let f = &mut self.fighters[p];
            f.lock_dir = dirs[p];
            match f.state {
                FighterState::Idle | FighterState::Guard => {
                    f.tracking_locked = false;
                    f.facing = dirs[p];
                }
                FighterState::Run
                | FighterState::Jump
                | FighterState::Dash { .. }
                | FighterState::Dodge { .. }
                | FighterState::Hitstun { .. }
                | FighterState::Blockstun { .. }
                | FighterState::GuardBreak { .. }
                | FighterState::Knockdown { .. }
                | FighterState::Thrown { .. } => {
                    f.tracking_locked = false;
                }
                FighterState::Attack {
                    move_id, elapsed, ..
                } => {
                    if let Some(mv) = cfg.fighter_move(p, move_id) {
                        let track_limit = mv.tracking_frames.min(mv.startup_frames);
                        if elapsed < track_limit {
                            f.tracking_locked = false;
                            // Track smoothly within a 60° cone during startup frames; lock before active hitbox frames.
                            f.facing = steer_xz_towards_clamped(
                                f.facing,
                                dirs[p],
                                Fix::lit("7.0"),
                                Fix::lit("0.50"),
                            );
                        } else {
                            f.tracking_locked = true;
                        }
                    } else {
                        f.tracking_locked = true;
                    }
                }
            }
        }

        [
            (dirs[0], dirs[0].perp_right_xz()),
            (dirs[1], dirs[1].perp_right_xz()),
        ]
    }

    #[allow(clippy::too_many_arguments)]
    fn step_fighter_state_and_move(
        &mut self,
        p: usize,
        cfg: &SimConfig,
        lock_dir: Vec3Fix,
        lock_right: Vec3Fix,
        opp_snap: (Vec3Fix, Vec3Fix),
        frame: u32,
        active_tick: u32,
    ) {
        let rule_grav = self.rules.gravity_scale;
        let stats = cfg.fighters[p];
        let moveset = &cfg.movesets[p];
        let moves = moveset.moves.as_slice();
        let mut spawn_req: Option<(u16, Vec3Fix, Vec3Fix)> = None;
        let mut ground_bounced = false;
        let mut throw_tech_req: Option<u8> = None;
        let mut throw_finish_req: Option<(u8, u16, bool)> = None;

        if self.try_process_kairos_cancel(p, cfg, lock_dir, frame, active_tick, false) {
            let f = &mut self.fighters[p];
            if step_air_gravity_only(f, &stats, rule_grav) {
                let bpos = f.pos;
                self.events
                    .push(frame, SimEventKind::GroundBounce { player: p as u8 }, bpos);
            }
            if self.rules.infinite_kairos {
                self.fighters[p].kairos_meter = MAX_KAIROS_METER;
            }
            return;
        }

        {
            let f = &mut self.fighters[p];
            let inp = f.input_buffer.latest();
            let wish = wish_direction(inp, lock_dir, lock_right);

            if !matches!(f.state, FighterState::Dash { .. }) {
                f.dash_cooldown_frames = f.dash_cooldown_frames.saturating_sub(1);
            }
            if f.grounded {
                f.landing_frames = f.landing_frames.saturating_sub(1);
            }
            if !matches!(f.state, FighterState::Knockdown { .. }) {
                f.wakeup_invuln_frames = f.wakeup_invuln_frames.saturating_sub(1);
            }

            if !matches!(
                f.state,
                FighterState::Guard | FighterState::Blockstun { .. }
            ) {
                f.guard_frames = 0;
            }

            // Passive resource regeneration & posture decay outside guard pressure
            if matches!(
                f.state,
                FighterState::Idle | FighterState::Run | FighterState::Jump | FighterState::Guard
            ) {
                f.stamina = (f.stamina + stats.stamina_regen_per_frame).min(stats.max_stamina);
            }
            if !matches!(
                f.state,
                FighterState::Guard | FighterState::Blockstun { .. } | FighterState::GuardBreak { .. }
            ) {
                f.guard_gauge =
                    (f.guard_gauge + stats.guard_regen_per_frame).min(stats.max_guard_gauge);
                f.posture = (f.posture - stats.guard_regen_per_frame).max(0);
            }

            let mut finish_action_early = false;

            match f.state {
                FighterState::Attack {
                    move_id,
                    elapsed,
                    has_connected,
                } => {
                    let Some(mv) = moves.get(move_id as usize) else {
                        f.armor_remaining = 0;
                        f.tracking_locked = false;
                        f.state = if f.grounded {
                            FighterState::Idle
                        } else {
                            FighterState::Jump
                        };
                        step_air_gravity_only(f, &stats, rule_grav);
                        return;
                    };
                    // Hit-confirm combo routes via declarative trigger table (active + early recovery window)
                    let cancel_window_end = mv.startup_frames + mv.active_frames + 8;
                    if has_connected
                        && elapsed >= mv.startup_frames
                        && elapsed <= cancel_window_end
                        && let Some(next_move_id) = choose_triggered_attack(
                            f,
                            moveset,
                            TriggerContext::Combo,
                            Some(move_id),
                            active_tick,
                        )
                    {
                        self.start_attack_on_fighter(
                            p,
                            cfg,
                            next_move_id,
                            lock_dir,
                            opp_snap.0,
                            frame,
                        );
                        return;
                    }

                    // Dash-cancel on connect (cancelable melee routes)
                    if has_connected
                        && mv.cancel_into_dash_on_hit
                        && f.dash_cooldown_frames == 0
                        && (f.grounded || f.air_dashes_used == 0)
                        && f.stamina >= stats.dash_stamina_cost
                        && f.input_buffer.consume_buffered_dash(active_tick)
                    {
                        self.start_dash_on_fighter(p, &stats, lock_dir, wish, frame);
                        return;
                    }

                    let total = mv.total_frames();
                    if elapsed + 1 >= total {
                        f.armor_remaining = 0;
                        f.state = if f.grounded {
                            FighterState::Idle
                        } else {
                            FighterState::Jump
                        };
                        f.tracking_locked = false;
                        finish_action_early = true;
                    } else {
                        let next_elapsed = elapsed + 1;
                        apply_baked_root_motion(f, mv, next_elapsed);
                        if f.grounded {
                            let min_gap =
                                stats.pushbox_radius + cfg.fighters[1 - p].pushbox_radius + Fix::lit("0.10");
                            let dist = (opp_snap.0.xz() - f.pos.xz()).length();
                            if mv.kind == MoveKind::Melee
                                && next_elapsed <= mv.startup_frames
                                && dist > min_gap
                            {
                                f.pos.x += f.vel.x;
                                f.pos.z += f.vel.z;
                            } else {
                                decay_ground_slide(f, stats.run_speed * Fix::lit("0.55"));
                            }
                        }
                        f.state = FighterState::Attack {
                            move_id,
                            elapsed: next_elapsed,
                            has_connected,
                        };
                        if mv.kind == MoveKind::Projectile && next_elapsed == mv.startup_frames {
                            spawn_req = Some((move_id, f.pos, f.facing));
                        }
                        if step_air_gravity_only(f, &stats, rule_grav) {
                            ground_bounced = true;
                        }
                        let bpos = f.pos;
                        if ground_bounced {
                            self.events.push(
                                frame,
                                SimEventKind::GroundBounce { player: p as u8 },
                                bpos,
                            );
                        }
                        if let Some((mid, pos, facing)) = spawn_req {
                            self.spawn_projectile_from_move(p, cfg, mid, pos, facing, opp_snap.0, frame);
                        }
                        return;
                    }
                }
                FighterState::Hitstun { remaining } => {
                    // Substitution Escape: break pressure out of hitstun for high stamina cost
                    if f.stamina >= stats.substitution_stamina_cost
                        && f.input_buffer.consume_buffered_dodge(active_tick)
                    {
                        f.stamina -= stats.substitution_stamina_cost;
                        let target = opp_snap.0
                            - opp_snap.1 * Fix::lit("1.6")
                            + lock_right * Fix::lit("0.6");
                        let contact = cfg.arena.constrain_circle(target.xz(), stats.pushbox_radius);
                        f.pos.x = contact.constrained_pos.x;
                        f.pos.z = contact.constrained_pos.z;
                        f.vel = Vec3Fix::ZERO;
                        let new_face = Vec3Fix::new(
                            opp_snap.0.x - f.pos.x,
                            Fix::ZERO,
                            opp_snap.0.z - f.pos.z,
                        )
                        .normalize_or(lock_dir);
                        f.facing = new_face;
                        f.state = FighterState::Dodge {
                            dir: new_face,
                            elapsed: 0,
                        };
                        self.events.push(
                            frame,
                            SimEventKind::DodgeStarted {
                                player: p as u8,
                                substitution: true,
                            },
                            f.pos,
                        );
                        step_air_gravity_only(f, &stats, rule_grav);
                        return;
                    }

                    if remaining == 0 {
                        f.state = if f.grounded {
                            FighterState::Idle
                        } else {
                            FighterState::Jump
                        };
                        finish_action_early = true;
                    } else {
                        f.state = FighterState::Hitstun {
                            remaining: remaining - 1,
                        };
                        if step_air_gravity_only(f, &stats, rule_grav) {
                            let bpos = f.pos;
                            self.events.push(
                                frame,
                                SimEventKind::GroundBounce { player: p as u8 },
                                bpos,
                            );
                        }
                        return;
                    }
                }
                FighterState::Blockstun { remaining } => {
                    f.guard_frames = PERFECT_PARRY_WINDOW_FRAMES + 1;
                    if remaining == 0 {
                        f.guard_frames = 0;
                        f.state = FighterState::Idle;
                        finish_action_early = true;
                    } else {
                        f.state = FighterState::Blockstun {
                            remaining: remaining - 1,
                        };
                        return;
                    }
                }
                FighterState::GuardBreak { remaining } => {
                    if remaining == 0 {
                        f.guard_gauge = (stats.max_guard_gauge / 2).max(1);
                        f.posture = stats.max_guard_gauge - f.guard_gauge;
                        f.state = FighterState::Idle;
                        finish_action_early = true;
                    } else {
                        f.state = FighterState::GuardBreak {
                            remaining: remaining - 1,
                        };
                        step_air_gravity_only(f, &stats, rule_grav);
                        return;
                    }
                }
                FighterState::Knockdown { remaining } => {
                    if f.grounded {
                        decay_ground_slide(f, stats.run_speed * Fix::lit("0.45"));
                    }
                    if step_air_gravity_only(f, &stats, rule_grav) {
                        ground_bounced = true;
                    }
                    if remaining == 0 && f.grounded {
                        f.state = FighterState::Idle;
                        f.wakeup_invuln_frames = WAKEUP_INVULN_FRAMES;
                        f.combo_hits_taken = 0;
                        f.combo_decay_accum = Fix::ZERO;
                        f.ground_bounce_used_in_combo = false;
                        f.pending_ground_bounce = false;
                        f.wall_splat_used_in_combo = false;
                        finish_action_early = true;
                    } else {
                        f.state = FighterState::Knockdown {
                            remaining: remaining.saturating_sub(1),
                        };
                        let bpos = f.pos;
                        if ground_bounced {
                            self.events.push(
                                frame,
                                SimEventKind::GroundBounce { player: p as u8 },
                                bpos,
                            );
                        }
                        return;
                    }
                }
                FighterState::Thrown {
                    by,
                    move_id,
                    techable,
                    tech_window,
                    remaining,
                    back_throw,
                } => {
                    if techable && tech_window > 0 && f.input_buffer.consume_buffered_throw(active_tick)
                    {
                        throw_tech_req = Some(by);
                    } else if remaining == 0 {
                        throw_finish_req = Some((by, move_id, back_throw));
                    } else {
                        let hold = opp_snap.0 + opp_snap.1 * Fix::lit("0.85");
                        f.pos.x = hold.x;
                        f.pos.z = hold.z;
                        f.vel = Vec3Fix::ZERO;
                        f.facing = lock_dir;
                        f.state = FighterState::Thrown {
                            by,
                            move_id,
                            techable,
                            tech_window: tech_window.saturating_sub(1),
                            remaining: remaining - 1,
                            back_throw,
                        };
                        return;
                    }
                }
                FighterState::Dodge { dir, elapsed } => {
                    if elapsed + 1 >= stats.dodge_duration_frames {
                        f.vel.x = dir.x * (stats.run_speed * Fix::lit("0.45"));
                        f.vel.z = dir.z * (stats.run_speed * Fix::lit("0.45"));
                        f.state = if f.grounded {
                            FighterState::Idle
                        } else {
                            FighterState::Jump
                        };
                        finish_action_early = true;
                    } else {
                        f.vel.x = dir.x * stats.dodge_speed;
                        f.vel.z = dir.z * stats.dodge_speed;
                        f.pos.x += f.vel.x;
                        f.pos.z += f.vel.z;
                        f.state = FighterState::Dodge {
                            dir,
                            elapsed: elapsed + 1,
                        };
                        step_air_gravity_only(f, &stats, rule_grav);
                        return;
                    }
                }
                FighterState::Dash {
                    mut dir,
                    elapsed,
                    homing,
                } => {
                    // Homing dash only tracks in initial 2 frames so timely evasion beats it cleanly.
                    if homing && elapsed < 2 {
                        dir = lock_dir;
                        f.facing = dir;
                    }

                    // Cancelable Dash window once `dash_cancel_frame` is reached
                    if elapsed >= stats.dash_cancel_frame {
                        if let Some(move_id) = choose_triggered_attack(
                            f,
                            moveset,
                            TriggerContext::Dash,
                            None,
                            active_tick,
                        ) {
                            self.start_attack_on_fighter(
                                p, cfg, move_id, lock_dir, opp_snap.0, frame,
                            );
                            return;
                        }
                        if inp.guard() && f.grounded {
                            f.state = FighterState::Guard;
                            f.guard_frames = 1;
                            f.facing = lock_dir;
                            return;
                        }
                        if f.grounded && f.input_buffer.consume_buffered_jump(active_tick) {
                            f.vel.y = stats.jump_velocity;
                            f.vel.x = dir.x * stats.max_air_horizontal_speed;
                            f.vel.z = dir.z * stats.max_air_horizontal_speed;
                            f.grounded = false;
                            f.state = FighterState::Jump;
                            step_air_physics(f, &stats, wish, rule_grav);
                            return;
                        }
                        if f.stamina >= stats.dodge_stamina_cost
                            && f.input_buffer.consume_buffered_dodge(active_tick)
                        {
                            let dodge_dir = if wish != Vec3Fix::ZERO { wish } else { lock_right };
                            f.stamina -= stats.dodge_stamina_cost;
                            f.state = FighterState::Dodge {
                                dir: dodge_dir,
                                elapsed: 0,
                            };
                            self.events.push(
                                frame,
                                SimEventKind::DodgeStarted {
                                    player: p as u8,
                                    substitution: false,
                                },
                                f.pos,
                            );
                            return;
                        }
                    }

                    let step_frames = stats.dash_duration_frames.clamp(12, 16);
                    if elapsed + 1 >= step_frames {
                        // Crisp Snap-Step halt: zero sliding when neutral, controlled carry when steered.
                        if wish == Vec3Fix::ZERO {
                            f.vel.x = Fix::ZERO;
                            f.vel.z = Fix::ZERO;
                        } else {
                            let carry = stats.run_speed * Fix::lit("0.55");
                            f.vel.x = wish.x * carry;
                            f.vel.z = wish.z * carry;
                        }
                        f.dash_cooldown_frames = 12;
                        if !f.grounded {
                            step_air_gravity_only(f, &stats, rule_grav);
                        }
                        f.state = if f.grounded {
                            FighterState::Idle
                        } else {
                            FighterState::Jump
                        };
                        finish_action_early = true;
                    } else {
                        let half = (step_frames / 2).max(1);
                        let step_speed = if elapsed < half {
                            stats.dash_speed * Fix::lit("1.24")
                        } else {
                            let rem = Fix::from_num((step_frames - elapsed) as i32);
                            let span = Fix::from_num((step_frames - half).max(1) as i32);
                            let t = rem / span;
                            let min_sp = stats.dash_speed * Fix::lit("0.22");
                            min_sp + (stats.dash_speed - min_sp) * t
                        };
                        f.vel.x = dir.x * step_speed;
                        f.vel.z = dir.z * step_speed;
                        f.pos.x += f.vel.x;
                        f.pos.z += f.vel.z;
                        if !f.grounded {
                            // Air Snap-Step is strictly horizontal: zero positive Y gain, mild hover for <=5f, then full gravity.
                            if f.vel.y > Fix::ZERO {
                                f.vel.y = Fix::ZERO;
                            }
                            if elapsed < 5 {
                                f.vel.y = (f.vel.y - stats.gravity * Fix::lit("0.20") * rule_grav)
                                    .max(-stats.jump_velocity);
                                f.pos.y += f.vel.y;
                                if f.pos.y <= Fix::ZERO {
                                    f.pos.y = Fix::ZERO;
                                    f.vel = Vec3Fix::ZERO;
                                    f.grounded = true;
                                    f.air_dashes_used = 0;
                                }
                            } else {
                                step_air_gravity_only(f, &stats, rule_grav);
                            }
                        }
                        f.state = FighterState::Dash {
                            dir,
                            elapsed: elapsed + 1,
                            homing,
                        };
                        return;
                    }
                }
                FighterState::Idle | FighterState::Run | FighterState::Jump | FighterState::Guard => {}
            }

            let _ = finish_action_early;
        }

        if let Some(by) = throw_tech_req {
            let thrower_idx = (by as usize).min(1);
            for idx in [p, thrower_idx] {
                self.fighters[idx].state = FighterState::Idle;
                self.fighters[idx].vel = Vec3Fix::ZERO;
                self.fighters[idx].tracking_locked = false;
                self.fighters[idx].armor_remaining = 0;
            }
            self.apply_pushback_with_wall_transfer(cfg, thrower_idx, p, Fix::lit("0.95"), frame);
            self.hitstop_remaining = self.hitstop_remaining.max(6);
            let mid_pos = self.fighters[p].pos;
            self.events.push(
                frame,
                SimEventKind::ThrowTech {
                    p1: by,
                    p2: p as u8,
                },
                mid_pos,
            );
            return;
        }

        if let Some((by, move_id, back_throw)) = throw_finish_req {
            let thrower_idx = (by as usize).min(1);
            let base_dmg = cfg
                .fighter_move(thrower_idx, move_id)
                .map(|m| m.damage)
                .unwrap_or(110);
            let mut dmg = if self.rules.damage_scale != Fix::ONE && base_dmg > 0 {
                (Fix::from_num(base_dmg) * self.rules.damage_scale)
                    .to_num::<i32>()
                    .max(1)
            } else {
                base_dmg
            };
            if self.rules.one_hit_ko && base_dmg > 0 {
                dmg = self.fighters[p].hp.max(1);
            }

            let thrower_pos = self.fighters[thrower_idx].pos;
            let base_dir = self.fighters[thrower_idx].lock_dir;
            let throw_dir = if back_throw { -base_dir } else { base_dir };
            let target_xz = thrower_pos.xz() + throw_dir.xz() * Fix::lit("1.85");
            let contact = cfg
                .arena
                .constrain_circle(target_xz, cfg.fighters[p].pushbox_radius);

            self.fighters[thrower_idx].kairos_meter =
                (self.fighters[thrower_idx].kairos_meter + 15).min(MAX_KAIROS_METER);
            if matches!(self.fighters[thrower_idx].state, FighterState::Attack { .. }) {
                self.fighters[thrower_idx].state = FighterState::Idle;
                self.fighters[thrower_idx].tracking_locked = false;
            }

            let def = &mut self.fighters[p];
            def.hp = (def.hp - dmg).max(0);
            def.pos.x = contact.constrained_pos.x;
            def.pos.z = contact.constrained_pos.z;
            def.pos.y = Fix::ZERO;
            def.vel = Vec3Fix::ZERO;
            def.grounded = true;
            def.facing = -throw_dir;
            def.combo_hits_taken = 0;
            def.combo_decay_accum = Fix::ZERO;
            def.ground_bounce_used_in_combo = false;
            def.pending_ground_bounce = false;
            def.wall_splat_used_in_combo = false;

            let wall_splat = contact.wall_correction != Vec2Fix::ZERO
                && matches!(contact.touched_edge, Some((_, EdgeProp::WallSplat)));
            def.state = if wall_splat {
                FighterState::Hitstun { remaining: 28 }
            } else {
                FighterState::Knockdown {
                    remaining: KNOCKDOWN_FRAMES,
                }
            };
            let end_pos = def.pos;
            if wall_splat {
                self.events.push(
                    frame,
                    SimEventKind::WallContact {
                        player: p as u8,
                        prop: EdgeProp::WallSplat,
                    },
                    end_pos,
                );
            }
            self.events.push(
                frame,
                SimEventKind::ThrowCompleted {
                    attacker: by,
                    defender: p as u8,
                    move_id,
                    damage: dmg,
                    back_throw,
                },
                end_pos,
            );
            self.hitstop_remaining = self.hitstop_remaining.max(6);
            return;
        }

        // Neutral / Guard state action triggers
        let (is_neutral_or_guard, grounded, stamina) = {
            let f = &self.fighters[p];
            (
                f.state.is_neutral() || matches!(f.state, FighterState::Guard),
                f.grounded,
                f.stamina,
            )
        };

        if is_neutral_or_guard {
            let f = &mut self.fighters[p];
            let inp = f.input_buffer.latest();
            let wish = wish_direction(inp, lock_dir, lock_right);

            // Brief 3f landing recovery: blocking is allowed immediately, inputs stay buffered.
            if grounded && f.landing_frames > 0 {
                if inp.guard() {
                    f.landing_frames = 0;
                } else {
                    f.state = FighterState::Idle;
                    decay_ground_slide(f, stats.run_speed * Fix::lit("0.60"));
                    return;
                }
            }

            // Guard (grounded 360° block; first 5 frames grant Perfect Parry timing)
            if grounded && inp.guard() {
                if !matches!(f.state, FighterState::Guard) {
                    f.state = FighterState::Guard;
                    f.guard_frames = 1;
                } else {
                    f.guard_frames = f.guard_frames.saturating_add(1).min(1000);
                }
                f.facing = lock_dir;
                decay_ground_slide(f, stats.run_speed * Fix::lit("0.70"));
                // Allow dodge out of guard on explicit dodge press
                if stamina >= stats.dodge_stamina_cost
                    && f.input_buffer.consume_buffered_dodge(active_tick)
                {
                    let dodge_dir = if wish != Vec3Fix::ZERO { wish } else { lock_right };
                    f.stamina -= stats.dodge_stamina_cost;
                    f.guard_frames = 0;
                    f.state = FighterState::Dodge {
                        dir: dodge_dir,
                        elapsed: 0,
                    };
                    self.events.push(
                        frame,
                        SimEventKind::DodgeStarted {
                            player: p as u8,
                            substitution: false,
                        },
                        f.pos,
                    );
                }
                return;
            } else if matches!(f.state, FighterState::Guard) {
                f.guard_frames = 0;
                f.state = FighterState::Idle;
            }

            // Buffered Attacks (ground or air via declarative trigger table)
            let trigger_ctx = if grounded {
                TriggerContext::Ground
            } else {
                TriggerContext::Air
            };
            if let Some(move_id) =
                choose_triggered_attack(f, moveset, trigger_ctx, None, active_tick)
            {
                self.start_attack_on_fighter(p, cfg, move_id, lock_dir, opp_snap.0, frame);
                return;
            }

            // Buffered Dodge
            if stamina >= stats.dodge_stamina_cost
                && f.input_buffer.consume_buffered_dodge(active_tick)
            {
                let dodge_dir = if wish != Vec3Fix::ZERO { wish } else { lock_right };
                f.stamina -= stats.dodge_stamina_cost;
                f.state = FighterState::Dodge {
                    dir: dodge_dir,
                    elapsed: 0,
                };
                self.events.push(
                    frame,
                    SimEventKind::DodgeStarted {
                        player: p as u8,
                        substitution: false,
                    },
                    f.pos,
                );
                step_air_gravity_only(f, &stats, rule_grav);
                return;
            }

            // Buffered Directional / Homing Dash (max 1 air Snap-Step per jump + ground cooldown)
            if stamina >= stats.dash_stamina_cost
                && f.dash_cooldown_frames == 0
                && (grounded || f.air_dashes_used == 0)
                && f.input_buffer.consume_buffered_dash(active_tick)
            {
                self.start_dash_on_fighter(p, &stats, lock_dir, wish, frame);
                return;
            }

            // Jump trigger (preserves current ground momentum into air drift)
            if grounded && f.input_buffer.consume_buffered_jump(active_tick) {
                let jump_vx = if wish != Vec3Fix::ZERO {
                    wish.x * (stats.run_speed * Fix::lit("0.8"))
                } else {
                    f.vel.x * Fix::lit("0.8")
                };
                let jump_vz = if wish != Vec3Fix::ZERO {
                    wish.z * (stats.run_speed * Fix::lit("0.8"))
                } else {
                    f.vel.z * Fix::lit("0.8")
                };
                f.vel = Vec3Fix::new(jump_vx, stats.jump_velocity, jump_vz);
                f.grounded = false;
                f.state = FighterState::Jump;
                step_air_physics(f, &stats, wish, rule_grav);
                return;
            }

            // Free 360° Ground Acceleration/Friction & Air Drift
            if !grounded {
                f.state = FighterState::Jump;
                if wish != Vec3Fix::ZERO {
                    f.facing = wish;
                }
                step_air_physics(f, &stats, wish, rule_grav);
            } else {
                step_ground_360_movement(f, &stats, wish, lock_dir);
            }
        } else {
            let f = &mut self.fighters[p];
            step_air_gravity_only(f, &stats, rule_grav);
        }
    }

    fn try_process_kairos_cancel(
        &mut self,
        p: usize,
        cfg: &SimConfig,
        lock_dir: Vec3Fix,
        frame: u32,
        active_tick: u32,
        in_hitstop: bool,
    ) -> bool {
        if self.fighters[p].kairos_meter >= SUPER_ATTACK_COST
            && self.fighters[p]
                .input_buffer
                .has_buffered_button(active_tick, TriggerButton::Super)
        {
            return false;
        }
        let stats = cfg.fighters[p];
        let mut chain_dash: Option<Vec3Fix> = None;
        let can_offensive_cancel = match self.fighters[p].state {
            FighterState::Attack {
                move_id,
                elapsed,
                has_connected,
            } => {
                has_connected
                    || cfg
                        .fighter_move(p, move_id)
                        .is_some_and(|mv| elapsed >= mv.startup_frames + mv.active_frames)
            }
            _ => false,
        };
        let cancelled = match self.fighters[p].state {
            FighterState::Attack { .. }
                if can_offensive_cancel
                    && self.fighters[p].kairos_meter >= KAIROS_CANCEL_COST_MAIN
                    && self.fighters[p].input_buffer.has_buffered_kairos_cancel(active_tick) =>
            {
                let f = &mut self.fighters[p];
                let wish = wish_direction(f.input_buffer.latest(), lock_dir, lock_dir.perp_right_xz());
                f.input_buffer.consume_buffered_kairos_cancel(active_tick);
                f.kairos_meter = (f.kairos_meter - KAIROS_CANCEL_COST_MAIN).clamp(0, MAX_KAIROS_METER);
                f.tracking_locked = false;
                f.dash_cooldown_frames = 0;
                f.landing_frames = 0;
                if f.stamina >= stats.dash_stamina_cost
                    && (f.grounded || f.air_dashes_used == 0)
                    && f.input_buffer.consume_buffered_dash(active_tick)
                {
                    chain_dash = Some(wish);
                } else {
                    let carry = stats.run_speed * Fix::lit("0.65");
                    f.vel.x = lock_dir.x * carry;
                    f.vel.z = lock_dir.z * carry;
                    f.facing = lock_dir;
                    f.state = if f.grounded {
                        FighterState::Idle
                    } else {
                        FighterState::Jump
                    };
                }
                self.hitstop_remaining = self.hitstop_remaining.max(3);
                self.events.push(
                    frame,
                    SimEventKind::KairosCancel {
                        player: p as u8,
                        kind: KairosCancelKind::Offensive,
                    },
                    f.pos,
                );
                true
            }
            FighterState::Blockstun { .. }
                if self.fighters[p].kairos_meter >= KAIROS_CANCEL_COST_MAIN
                    && self.fighters[p].input_buffer.has_buffered_kairos_cancel(active_tick) =>
            {
                let opp_idx = 1 - p;
                let dist = (self.fighters[opp_idx].pos.xz() - self.fighters[p].pos.xz()).length();
                let f = &mut self.fighters[p];
                f.input_buffer.consume_buffered_kairos_cancel(active_tick);
                f.kairos_meter = (f.kairos_meter - KAIROS_CANCEL_COST_MAIN).clamp(0, MAX_KAIROS_METER);
                let recover = (stats.max_guard_gauge / 4).max(1);
                f.posture = (f.posture - recover).max(0);
                f.guard_gauge = (f.guard_gauge + recover).min(stats.max_guard_gauge);
                f.guard_frames = 0;
                f.vel = Vec3Fix::ZERO;
                f.facing = lock_dir;
                f.state = if f.grounded {
                    FighterState::Idle
                } else {
                    FighterState::Jump
                };
                let cancel_pos = f.pos;
                if dist <= Fix::lit("2.60") {
                    self.fighters[opp_idx].state = FighterState::Hitstun { remaining: 10 };
                    self.fighters[opp_idx].vel.x = Fix::ZERO;
                    self.fighters[opp_idx].vel.z = Fix::ZERO;
                    self.apply_pushback_with_wall_transfer(
                        cfg,
                        p,
                        opp_idx,
                        Fix::lit("1.35"),
                        frame,
                    );
                }
                self.hitstop_remaining = self.hitstop_remaining.max(4);
                self.events.push(
                    frame,
                    SimEventKind::KairosCancel {
                        player: p as u8,
                        kind: KairosCancelKind::Defensive,
                    },
                    cancel_pos,
                );
                true
            }
            FighterState::Dash { .. }
                if !in_hitstop
                    && self.fighters[p].kairos_meter >= KAIROS_CANCEL_COST_STEP
                    && self.fighters[p].input_buffer.has_buffered_kairos_cancel(active_tick) =>
            {
                let f = &mut self.fighters[p];
                f.input_buffer.consume_buffered_kairos_cancel(active_tick);
                f.kairos_meter = (f.kairos_meter - KAIROS_CANCEL_COST_STEP).clamp(0, MAX_KAIROS_METER);
                f.vel.x = Fix::ZERO;
                f.vel.z = Fix::ZERO;
                f.dash_cooldown_frames = 12;
                f.facing = lock_dir;
                f.state = if f.grounded {
                    FighterState::Idle
                } else {
                    FighterState::Jump
                };
                self.hitstop_remaining = self.hitstop_remaining.max(2);
                self.events.push(
                    frame,
                    SimEventKind::KairosCancel {
                        player: p as u8,
                        kind: KairosCancelKind::Neutral,
                    },
                    f.pos,
                );
                true
            }
            _ => false,
        };
        if cancelled {
            self.match_stats[p].kairos_cancels =
                self.match_stats[p].kairos_cancels.saturating_add(1);
            if let Some(wish) = chain_dash {
                self.start_dash_on_fighter(p, &stats, lock_dir, wish, frame);
            }
        }
        cancelled
    }

    fn start_dash_on_fighter(
        &mut self,
        p: usize,
        stats: &FighterSimStats,
        lock_dir: Vec3Fix,
        wish: Vec3Fix,
        frame: u32,
    ) {
        let f = &mut self.fighters[p];
        let (dir, homing) = if wish != Vec3Fix::ZERO {
            (wish, false)
        } else {
            (lock_dir, true)
        };
        f.stamina = (f.stamina - stats.dash_stamina_cost).max(0);
        if !f.grounded {
            f.air_dashes_used = f.air_dashes_used.saturating_add(1).min(1);
            if f.vel.y > Fix::ZERO {
                f.vel.y = Fix::ZERO;
            }
        }
        if dir.dot(lock_dir) > Fix::lit("0.35") {
            f.kairos_meter = (f.kairos_meter + 4).min(MAX_KAIROS_METER);
        }
        f.facing = dir;
        let burst = stats.dash_speed * Fix::lit("1.24");
        f.pos.x += dir.x * burst;
        f.pos.z += dir.z * burst;
        f.state = FighterState::Dash {
            dir,
            elapsed: 0,
            homing,
        };
        self.events.push(
            frame,
            SimEventKind::DashStarted {
                player: p as u8,
                homing,
            },
            f.pos,
        );
    }

    fn start_attack_on_fighter(
        &mut self,
        p: usize,
        cfg: &SimConfig,
        move_id: u16,
        lock_dir: Vec3Fix,
        opp_pos: Vec3Fix,
        frame: u32,
    ) {
        let mv = &cfg.movesets[p].moves[move_id as usize];
        let stats = &cfg.fighters[p];
        let opp_stats = &cfg.fighters[1 - p];
        let f = &mut self.fighters[p];
        f.stamina = (f.stamina - mv.stamina_cost).max(0);
        f.kairos_meter = (f.kairos_meter - mv.kairos_cost).max(0);
        f.armor_remaining = mv.armor_hits;
        let dist = (opp_pos.xz() - f.pos.xz()).length();
        let rush_special =
            mv.kind == MoveKind::Melee && mv.stamina_cost >= 60 && mv.startup_frames <= 8;
        let engage_limit = if rush_special {
            Fix::lit("3.80")
        } else {
            ENGAGEMENT_RADIUS
        };
        let in_engage = dist <= engage_limit;
        if matches!(f.state, FighterState::Attack { has_connected: true, .. }) {
            // Preserve seamless facing onto target across connected combo routes.
            f.facing = lock_dir;
        } else {
            // Align initial facing toward target within a 75° cone to prevent 180° cross-up snaps.
            f.facing = steer_xz_towards_clamped(f.facing, lock_dir, Fix::lit("75.0"), Fix::lit("0.2588"));
        }

        let eff_reach = mv.hitbox_a.x.max(mv.hitbox_b.x)
            + mv.hitbox_radius
            + opp_stats.hurtbox_radius
            - Fix::lit("0.18");
        let max_lunge = if rush_special {
            Fix::lit("1.55")
        } else {
            MAX_LUNGE_GAP
        };
        let lunge_speed = if matches!(
            mv.kind,
            MoveKind::Melee | MoveKind::Throw | MoveKind::CommandGrab
        ) && f.grounded
            && dist > eff_reach
            && in_engage
        {
            let gap = (dist - eff_reach).min(max_lunge);
            let divisor = Fix::from_num(mv.startup_frames.max(2) as i32);
            gap / divisor
        } else {
            Fix::ZERO
        };

        if matches!(f.state, FighterState::Dash { .. }) {
            // Preserve controlled forward carry or magnetic lunge when canceling a Snap-Step.
            let carry = (stats.run_speed * Fix::lit("0.45")).max(lunge_speed);
            f.vel.x = lock_dir.x * carry;
            f.vel.z = lock_dir.z * carry;
        } else if lunge_speed > Fix::ZERO {
            f.vel.x = f.facing.x * lunge_speed;
            f.vel.z = f.facing.z * lunge_speed;
        } else if f.grounded {
            f.vel.x = Fix::ZERO;
            f.vel.z = Fix::ZERO;
        }
        f.tracking_locked = mv.tracking_frames == 0;
        if mv.super_flash_frames > 0 {
            f.wakeup_invuln_frames = f.wakeup_invuln_frames.max(mv.startup_frames + 2);
        }
        apply_baked_root_motion(f, mv, 0);
        f.state = FighterState::Attack {
            move_id,
            elapsed: 0,
            has_connected: false,
        };
        let pos = f.pos;
        let facing = f.facing;
        if mv.super_flash_frames > 0 {
            self.super_freeze_remaining = mv.super_flash_frames;
            self.super_freeze_owner = p as u8;
            self.events.push(
                frame,
                SimEventKind::SuperActivated {
                    player: p as u8,
                    move_id,
                    flash_frames: mv.super_flash_frames,
                },
                pos,
            );
        } else if mv.kairos_cost >= EX_SPECIAL_COST {
            self.events.push(
                frame,
                SimEventKind::ExActivated {
                    player: p as u8,
                    move_id,
                },
                pos,
            );
        }
        self.events.push(
            frame,
            SimEventKind::AttackStarted {
                player: p as u8,
                move_id,
            },
            pos,
        );
        if mv.kind == MoveKind::Projectile && mv.startup_frames == 0 {
            self.spawn_projectile_from_move(p, cfg, move_id, pos, facing, opp_pos, frame);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn spawn_projectile_from_move(
        &mut self,
        owner_idx: usize,
        cfg: &SimConfig,
        move_id: u16,
        pos: Vec3Fix,
        facing: Vec3Fix,
        opp_pos: Vec3Fix,
        frame: u32,
    ) {
        let mv = &cfg.movesets[owner_idx].moves[move_id as usize];
        let Some(slot) = self.projectiles.iter().position(|pr| !pr.active) else {
            return;
        };
        let right = facing.perp_right_xz();
        let spawn_pos = pos
            + facing * mv.projectile_spawn_offset.x
            + Vec3Fix::UP * mv.projectile_spawn_offset.y
            + right * mv.projectile_spawn_offset.z;
        let aim_target = opp_pos + Vec3Fix::UP * Fix::lit("1.10");
        let dir = (aim_target - spawn_pos).normalize_or(facing);
        let id = self.next_projectile_id;
        self.next_projectile_id = self.next_projectile_id.wrapping_add(1);

        self.projectiles[slot] = Projectile {
            active: true,
            id,
            owner: owner_idx as u8,
            move_id,
            pos: spawn_pos,
            vel: dir * mv.projectile_speed,
            radius: mv.projectile_radius,
            damage: mv.damage,
            chip_damage: mv.chip_damage,
            guard_damage: mv.guard_damage,
            hitstop_frames: mv.hitstop_frames,
            hitstun_frames: mv.hitstun_frames,
            blockstun_frames: mv.blockstun_frames,
            pushback_on_hit: mv.pushback_on_hit,
            pushback_on_block: mv.pushback_on_block,
            remaining_frames: mv.projectile_lifetime_frames,
        };

        self.events.push(
            frame,
            SimEventKind::ProjectileSpawned {
                owner: owner_idx as u8,
                proj_id: id,
            },
            spawn_pos,
        );

        if mv.dual_projectile
            && let Some(slot2) = self.projectiles.iter().position(|pr| !pr.active)
        {
            let spawn2 = spawn_pos + right * Fix::lit("0.32");
            let id2 = self.next_projectile_id;
            self.next_projectile_id = self.next_projectile_id.wrapping_add(1);
            self.projectiles[slot2] = Projectile {
                active: true,
                id: id2,
                owner: owner_idx as u8,
                move_id,
                pos: spawn2,
                vel: dir * (mv.projectile_speed * Fix::lit("1.06")),
                radius: mv.projectile_radius,
                damage: (mv.damage * 2) / 3,
                chip_damage: mv.chip_damage,
                guard_damage: mv.guard_damage,
                hitstop_frames: mv.hitstop_frames,
                hitstun_frames: mv.hitstun_frames,
                blockstun_frames: mv.blockstun_frames,
                pushback_on_hit: mv.pushback_on_hit,
                pushback_on_block: mv.pushback_on_block,
                remaining_frames: mv.projectile_lifetime_frames,
            };
            self.events.push(
                frame,
                SimEventKind::ProjectileSpawned {
                    owner: owner_idx as u8,
                    proj_id: id2,
                },
                spawn2,
            );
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

        // Second pass in case arena containment pushed fighters into overlap.
        self.separate_pushboxes(cfg);
        for p in 0..2 {
            let radius = cfg.fighters[p].pushbox_radius;
            let contact = cfg.arena.constrain_circle(self.fighters[p].pos.xz(), radius);
            self.fighters[p].pos.x = contact.constrained_pos.x;
            self.fighters[p].pos.z = contact.constrained_pos.z;
        }
    }

    fn separate_pushboxes(&mut self, cfg: &SimConfig) {
        let cap0 = self.fighters[0].pushbox_capsule(&cfg.fighters[0]);
        let cap1 = self.fighters[1].pushbox_capsule(&cfg.fighters[1]);
        let r0 = cfg.fighters[0].pushbox_radius;
        let r1 = cfg.fighters[1].pushbox_radius;
        // Skip horizontal separation when one fighter cleanly jumps above the other.
        if (cap0.a.y - r0) > (cap1.b.y + r1) || (cap1.a.y - r1) > (cap0.b.y + r0) {
            return;
        }

        let min_dist = r0 + r1;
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

    fn resolve_melee_combat(&mut self, cfg: &SimConfig, frame: u32) {
        let hurtboxes = [
            self.fighters[0].hurtbox_capsule(&cfg.fighters[0]),
            self.fighters[1].hurtbox_capsule(&cfg.fighters[1]),
        ];

        // 1. Resolve Throws and Command Grabs first (beat grounded Guard/Idle/Run/Dash/Attack).
        let mut grab_hits: [Option<(u16, bool, Vec3Fix)>; 2] = [None, None];
        for atk_idx in 0..2 {
            let def_idx = 1 - atk_idx;
            let def = &self.fighters[def_idx];
            if !def.grounded
                || def.is_invulnerable(&cfg.fighters[def_idx])
                || matches!(
                    def.state,
                    FighterState::Hitstun { .. }
                        | FighterState::Blockstun { .. }
                        | FighterState::Knockdown { .. }
                        | FighterState::Thrown { .. }
                )
            {
                continue;
            }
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
            let moves = cfg.fighter_moves(atk_idx);
            let Some(mv) = moves.get(move_id as usize) else {
                continue;
            };
            if !matches!(mv.kind, MoveKind::Throw | MoveKind::CommandGrab) {
                continue;
            }
            let Some(hitbox) = self.fighters[atk_idx].active_hitbox_capsule(moves) else {
                continue;
            };
            if let Some(collision) = hitbox.collide(&hurtboxes[def_idx]) {
                grab_hits[atk_idx] = Some((
                    move_id,
                    mv.kind == MoveKind::CommandGrab,
                    collision.contact_point,
                ));
            }
        }

        // Simultaneous normal throws tech cleanly on contact.
        if let (Some((_, cmd0, pos0)), Some((_, cmd1, _))) = (grab_hits[0], grab_hits[1])
            && !cmd0
            && !cmd1
        {
            for idx in 0..2 {
                self.fighters[idx].state = FighterState::Idle;
                self.fighters[idx].vel = Vec3Fix::ZERO;
                self.fighters[idx].tracking_locked = false;
            }
            self.apply_pushback_with_wall_transfer(cfg, 0, 1, Fix::lit("0.95"), frame);
            self.hitstop_remaining = self.hitstop_remaining.max(6);
            self.events
                .push(frame, SimEventKind::ThrowTech { p1: 0, p2: 1 }, pos0);
            return;
        }

        for atk_idx in 0..2 {
            let Some((move_id, command_grab, contact_pos)) = grab_hits[atk_idx] else {
                continue;
            };
            let def_idx = 1 - atk_idx;
            let back_throw = self.fighters[atk_idx].input_buffer.latest().forward_axis() < 0;
            if let FighterState::Attack {
                ref mut has_connected,
                ..
            } = self.fighters[atk_idx].state
            {
                *has_connected = true;
            }
            let techable = !command_grab;
            self.fighters[def_idx].state = FighterState::Thrown {
                by: atk_idx as u8,
                move_id,
                techable,
                tech_window: if techable { THROW_TECH_WINDOW_FRAMES } else { 0 },
                remaining: 12,
                back_throw,
            };
            self.fighters[def_idx].vel = Vec3Fix::ZERO;
            self.fighters[def_idx].guard_frames = 0;
            self.events.push(
                frame,
                SimEventKind::ThrowStarted {
                    attacker: atk_idx as u8,
                    defender: def_idx as u8,
                    move_id,
                    command_grab,
                },
                contact_pos,
            );
            return;
        }

        // 2. Collect active Melee strike collisions.
        let mut pending: [Option<StrikePayload>; 2] = [None, None];
        for atk_idx in 0..2 {
            let def_idx = 1 - atk_idx;
            if self.fighters[def_idx].is_invulnerable(&cfg.fighters[def_idx]) {
                continue;
            }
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
            let moves = cfg.fighter_moves(atk_idx);
            let Some(mv) = moves.get(move_id as usize) else {
                continue;
            };
            if mv.kind != MoveKind::Melee {
                continue;
            }
            // Defender performing an active anti-air is immune to airborne jumping attacks.
            if !self.fighters[atk_idx].grounded
                && let FighterState::Attack {
                    move_id: def_mid,
                    elapsed: def_el,
                    ..
                } = self.fighters[def_idx].state
                && let Some(def_mv) = cfg.fighter_move(def_idx, def_mid)
                && def_mv.anti_air
                && def_el < def_mv.startup_frames + def_mv.active_frames
            {
                continue;
            }
            let Some(hitbox) = self.fighters[atk_idx].active_hitbox_capsule(moves) else {
                continue;
            };

            if let Some(collision) = hitbox.collide(&hurtboxes[def_idx]) {
                pending[atk_idx] = Some(StrikePayload {
                    atk_idx,
                    def_idx,
                    move_id,
                    priority_rank: mv.priority_rank(),
                    damage: mv.damage,
                    chip_damage: mv.chip_damage,
                    guard_damage: mv.guard_damage,
                    hitstun_frames: mv.hitstun_frames,
                    blockstun_frames: mv.blockstun_frames,
                    pushback_on_hit: mv.pushback_on_hit,
                    pushback_on_block: mv.pushback_on_block,
                    launch_vel_y: mv.launch_vel_y,
                    ground_bounce: mv.ground_bounce,
                    wall_bounce: mv.wall_bounce,
                    contact_point: collision.contact_point,
                });
            }
        }

        // 3. Deterministic Priority & Simultaneous Trade resolution (`Super > Heavy/EX > Medium > Light`).
        let mut traded_pair: Option<(u16, u16, i32, i32, Vec3Fix)> = None;
        if let (Some(s0), Some(s1)) = (&pending[0], &pending[1]) {
            if s0.priority_rank > s1.priority_rank {
                pending[1] = None;
            } else if s1.priority_rank > s0.priority_rank {
                pending[0] = None;
            } else {
                traded_pair = Some((
                    s0.move_id,
                    s1.move_id,
                    s0.damage,
                    s1.damage,
                    s0.contact_point,
                ));
            }
        }

        for atk_idx in 0..2 {
            let Some(strike) = pending[atk_idx].take() else {
                continue;
            };
            if let FighterState::Attack {
                ref mut has_connected,
                ..
            } = self.fighters[atk_idx].state
            {
                *has_connected = true;
            }
            self.apply_strike_to_defender(cfg, strike, frame);
        }

        if let Some((m0, m1, d0, d1, cpos)) = traded_pair {
            self.events.push(
                frame,
                SimEventKind::Trade {
                    p1_move: m0,
                    p2_move: m1,
                    p1_damage: d0,
                    p2_damage: d1,
                },
                cpos,
            );
        }
    }

    fn step_and_resolve_projectiles(&mut self, cfg: &SimConfig, frame: u32) {
        let mut swept_caps: [Option<(usize, Capsule3D)>; MAX_PROJECTILES] = [None; MAX_PROJECTILES];
        for i in 0..MAX_PROJECTILES {
            let pr = &mut self.projectiles[i];
            if !pr.active {
                continue;
            }
            let prev = pr.pos;
            let next = prev + pr.vel;
            pr.pos = next;
            swept_caps[i] = Some((i, Capsule3D::new(prev, next, pr.radius)));

            if pr.remaining_frames == 0 {
                pr.active = false;
            } else {
                pr.remaining_frames -= 1;
            }

            let wall_check = cfg.arena.constrain_circle(pr.pos.xz(), pr.radius);
            if wall_check.wall_correction != Vec2Fix::ZERO || pr.pos.y < Fix::ZERO {
                pr.active = false;
            }
        }

        // Projectile vs Projectile clashes (different owners)
        for i in 0..MAX_PROJECTILES {
            let Some((_, cap_a)) = swept_caps[i] else {
                continue;
            };
            if !self.projectiles[i].active {
                continue;
            }
            for j in (i + 1)..MAX_PROJECTILES {
                let Some((_, cap_b)) = swept_caps[j] else {
                    continue;
                };
                if !self.projectiles[j].active {
                    continue;
                }
                if self.projectiles[i].owner == self.projectiles[j].owner {
                    continue;
                }
                if let Some(clash) = cap_a.collide(&cap_b) {
                    let id_a = self.projectiles[i].id;
                    let id_b = self.projectiles[j].id;
                    self.projectiles[i].active = false;
                    self.projectiles[j].active = false;
                    self.events.push(
                        frame,
                        SimEventKind::ProjectileClash {
                            proj_a: id_a,
                            proj_b: id_b,
                        },
                        clash.contact_point,
                    );
                    break;
                }
            }
        }

        // Projectile vs Opponent Hurtbox
        let hurtboxes = [
            self.fighters[0].hurtbox_capsule(&cfg.fighters[0]),
            self.fighters[1].hurtbox_capsule(&cfg.fighters[1]),
        ];
        for i in 0..MAX_PROJECTILES {
            let Some((_, cap)) = swept_caps[i] else {
                continue;
            };
            if !self.projectiles[i].active {
                continue;
            }
            let pr = self.projectiles[i];
            let atk_idx = pr.owner as usize;
            let def_idx = 1 - atk_idx;
            if self.fighters[def_idx].is_invulnerable(&cfg.fighters[def_idx]) {
                continue;
            }
            if let Some(collision) = cap.collide(&hurtboxes[def_idx]) {
                self.projectiles[i].active = false;
                if let FighterState::Attack {
                    move_id,
                    ref mut has_connected,
                    ..
                } = self.fighters[atk_idx].state
                    && move_id == pr.move_id
                {
                    *has_connected = true;
                }
                let priority_rank = cfg
                    .fighter_move(atk_idx, pr.move_id)
                    .map(|m| m.priority_rank())
                    .unwrap_or(2);
                self.apply_strike_to_defender(
                    cfg,
                    StrikePayload {
                        atk_idx,
                        def_idx,
                        move_id: pr.move_id,
                        priority_rank,
                        damage: pr.damage,
                        chip_damage: pr.chip_damage,
                        guard_damage: pr.guard_damage,
                        hitstun_frames: pr.hitstun_frames,
                        blockstun_frames: pr.blockstun_frames,
                        pushback_on_hit: pr.pushback_on_hit,
                        pushback_on_block: pr.pushback_on_block,
                        launch_vel_y: Fix::ZERO,
                        ground_bounce: false,
                        wall_bounce: false,
                        contact_point: collision.contact_point,
                    },
                    frame,
                );
            }
        }
    }

    fn apply_strike_to_defender(&mut self, cfg: &SimConfig, strike: StrikePayload, frame: u32) {
        let atk_idx = strike.atk_idx;
        let def_idx = strike.def_idx;
        let def_facing_xz = self.fighters[def_idx].facing.xz();
        let to_atk = self.fighters[atk_idx].pos.xz() - self.fighters[def_idx].pos.xz();
        let is_back_hit = to_atk.length() > Fix::lit("0.05")
            && to_atk.normalize_or(def_facing_xz).dot(def_facing_xz) < Fix::lit("-0.25");
        let perfect_parry = !is_back_hit
            && matches!(self.fighters[def_idx].state, FighterState::Guard)
            && self.fighters[def_idx].guard_frames > 0
            && self.fighters[def_idx].guard_frames <= PERFECT_PARRY_WINDOW_FRAMES;

        if perfect_parry {
            {
                let def = &mut self.fighters[def_idx];
                def.state = FighterState::Idle;
                def.guard_frames = 0;
                def.vel.x = Fix::ZERO;
                def.vel.z = Fix::ZERO;
                def.kairos_meter = (def.kairos_meter + 35).min(MAX_KAIROS_METER);
            }
            if let Some(mv) = cfg.fighter_move(atk_idx, strike.move_id)
                && let FighterState::Attack {
                    move_id,
                    ref mut elapsed,
                    ref mut has_connected,
                } = self.fighters[atk_idx].state
                && move_id == strike.move_id
            {
                // Parried attack loses cancel rights and locks attacker into 8f parry recovery (+7f advantage to defender).
                *elapsed = mv.total_frames().saturating_sub(8);
                *has_connected = false;
            }
            self.hitstop_remaining = self.hitstop_remaining.max(10);
            self.match_stats[def_idx].perfect_parries =
                self.match_stats[def_idx].perfect_parries.saturating_add(1);
            self.events.push(
                frame,
                SimEventKind::PerfectParry {
                    attacker: atk_idx as u8,
                    defender: def_idx as u8,
                    move_id: strike.move_id,
                },
                strike.contact_point,
            );
            return;
        }

        let is_blocking = !is_back_hit && can_block(&self.fighters[def_idx]);
        // Super attacks break normal EX armor cleanly (`priority_rank == 4`).
        if !is_blocking && self.fighters[def_idx].armor_remaining > 0 && strike.priority_rank < 4 {
            let def = &mut self.fighters[def_idx];
            def.armor_remaining -= 1;
            let armor_dmg = (strike.damage / 2).max(1);
            def.hp = (def.hp - armor_dmg).max(0);
            def.kairos_meter = (def.kairos_meter + 5).min(MAX_KAIROS_METER);
            self.hitstop_remaining = self.hitstop_remaining.max(4);
            self.events.push(
                frame,
                SimEventKind::AttackHit {
                    attacker: atk_idx as u8,
                    defender: def_idx as u8,
                    move_id: strike.move_id,
                    damage: armor_dmg,
                },
                strike.contact_point,
            );
            return;
        }
        let max_guard = cfg.fighters[def_idx].max_guard_gauge;
        let remaining_guard = self.fighters[def_idx]
            .guard_gauge
            .min(max_guard - self.fighters[def_idx].posture);
        let guard_broken = is_blocking && (remaining_guard - strike.guard_damage) <= 0;
        let impact_hitstop = compute_impact_hitstop(&strike, is_blocking, guard_broken);
        self.hitstop_remaining = self.hitstop_remaining.max(impact_hitstop);

        let meter_gain = if guard_broken {
            25
        } else if is_blocking {
            10
        } else {
            18
        };
        self.fighters[atk_idx].kairos_meter =
            (self.fighters[atk_idx].kairos_meter + meter_gain).min(MAX_KAIROS_METER);

        let mut immediate_bounce = false;
        let pushback_mag = if is_blocking {
            let def = &mut self.fighters[def_idx];
            def.hp = (def.hp - strike.chip_damage).max(0);
            def.guard_gauge = (def.guard_gauge - strike.guard_damage).max(0);
            def.posture = (def.posture + strike.guard_damage).min(max_guard);
            if def.guard_gauge <= 0 || def.posture >= max_guard {
                def.guard_gauge = 0;
                def.posture = max_guard;
                def.guard_frames = 0;
                def.state = FighterState::GuardBreak {
                    remaining: cfg.fighters[def_idx].guard_break_stun_frames,
                };
                self.events.push(
                    frame,
                    SimEventKind::GuardBroken {
                        player: def_idx as u8,
                    },
                    strike.contact_point,
                );
            } else {
                def.guard_frames = PERFECT_PARRY_WINDOW_FRAMES + 1;
                def.state = FighterState::Blockstun {
                    remaining: strike.blockstun_frames,
                };
                self.events.push(
                    frame,
                    SimEventKind::AttackBlocked {
                        attacker: atk_idx as u8,
                        defender: def_idx as u8,
                        move_id: strike.move_id,
                    },
                    strike.contact_point,
                );
            }
            strike.pushback_on_block
        } else {
            let (prorated_damage, scaled_pushback, forced_kd) = {
                let def = &mut self.fighters[def_idx];
                def.combo_hits_taken = def.combo_hits_taken.saturating_add(1);
                def.armor_remaining = 0;
                def.kairos_meter = (def.kairos_meter + 5).min(MAX_KAIROS_METER);
                let decay_step = Fix::lit("0.12")
                    + if !def.grounded {
                        Fix::lit("0.04")
                    } else {
                        Fix::ZERO
                    };
                def.combo_decay_accum += decay_step;

                let hits = def.combo_hits_taken;
                let decay_steps = hits.saturating_sub(2) as i32;
                let dmg_scale = (Fix::ONE - Fix::lit("0.10") * Fix::from_num(decay_steps))
                    .max(Fix::lit("0.20"));
                let min_dmg = (strike.damage / 5).max(1);
                let mut prorated_damage = if strike.damage > 0 {
                    ((Fix::from_num(strike.damage) * dmg_scale).to_num::<i32>()).max(min_dmg)
                } else {
                    0
                };
                if self.rules.damage_scale != Fix::ONE && prorated_damage > 0 {
                    prorated_damage = (Fix::from_num(prorated_damage) * self.rules.damage_scale)
                        .to_num::<i32>()
                        .max(1);
                }
                if self.rules.one_hit_ko && strike.damage > 0 {
                    prorated_damage = def.hp.max(1);
                }

                let stun_scale = (Fix::ONE - Fix::lit("0.08") * Fix::from_num(decay_steps))
                    .max(Fix::lit("0.35"));
                let mut scaled_hitstun = if decay_steps > 0 {
                    ((Fix::from_num(strike.hitstun_frames as i32) * stun_scale).to_num::<i32>())
                        .max(4) as u16
                } else {
                    strike.hitstun_frames
                };

                let push_scale = Fix::ONE + Fix::lit("0.14") * Fix::from_num(decay_steps);
                let base_push = if decay_steps > 0 {
                    strike.pushback_on_hit.max(Fix::lit("0.18"))
                } else {
                    strike.pushback_on_hit
                };
                let mut scaled_pushback = base_push * push_scale;

                def.hp = (def.hp - prorated_damage).max(0);
                if strike.launch_vel_y > Fix::ZERO {
                    let launch_scale = (Fix::ONE
                        - Fix::lit("0.12") * Fix::from_num(decay_steps.min(6)))
                    .max(Fix::lit("0.30"));
                    def.vel.y = strike.launch_vel_y * launch_scale;
                    def.grounded = false;
                }
                if strike.ground_bounce && !def.ground_bounce_used_in_combo {
                    if def.grounded {
                        def.vel.y = Fix::lit("0.22");
                        def.grounded = false;
                        def.ground_bounce_used_in_combo = true;
                        def.pending_ground_bounce = false;
                        scaled_hitstun = scaled_hitstun.max(26);
                        immediate_bounce = true;
                    } else {
                        def.pending_ground_bounce = true;
                        if strike.launch_vel_y <= Fix::ZERO {
                            def.vel.y = -Fix::lit("0.22");
                        }
                    }
                }
                def.guard_frames = 0;

                let forced_kd = hits >= MAX_COMBO_HITS_BEFORE_KNOCKDOWN
                    || def.combo_decay_accum >= COMBO_DECAY_KNOCKDOWN_LIMIT;
                if forced_kd {
                    def.state = FighterState::Knockdown {
                        remaining: KNOCKDOWN_FRAMES,
                    };
                    def.pending_ground_bounce = false;
                    def.vel.y = def.vel.y.min(Fix::lit("0.08"));
                    scaled_pushback = scaled_pushback.max(Fix::lit("0.65"));
                } else {
                    def.state = FighterState::Hitstun {
                        remaining: scaled_hitstun,
                    };
                }
                (prorated_damage, scaled_pushback, forced_kd)
            };
            let _ = forced_kd;
            let atk_stats = &mut self.match_stats[atk_idx];
            atk_stats.current_combo = atk_stats.current_combo.saturating_add(1);
            atk_stats.max_combo = atk_stats.max_combo.max(atk_stats.current_combo);
            self.events.push(
                frame,
                SimEventKind::AttackHit {
                    attacker: atk_idx as u8,
                    defender: def_idx as u8,
                    move_id: strike.move_id,
                    damage: prorated_damage,
                },
                strike.contact_point,
            );
            if immediate_bounce {
                self.events.push(
                    frame,
                    SimEventKind::GroundBounce {
                        player: def_idx as u8,
                    },
                    self.fighters[def_idx].pos,
                );
            }
            scaled_pushback
        };

        let touched_wall =
            self.apply_pushback_with_wall_transfer(cfg, atk_idx, def_idx, pushback_mag, frame);
        if strike.wall_bounce
            && touched_wall
            && !is_blocking
            && !self.fighters[def_idx].wall_splat_used_in_combo
            && matches!(self.fighters[def_idx].state, FighterState::Hitstun { .. })
        {
            let back_dir = (self.fighters[atk_idx].pos.xz() - self.fighters[def_idx].pos.xz())
                .normalize_or(Vec2Fix::UNIT_X);
            let def = &mut self.fighters[def_idx];
            def.wall_splat_used_in_combo = true;
            def.vel = Vec3Fix::new(
                back_dir.x * Fix::lit("0.12"),
                Fix::lit("0.16"),
                back_dir.z * Fix::lit("0.12"),
            );
            def.grounded = false;
            def.state = FighterState::Hitstun { remaining: 28 };
        }
        if self.fighters[def_idx].hp <= 0 {
            self.hitstop_remaining = self.hitstop_remaining.max(12);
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
    ) -> bool {
        if pushback <= Fix::ZERO {
            return false;
        }

        let push_dir = (self.fighters[def_idx].pos.xz() - self.fighters[atk_idx].pos.xz())
            .normalize_or(self.fighters[atk_idx].facing.xz());
        let desired_def_pos = self.fighters[def_idx].pos.xz() + push_dir * pushback;

        let def_radius = cfg.fighters[def_idx].pushbox_radius;
        let def_contact = cfg.arena.constrain_circle(desired_def_pos, def_radius);
        self.fighters[def_idx].pos.x = def_contact.constrained_pos.x;
        self.fighters[def_idx].pos.z = def_contact.constrained_pos.z;

        let touched_wall = def_contact.wall_correction != Vec2Fix::ZERO;
        if touched_wall {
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
        self.separate_pushboxes(cfg);
        for idx in [def_idx, atk_idx] {
            let r = cfg.fighters[idx].pushbox_radius;
            let c = cfg.arena.constrain_circle(self.fighters[idx].pos.xz(), r);
            self.fighters[idx].pos.x = c.constrained_pos.x;
            self.fighters[idx].pos.z = c.constrained_pos.z;
        }
        touched_wall
    }
}

#[inline]
fn wish_direction(input: CleanInput, lock_dir: Vec3Fix, lock_right: Vec3Fix) -> Vec3Fix {
    let fwd_ax = input.forward_axis();
    let right_ax = input.right_axis();
    if fwd_ax == 0 && right_ax == 0 {
        return Vec3Fix::ZERO;
    }
    let step = input.yaw_step();
    let (basis_fwd, basis_right) = if step == 0 {
        (lock_dir, lock_right)
    } else {
        // 11.25 degrees per step in Q16: 11.25 * 65536 = 737_280.
        let deg = Fix::from_bits((step as i64) * 737_280);
        let c = cos_deg(deg);
        let s = sin_deg(deg);
        let rot_fwd = (lock_dir * c + lock_right * s).normalize_or(lock_dir);
        let rot_right = rot_fwd.perp_right_xz();
        (rot_fwd, rot_right)
    };
    (basis_fwd * Fix::from_num(fwd_ax) + basis_right * Fix::from_num(right_ax))
        .normalize_or(Vec3Fix::ZERO)
}

fn choose_triggered_attack(
    f: &mut Fighter,
    moveset: &FighterMoveSet,
    ctx: TriggerContext,
    from_move_id: Option<u16>,
    frame: u32,
) -> Option<u16> {
    let moves = moveset.moves.as_slice();
    let triggers = moveset.triggers.as_slice();

    // Pass 1: exact context match (e.g. Dash -> Dash attack, Air -> Air attack, Combo -> follow-up)
    for trig in triggers {
        if trig.context != ctx {
            continue;
        }
        if ctx == TriggerContext::Combo
            && let Some(req_prev) = trig.from_move_id
            && Some(req_prev) != from_move_id
        {
            continue;
        }
        if trigger_is_usable(f, moves, trig.move_id, trig.button, frame) {
            consume_trigger_chord_slots(f, trig.button, frame);
            return Some(trig.move_id);
        }
    }

    // Pass 2: fallback general contexts (never applied to Combo chains)
    if ctx == TriggerContext::Combo {
        return None;
    }

    for trig in triggers {
        let fallback_ok = match ctx {
            TriggerContext::Dash => {
                trig.context == TriggerContext::Any
                    || (f.grounded && trig.context == TriggerContext::Ground)
                    || (!f.grounded && trig.context == TriggerContext::Air)
            }
            TriggerContext::Ground | TriggerContext::Air => trig.context == TriggerContext::Any,
            TriggerContext::Any => trig.context == TriggerContext::Any,
            TriggerContext::Combo => false,
        };
        if !fallback_ok {
            continue;
        }
        if trigger_is_usable(f, moves, trig.move_id, trig.button, frame) {
            consume_trigger_chord_slots(f, trig.button, frame);
            return Some(trig.move_id);
        }
    }

    None
}

#[inline]
fn consume_trigger_chord_slots(f: &mut Fighter, btn: TriggerButton, frame: u32) {
    f.input_buffer.consume_buffered_button(frame, btn);
    match btn {
        TriggerButton::Throw => {
            f.input_buffer.consume_buffered_attack_light(frame);
        }
        TriggerButton::ExSpecial => {
            f.input_buffer.consume_buffered_projectile(frame);
            f.input_buffer.consume_buffered_guard_break(frame);
            f.input_buffer.consume_buffered_dash(frame);
        }
        TriggerButton::Super => {
            f.input_buffer.consume_buffered_projectile(frame);
            f.input_buffer.consume_buffered_kairos_cancel(frame);
        }
        _ => {}
    }
}

#[inline]
fn trigger_is_usable(
    f: &Fighter,
    moves: &[SimMoveData],
    move_id: u16,
    button: crate::input::TriggerButton,
    frame: u32,
) -> bool {
    let Some(mv) = moves.get(move_id as usize) else {
        return false;
    };
    if !f.grounded && !mv.air_ok {
        return false;
    }
    if f.stamina < mv.stamina_cost {
        return false;
    }
    if f.kairos_meter < mv.kairos_cost {
        return false;
    }
    f.input_buffer.has_buffered_button(frame, button)
}

fn step_ground_360_movement(
    f: &mut Fighter,
    stats: &FighterSimStats,
    wish: Vec3Fix,
    lock_dir: Vec3Fix,
) {
    let horiz = Vec2Fix::new(f.vel.x, f.vel.z);
    if wish != Vec3Fix::ZERO {
        let target = Vec2Fix::new(wish.x * stats.run_speed, wish.z * stats.run_speed);
        let delta = target - horiz;
        let reversing = horiz.dot(target) < Fix::ZERO;
        let max_accel = if reversing {
            stats.run_speed * Fix::lit("0.60")
        } else {
            stats.run_speed * Fix::lit("0.34")
        };
        let mut next = if delta.length() <= max_accel {
            target
        } else {
            horiz + delta.normalize_or(Vec2Fix::ZERO) * max_accel
        };
        let cap = stats.run_speed * Fix::lit("1.15");
        if next.length() > cap {
            next = next.normalize_or(Vec2Fix::ZERO) * cap;
        }
        f.vel.x = next.x;
        f.vel.z = next.z;
        f.pos.x += f.vel.x;
        f.pos.z += f.vel.z;
        f.facing = wish;
        f.state = FighterState::Run;
    } else {
        decay_ground_slide(f, stats.run_speed * Fix::lit("0.52"));
        f.facing = lock_dir;
        f.state = FighterState::Idle;
    }
}

#[inline]
fn decay_ground_slide(f: &mut Fighter, decel: Fix) {
    let horiz = Vec2Fix::new(f.vel.x, f.vel.z);
    let len = horiz.length();
    if len <= decel || len == Fix::ZERO {
        f.vel.x = Fix::ZERO;
        f.vel.z = Fix::ZERO;
        return;
    }
    let next = horiz - horiz.normalize_or(Vec2Fix::ZERO) * decel;
    f.vel.x = next.x;
    f.vel.z = next.z;
    f.pos.x += f.vel.x;
    f.pos.z += f.vel.z;
}

fn init_fighter_for_rules(
    pos: Vec3Fix,
    facing: Vec3Fix,
    stats: &FighterSimStats,
    rules: &MatchRules,
) -> Fighter {
    let mut f = Fighter::new(pos, facing, stats);
    f.hp = effective_max_hp(stats.max_hp, rules);
    if rules.infinite_kairos {
        f.kairos_meter = MAX_KAIROS_METER;
    }
    f
}

fn step_air_physics(f: &mut Fighter, stats: &FighterSimStats, wish: Vec3Fix, rule_grav: Fix) {
    if wish != Vec3Fix::ZERO {
        f.vel.x += wish.x * stats.air_drift_accel;
        f.vel.z += wish.z * stats.air_drift_accel;
        let horiz = Vec2Fix::new(f.vel.x, f.vel.z);
        if horiz.length() > stats.max_air_horizontal_speed {
            let clamped =
                horiz.normalize_or(Vec2Fix::ZERO) * stats.max_air_horizontal_speed;
            f.vel.x = clamped.x;
            f.vel.z = clamped.z;
        }
    }
    step_air_gravity_only(f, stats, rule_grav);
}

fn step_air_gravity_only(f: &mut Fighter, stats: &FighterSimStats, rule_grav: Fix) -> bool {
    if f.grounded && f.vel.y <= Fix::ZERO {
        return false;
    }
    let was_grounded = f.grounded;
    let combo_grav = if f.combo_hits_taken >= 2 {
        Fix::ONE + Fix::lit("0.15") * Fix::from_num((f.combo_hits_taken - 1).min(10) as i32)
    } else {
        Fix::ONE
    };
    let grav_scale = if rule_grav == Fix::ONE {
        combo_grav
    } else {
        combo_grav * rule_grav
    };
    let eff_grav = (stats.gravity * grav_scale).max(Fix::lit("0.002"));
    f.vel.y -= eff_grav;
    f.pos += f.vel;
    if f.pos.y <= Fix::ZERO {
        if f.pending_ground_bounce && !f.ground_bounce_used_in_combo {
            f.pos.y = Fix::lit("0.02");
            f.vel.y = Fix::lit("0.22");
            f.grounded = false;
            f.pending_ground_bounce = false;
            f.ground_bounce_used_in_combo = true;
            f.state = FighterState::Hitstun { remaining: 24 };
            return true;
        }
        f.pos.y = Fix::ZERO;
        f.vel = Vec3Fix::ZERO;
        f.grounded = true;
        f.air_dashes_used = 0;
        if !was_grounded && matches!(f.state, FighterState::Jump | FighterState::Attack { .. }) {
            f.state = FighterState::Idle;
            f.tracking_locked = false;
            f.landing_frames = 3;
        }
    }
    false
}

/// Deterministically rotates unit XZ vector `current` toward `target` by up to `max_step_deg`
/// whenever `dot(current, target) >= min_cone_cos`. Zero floating point math.
#[inline]
fn steer_xz_towards_clamped(
    current: Vec3Fix,
    target: Vec3Fix,
    max_step_deg: Fix,
    min_cone_cos: Fix,
) -> Vec3Fix {
    let cur_xz = Vec3Fix::new(current.x, Fix::ZERO, current.z).normalize_or(Vec3Fix::RIGHT_X);
    let tgt_xz = Vec3Fix::new(target.x, Fix::ZERO, target.z).normalize_or(cur_xz);
    let cos_a = cur_xz.x * tgt_xz.x + cur_xz.z * tgt_xz.z;
    if cos_a < min_cone_cos {
        return cur_xz;
    }
    let cos_step = cos_deg(max_step_deg);
    if cos_a >= cos_step {
        return tgt_xz;
    }
    let sin_step = sin_deg(max_step_deg);
    let cross_y = cur_xz.x * tgt_xz.z - cur_xz.z * tgt_xz.x;
    let signed_sin = if cross_y >= Fix::ZERO {
        sin_step
    } else {
        -sin_step
    };
    let rx = cur_xz.x * cos_step - cur_xz.z * signed_sin;
    let rz = cur_xz.x * signed_sin + cur_xz.z * cos_step;
    Vec3Fix::new(rx, Fix::ZERO, rz).normalize_or(cur_xz)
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
fn can_block(def: &Fighter) -> bool {
    def.grounded
        && matches!(
            def.state,
            FighterState::Guard | FighterState::Blockstun { .. }
        )
}

#[inline]
fn compute_impact_hitstop(strike: &StrikePayload, is_blocking: bool, guard_broken: bool) -> u16 {
    if guard_broken {
        return 11;
    }
    let is_heavy = strike.damage >= 110
        || strike.guard_damage >= 240
        || strike.launch_vel_y > Fix::ZERO;
    let is_medium = !is_heavy && strike.damage >= 85;
    if is_blocking {
        return if is_heavy {
            5
        } else if is_medium {
            4
        } else {
            2
        };
    }
    if is_heavy {
        7
    } else if is_medium {
        5
    } else {
        3
    }
}
