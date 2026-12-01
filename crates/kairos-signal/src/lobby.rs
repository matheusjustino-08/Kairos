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
}

fn default_max_players() -> usize {
    8
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateLobbyResponse {
    pub room_code: String,
    pub ws_path: String,
    pub max_players: usize,
    pub required_logic_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArcadeLobbySnapshot {
    pub room_code: String,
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

pub(crate) struct LobbyPeer {
    pub(crate) tx: mpsc::UnboundedSender<LobbyServerMsg>,
    pub(crate) display_name: String,
}

pub(crate) struct ArcadeLobby {
    pub(crate) room_code: String,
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

impl ArcadeLobby {
    pub(crate) fn new(room_code: String, req: CreateLobbyRequest) -> Self {
        Self {
            room_code,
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

    pub(crate) fn remove_peer(&mut self, peer_id: PeerId) {
        self.members.remove(&peer_id);
        self.challenger_queue.retain(|id| *id != peer_id);
        self.spectators.remove(&peer_id);
        if self.champion == Some(peer_id) {
            self.champion = None;
            self.win_streak = 0;
        }
        if let Some([p1, p2]) = self.active_match
            && (p1 == peer_id || p2 == peer_id)
        {
            let survivor = if p1 == peer_id { p2 } else { p1 };
            self.active_match = None;
            if self.members.contains_key(&survivor) && !self.spectators.contains(&survivor) {
                self.challenger_queue.push_front(survivor);
            }
        }
        if self.host_id == Some(peer_id) {
            self.host_id = self.members.keys().next().copied();
        }
    }
}
