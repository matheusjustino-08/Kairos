use std::collections::{BTreeSet, VecDeque};

use matchbox_protocol::PeerId;
use serde::{Deserialize, Serialize};

/// Mod requirement announced by an Arcade Lobby host so joining clients can verify
/// BLAKE3 hashes or auto-download missing Logic Mods prior to match launch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequiredModDescriptor {
    pub mod_id: String,
    pub version: String,
    pub blake3_hash: String,
    pub download_url: String,
    pub is_logic: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyMemberInfo {
    pub peer_id: PeerId,
    pub display_name: String,
    pub is_host: bool,
    pub is_spectator: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpectatorFrameBatch {
    pub start_frame: u32,
    pub inputs: Vec<[u32; 2]>,
    pub state_hash_checkpoint: Option<(u32, [u8; 32])>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArcadeLobbySnapshot {
    pub room_code: String,
    pub host_id: PeerId,
    pub max_players: usize,
    pub required_logic_hash: String,
    #[serde(default)]
    pub required_mods: Vec<RequiredModDescriptor>,
    pub members: Vec<LobbyMemberInfo>,
    pub active_match: Option<[PeerId; 2]>,
    pub challenger_queue: VecDeque<PeerId>,
    pub spectators: Vec<PeerId>,
    pub win_streak: u32,
    pub max_win_streak: Option<u32>,
    pub active_scores: [u8; 2],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum LobbyClientMsg {
    JoinQueue,
    LeaveQueue,
    ToggleSpectate,
    MatchStart {
        seed: u64,
    },
    MatchResult {
        winner: PeerId,
        p1_rounds: u8,
        p2_rounds: u8,
    },
    KickPeer {
        target: PeerId,
    },
    ChatPreset {
        code: String,
    },
    SpectatorBatch(SpectatorFrameBatch),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum LobbyServerMsg {
    Welcome {
        peer_id: PeerId,
        snapshot: ArcadeLobbySnapshot,
    },
    LobbyStateSync {
        snapshot: ArcadeLobbySnapshot,
    },
    MatchStart {
        p1: PeerId,
        p2: PeerId,
        match_room_code: String,
        seed: u64,
    },
    MatchResult {
        winner: PeerId,
        win_streak: u32,
        rotated_winner: bool,
    },
    Kicked {
        reason: String,
    },
    ChatPreset {
        sender: PeerId,
        code: String,
    },
    SpectatorBatch(SpectatorFrameBatch),
    Error {
        message: String,
    },
}

/// Identifies Logic Mods required by a lobby that are missing locally or have a mismatched digest.
pub fn find_missing_required_mods<'a>(
    local_logic_hash_hex: &str,
    installed_mod_hashes: &[(String, String)],
    required_mods: &'a [RequiredModDescriptor],
) -> Vec<&'a RequiredModDescriptor> {
    let mut missing = Vec::new();
    let local_norm = local_logic_hash_hex.trim().to_ascii_lowercase();
    for req in required_mods {
        if !req.is_logic {
            continue;
        }
        let req_hash = req.blake3_hash.trim().to_ascii_lowercase();
        let present_ok = installed_mod_hashes.iter().any(|(id, hash)| {
            id.eq_ignore_ascii_case(&req.mod_id)
                && (req_hash.is_empty() || hash.trim().eq_ignore_ascii_case(&req_hash))
        });
        if !present_ok {
            missing.push(req);
        }
    }
    if missing.is_empty() && required_mods.is_empty() && !local_norm.is_empty() {
        // Fallback when lobby advertises aggregate logic hash only
        let _ = BTreeSet::<String>::new();
    }
    missing
}
