use std::collections::BTreeMap;

use kairos_sim::{GameState, RawInput, SimConfig, SimEvent};

use crate::lobby::SpectatorFrameBatch;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SpectatorSyncStatus {
    Buffering { buffered: usize, target: usize },
    Synced { last_verified_frame: u32 },
    Desynced {
        frame: u32,
        expected: [u8; 32],
        actual: [u8; 32],
    },
}

/// Deterministic input-stream spectator player.
/// Executes `kairos-sim` locally with a short jitter buffer (6–10 frames) and verifies
/// periodic BLAKE3 state checkpoints without transmitting video or trusting UI state.
#[derive(Clone, Debug)]
pub struct SpectatorSession {
    pub room_code: String,
    pub state: GameState,
    pub cfg: SimConfig,
    pub buffer_target_frames: usize,
    pub started: bool,
    pub status: SpectatorSyncStatus,
    pub win_streak: u32,
    pub spectator_count: usize,
    pub queue_len: usize,
    pending_inputs: BTreeMap<u32, [RawInput; 2]>,
    checkpoints: BTreeMap<u32, [u8; 32]>,
}

impl SpectatorSession {
    pub fn new(
        room_code: impl Into<String>,
        cfg: SimConfig,
        seed: u64,
        buffer_target_frames: usize,
    ) -> Self {
        let target = buffer_target_frames.clamp(6, 10);
        Self {
            room_code: room_code.into(),
            state: GameState::new_with_seed(&cfg, seed),
            cfg,
            buffer_target_frames: target,
            started: false,
            status: SpectatorSyncStatus::Buffering {
                buffered: 0,
                target,
            },
            win_streak: 0,
            spectator_count: 1,
            queue_len: 0,
            pending_inputs: BTreeMap::new(),
            checkpoints: BTreeMap::new(),
        }
    }

    pub fn push_batch(&mut self, batch: SpectatorFrameBatch) {
        for (offset, pair) in batch.inputs.into_iter().enumerate() {
            let f = batch.start_frame.saturating_add(offset as u32);
            if f >= self.state.frame {
                self.pending_inputs
                    .insert(f, [RawInput(pair[0]), RawInput(pair[1])]);
            }
        }
        if let Some((cp_frame, hash)) = batch.state_hash_checkpoint {
            self.checkpoints.insert(cp_frame, hash);
        }
        if !self.started {
            self.status = SpectatorSyncStatus::Buffering {
                buffered: self.pending_inputs.len(),
                target: self.buffer_target_frames,
            };
        }
    }

    pub fn buffered_frames(&self) -> usize {
        self.pending_inputs.len()
    }

    /// Advances exactly one 60Hz simulation frame once the initial jitter buffer is filled.
    pub fn step_one_frame(&mut self) -> Option<Vec<SimEvent>> {
        if !self.started {
            if self.pending_inputs.len() < self.buffer_target_frames {
                self.status = SpectatorSyncStatus::Buffering {
                    buffered: self.pending_inputs.len(),
                    target: self.buffer_target_frames,
                };
                return None;
            }
            self.started = true;
        }

        let target_frame = self.state.frame;
        let inputs = self.pending_inputs.remove(&target_frame)?;
        self.state.advance_frame(&self.cfg, inputs);

        if let Some(expected) = self.checkpoints.remove(&self.state.frame) {
            let actual = self.state.blake3_hash();
            if actual == expected {
                self.status = SpectatorSyncStatus::Synced {
                    last_verified_frame: self.state.frame,
                };
            } else {
                self.status = SpectatorSyncStatus::Desynced {
                    frame: self.state.frame,
                    expected,
                    actual,
                };
            }
        } else if matches!(self.status, SpectatorSyncStatus::Buffering { .. }) {
            self.status = SpectatorSyncStatus::Synced {
                last_verified_frame: self.state.frame,
            };
        }

        Some(self.state.events.iter().copied().collect())
    }
}
