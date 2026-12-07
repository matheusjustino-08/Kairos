use std::collections::{BTreeMap, BTreeSet, VecDeque};

use matchbox_protocol::PeerId;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

pub const MIN_LOBBY_PLAYERS: usize = 2;
pub const MAX_LOBBY_PLAYERS: usize = 16;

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
pub struct CreateLobbyRequest {
    #[serde(default = "default_max_players")]
    pub max_players: usize,
    #[serde(default)]
    pub required_logic_hash: String,
    #[serde(default)]
    pub required_mods: Vec<RequiredModDescriptor>,
    #[serde(default)]
    pub max_win_streak: Option<u32>,
    #[serde(default)]
    pub lobby_name: String,
    #[serde(default = "default_true")]
    pub is_public: bool,
    #[serde(default = "default_region")]
    pub region: String,
    #[serde(default)]
    pub host_ping_ms: u32,
}

impl Default for CreateLobbyRequest {
    fn default() -> Self {
        Self {
            max_players: default_max_players(),
            required_logic_hash: String::new(),
            required_mods: Vec::new(),
            max_win_streak: None,
            lobby_name: String::new(),
            is_public: true,
            region: default_region(),
            host_ping_ms: 0,
        }
    }
}

fn default_max_players() -> usize {
    8
}

fn default_true() -> bool {
    true
}

fn default_region() -> String {
    "americas".to_owned()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateLobbyResponse {
    pub room_code: String,
    pub ws_path: String,
    pub max_players: usize,
    pub required_logic_hash: String,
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
    Ping {
        client_ts_ms: u64,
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
    Pong {
        client_ts_ms: u64,
        server_ts_ms: u64,
    },
    SpectatorBatch(SpectatorFrameBatch),
    Error {
        message: String,
    },
}

pub(crate) struct LobbyPeer {
    pub(crate) tx: mpsc::UnboundedSender<LobbyServerMsg>,
    pub(crate) display_name: String,
}

pub(crate) struct ArcadeLobby {
    pub(crate) room_code: String,
    pub(crate) lobby_name: String,
    pub(crate) is_public: bool,
    pub(crate) region: String,
    pub(crate) host_ping_ms: u32,
    pub(crate) host_id: Option<PeerId>,
    pub(crate) max_players: usize,
    pub(crate) required_logic_hash: String,
    pub(crate) required_mods: Vec<RequiredModDescriptor>,
    pub(crate) members: BTreeMap<PeerId, LobbyPeer>,
    pub(crate) active_match: Option<[PeerId; 2]>,
    pub(crate) champion: Option<PeerId>,
    pub(crate) challenger_queue: VecDeque<PeerId>,
    pub(crate) spectators: BTreeSet<PeerId>,
    pub(crate) win_streak: u32,
    pub(crate) max_win_streak: Option<u32>,
    pub(crate) active_scores: [u8; 2],
}

pub(crate) struct ForfeitOutcome {
    pub(crate) winner: PeerId,
    pub(crate) winner_name: String,
    pub(crate) disconnected_name: String,
    pub(crate) win_streak: u32,
    pub(crate) rotated_winner: bool,
}

impl ArcadeLobby {
    pub(crate) fn new(room_code: String, req: CreateLobbyRequest) -> Self {
        let clean_name = req.lobby_name.trim().chars().take(36).collect::<String>();
        let lobby_name = if clean_name.is_empty() {
            format!("ARENA {room_code}")
        } else {
            clean_name
        };
        let region = if req.region.trim().is_empty() {
            default_region()
        } else {
            req.region.trim().chars().take(20).collect()
        };
        Self {
            room_code,
            lobby_name,
            is_public: req.is_public,
            region,
            host_ping_ms: req.host_ping_ms,
            host_id: None,
            max_players: req.max_players.clamp(MIN_LOBBY_PLAYERS, MAX_LOBBY_PLAYERS),
            required_logic_hash: req.required_logic_hash,
            required_mods: req.required_mods,
            members: BTreeMap::new(),
            active_match: None,
            champion: None,
            challenger_queue: VecDeque::new(),
            spectators: BTreeSet::new(),
            win_streak: 0,
            max_win_streak: req.max_win_streak.filter(|&m| m >= 1),
            active_scores: [0, 0],
        }
    }

    pub(crate) fn public_summary(&self) -> PublicLobbySummary {
        PublicLobbySummary {
            room_code: self.room_code.clone(),
            lobby_name: self.lobby_name.clone(),
            player_count: self.members.len(),
            max_players: self.max_players,
            required_logic_hash: self.required_logic_hash.clone(),
            required_mods: self.required_mods.clone(),
            region: self.region.clone(),
            host_ping_ms: self.host_ping_ms,
            in_match: self.active_match.is_some(),
        }
    }

    pub(crate) fn snapshot(&self) -> ArcadeLobbySnapshot {
        let host_id = self
            .host_id
            .or_else(|| self.members.keys().next().copied())
            .unwrap_or_else(|| PeerId(uuid::Uuid::nil()));
        let members = self
            .members
            .iter()
            .map(|(&peer_id, peer)| LobbyMemberInfo {
                peer_id,
                display_name: peer.display_name.clone(),
                is_host: peer_id == host_id,
                is_spectator: self.spectators.contains(&peer_id),
            })
            .collect();
        ArcadeLobbySnapshot {
            room_code: self.room_code.clone(),
            lobby_name: self.lobby_name.clone(),
            is_public: self.is_public,
            region: self.region.clone(),
            host_ping_ms: self.host_ping_ms,
            host_id,
            max_players: self.max_players,
            required_logic_hash: self.required_logic_hash.clone(),
            required_mods: self.required_mods.clone(),
            members,
            active_match: self.active_match,
            challenger_queue: self.challenger_queue.clone(),
            spectators: self.spectators.iter().copied().collect(),
            win_streak: self.win_streak,
            max_win_streak: self.max_win_streak,
            active_scores: self.active_scores,
        }
    }

    pub(crate) fn broadcast(&self, msg: &LobbyServerMsg) {
        for peer in self.members.values() {
            let _ = peer.tx.send(msg.clone());
        }
    }

    pub(crate) fn broadcast_state_sync(&self) {
        self.broadcast(&LobbyServerMsg::LobbyStateSync {
            snapshot: self.snapshot(),
        });
    }

    pub(crate) fn try_fill_match_slots(&mut self) -> Option<[PeerId; 2]> {
        if self.active_match.is_some() {
            return self.active_match;
        }
        let p1 = self.champion.filter(|id| {
            self.members.contains_key(id) && !self.spectators.contains(id)
        });
        let first = match p1 {
            Some(c) => {
                self.challenger_queue.retain(|q| *q != c);
                c
            }
            None => self.challenger_queue.pop_front()?,
        };
        let second = loop {
            let next = match self.challenger_queue.pop_front() {
                Some(c) => c,
                None => {
                    if self.champion != Some(first) {
                        self.challenger_queue.push_front(first);
                    }
                    return None;
                }
            };
            if next != first && self.members.contains_key(&next) && !self.spectators.contains(&next)
            {
                break next;
            }
        };
        self.active_match = Some([first, second]);
        self.active_scores = [0, 0];
        self.active_match
    }

    pub(crate) fn remove_peer(&mut self, peer_id: PeerId) -> Option<ForfeitOutcome> {
        let disconnected_name = self
            .members
            .remove(&peer_id)
            .map(|p| p.display_name)
            .unwrap_or_else(|| "Player".to_owned());
        self.challenger_queue.retain(|id| *id != peer_id);
        self.spectators.remove(&peer_id);
        if self.champion == Some(peer_id) {
            self.champion = None;
            self.win_streak = 0;
        }
        let mut forfeit = None;
        if let Some([p1, p2]) = self.active_match
            && (p1 == peer_id || p2 == peer_id)
        {
            let survivor = if p1 == peer_id { p2 } else { p1 };
            self.active_match = None;
            if let Some(surv_peer) = self.members.get(&survivor)
                && !self.spectators.contains(&survivor)
            {
                let winner_name = surv_peer.display_name.clone();
                let streak = if self.champion == Some(survivor) {
                    self.win_streak.saturating_add(1)
                } else {
                    1
                };
                self.win_streak = streak;
                self.champion = Some(survivor);
                let rotated_winner = self
                    .max_win_streak
                    .is_some_and(|cap| streak >= cap && !self.challenger_queue.is_empty());
                if rotated_winner {
                    self.champion = None;
                    self.win_streak = 0;
                    self.challenger_queue.push_back(survivor);
                }
                forfeit = Some(ForfeitOutcome {
                    winner: survivor,
                    winner_name,
                    disconnected_name,
                    win_streak: streak,
                    rotated_winner,
                });
            }
        }
        if self.host_id == Some(peer_id) {
            self.host_id = self.members.keys().next().copied();
        }
        forfeit
    }
}
