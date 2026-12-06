pub mod desync;
pub mod handshake;
pub mod ice;
pub mod lobby;
pub mod p2p;
pub mod replay;
pub mod spectator;

use std::fmt;
use std::path::PathBuf;

pub use desync::{DesyncReportInput, export_desync_report};
pub use handshake::{
    ENGINE_PROTOCOL_VERSION, HandshakePacket, LogicModEntry, compute_logic_mods_hash,
    decode_handshake_packet, encode_handshake_packet, hash_hex, verify_handshake,
};
pub use ice::{DEFAULT_SIGNALING_URL, DEFAULT_STUN_URLS, NetworkIceConfig};
pub use lobby::{
    ArcadeLobbySnapshot, LeaderboardEntry, LobbyClientMsg, LobbyMemberInfo, LobbyServerMsg,
    MatchRecord, PublicLobbySummary, QuickPlayJoinRequest, QuickPlayTicketResponse,
    ReportMatchRequest, RequiredModDescriptor, SpectatorFrameBatch, find_missing_required_mods,
};
pub use p2p::{
    DesyncNotice, KairosOnlineGgrsConfig, NetMetrics, OnlinePhase, OnlineSessionManager,
    is_online_anticheat_locked,
};
pub use replay::{ReplayFile, ReplayPlayer, TakeoverSession};
pub use spectator::{SpectatorSession, SpectatorSyncStatus};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetError {
    Io { path: PathBuf, msg: String },
    Toml { path: PathBuf, msg: String },
    Serialization(String),
    ModMismatch { local: String, remote: String },
    ProtocolMismatch { detail: String },
    Socket(String),
    Ggrs(String),
}

impl fmt::Display for NetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, msg } => write!(f, "I/O error on {}: {msg}", path.display()),
            Self::Toml { path, msg } => write!(f, "TOML parse error on {}: {msg}", path.display()),
            Self::Serialization(e) => write!(f, "serialization error: {e}"),
            Self::ModMismatch { local, remote } => {
                write!(f, "logic mod mismatch: local={local}, remote={remote}")
            }
            Self::ProtocolMismatch { detail } => write!(f, "protocol mismatch: {detail}"),
            Self::Socket(e) => write!(f, "P2P socket error: {e}"),
            Self::Ggrs(e) => write!(f, "GGRS P2P error: {e}"),
        }
    }
}

impl std::error::Error for NetError {}
