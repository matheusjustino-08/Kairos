use serde::{Deserialize, Serialize};

use kairos_math::Fix;

use crate::SimConfig;
use crate::input::RawInput;
use crate::state::{FighterState, GameState};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CpuDifficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl CpuDifficulty {
    pub const ALL: [Self; 3] = [Self::Easy, Self::Normal, Self::Hard];

    pub fn next(self) -> Self {
        match self {
            Self::Easy => Self::Normal,
            Self::Normal => Self::Hard,
            Self::Hard => Self::Easy,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Easy => Self::Hard,
            Self::Normal => Self::Easy,
            Self::Hard => Self::Normal,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Easy => "char_select.diff_easy",
            Self::Normal => "char_select.diff_normal",
            Self::Hard => "char_select.diff_hard",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum CpuFsmState {
    #[default]
    Approach,
    Footsies,
    Offense,
    Defense,
}

#[derive(Copy, Clone, Debug)]
struct DifficultyProfile {
    reaction_delay_frames: u16,
    parry_pct: u64,
    kairos_cancel_pct: u64,
    aggression_pct: u64,
    max_chain: u8,
}

/// Deterministic finite-state-machine AI opponent operating strictly in integers and fixed-point.
#[derive(Clone, Debug)]
pub struct CpuController {
    pub player_idx: u8,
    pub difficulty: CpuDifficulty,
    pub fsm: CpuFsmState,
    state_timer: u16,
    threat_seen_frames: u16,
    strafe_right: bool,
    combo_hits_left: u8,
    parry_drop_frame: bool,
    pub prefer_zoner: bool,
}

impl CpuController {
    pub fn new(player_idx: u8, difficulty: CpuDifficulty, prefer_zoner: bool) -> Self {
        Self {
            player_idx: player_idx.min(1),
            difficulty,
            fsm: CpuFsmState::Approach,
            state_timer: 0,
            threat_seen_frames: 0,
            strafe_right: player_idx == 0,
            combo_hits_left: 0,
            parry_drop_frame: false,
            prefer_zoner,
        }
    }

    pub fn reset(&mut self) {
        self.fsm = CpuFsmState::Approach;
        self.state_timer = 0;
        self.threat_seen_frames = 0;
        self.combo_hits_left = 0;
        self.parry_drop_frame = false;
    }

    fn profile(&self) -> DifficultyProfile {
        match self.difficulty {
            CpuDifficulty::Easy => DifficultyProfile {
                reaction_delay_frames: 20,
                parry_pct: 5,
                kairos_cancel_pct: 10,
                aggression_pct: 32,
                max_chain: 2,
            },
            CpuDifficulty::Normal => DifficultyProfile {
                reaction_delay_frames: 11,
                parry_pct: 18,
                kairos_cancel_pct: 35,
                aggression_pct: 58,
                max_chain: 3,
            },
            CpuDifficulty::Hard => DifficultyProfile {
                reaction_delay_frames: 5,
                parry_pct: 38,
                kairos_cancel_pct: 72,
                aggression_pct: 84,
                max_chain: 3,
            },
        }
    }

    /// Produces a deterministic [`RawInput`] decision for `self.player_idx` without any floating-point math.
    pub fn decide_input(&mut self, state: &GameState, cfg: &SimConfig) -> RawInput {
        RawInput(self.decide_bits(state, cfg))
    }

    fn decide_bits(&mut self, state: &GameState, cfg: &SimConfig) -> u32 {
        if !matches!(state.round_phase, crate::state::RoundPhase::Fighting) {
            return 0;
        }
        let idx = (self.player_idx as usize).min(1);
        let opp_idx = 1 - idx;
        let me = &state.fighters[idx];
        let opp = &state.fighters[opp_idx];
        let stats = &cfg.fighters[idx];
        let profile = self.profile();

        let dx = opp.pos.x - me.pos.x;
        let dz = opp.pos.z - me.pos.z;
        let dist_sq = dx * dx + dz * dz;
        let dist = dist_sq.sqrt();

        let roll = |salt: u64| -> u64 {
            let mix = state.seed
                ^ ((state.frame as u64) << 16)
                ^ ((idx as u64) << 8)
                ^ ((me.hp as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                ^ (dx.to_bits() as u64)
                ^ ((dz.to_bits() as u64) << 3);
            det_rand(mix, state.frame, salt) % 100
        };

        // 1. Check incoming threats (close opponent attacks or approaching enemy projectiles).
        let (opp_attack_dangerous, opp_whiff_recovering, frames_until_active) =
            match opp.state {
                FighterState::Attack { move_id, elapsed, .. } => {
                    if let Some(mv) = cfg.fighter_move(opp_idx, move_id) {
                        let recovering = elapsed >= mv.startup_frames + mv.active_frames;
                        let until_active = mv.startup_frames.saturating_sub(elapsed);
                        let close = dist <= Fix::lit("3.2");
                        (!recovering && close, recovering && close, until_active)
                    } else {
                        (false, false, 99)
                    }
                }
                _ => (false, false, 99),
            };

        let proj_threat = state.projectiles.iter().any(|p| {
            if !p.active || p.owner != opp_idx as u8 {
                return false;
            }
            let pdx = me.pos.x - p.pos.x;
            let pdz = me.pos.z - p.pos.z;
            let pdist_sq = pdx * pdx + pdz * pdz;
            pdist_sq <= Fix::lit("7.84")
        });

        let threat_present = opp_attack_dangerous || proj_threat;
        if threat_present {
            self.threat_seen_frames = self.threat_seen_frames.saturating_add(1);
        } else {
            self.threat_seen_frames = 0;
            self.parry_drop_frame = false;
        }

        let under_stun = matches!(
            me.state,
            FighterState::Hitstun { .. } | FighterState::Blockstun { .. }
        );
        let max_guard = stats.max_guard_gauge.max(1);

        // Defensive Kairós Cancel (Guard Push) when under heavy posture pressure
        if under_stun
            && me.kairos_meter >= 50
            && (me.posture * 100) >= (max_guard * 60)
            && roll(11) < profile.kairos_cancel_pct
        {
            self.fsm = CpuFsmState::Defense;
            self.state_timer = 10;
            return RawInput::KAIROS_CANCEL;
        }

        // Enter Defense once reaction delay has elapsed
        if (threat_present && self.threat_seen_frames >= profile.reaction_delay_frames)
            || (matches!(me.state, FighterState::Blockstun { .. }) && threat_present)
        {
            self.fsm = CpuFsmState::Defense;

            // Attempt calibrated 5-frame Perfect Parry right before attack becomes active
            if self.parry_drop_frame {
                self.parry_drop_frame = false;
                return RawInput::GUARD;
            }
            if opp_attack_dangerous
                && (1..=3).contains(&frames_until_active)
                && matches!(me.state, FighterState::Guard)
                && me.guard_frames > 5
                && roll(23) < profile.parry_pct
            {
                self.parry_drop_frame = true;
                return 0;
            }

            // If a projectile is far enough, lateral dodge or guard
            if proj_threat && !opp_attack_dangerous && me.stamina >= 180 && roll(29) < 35 {
                let lat = if self.strafe_right {
                    RawInput::MOVE_RIGHT
                } else {
                    RawInput::MOVE_LEFT
                };
                return lat | RawInput::DODGE;
            }
            return RawInput::GUARD;
        }

        // Whiff punish opening if opponent is recovering close by
        if opp_whiff_recovering && dist <= Fix::lit("3.2") && roll(37) < (profile.aggression_pct + 15).min(98) {
            self.fsm = CpuFsmState::Offense;
            self.combo_hits_left = profile.max_chain;
            self.state_timer = 18;
            if dist > Fix::lit("2.0") && me.stamina >= stats.dash_stamina_cost {
                return RawInput::MOVE_FORWARD | RawInput::DASH;
            }
            return RawInput::ATTACK_LIGHT | RawInput::MOVE_FORWARD;
        }

        if self.state_timer > 0 {
            self.state_timer -= 1;
        }

        // Handle active Offense chains + Offensive Kairós Cancel
        if self.fsm == CpuFsmState::Offense {
            if let FighterState::Attack {
                has_connected,
                elapsed,
                ..
            } = me.state
            {
                if has_connected && me.kairos_meter >= 50 && self.combo_hits_left == 0 && roll(41) < profile.kairos_cancel_pct {
                    self.combo_hits_left = profile.max_chain;
                    return RawInput::KAIROS_CANCEL | RawInput::MOVE_FORWARD;
                }
                if self.combo_hits_left > 0 && elapsed >= 3 {
                    self.combo_hits_left -= 1;
                    if matches!(opp.state, FighterState::Guard | FighterState::Blockstun { .. })
                        && roll(43) < 40
                    {
                        return RawInput::ATTACK_GUARD_BREAK | RawInput::MOVE_FORWARD;
                    }
                    return RawInput::ATTACK_LIGHT | RawInput::MOVE_FORWARD;
                }
                return RawInput::MOVE_FORWARD;
            }

            if dist <= Fix::lit("2.25") && (self.combo_hits_left > 0 || self.state_timer > 0) {
                if self.combo_hits_left == 0 {
                    self.combo_hits_left = profile.max_chain;
                }
                self.combo_hits_left = self.combo_hits_left.saturating_sub(1);
                if matches!(opp.state, FighterState::Guard | FighterState::Blockstun { .. })
                    && roll(47) < 35
                {
                    return RawInput::ATTACK_GUARD_BREAK | RawInput::MOVE_FORWARD;
                }
                return RawInput::ATTACK_LIGHT | RawInput::MOVE_FORWARD;
            }
        }

        // State selection based on spacing
        if dist > Fix::lit("4.2") {
            self.fsm = CpuFsmState::Approach;
            if self.state_timer == 0 {
                self.strafe_right = (roll(53) & 1) == 0;
                self.state_timer = 18;
            }
            // Zoner projectile check at range
            let proj_chance = if self.prefer_zoner { 32 } else { 10 };
            if me.stamina >= 350 && roll(59) < proj_chance && matches!(me.state, FighterState::Idle | FighterState::Run) {
                return RawInput::ATTACK_PROJECTILE;
            }
            // Snap-Step gap close when stamina permits
            if me.stamina >= (stats.max_stamina * 40 / 100)
                && roll(61) < (profile.aggression_pct / 2 + 10)
                && matches!(me.state, FighterState::Idle | FighterState::Run)
            {
                let diag = if self.strafe_right {
                    RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT
                } else {
                    RawInput::MOVE_FORWARD | RawInput::MOVE_LEFT
                };
                return diag | RawInput::DASH;
            }
            RawInput::MOVE_FORWARD
        } else if dist > Fix::lit("2.15") {
            self.fsm = CpuFsmState::Footsies;
            if self.state_timer == 0 {
                self.strafe_right = (roll(67) & 1) == 0;
                self.state_timer = 16;
            }
            let zoner_shot = if self.prefer_zoner { 26 } else { 8 };
            if me.stamina >= 350 && roll(71) < zoner_shot && matches!(me.state, FighterState::Idle | FighterState::Run) {
                return RawInput::ATTACK_PROJECTILE;
            }
            if roll(73) < (profile.aggression_pct / 2) {
                self.fsm = CpuFsmState::Offense;
                self.combo_hits_left = profile.max_chain;
                self.state_timer = 22;
                if me.stamina >= stats.dash_stamina_cost && roll(79) < 55 {
                    return RawInput::MOVE_FORWARD | RawInput::DASH;
                }
                return RawInput::MOVE_FORWARD | RawInput::ATTACK_LIGHT;
            }
            let lat = if self.strafe_right {
                RawInput::MOVE_RIGHT
            } else {
                RawInput::MOVE_LEFT
            };
            if me.stamina >= (stats.max_stamina * 45 / 100) && roll(83) < 12 {
                return lat | RawInput::DASH;
            }
            lat | RawInput::MOVE_FORWARD
        } else {
            // Inside close combat range
            if roll(89) < profile.aggression_pct {
                self.fsm = CpuFsmState::Offense;
                self.combo_hits_left = profile.max_chain;
                self.state_timer = 24;
                if matches!(opp.state, FighterState::Guard | FighterState::Blockstun { .. })
                    && roll(97) < 42
                {
                    return RawInput::ATTACK_GUARD_BREAK | RawInput::MOVE_FORWARD;
                }
                return RawInput::ATTACK_LIGHT | RawInput::MOVE_FORWARD;
            }
            self.fsm = CpuFsmState::Footsies;
            if self.strafe_right {
                RawInput::MOVE_RIGHT
            } else {
                RawInput::MOVE_LEFT
            }
        }
    }
}

#[inline]
fn det_rand(seed: u64, frame: u32, salt: u64) -> u64 {
    let mut x = seed
        .wrapping_add((frame as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(salt.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::fixture_config;

    #[test]
    fn cpu_controller_transitions_across_approach_defense_and_offense() {
        let cfg = fixture_config();
        let mut state = GameState::new_with_seed(&cfg, 0x1234_5678);
        state.fighters[0].pos.x = Fix::lit("-4.0");
        state.fighters[1].pos.x = Fix::lit("4.0");

        let mut cpu = CpuController::new(1, CpuDifficulty::Hard, true);
        let far_in = cpu.decide_input(&state, &cfg);
        assert_eq!(cpu.fsm, CpuFsmState::Approach);
        assert!(far_in.has(RawInput::MOVE_FORWARD) || far_in.has(RawInput::ATTACK_PROJECTILE));

        // Put P1 right next to P2 in active startup -> Hard CPU reacts into Defense after 5 frames
        state.fighters[0].pos.x = Fix::lit("2.4");
        state.fighters[0].state = FighterState::Attack {
            move_id: 0,
            elapsed: 2,
            has_connected: false,
        };
        let mut def_seen = false;
        for f in 0..8u32 {
            state.frame = f;
            let inp = cpu.decide_input(&state, &cfg);
            if cpu.fsm == CpuFsmState::Defense && inp.has(RawInput::GUARD) {
                def_seen = true;
                break;
            }
        }
        assert!(def_seen, "Hard CPU must react defensively within 5 frames");

        // Calm opponent within melee range -> CPU enters Offense/Footsies and executes attack
        state.fighters[0].state = FighterState::Idle;
        state.fighters[0].pos.x = Fix::lit("2.5");
        let mut attacked = false;
        for f in 10..40u32 {
            state.frame = f;
            let inp = cpu.decide_input(&state, &cfg);
            if inp.has(RawInput::ATTACK_LIGHT) || inp.has(RawInput::ATTACK_GUARD_BREAK) {
                attacked = true;
                break;
            }
        }
        assert!(attacked, "CPU must engage Offense and strike in melee range");
    }

    #[test]
    fn cpu_vs_cpu_600_frames_produces_identical_blake3_hash() {
        let cfg = fixture_config();
        let run_sim = || {
            let mut state = GameState::new_with_seed(&cfg, 0xCA1B_0500_0001);
            let mut cpu_p1 = CpuController::new(0, CpuDifficulty::Normal, true);
            let mut cpu_p2 = CpuController::new(1, CpuDifficulty::Hard, false);
            for _ in 0..600 {
                let in0 = cpu_p1.decide_input(&state, &cfg);
                let in1 = cpu_p2.decide_input(&state, &cfg);
                state.advance_frame(&cfg, [in0, in1]);
            }
            state.blake3_hash()
        };

        let h1 = run_sim();
        let h2 = run_sim();
        assert_eq!(h1, h2, "CPU vs CPU simulation must be bit-for-bit deterministic");
    }
}
