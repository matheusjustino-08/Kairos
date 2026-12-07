use kairos_sim::{CpuDifficulty, CpuProfile, GameState, SimConfig, SimEvent, SimEventKind};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SoloModeKind {
    Arcade,
    ComboTrials,
    Survival,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArcadeStage {
    pub opponent_id: String,
    pub difficulty: CpuDifficulty,
    pub profile: CpuProfile,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArcadeState {
    pub fighter_id: String,
    pub stages: Vec<ArcadeStage>,
    pub stage_idx: usize,
    pub completed: bool,
    pub failed: bool,
}

impl ArcadeState {
    pub fn new(player_id: &str) -> Self {
        let roster = ["kuro", "kaze", "tetsuo", "vex"];
        let mut rivals: Vec<&str> = roster
            .iter()
            .copied()
            .filter(|id| *id != player_id)
            .collect();
        if rivals.is_empty() {
            rivals.push("kaze");
        }
        // 4-fight ladder: 3 distinct rivals + final boss clash
        let stage_specs = [
            (rivals[0], CpuDifficulty::Easy, CpuProfile::Balanced),
            (
                rivals[1 % rivals.len()],
                CpuDifficulty::Normal,
                CpuProfile::Aggressive,
            ),
            (
                rivals[2 % rivals.len()],
                CpuDifficulty::Normal,
                CpuProfile::Technical,
            ),
            (
                player_id_boss(player_id),
                CpuDifficulty::Hard,
                CpuProfile::Grappler,
            ),
        ];
        let stages = stage_specs
            .into_iter()
            .map(|(opp, difficulty, profile)| ArcadeStage {
                opponent_id: opp.to_owned(),
                difficulty,
                profile,
            })
            .collect();
        Self {
            fighter_id: player_id.to_owned(),
            stages,
            stage_idx: 0,
            completed: false,
            failed: false,
        }
    }

    pub fn current_stage(&self) -> Option<&ArcadeStage> {
        self.stages.get(self.stage_idx)
    }

    pub fn record_match_result(&mut self, winner: Option<usize>) {
        if winner == Some(0) {
            if self.stage_idx + 1 >= self.stages.len() {
                self.completed = true;
            } else {
                self.stage_idx += 1;
            }
        } else {
            self.failed = true;
        }
    }
}

fn player_id_boss(player_id: &str) -> &'static str {
    match player_id {
        "tetsuo" => "kuro",
        "vex" => "tetsuo",
        "kaze" => "vex",
        _ => "tetsuo",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurvivalState {
    pub fighter_id: String,
    pub streak: u32,
    pub best_streak: u32,
    pub current_hp_carry: Option<i32>,
    pub opponent_cursor: usize,
    pub game_over: bool,
}

impl SurvivalState {
    pub fn new(player_id: &str, best_streak: u32) -> Self {
        Self {
            fighter_id: player_id.to_owned(),
            streak: 0,
            best_streak,
            current_hp_carry: None,
            opponent_cursor: 0,
            game_over: false,
        }
    }

    pub fn current_opponent(&self) -> (String, CpuDifficulty, CpuProfile) {
        let roster = ["kaze", "kuro", "tetsuo", "vex"];
        let mut pool: Vec<&str> = roster
            .iter()
            .copied()
            .filter(|id| *id != self.fighter_id)
            .collect();
        if pool.is_empty() {
            pool.push("kuro");
        }
        let opp = pool[self.opponent_cursor % pool.len()].to_owned();
        let diff = if self.streak < 2 {
            CpuDifficulty::Easy
        } else if self.streak < 5 {
            CpuDifficulty::Normal
        } else {
            CpuDifficulty::Hard
        };
        let profile = CpuProfile::ALL[(self.streak as usize) % CpuProfile::ALL.len()];
        (opp, diff, profile)
    }

    /// Computes post-victory carried HP by healing +25% of `max_hp` clamped to `max_hp`.
    pub fn heal_between_fights_hp(remaining_hp: i32, max_hp: i32) -> i32 {
        let bonus = max_hp.max(1) * 25 / 100;
        remaining_hp.max(1).saturating_add(bonus).min(max_hp.max(1))
    }

    pub fn record_win(&mut self, remaining_hp: i32, max_hp: i32) -> u32 {
        self.streak = self.streak.saturating_add(1);
        self.best_streak = self.best_streak.max(self.streak);
        self.current_hp_carry = Some(Self::heal_between_fights_hp(remaining_hp, max_hp));
        self.opponent_cursor = self.opponent_cursor.wrapping_add(1);
        self.best_streak
    }

    pub fn record_loss(&mut self) {
        self.game_over = true;
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TrialStepKind {
    LightHit,
    FollowupHit,
    SpecialOrProjectile,
    LauncherHit,
    GroundBounceHit,
    ExOrKairosCancel,
    SuperAttack,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComboTrialStep {
    pub label_key: &'static str,
    pub kind: TrialStepKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComboTrialDef {
    pub title_key: &'static str,
    pub steps: Vec<ComboTrialStep>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComboTrialSession {
    pub fighter_id: String,
    pub trials: Vec<ComboTrialDef>,
    pub trial_idx: usize,
    pub current_step: usize,
    pub completed: [bool; 4],
}

impl ComboTrialSession {
    pub fn new(fighter_id: &str) -> Self {
        Self {
            fighter_id: fighter_id.to_owned(),
            trials: trials_for_fighter(fighter_id),
            trial_idx: 0,
            current_step: 0,
            completed: [false; 4],
        }
    }

    pub fn current_trial(&self) -> Option<&ComboTrialDef> {
        self.trials.get(self.trial_idx)
    }

    pub fn next_trial(&mut self) {
        if !self.trials.is_empty() {
            self.trial_idx = (self.trial_idx + 1) % self.trials.len();
            self.current_step = 0;
        }
    }

    pub fn prev_trial(&mut self) {
        if !self.trials.is_empty() {
            self.trial_idx = (self.trial_idx + self.trials.len() - 1) % self.trials.len();
            self.current_step = 0;
        }
    }

    pub fn completed_count(&self) -> usize {
        self.completed.iter().filter(|&&done| done).count()
    }

    pub fn observe_step(&mut self, state: &GameState, cfg: &SimConfig, events: &[SimEvent]) {
        let Some(trial) = self.trials.get(self.trial_idx) else {
            return;
        };
        if self.current_step >= trial.steps.len() {
            return;
        }
        for evt in events {
            if self.current_step >= trial.steps.len() {
                break;
            }
            let step_kind = trial.steps[self.current_step].kind;
            let matched = match (step_kind, evt.kind) {
                (TrialStepKind::LightHit, SimEventKind::AttackHit { attacker: 0, .. }) => true,
                (TrialStepKind::FollowupHit, SimEventKind::AttackHit { attacker: 0, .. }) => {
                    state.fighters[1].combo_hits_taken >= 2
                }
                (
                    TrialStepKind::SpecialOrProjectile,
                    SimEventKind::ProjectileSpawned { owner: 0, .. },
                ) => true,
                (
                    TrialStepKind::SpecialOrProjectile,
                    SimEventKind::AttackHit {
                        attacker: 0,
                        move_id,
                        ..
                    },
                ) => cfg
                    .fighter_move(0, move_id)
                    .is_some_and(|m| m.guard_damage >= 200 || m.kairos_cost > 0),
                (
                    TrialStepKind::LauncherHit,
                    SimEventKind::AttackHit {
                        attacker: 0,
                        move_id,
                        ..
                    },
                ) => {
                    cfg.fighter_move(0, move_id).is_some_and(|m| m.launcher)
                        || !state.fighters[1].grounded
                }
                (TrialStepKind::GroundBounceHit, SimEventKind::GroundBounce { player: 1 }) => true,
                (
                    TrialStepKind::ExOrKairosCancel,
                    SimEventKind::ExActivated { player: 0, .. }
                    | SimEventKind::KairosCancel { player: 0, .. },
                ) => true,
                (
                    TrialStepKind::SuperAttack,
                    SimEventKind::SuperActivated { player: 0, .. },
                ) => true,
                _ => false,
            };
            if matched {
                self.current_step += 1;
                if self.current_step >= trial.steps.len() && self.trial_idx < 4 {
                    self.completed[self.trial_idx] = true;
                }
            }
        }

        // If combo resets back to neutral before completing all steps, reset checklist cleanly.
        if self.current_step > 0
            && self.current_step < trial.steps.len()
            && !matches!(
                trial.steps[0].kind,
                TrialStepKind::ExOrKairosCancel | TrialStepKind::SuperAttack
            )
            && state.fighters[1].state.is_neutral()
            && state.fighters[1].grounded
            && state.fighters[1].combo_hits_taken == 0
        {
            self.current_step = 0;
        }
    }
}

pub fn trials_for_fighter(fighter_id: &str) -> Vec<ComboTrialDef> {
    let prefix = match fighter_id {
        "kuro" | "kaze" | "tetsuo" | "vex" => fighter_id,
        _ => "kuro",
    };
    let _ = prefix;
    vec![
        ComboTrialDef {
            title_key: "solo.trial_1_title",
            steps: vec![
                ComboTrialStep {
                    label_key: "solo.step_light",
                    kind: TrialStepKind::LightHit,
                },
                ComboTrialStep {
                    label_key: "solo.step_chain",
                    kind: TrialStepKind::FollowupHit,
                },
            ],
        },
        ComboTrialDef {
            title_key: "solo.trial_2_title",
            steps: vec![
                ComboTrialStep {
                    label_key: "solo.step_light",
                    kind: TrialStepKind::LightHit,
                },
                ComboTrialStep {
                    label_key: "solo.step_special",
                    kind: TrialStepKind::SpecialOrProjectile,
                },
            ],
        },
        ComboTrialDef {
            title_key: "solo.trial_3_title",
            steps: vec![
                ComboTrialStep {
                    label_key: "solo.step_launcher",
                    kind: TrialStepKind::LauncherHit,
                },
                ComboTrialStep {
                    label_key: "solo.step_ground_bounce",
                    kind: TrialStepKind::GroundBounceHit,
                },
            ],
        },
        ComboTrialDef {
            title_key: "solo.trial_4_title",
            steps: vec![
                ComboTrialStep {
                    label_key: "solo.step_ex_or_cancel",
                    kind: TrialStepKind::ExOrKairosCancel,
                },
                ComboTrialStep {
                    label_key: "solo.step_super",
                    kind: TrialStepKind::SuperAttack,
                },
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_math::Fix;
    use kairos_mod::BaseModPack;
    use kairos_sim::{MatchRules, RawInput};

    #[test]
    fn arcade_ladder_has_four_escalating_stages_and_completes() {
        let mut arcade = ArcadeState::new("kuro");
        assert_eq!(arcade.stages.len(), 4);
        assert_eq!(arcade.stages[0].difficulty, CpuDifficulty::Easy);
        assert_eq!(arcade.stages[3].difficulty, CpuDifficulty::Hard);
        for _ in 0..4 {
            assert!(!arcade.completed);
            arcade.record_match_result(Some(0));
        }
        assert!(arcade.completed);
    }

    #[test]
    fn survival_heals_25_percent_hp_and_updates_best_streak() {
        assert_eq!(SurvivalState::heal_between_fights_hp(500, 1000), 750);
        assert_eq!(SurvivalState::heal_between_fights_hp(900, 1000), 1000);
        let mut surv = SurvivalState::new("kaze", 1);
        assert_eq!(surv.record_win(400, 920), 1);
        assert_eq!(surv.current_hp_carry, Some(630));
        assert_eq!(surv.record_win(600, 920), 2);
        assert_eq!(surv.best_streak, 2);
    }

    #[test]
    fn combo_trials_define_four_trials_for_every_base_fighter_and_advance_on_events() {
        for fid in ["kuro", "kaze", "tetsuo", "vex"] {
            let sess = ComboTrialSession::new(fid);
            assert_eq!(sess.trials.len(), 4);
        }
        let pack = BaseModPack::load_default().expect("mods/base");
        let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
        let mut rules = MatchRules::training();
        rules.intro_frames = 0;
        let mut st = GameState::new_match(&cfg, 901, rules);
        st.fighters[0].pos.x = Fix::lit("-0.45");
        st.fighters[1].pos.x = Fix::lit("0.45");
        let mut session = ComboTrialSession::new("kuro");

        // Trial 1: Jab -> Jab
        for f in 0..30 {
            let p1 = if f == 0 || f == 9 {
                RawInput(RawInput::ATTACK_LIGHT)
            } else {
                RawInput::NONE
            };
            let seq0 = st.events.total_emitted();
            st.advance_frame(&cfg, [p1, RawInput::NONE]);
            let evts: Vec<_> = st.events.iter().filter(|e| e.seq >= seq0).copied().collect();
            session.observe_step(&st, &cfg, &evts);
        }
        assert!(session.completed[0], "Trial 1 2-hit chain must complete on live hit events");
    }
}
