use std::fs;
use std::path::{Path, PathBuf};

use kairos_sim::{GameState, RawInput, SimConfig};
use serde::{Deserialize, Serialize};

use crate::NetError;
use crate::handshake::LogicModEntry;

const REPLAY_MAGIC: &[u8; 4] = b"KREP";
const CHECKPOINT_INTERVAL: u32 = 60;

/// Serializable deterministic match recording (`.krep` with `postcard`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayFile {
    pub engine_version: String,
    pub mod_api_version: u16,
    pub seed: u64,
    pub logic_mods: Vec<LogicModEntry>,
    pub inputs: Vec<[u32; 2]>,
}

impl ReplayFile {
    pub fn to_bytes(&self) -> Result<Vec<u8>, NetError> {
        let mut out = REPLAY_MAGIC.to_vec();
        let body =
            postcard::to_allocvec(self).map_err(|e| NetError::Serialization(e.to_string()))?;
        out.extend_from_slice(&body);
        Ok(out)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, NetError> {
        if bytes.len() < 4 || &bytes[..4] != REPLAY_MAGIC {
            return Err(NetError::Serialization("invalid .krep magic header".into()));
        }
        postcard::from_bytes(&bytes[4..]).map_err(|e| NetError::Serialization(e.to_string()))
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), NetError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| NetError::Io {
                path: parent.to_path_buf(),
                msg: e.to_string(),
            })?;
        }
        let encoded = self.to_bytes()?;
        fs::write(path, encoded).map_err(|e| NetError::Io {
            path: path.to_path_buf(),
            msg: e.to_string(),
        })
    }

    pub fn load_from_path(path: &Path) -> Result<Self, NetError> {
        let bytes = fs::read(path).map_err(|e| NetError::Io {
            path: path.to_path_buf(),
            msg: e.to_string(),
        })?;
        Self::from_bytes(&bytes)
    }

    pub fn auto_save_in_dir(&self, replays_dir: &Path) -> Result<PathBuf, NetError> {
        fs::create_dir_all(replays_dir).map_err(|e| NetError::Io {
            path: replays_dir.to_path_buf(),
            msg: e.to_string(),
        })?;
        let filename = format!("match_{:016x}_{}f.krep", self.seed, self.inputs.len());
        let path = replays_dir.join(filename);
        self.save_to_path(&path)?;
        Ok(path)
    }
}

#[derive(Clone, Debug)]
pub struct TakeoverSession {
    pub player_index: usize,
    pub anchor_frame: u32,
    pub anchor_state: GameState,
}

/// Deterministic `.krep` replay playback engine with periodic checkpoint scrubbing
/// and 1-button Replay Takeover.
#[derive(Clone, Debug)]
pub struct ReplayPlayer {
    pub replay: ReplayFile,
    cfg: SimConfig,
    pub current_state: GameState,
    pub paused: bool,
    checkpoints: Vec<GameState>,
    pub takeover: Option<TakeoverSession>,
}

impl ReplayPlayer {
    pub fn new(replay: ReplayFile, cfg: SimConfig) -> Self {
        let initial = GameState::new_with_seed(&cfg, replay.seed);
        Self {
            replay,
            cfg,
            current_state: initial.clone(),
            paused: false,
            checkpoints: vec![initial],
            takeover: None,
        }
    }

    pub fn total_frames(&self) -> u32 {
        self.replay.inputs.len() as u32
    }

    pub fn current_frame(&self) -> u32 {
        self.current_state.frame
    }

    pub fn seek_to_frame(&mut self, target_frame: u32) {
        let clamped = target_frame.min(self.total_frames());
        self.takeover = None;

        // Start from nearest cached checkpoint <= clamped
        let cp_idx = ((clamped / CHECKPOINT_INTERVAL) as usize)
            .min(self.checkpoints.len().saturating_sub(1));
        let mut st = self.checkpoints[cp_idx].clone();

        while st.frame < clamped {
            let f_idx = st.frame as usize;
            let raw = self.replay.inputs[f_idx];
            st.advance_frame(&self.cfg, [RawInput(raw[0]), RawInput(raw[1])]);

            if st.frame.is_multiple_of(CHECKPOINT_INTERVAL) {
                let slot = (st.frame / CHECKPOINT_INTERVAL) as usize;
                if slot == self.checkpoints.len() {
                    self.checkpoints.push(st.clone());
                }
            }
        }

        self.current_state = st;
    }

    /// Advances 1 frame if playing and not in takeover. Returns `true` if a frame stepped.
    pub fn step_playback(&mut self) -> bool {
        if self.paused || self.takeover.is_some() {
            return false;
        }
        let f_idx = self.current_state.frame as usize;
        if f_idx >= self.replay.inputs.len() {
            self.paused = true;
            return false;
        }
        let raw = self.replay.inputs[f_idx];
        self.current_state
            .advance_frame(&self.cfg, [RawInput(raw[0]), RawInput(raw[1])]);
        if self.current_state.frame.is_multiple_of(CHECKPOINT_INTERVAL) {
            let slot = (self.current_state.frame / CHECKPOINT_INTERVAL) as usize;
            if slot == self.checkpoints.len() {
                self.checkpoints.push(self.current_state.clone());
            }
        }
        if self.current_state.frame as usize >= self.replay.inputs.len() {
            self.paused = true;
        }
        true
    }

    pub fn step_forward_one(&mut self) {
        self.paused = true;
        self.takeover = None;
        let next = self.current_state.frame.saturating_add(1).min(self.total_frames());
        self.seek_to_frame(next);
    }

    pub fn step_back_one(&mut self) {
        self.paused = true;
        self.takeover = None;
        let prev = self.current_state.frame.saturating_sub(1);
        self.seek_to_frame(prev);
    }

    pub fn start_takeover(&mut self, player_index: usize) {
        self.paused = false;
        self.takeover = Some(TakeoverSession {
            player_index: player_index.min(1),
            anchor_frame: self.current_state.frame,
            anchor_state: self.current_state.clone(),
        });
    }

    pub fn step_takeover(&mut self, human_input: RawInput) {
        let Some(ref tk) = self.takeover else {
            return;
        };
        let f_idx = self.current_state.frame as usize;
        let recorded = self.replay.inputs.get(f_idx).copied().unwrap_or([0, 0]);
        let pair = if tk.player_index == 0 {
            [human_input, RawInput(recorded[1])]
        } else {
            [RawInput(recorded[0]), human_input]
        };
        self.current_state.advance_frame(&self.cfg, pair);
    }

    pub fn return_to_paused_frame(&mut self) -> bool {
        let Some(tk) = self.takeover.take() else {
            return false;
        };
        self.current_state = tk.anchor_state;
        self.paused = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_mod::BaseModPack;

    fn scripted_600f_inputs(frame: u32) -> [RawInput; 2] {
        let p1 = match frame % 120 {
            0..=14 => RawInput(RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT),
            16 => RawInput(RawInput::DASH),
            24 => RawInput(RawInput::ATTACK_LIGHT),
            44 => RawInput(RawInput::JUMP),
            50 => RawInput(RawInput::ATTACK_PROJECTILE),
            80..=90 => RawInput(RawInput::MOVE_LEFT),
            _ => RawInput::NONE,
        };
        let p2 = match frame % 120 {
            0..=10 => RawInput(RawInput::MOVE_LEFT),
            20..=30 => RawInput(RawInput::GUARD),
            46 => RawInput(RawInput::DODGE),
            68 => RawInput(RawInput::ATTACK_PROJECTILE),
            92 => RawInput(RawInput::ATTACK_LIGHT),
            _ => RawInput::NONE,
        };
        [p1, p2]
    }

    #[test]
    fn replay_600_frames_encode_decode_matches_blake3_bit_identically() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid config");
        let seed = 0xDEAD_BEEF_CAFE_0600u64;

        let mut live_state = GameState::new_with_seed(&cfg, seed);
        let mut inputs = Vec::with_capacity(600);
        for f in 0..600u32 {
            let pair = scripted_600f_inputs(f);
            inputs.push([pair[0].0, pair[1].0]);
            live_state.advance_frame(&cfg, pair);
        }
        let expected_hash = live_state.blake3_hash();

        let replay = ReplayFile {
            engine_version: crate::ENGINE_PROTOCOL_VERSION.to_owned(),
            mod_api_version: pack.manifest.mod_api as u16,
            seed,
            logic_mods: vec![LogicModEntry {
                id: pack.manifest.id.clone(),
                version: pack.manifest.version.clone(),
                priority: pack.manifest.priority,
                blake3_hash: [0x42; 32],
            }],
            inputs,
        };

        let encoded = replay.to_bytes().expect("encode .krep");
        let decoded = ReplayFile::from_bytes(&encoded).expect("decode .krep");
        assert_eq!(replay, decoded);

        let mut player = ReplayPlayer::new(decoded, cfg);
        while player.step_playback() {}
        assert_eq!(player.current_frame(), 600);
        assert_eq!(player.current_state.blake3_hash(), expected_hash);
    }

    #[test]
    fn replay_takeover_allows_human_control_and_one_button_return_to_paused_frame() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid config");
        let seed = 0x1234_5678_9ABC_DEF0u64;

        let inputs: Vec<[u32; 2]> = (0..360u32)
            .map(|f| {
                let p = scripted_600f_inputs(f);
                [p[0].0, p[1].0]
            })
            .collect();

        let replay = ReplayFile {
            engine_version: crate::ENGINE_PROTOCOL_VERSION.to_owned(),
            mod_api_version: 1,
            seed,
            logic_mods: Vec::new(),
            inputs,
        };

        let mut player = ReplayPlayer::new(replay, cfg);
        player.seek_to_frame(240);
        player.paused = true;
        let anchor_hash = player.current_state.blake3_hash();

        player.start_takeover(0);
        for _ in 0..20 {
            player.step_takeover(RawInput(RawInput::ATTACK_PROJECTILE | RawInput::MOVE_RIGHT));
        }
        assert_ne!(player.current_state.blake3_hash(), anchor_hash);

        assert!(player.return_to_paused_frame());
        assert!(player.paused);
        assert_eq!(player.current_frame(), 240);
        assert_eq!(player.current_state.blake3_hash(), anchor_hash);
    }
}
