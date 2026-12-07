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

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CpuProfile {
    #[default]
    Balanced,
    Aggressive,
    Defensive,
    Technical,
    Grappler,
    Zoner,
    Unpredictable,
}

impl CpuProfile {
    pub const ALL: [Self; 7] = [
        Self::Balanced,
        Self::Aggressive,
        Self::Defensive,
        Self::Technical,
        Self::Grappler,
        Self::Zoner,
        Self::Unpredictable,
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|p| *p == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|p| *p == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Balanced => "char_select.profile_balanced",
            Self::Aggressive => "char_select.profile_aggressive",
            Self::Defensive => "char_select.profile_defensive",
            Self::Technical => "char_select.profile_technical",
            Self::Grappler => "char_select.profile_grappler",
            Self::Zoner => "char_select.profile_zoner",
            Self::Unpredictable => "char_select.profile_unpredictable",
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

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum CpuIntent {
    #[default]
    Approach,
    StrafeLeft,
    StrafeRight,
    Retreat,
    GuardHold,
    ComboAttempt,
    Pause,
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
/// Uses human-like 15–35 frame commitment windows, real reaction delays, breathers, and >=90f
/// projectile spacing cooldowns.
#[derive(Clone, Debug)]
pub struct CpuController {
    pub player_idx: u8,
    pub difficulty: CpuDifficulty,
    pub profile: CpuProfile,
    pub fsm: CpuFsmState,
    pub intent: CpuIntent,
    intent_timer: u16,
    threat_seen_frames: u16,
    projectile_cooldown: u16,
    was_under_pressure: bool,
    combo_hits_left: u8,
    parry_drop_frame: bool,
    pub prefer_zoner: bool,
    opp_move_history: [u16; 6],
    opp_move_len: u8,
    opp_move_cursor: u8,
    last_opp_attack_frame: u32,
    last_opp_move_id: u16,
}

impl CpuController {
    pub fn new(player_idx: u8, difficulty: CpuDifficulty, prefer_zoner: bool) -> Self {
        Self {
            player_idx: player_idx.min(1),
            difficulty,
            profile: CpuProfile::Balanced,
            fsm: CpuFsmState::Approach,
            intent: if player_idx == 0 {
                CpuIntent::Approach
            } else {
                CpuIntent::StrafeLeft
            },
            intent_timer: 0,
            threat_seen_frames: 0,
            projectile_cooldown: 0,
            was_under_pressure: false,
            combo_hits_left: 0,
            parry_drop_frame: false,
            prefer_zoner,
            opp_move_history: [u16::MAX; 6],
            opp_move_len: 0,
            opp_move_cursor: 0,
            last_opp_attack_frame: u32::MAX,
            last_opp_move_id: u16::MAX,
        }
    }

    pub fn with_profile(mut self, profile: CpuProfile) -> Self {
        self.profile = profile;
        if matches!(profile, CpuProfile::Zoner) {
            self.prefer_zoner = true;
        }
        self
    }

    pub fn reset(&mut self) {
        self.fsm = CpuFsmState::Approach;
        self.intent = CpuIntent::Approach;
        self.intent_timer = 0;
        self.threat_seen_frames = 0;
        self.projectile_cooldown = 0;
        self.was_under_pressure = false;
        self.combo_hits_left = 0;
        self.parry_drop_frame = false;
        self.opp_move_history = [u16::MAX; 6];
        self.opp_move_len = 0;
        self.opp_move_cursor = 0;
        self.last_opp_attack_frame = u32::MAX;
        self.last_opp_move_id = u16::MAX;
    }

    /// Counts how many times `move_id` appears in the opponent's last 6 recorded attacks.
    pub fn spam_move_count(&self, move_id: u16) -> u8 {
        let len = (self.opp_move_len as usize).min(6);
        let mut count = 0u8;
        for &m in self.opp_move_history.iter().take(len) {
            if m == move_id {
                count += 1;
            }
        }
        count
    }

    /// Returns the repeated opponent move ID if `>= 4` of the last 6 attacks were identical.
    pub fn spammed_move_id(&self) -> Option<u16> {
        let len = (self.opp_move_len as usize).min(6);
        if len < 4 {
            return None;
        }
        for i in 0..len {
            let candidate = self.opp_move_history[i];
            if candidate != u16::MAX && self.spam_move_count(candidate) >= 4 {
                return Some(candidate);
            }
        }
        None
    }

    pub fn is_adapting_to_spam(&self) -> bool {
        self.spammed_move_id().is_some()
    }

    fn observe_opponent_attack(&mut self, opp_state: FighterState, frame: u32) {
        if let FighterState::Attack {
            move_id, elapsed, ..
        } = opp_state
            && elapsed <= 1
            && (frame != self.last_opp_attack_frame || move_id != self.last_opp_move_id)
        {
            self.last_opp_attack_frame = frame;
            self.last_opp_move_id = move_id;
            let slot = (self.opp_move_cursor as usize) % 6;
            self.opp_move_history[slot] = move_id;
            self.opp_move_cursor = ((slot + 1) % 6) as u8;
            if self.opp_move_len < 6 {
                self.opp_move_len += 1;
            }
        }
    }

    fn commit_intent(&mut self, intent: CpuIntent, seed: u64, frame: u32, salt: u64) {
        self.intent = intent;
        self.intent_timer = match intent {
            CpuIntent::Pause => 15 + (det_rand(seed, frame, salt) % 8) as u16,
            _ => 15 + (det_rand(seed, frame, salt) % 21) as u16,
        };
        self.fsm = match intent {
            CpuIntent::Approach => CpuFsmState::Approach,
            CpuIntent::StrafeLeft | CpuIntent::StrafeRight | CpuIntent::Retreat | CpuIntent::Pause => {
                CpuFsmState::Footsies
            }
            CpuIntent::GuardHold => CpuFsmState::Defense,
            CpuIntent::ComboAttempt => CpuFsmState::Offense,
        };
    }

    fn profile(&self) -> DifficultyProfile {
        let mut p = match self.difficulty {
            CpuDifficulty::Easy => DifficultyProfile {
                reaction_delay_frames: 20,
                parry_pct: 5,
                kairos_cancel_pct: 10,
                aggression_pct: 34,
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
        };
        match self.profile {
            CpuProfile::Balanced => {}
            CpuProfile::Aggressive => {
                p.aggression_pct = (p.aggression_pct + 20).min(96);
                p.max_chain = 3;
            }
            CpuProfile::Defensive => {
                p.aggression_pct = p.aggression_pct.saturating_sub(18).max(16);
                p.parry_pct = (p.parry_pct + 22).min(90);
                p.reaction_delay_frames = p.reaction_delay_frames.saturating_sub(2).max(3);
            }
            CpuProfile::Technical => {
                p.parry_pct = (p.parry_pct + 18).min(88);
                p.kairos_cancel_pct = (p.kairos_cancel_pct + 25).min(95);
                p.reaction_delay_frames = p.reaction_delay_frames.saturating_sub(2).max(3);
            }
            CpuProfile::Grappler => {
                p.aggression_pct = (p.aggression_pct + 16).min(94);
                p.max_chain = 2;
            }
            CpuProfile::Zoner => {
                p.aggression_pct = p.aggression_pct.saturating_sub(10).max(20);
            }
            CpuProfile::Unpredictable => {
                p.kairos_cancel_pct = (p.kairos_cancel_pct + 12).min(90);
                p.parry_pct = (p.parry_pct + 10).min(80);
            }
        }
        p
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
        self.observe_opponent_attack(opp.state, state.frame);
        let spammed_id = self.spammed_move_id();
        let opp_using_spammed = matches!(opp.state, FighterState::Attack { move_id, .. } if spammed_id == Some(move_id));
        let mut profile = self.profile();
        if opp_using_spammed {
            profile.parry_pct = (profile.parry_pct + 42).min(94);
            profile.reaction_delay_frames = profile.reaction_delay_frames.saturating_sub(3).max(2);
        }
        let zoner_mode = self.prefer_zoner || matches!(self.profile, CpuProfile::Zoner);

        if self.projectile_cooldown > 0 {
            self.projectile_cooldown -= 1;
        }
        if self.intent_timer > 0 {
            self.intent_timer -= 1;
        }

        let dx = opp.pos.x - me.pos.x;
        let dz = opp.pos.z - me.pos.z;
        let dist_sq = dx * dx + dz * dz;
        let dist = dist_sq.sqrt();

        let mix = state.seed
            ^ ((state.frame as u64) << 16)
            ^ ((idx as u64) << 8)
            ^ ((me.hp as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ (dx.to_bits() as u64)
            ^ ((dz.to_bits() as u64) << 3);
        let roll = |salt: u64| -> u64 { det_rand(mix, state.frame, salt) % 100 };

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
            self.commit_intent(CpuIntent::Pause, mix, state.frame, 13);
            self.fsm = CpuFsmState::Defense;
            return RawInput::KAIROS_CANCEL;
        }

        if under_stun {
            self.was_under_pressure = true;
        } else if self.was_under_pressure {
            self.was_under_pressure = false;
            // Human breather after blocking/getting hit before snapping back to offense
            self.commit_intent(CpuIntent::Pause, mix, state.frame, 17);
        }

        // Enter Defense once human reaction delay has elapsed
        if (threat_present && self.threat_seen_frames >= profile.reaction_delay_frames)
            || (matches!(me.state, FighterState::Blockstun { .. }) && threat_present)
        {
            self.fsm = CpuFsmState::Defense;
            self.intent = CpuIntent::GuardHold;
            self.intent_timer = self.intent_timer.max(15);

            if opp_attack_dangerous && opp_using_spammed && dist <= Fix::lit("3.0") {
                let counter_roll = roll(27);
                if me.stamina >= stats.dodge_stamina_cost && counter_roll < 34 {
                    return RawInput::DODGE
                        | if (roll(28) & 1) == 0 {
                            RawInput::MOVE_RIGHT
                        } else {
                            RawInput::MOVE_LEFT
                        };
                }
                if me.grounded && counter_roll >= 34 && counter_roll < 52 {
                    return RawInput::JUMP | RawInput::MOVE_FORWARD;
                }
            }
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

            if proj_threat && !opp_attack_dangerous && me.stamina >= stats.dash_stamina_cost && roll(29) < 30 {
                return RawInput::MOVE_RIGHT | RawInput::DASH;
            }
            return RawInput::GUARD;
        }

        // Whiff punish opening if opponent is recovering close by (respects reaction window)
        if opp_whiff_recovering
            && dist <= Fix::lit("3.2")
            && self.intent != CpuIntent::ComboAttempt
            && roll(37) < profile.aggression_pct
        {
            self.commit_intent(CpuIntent::ComboAttempt, mix, state.frame, 39);
            self.combo_hits_left = profile.max_chain;
            if dist > Fix::lit("2.0") && me.stamina >= stats.dash_stamina_cost && me.dash_cooldown_frames == 0 {
                return RawInput::MOVE_FORWARD | RawInput::DASH;
            }
            return RawInput::ATTACK_LIGHT | RawInput::MOVE_FORWARD;
        }

        // Handle active Offense combo continuation
        if self.intent == CpuIntent::ComboAttempt {
            self.fsm = CpuFsmState::Offense;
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

            if self.combo_hits_left == 0 && self.intent_timer == 0 {
                // Take a natural human breather after finishing a combo commitment
                self.commit_intent(CpuIntent::Pause, mix, state.frame, 44);
                return 0;
            }

            if dist <= Fix::lit("2.35") && self.combo_hits_left > 0 {
                self.combo_hits_left = self.combo_hits_left.saturating_sub(1);
                if matches!(opp.state, FighterState::Guard | FighterState::Blockstun { .. })
                    && roll(47) < 38
                {
                    return RawInput::ATTACK_GUARD_BREAK | RawInput::MOVE_FORWARD;
                }
                return RawInput::ATTACK_LIGHT | RawInput::MOVE_FORWARD;
            }
        }

        // Choose next committed 15-35f intent only once current timer expires (no per-frame jitter)
        if self.intent_timer == 0 {
            if dist > Fix::lit("4.2") {
                if zoner_mode && self.projectile_cooldown == 0 && me.stamina >= 320 && roll(59) < 48 {
                    self.projectile_cooldown = 95 + (roll(57) % 30) as u16;
                    self.commit_intent(CpuIntent::Approach, mix, state.frame, 60);
                    return RawInput::ATTACK_PROJECTILE;
                }
                self.commit_intent(CpuIntent::Approach, mix, state.frame, 61);
                if !zoner_mode
                    && me.stamina >= (stats.max_stamina * 40 / 100)
                    && me.dash_cooldown_frames == 0
                    && matches!(me.state, FighterState::Idle | FighterState::Run)
                    && roll(62) < 65
                {
                    return RawInput::MOVE_FORWARD | RawInput::DASH;
                }
            } else if dist > Fix::lit("2.15") {
                if zoner_mode && self.projectile_cooldown == 0 && me.stamina >= 320 && roll(71) < 35 {
                    self.projectile_cooldown = 95 + (roll(72) % 35) as u16;
                    self.commit_intent(CpuIntent::Pause, mix, state.frame, 73);
                    return RawInput::ATTACK_PROJECTILE;
                }
                let r = roll(74);
                if r < profile.aggression_pct / 2 {
                    self.commit_intent(CpuIntent::ComboAttempt, mix, state.frame, 75);
                    self.combo_hits_left = profile.max_chain;
                    if !zoner_mode
                        && me.stamina >= stats.dash_stamina_cost
                        && me.dash_cooldown_frames == 0
                        && roll(79) < 65
                    {
                        return RawInput::MOVE_FORWARD | RawInput::DASH;
                    }
                    return RawInput::MOVE_FORWARD | RawInput::ATTACK_LIGHT;
                } else if zoner_mode && dist < Fix::lit("2.9") && r < 68 {
                    self.commit_intent(CpuIntent::Retreat, mix, state.frame, 76);
                } else if r < 84 {
                    let s = if (roll(77) & 1) == 0 {
                        CpuIntent::StrafeRight
                    } else {
                        CpuIntent::StrafeLeft
                    };
                    self.commit_intent(s, mix, state.frame, 78);
                } else {
                    self.commit_intent(CpuIntent::Approach, mix, state.frame, 79);
                }
            } else {
                // Close range decision
                let r = roll(89);
                let grappler_throw = matches!(self.profile, CpuProfile::Grappler)
                    && dist <= Fix::lit("1.65")
                    && roll(88) < 42;
                let unpredictable_throw = matches!(self.profile, CpuProfile::Unpredictable)
                    && dist <= Fix::lit("1.55")
                    && roll(88) < 22;
                if grappler_throw || unpredictable_throw {
                    self.commit_intent(CpuIntent::Pause, mix, state.frame, 90);
                    return RawInput::THROW;
                }
                if r < profile.aggression_pct {
                    self.commit_intent(CpuIntent::ComboAttempt, mix, state.frame, 90);
                    self.combo_hits_left = profile.max_chain;
                    if matches!(opp.state, FighterState::Guard | FighterState::Blockstun { .. })
                        && roll(97) < 42
                    {
                        return RawInput::ATTACK_GUARD_BREAK | RawInput::MOVE_FORWARD;
                    }
                    return RawInput::ATTACK_LIGHT | RawInput::MOVE_FORWARD;
                } else if zoner_mode && roll(91) < 45 {
                    self.commit_intent(CpuIntent::Retreat, mix, state.frame, 92);
                } else if roll(93) < 65 {
                    let s = if (roll(94) & 1) == 0 {
                        CpuIntent::StrafeRight
                    } else {
                        CpuIntent::StrafeLeft
                    };
                    self.commit_intent(s, mix, state.frame, 95);
                } else {
                    self.commit_intent(CpuIntent::Pause, mix, state.frame, 96);
                }
            }
        }

        // Execute committed intent steadily (zero tick-to-tick direction flipping)
        match self.intent {
            CpuIntent::Approach => {
                self.fsm = CpuFsmState::Approach;
                if !zoner_mode
                    && dist > Fix::lit("3.8")
                    && self.intent_timer == 20
                    && me.stamina >= stats.dash_stamina_cost
                    && me.dash_cooldown_frames == 0
                {
                    RawInput::MOVE_FORWARD | RawInput::DASH
                } else {
                    RawInput::MOVE_FORWARD
                }
            }
            CpuIntent::StrafeLeft => {
                self.fsm = CpuFsmState::Footsies;
                RawInput::MOVE_LEFT | RawInput::MOVE_FORWARD
            }
            CpuIntent::StrafeRight => {
                self.fsm = CpuFsmState::Footsies;
                RawInput::MOVE_RIGHT | RawInput::MOVE_FORWARD
            }
            CpuIntent::Retreat => {
                self.fsm = CpuFsmState::Footsies;
                RawInput::MOVE_BACK
            }
            CpuIntent::GuardHold => {
                self.fsm = CpuFsmState::Defense;
                RawInput::GUARD
            }
            CpuIntent::ComboAttempt => {
                self.fsm = CpuFsmState::Offense;
                RawInput::MOVE_FORWARD
            }
            CpuIntent::Pause => {
                self.fsm = CpuFsmState::Footsies;
                0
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

    #[test]
    fn cpu_adapts_deterministically_when_player_spams_same_move_and_honors_profiles() {
        let cfg = fixture_config();
        let mut state = GameState::new_with_seed(&cfg, 0xA1B2_C3D4);
        state.fighters[0].pos.x = Fix::lit("1.8");
        state.fighters[1].pos.x = Fix::lit("3.2");

        let mut cpu = CpuController::new(1, CpuDifficulty::Normal, false).with_profile(CpuProfile::Technical);
        assert!(!cpu.is_adapting_to_spam());

        // Simulate 4 repeated jabs (move_id 0) across distinct frames
        for i in 0..4u32 {
            state.frame = i * 20;
            state.fighters[0].state = FighterState::Attack {
                move_id: 0,
                elapsed: 0,
                has_connected: false,
            };
            let _ = cpu.decide_input(&state, &cfg);
        }
        assert!(cpu.is_adapting_to_spam(), "4 repeated moves out of last 6 must activate spam adaptation");
        assert_eq!(cpu.spam_move_count(0), 4);
        assert_eq!(cpu.spammed_move_id(), Some(0));

        // Verify Grappler profile issues throws up close and Zoner respects distance deterministically
        let mut grappler = CpuController::new(1, CpuDifficulty::Hard, false).with_profile(CpuProfile::Grappler);
        state.fighters[0].pos.x = Fix::lit("2.2");
        state.fighters[1].pos.x = Fix::lit("3.1");
        state.fighters[0].state = FighterState::Idle;
        let mut saw_throw = false;
        for f in 100..150u32 {
            state.frame = f;
            if grappler.decide_input(&state, &cfg).has(RawInput::THROW) {
                saw_throw = true;
                break;
            }
        }
        assert!(saw_throw, "Grappler AI profile must mix in Throws at close range");
    }
}
