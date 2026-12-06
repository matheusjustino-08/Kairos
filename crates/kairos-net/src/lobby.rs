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
    #[serde(default)]
    pub lobby_name: String,
    #[serde(default = "default_true")]
    pub is_public: bool,
    #[serde(default = "default_region")]
    pub region: String,
    #[serde(default)]
    pub host_ping_ms: u32,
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

fn default_true() -> bool {
    true
}

fn default_region() -> String {
    "americas".to_owned()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicLobbySummary {
    pub room_code: String,
    pub lobby_name: String,
    pub player_count: usize,
    pub max_players: usize,
    pub required_logic_hash: String,
    #[serde(default)]
    pub required_mods: Vec<RequiredModDescriptor>,
    pub region: String,
    pub host_ping_ms: u32,
    pub in_match: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickPlayJoinRequest {
    pub display_name: String,
    pub logic_blake3: String,
    #[serde(default = "default_region")]
    pub region: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status")]
pub enum QuickPlayTicketResponse {
    Queued {
        ticket_id: String,
        queue_depth: usize,
    },
    Matched {
        ticket_id: String,
        room_code: String,
        seed: u64,
        player_side: u8,
        opponent_name: String,
    },
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeaderboardEntry {
    pub player_name: String,
    pub elo: i32,
    pub wins: u32,
    pub losses: u32,
    pub wo_losses: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchRecord {
    pub id: u64,
    pub p1_name: String,
    pub p2_name: String,
    pub p1_fighter: String,
    pub p2_fighter: String,
    pub winner_side: Option<u8>,
    pub p1_rounds: u8,
    pub p2_rounds: u8,
    pub elo_delta_p1: i32,
    pub is_wo: bool,
    pub timestamp_unix: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportMatchRequest {
    pub p1_name: String,
    pub p2_name: String,
    #[serde(default)]
    pub p1_fighter: String,
    #[serde(default)]
    pub p2_fighter: String,
    pub winner_side: Option<u8>,
    pub p1_rounds: u8,
    pub p2_rounds: u8,
    #[serde(default)]
    pub is_wo: bool,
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
    MatchForfeit {
        winner: PeerId,
        disconnected: PeerId,
        disconnected_name: String,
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
