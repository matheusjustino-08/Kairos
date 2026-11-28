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

    /// Creates a new 2-player local [`SyncTestSession`] simulating `check_distance`
    /// frames of rollback on every tick.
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
            total_unique_events: 0,
            total_rollbacks: 0,
        })
    }

    /// Replaces the current state (e.g. Training Mode 1-button Load State) and
    /// resets the `SyncTestSession` baseline cleanly.
    pub fn reset_state(&mut self, restored: GameState) -> Result<(), GgrsError> {
        self.state = restored;
        self.seen_events.clear();
        self.state_history.clear();
        self.session = Self::build_session(self.check_distance)?;
        Ok(())
    }

    /// Rewinds simulation by 1 frame using the local rolling history (Editor `-1f` timeline).
    pub fn step_back_one_frame(&mut self) -> Result<bool, GgrsError> {
        let Some(prev) = self.state_history.pop_back() else {
            return Ok(false);
        };
        self.state = prev;
        self.seen_events.clear();
        self.session = Self::build_session(self.check_distance)?;
        Ok(true)
    }

    /// Submits local inputs for P1 and P2, runs GGRS rollback & checksum verification,
    /// and returns only non-duplicated [`SimEvent`]s produced by the advanced frames.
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

/// Generates a deterministic scripted 2-player input pattern exercising walk,
/// sidestep, jab hit, jab block, hitstop, and arena wall containment.
pub fn scripted_combat_inputs(frame: u32) -> [RawInput; 2] {
    let p1 = match frame % 120 {
        0..=24 => RawInput(RawInput::FORWARD),
        25..=26 => RawInput(RawInput::ATTACK_1),
        48..=62 => RawInput(RawInput::UP),
        70..=85 => RawInput(RawInput::FORWARD),
        86 => RawInput(RawInput::ATTACK_1),
        108..=116 => RawInput(RawInput::BACK),
        _ => RawInput::NONE,
    };

    let p2 = match frame % 120 {
        0..=18 => RawInput(RawInput::BACK),
        35..=52 => RawInput(RawInput::DOWN),
        68..=75 => RawInput(RawInput::FORWARD),
        80..=98 => RawInput(RawInput::BACK),
        102 => RawInput(RawInput::ATTACK_1),
        _ => RawInput::NONE,
    };

    [p1, p2]
}
