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

/// Drives local 60Hz simulation through `ggrs::SyncTestSession` with active
/// rollback verification and `SimEvent` deduplication.
pub struct SyncTestRunner {
    pub cfg: SimConfig,
    pub state: GameState,
    session: SyncTestSession<KairosGgrsConfig>,
    seen_events: VecDeque<(u32, u32, SimEventKind)>,
    pub total_unique_events: u64,
    pub total_rollbacks: u64,
}

impl SyncTestRunner {
    /// Creates a new 2-player local [`SyncTestSession`] simulating `check_distance`
    /// frames of rollback on every tick.
    pub fn new(cfg: SimConfig, check_distance: usize) -> Result<Self, GgrsError> {
        let state = GameState::new(&cfg);
        let session = SessionBuilder::<KairosGgrsConfig>::new()
            .with_num_players(2)?
            .with_fps(60)?
            .with_max_prediction_window(8)
            .with_check_distance(check_distance)
            .add_player(PlayerType::Local, 0)?
            .add_player(PlayerType::Local, 1)?
            .start_synctest_session()?;

        Ok(Self {
            cfg,
            state,
            session,
            seen_events: VecDeque::with_capacity(EVENT_DEDUP_CAPACITY),
            total_unique_events: 0,
            total_rollbacks: 0,
        })
    }

    /// Submits local inputs for P1 and P2, runs GGRS rollback & checksum verification,
    /// and returns only non-duplicated [`SimEvent`]s produced by the advanced frames.
    pub fn step(&mut self, inputs: [RawInput; 2]) -> Result<Vec<SimEvent>, GgrsError> {
        self.session.add_local_input(0, inputs[0])?;
        self.session.add_local_input(1, inputs[1])?;

        let requests = self.session.advance_frame()?;
        let mut fresh_events = Vec::new();

        for request in requests {
            match request {
                GgrsRequest::SaveGameState { cell, frame } => {
                    assert_eq!(
                        self.state.frame as i32, frame,
                        "GGRS save frame mismatch: expected {}, got {}",
                        frame, self.state.frame
                    );
                    let checksum = self.state.blake3_checksum_u128();
                    cell.save(frame, Some(self.state.clone()), Some(checksum));
                }
                GgrsRequest::LoadGameState { cell, frame } => {
                    let loaded = cell.load().expect("GGRS cell must contain a saved GameState");
                    assert_eq!(
                        loaded.frame as i32, frame,
                        "GGRS load frame mismatch: expected {}, got {}",
                        frame, loaded.frame
                    );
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
