use kairos_sim::CpuDifficulty;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BracketSize {
    Four = 4,
    Eight = 8,
}

impl BracketSize {
    pub fn slots(self) -> usize {
        self as usize
    }

    pub fn round_count(self) -> usize {
        match self {
            Self::Four => 2,
            Self::Eight => 3,
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Four => Self::Eight,
            Self::Eight => Self::Four,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ParticipantControl {
    Human,
    Cpu(CpuDifficulty),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TournamentParticipant {
    pub slot: usize,
    pub fighter_id: String,
    pub display_label: String,
    pub control: ParticipantControl,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BracketMatch {
    pub round: usize,
    pub index_in_round: usize,
    pub p1: Option<usize>,
    pub p2: Option<usize>,
    pub winner: Option<usize>,
}

/// Deterministic 4- or 8-fighter single-elimination tournament bracket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TournamentState {
    pub size: BracketSize,
    pub participants: Vec<TournamentParticipant>,
    pub matches: Vec<BracketMatch>,
    pub current_match_idx: Option<usize>,
}

impl TournamentState {
    pub fn generate(
        installed_fighters: &[&str],
        size: BracketSize,
        human_slots: usize,
        cpu_difficulty: CpuDifficulty,
        seed: u64,
    ) -> Self {
        let roster: Vec<&str> = if installed_fighters.is_empty() {
            vec!["kuro"]
        } else {
            installed_fighters.to_vec()
        };
        let slots = size.slots();
        let clamped_humans = human_slots.min(slots);
        let offset = (seed as usize) % roster.len();

        let mut participants = Vec::with_capacity(slots);
        for slot in 0..slots {
            let fighter_id = roster[(slot + offset) % roster.len()].to_owned();
            let clone_num = (slot / roster.len()) + 1;
            let display_label = if slots > roster.len() {
                format!("{} #{clone_num}", fighter_id.to_uppercase())
            } else {
                fighter_id.to_uppercase()
            };
            let control = if slot < clamped_humans {
                ParticipantControl::Human
            } else {
                ParticipantControl::Cpu(cpu_difficulty)
            };
            participants.push(TournamentParticipant {
                slot,
                fighter_id,
                display_label,
                control,
            });
        }

        let mut matches = Vec::with_capacity(slots - 1);
        for i in 0..(slots / 2) {
            matches.push(BracketMatch {
                round: 0,
                index_in_round: i,
                p1: Some(i * 2),
                p2: Some(i * 2 + 1),
                winner: None,
            });
        }
        let rounds = size.round_count();
        for round in 1..rounds {
            let count = slots >> (round + 1);
            for i in 0..count {
                matches.push(BracketMatch {
                    round,
                    index_in_round: i,
                    p1: None,
                    p2: None,
                    winner: None,
                });
            }
        }

        Self {
            size,
            participants,
            matches,
            current_match_idx: Some(0),
        }
    }

    pub fn active_pair(&self) -> Option<(usize, &TournamentParticipant, &TournamentParticipant)> {
        let idx = self.current_match_idx?;
        let m = self.matches.get(idx)?;
        let p1 = m.p1.and_then(|s| self.participants.get(s))?;
        let p2 = m.p2.and_then(|s| self.participants.get(s))?;
        Some((idx, p1, p2))
    }

    pub fn champion(&self) -> Option<&TournamentParticipant> {
        let final_match = self.matches.last()?;
        let winner_slot = final_match.winner?;
        self.participants.get(winner_slot)
    }

    /// Records winner (`Some(0)` -> P1, `Some(1)` -> P2, `None` draw -> higher seed P1)
    /// and advances the winner into the next round slot cleanly.
    pub fn record_active_winner(&mut self, winner_side: Option<usize>) -> bool {
        let Some(idx) = self.current_match_idx else {
            return false;
        };
        if idx >= self.matches.len() {
            return false;
        }
        let (round, index_in_round, winner_slot) = {
            let m = &mut self.matches[idx];
            let slot = match winner_side {
                Some(1) => m.p2.or(m.p1),
                _ => m.p1.or(m.p2),
            };
            let Some(slot) = slot else {
                return false;
            };
            m.winner = Some(slot);
            (m.round, m.index_in_round, slot)
        };

        let next_round = round + 1;
        let next_idx_in_round = index_in_round / 2;
        if let Some(next_match) = self
            .matches
            .iter_mut()
            .find(|m| m.round == next_round && m.index_in_round == next_idx_in_round)
        {
            if index_in_round % 2 == 0 {
                next_match.p1 = Some(winner_slot);
            } else {
                next_match.p2 = Some(winner_slot);
            }
        }

        self.current_match_idx = self
            .matches
            .iter()
            .position(|m| m.winner.is_none() && m.p1.is_some() && m.p2.is_some());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_and_eight_slot_brackets_progress_deterministically_to_champion() {
        let mut t4 = TournamentState::generate(
            &["kuro", "kaze"],
            BracketSize::Four,
            1,
            CpuDifficulty::Normal,
            0,
        );
        assert_eq!(t4.participants.len(), 4);
        assert_eq!(t4.matches.len(), 3);
        assert_eq!(t4.participants[0].control, ParticipantControl::Human);
        assert!(matches!(t4.participants[1].control, ParticipantControl::Cpu(_)));

        // Semi 1: P1 wins
        assert!(t4.record_active_winner(Some(0)));
        // Semi 2: P2 wins
        assert!(t4.record_active_winner(Some(1)));
        let (_, fp1, fp2) = t4.active_pair().expect("final pair ready");
        assert_eq!(fp1.slot, 0);
        assert_eq!(fp2.slot, 3);
        // Final: P1 wins -> slot 0 Champion
        assert!(t4.record_active_winner(Some(0)));
        assert_eq!(t4.champion().map(|p| p.slot), Some(0));
        assert!(t4.current_match_idx.is_none());

        let mut t8 = TournamentState::generate(
            &["kuro", "kaze"],
            BracketSize::Eight,
            0,
            CpuDifficulty::Hard,
            1,
        );
        assert_eq!(t8.participants.len(), 8);
        assert_eq!(t8.matches.len(), 7);
        for step in 0..7 {
            assert!(t8.active_pair().is_some(), "match {step} must be playable");
            assert!(t8.record_active_winner(Some(step % 2)));
        }
        assert!(t8.champion().is_some());
        assert!(t8.current_match_idx.is_none());
    }
}
