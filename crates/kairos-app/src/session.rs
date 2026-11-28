use std::collections::VecDeque;
use std::net::SocketAddr;

use ggrs::{GgrsError, GgrsRequest, PlayerType, SessionBuilder, SyncTestSession};
use kairos_sim::{GameState, RawInput, SimConfig, SimEvent, SimEventKind};

/// GGRS configuration binding KAIROS's deterministic [`RawInput`] and flat [`GameState`].
pub struct KairosGgrsConfig;

impl ggrs::Config for KairosGgrsConfig {
    type Input = RawInput;
    type InputPredictor = ggrs::PredictRepeatLast;
    type State = GameState;
    type Address = SocketAddr;
}

const EVENT_DEDUP_CAPACITY: usize = 256;
const STATE_HISTORY_CAPACITY: usize = 600;

/// Drives local 60Hz simulation through `ggrs::SyncTestSession` with active
/// rollback verification and `SimEvent` deduplication.
pub struct SyncTestRunner {
    pub cfg: SimConfig,
    pub state: GameState,
    check_distance: usize,
    session: SyncTestSession<KairosGgrsConfig>,
    seen_events: VecDeque<(u32, u32, SimEventKind)>,
    state_history: VecDeque<GameState>,
    pub recorded_inputs: Vec<[u16; 2]>,
    pub total_unique_events: u64,
    pub total_rollbacks: u64,
}

impl SyncTestRunner {
    fn build_session(check_distance: usize) -> Result<SyncTestSession<KairosGgrsConfig>, GgrsError> {
        SessionBuilder::<KairosGgrsConfig>::new()
            .with_num_players(2)?
            .with_fps(60)?
            .with_max_prediction_window(8)
            .with_check_distance(check_distance)
            .add_player(PlayerType::Local, 0)?
            .add_player(PlayerType::Local, 1)?
            .start_synctest_session()
    }

    pub fn new(cfg: SimConfig, check_distance: usize) -> Result<Self, GgrsError> {
        let state = GameState::new(&cfg);
        let session = Self::build_session(check_distance)?;

        Ok(Self {
            cfg,
            state,
            check_distance,
            session,
            seen_events: VecDeque::with_capacity(EVENT_DEDUP_CAPACITY),
            state_history: VecDeque::with_capacity(STATE_HISTORY_CAPACITY),
            recorded_inputs: Vec::new(),
            total_unique_events: 0,
            total_rollbacks: 0,
        })
    }

    pub fn reset_state(&mut self, restored: GameState) -> Result<(), GgrsError> {
        self.state = restored;
        self.seen_events.clear();
        self.state_history.clear();
        self.recorded_inputs.truncate(self.state.frame as usize);
        self.session = Self::build_session(self.check_distance)?;
        Ok(())
    }

    pub fn step_back_one_frame(&mut self) -> Result<bool, GgrsError> {
        let Some(prev) = self.state_history.pop_back() else {
            return Ok(false);
        };
        self.state = prev;
        self.seen_events.clear();
        self.recorded_inputs.truncate(self.state.frame as usize);
        self.session = Self::build_session(self.check_distance)?;
        Ok(true)
    }

    pub fn step(&mut self, inputs: [RawInput; 2]) -> Result<Vec<SimEvent>, GgrsError> {
        if self.state_history.len() == STATE_HISTORY_CAPACITY {
            self.state_history.pop_front();
        }
        self.state_history.push_back(self.state.clone());

        self.session.add_local_input(0, inputs[0])?;
        self.session.add_local_input(1, inputs[1])?;

        let requests = self.session.advance_frame()?;
        let mut fresh_events = Vec::new();

        for request in requests {
            match request {
                GgrsRequest::SaveGameState { cell, frame } => {
                    let checksum = self.state.blake3_checksum_u128();
                    cell.save(frame, Some(self.state.clone()), Some(checksum));
                }
                GgrsRequest::LoadGameState { cell, frame: _ } => {
                    let loaded = cell.load().expect("GGRS cell must contain a saved GameState");
                    self.state = loaded;
                    self.total_rollbacks += 1;
                }
                GgrsRequest::AdvanceFrame {
                    inputs: synced_inputs,
                } => {
                    let target_event_frame = self.state.frame;
                    let pair = [synced_inputs[0].0, synced_inputs[1].0];
                    let raw_pair = [pair[0].0, pair[1].0];
                    let idx = target_event_frame as usize;
                    if idx < self.recorded_inputs.len() {
                        self.recorded_inputs[idx] = raw_pair;
                    } else if idx == self.recorded_inputs.len() {
                        self.recorded_inputs.push(raw_pair);
                    }
                    self.state.advance_frame(&self.cfg, pair);

                    for &evt in self.state.events.iter() {
                        if evt.frame != target_event_frame {
                            continue;
                        }
                        let key = (evt.frame, evt.seq, evt.kind);
                        if !self.seen_events.contains(&key) {
                            if self.seen_events.len() == EVENT_DEDUP_CAPACITY {
                                self.seen_events.pop_front();
                            }
                            self.seen_events.push_back(key);
                            self.total_unique_events += 1;
                            fresh_events.push(evt);
                        }
                    }
                }
            }
        }

        Ok(fresh_events)
    }
}

/// Deterministic scripted 2-player Arena Fighter input sequence exercising 360° running,
/// jumps, dashes, projectiles, melee strikes, guard, dodge, and wall containment.
pub fn scripted_combat_inputs(frame: u32) -> [RawInput; 2] {
    let p1 = match frame % 120 {
        0..=16 => RawInput(RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT),
        18 => RawInput(RawInput::DASH),
        25..=26 => RawInput(RawInput::ATTACK_LIGHT),
        45 => RawInput(RawInput::JUMP),
        52 => RawInput(RawInput::ATTACK_PROJECTILE),
        70..=85 => RawInput(RawInput::MOVE_FORWARD),
        86 => RawInput(RawInput::ATTACK_LIGHT),
        108..=114 => RawInput(RawInput::MOVE_BACK),
        _ => RawInput::NONE,
    };

    let p2 = match frame % 120 {
        0..=12 => RawInput(RawInput::MOVE_LEFT),
        22..=32 => RawInput(RawInput::GUARD),
        48..=56 => RawInput(RawInput::DODGE),
        70 => RawInput(RawInput::ATTACK_PROJECTILE),
        80..=96 => RawInput(RawInput::GUARD),
        102 => RawInput(RawInput::ATTACK_LIGHT),
        _ => RawInput::NONE,
    };

    [p1, p2]
}
