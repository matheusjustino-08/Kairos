pub mod lobby;
pub mod store;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::body::Body;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{Method, Request, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use futures::{SinkExt, StreamExt};
pub use lobby::{
    ArcadeLobbySnapshot, CreateLobbyRequest, CreateLobbyResponse, LeaderboardEntry, LobbyClientMsg,
    LobbyMemberInfo, LobbyServerMsg, MAX_LOBBY_PLAYERS, MIN_LOBBY_PLAYERS, MatchRecord,
    PublicLobbySummary, QuickPlayJoinRequest, QuickPlayTicketResponse, ReportMatchRequest,
    RequiredModDescriptor, SpectatorFrameBatch,
};
use lobby::{ArcadeLobby, LobbyPeer};
use matchbox_protocol::{JsonPeerEvent, JsonPeerRequest, PeerEvent, PeerId, PeerRequest};
use serde::{Deserialize, Serialize};
use tokio::sync::{RwLock, mpsc};
use uuid::Uuid;

const QUICKPLAY_TTL_SECS: u64 = 60;
const INITIAL_ELO: i32 = 1200;
const MAX_HISTORY_RECORDS: usize = 100;

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Clone, Debug, Serialize)]
pub struct CreateRoomResponse {
    pub room_code: String,
    pub ws_path: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct JoinLobbyQuery {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub spectate: Option<bool>,
}

#[derive(Default)]
struct Room {
    peers: BTreeMap<PeerId, mpsc::UnboundedSender<JsonPeerEvent>>,
}

#[derive(Clone, Debug)]
struct QuickPlayTicket {
    ticket_id: String,
    display_name: String,
    logic_blake3: String,
    region: String,
    created_at: std::time::Instant,
    matched: Option<QuickPlayTicketResponse>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PingResponse {
    pub ok: bool,
    pub ts_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignalInsightsSnapshot {
    pub uptime_secs: u64,
    pub active_rooms: usize,
    pub active_lobbies: usize,
    pub active_lobby_players: usize,
    pub quickplay_queue_len: usize,
    pub total_rooms_created: u64,
    pub total_lobbies_created: u64,
    pub total_matches_reported: u64,
    pub total_events_ingested: u64,
    pub leaderboard_players: usize,
    pub history_matches: usize,
    pub supabase_connected: bool,
    pub event_counts: BTreeMap<String, u64>,
}

#[derive(Clone)]
pub struct SignalState {
    started_at_unix: u64,
    rooms: Arc<RwLock<HashMap<String, Room>>>,
    lobbies: Arc<RwLock<HashMap<String, ArcadeLobby>>>,
    quickplay: Arc<RwLock<Vec<QuickPlayTicket>>>,
    leaderboard: Arc<RwLock<BTreeMap<String, LeaderboardEntry>>>,
    history: Arc<RwLock<Vec<MatchRecord>>>,
    event_counts: Arc<RwLock<BTreeMap<String, u64>>>,
    total_rooms_created: Arc<AtomicU64>,
    total_lobbies_created: Arc<AtomicU64>,
    total_matches_reported: Arc<AtomicU64>,
    total_events_ingested: Arc<AtomicU64>,
    seq: Arc<AtomicU64>,
    store: Arc<store::SignalStore>,
}

impl Default for SignalState {
    fn default() -> Self {
        Self::with_store(store::SignalStore::default())
    }
}

impl SignalState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_env() -> Self {
        Self::with_store(store::SignalStore::from_env())
    }

    pub fn with_store(store: store::SignalStore) -> Self {
        let (lb, hist, seq_init) = store.load_initial();
        let ev_counts = store.load_event_counts();
        let initial_events: u64 = ev_counts.values().copied().sum();
        Self {
            started_at_unix: current_unix_secs(),
            rooms: Arc::new(RwLock::new(HashMap::new())),
            lobbies: Arc::new(RwLock::new(HashMap::new())),
            quickplay: Arc::new(RwLock::new(Vec::new())),
            leaderboard: Arc::new(RwLock::new(lb)),
            history: Arc::new(RwLock::new(hist)),
            event_counts: Arc::new(RwLock::new(ev_counts)),
            total_rooms_created: Arc::new(AtomicU64::new(0)),
            total_lobbies_created: Arc::new(AtomicU64::new(0)),
            total_matches_reported: Arc::new(AtomicU64::new(0)),
            total_events_ingested: Arc::new(AtomicU64::new(initial_events)),
            seq: Arc::new(AtomicU64::new(seq_init)),
            store: Arc::new(store),
        }
    }

    /// Generates an unambiguous 6-character uppercase alphanumeric room code.
    pub fn generate_room_code(&self) -> String {
        let ctr = self.seq.fetch_add(1, Ordering::Relaxed);
        let mut x = Uuid::new_v4().as_u128() ^ ((ctr as u128).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut out = String::with_capacity(6);
        for _ in 0..6 {
            let idx = (x as usize) % CODE_ALPHABET.len();
            out.push(CODE_ALPHABET[idx] as char);
            x /= CODE_ALPHABET.len() as u128;
        }
        out
    }

    pub async fn create_room(&self) -> String {
        let mut guard = self.rooms.write().await;
        loop {
            let code = self.generate_room_code();
            if !guard.contains_key(&code) {
                guard.insert(code.clone(), Room::default());
                self.total_rooms_created.fetch_add(1, Ordering::Relaxed);
                return code;
            }
        }
    }

    pub async fn room_count(&self) -> usize {
        self.rooms.read().await.len()
    }

    pub async fn peer_count(&self, code: &str) -> usize {
        self.rooms
            .read()
            .await
            .get(code)
            .map(|r| r.peers.len())
            .unwrap_or(0)
    }

    pub async fn join_room(
        &self,
        raw_code: &str,
    ) -> Result<(String, PeerId, mpsc::UnboundedReceiver<JsonPeerEvent>), StatusCode> {
        let code = normalize_room_code(raw_code).ok_or(StatusCode::BAD_REQUEST)?;
        let peer_id = PeerId(Uuid::new_v4());
        let (tx, rx) = mpsc::unbounded_channel();

        let mut rooms = self.rooms.write().await;
        let room = rooms.entry(code.clone()).or_default();
        if room.peers.len() >= 2 {
            return Err(StatusCode::CONFLICT);
        }

        // Notify connecting peer of its own PeerId first (matchbox_socket invariant).
        let _ = tx.send(PeerEvent::IdAssigned(peer_id));

        // Notify existing Offerer(s) of the newly joined Answerer so only P1 initiates Offer (no glare).
        for existing_tx in room.peers.values() {
            let _ = existing_tx.send(PeerEvent::NewPeer(peer_id));
        }

        room.peers.insert(peer_id, tx);
        Ok((code, peer_id, rx))
    }

    pub async fn relay_signal(&self, code: &str, sender: PeerId, req: JsonPeerRequest) {
        if let PeerRequest::Signal { receiver, data } = req {
            let rooms = self.rooms.read().await;
            if let Some(room) = rooms.get(code)
                && let Some(target_tx) = room.peers.get(&receiver)
            {
                let _ = target_tx.send(PeerEvent::Signal { sender, data });
            }
        }
    }

    pub async fn leave_room(&self, code: &str, peer_id: PeerId) {
        let mut rooms = self.rooms.write().await;
        let Some(room) = rooms.get_mut(code) else {
            return;
        };
        room.peers.remove(&peer_id);
        for remaining_tx in room.peers.values() {
            let _ = remaining_tx.send(PeerEvent::PeerLeft(peer_id));
        }
        if room.peers.is_empty() {
            rooms.remove(code);
        }
    }

    /// Creates a configurable 2..=16 player Arcade Lobby with `required_logic_hash` & Winner Stays rules.
    pub async fn create_lobby(&self, req: CreateLobbyRequest) -> CreateLobbyResponse {
        let mut lobbies = self.lobbies.write().await;
        let rooms = self.rooms.read().await;
        loop {
            let code = self.generate_room_code();
            if !lobbies.contains_key(&code) && !rooms.contains_key(&code) {
                let lobby = ArcadeLobby::new(code.clone(), req);
                let resp = CreateLobbyResponse {
                    room_code: code.clone(),
                    ws_path: format!("/ws/lobby/{code}"),
                    max_players: lobby.max_players,
                    required_logic_hash: lobby.required_logic_hash.clone(),
                };
                lobbies.insert(code, lobby);
                self.total_lobbies_created.fetch_add(1, Ordering::Relaxed);
                return resp;
            }
        }
    }

    pub async fn get_lobby_snapshot(&self, raw_code: &str) -> Option<ArcadeLobbySnapshot> {
        let code = normalize_room_code(raw_code)?;
        self.lobbies.read().await.get(&code).map(ArcadeLobby::snapshot)
    }

    pub async fn list_public_lobbies(&self) -> Vec<PublicLobbySummary> {
        let lobbies = self.lobbies.read().await;
        let mut out: Vec<PublicLobbySummary> = lobbies
            .values()
            .filter(|l| l.is_public)
            .map(ArcadeLobby::public_summary)
            .collect();
        out.sort_by(|a, b| b.player_count.cmp(&a.player_count).then_with(|| a.room_code.cmp(&b.room_code)));
        out
    }

    pub async fn join_quickplay(&self, req: QuickPlayJoinRequest) -> QuickPlayTicketResponse {
        let clean_name: String = req.display_name.trim().chars().take(24).collect();
        let display_name = if clean_name.is_empty() {
            "Fighter".to_owned()
        } else {
            clean_name
        };
        let logic_norm = req.logic_blake3.trim().to_ascii_lowercase();
        let region_norm = if req.region.trim().is_empty() {
            "americas".to_owned()
        } else {
            req.region.trim().to_ascii_lowercase()
        };

        let mut qp = self.quickplay.write().await;
        let now = std::time::Instant::now();
        qp.retain(|t| {
            let age = now.saturating_duration_since(t.created_at).as_secs();
            age <= QUICKPLAY_TTL_SECS * 2
        });

        // Match first waiting ticket with identical `logic_blake3`, preferring identical region
        let match_idx = qp
            .iter()
            .position(|t| {
                t.matched.is_none()
                    && t.logic_blake3 == logic_norm
                    && t.region == region_norm
                    && now.saturating_duration_since(t.created_at).as_secs() <= QUICKPLAY_TTL_SECS
            })
            .or_else(|| {
                qp.iter().position(|t| {
                    t.matched.is_none()
                        && t.logic_blake3 == logic_norm
                        && now.saturating_duration_since(t.created_at).as_secs()
                            <= QUICKPLAY_TTL_SECS
                })
            });
        if let Some(idx) = match_idx {
            let opponent_name = qp[idx].display_name.clone();
            let opponent_ticket_id = qp[idx].ticket_id.clone();
            let room_code = self.create_room().await;
            let seed = self.seq.fetch_add(1, Ordering::Relaxed) ^ 0x4B41_4952_4F53_5150;
            qp[idx].matched = Some(QuickPlayTicketResponse::Matched {
                ticket_id: opponent_ticket_id,
                room_code: room_code.clone(),
                seed,
                player_side: 0,
                opponent_name: display_name.clone(),
            });
            let my_id = format!("qp_{}", Uuid::new_v4().simple());
            let my_resp = QuickPlayTicketResponse::Matched {
                ticket_id: my_id.clone(),
                room_code,
                seed,
                player_side: 1,
                opponent_name,
            };
            qp.push(QuickPlayTicket {
                ticket_id: my_id,
                display_name,
                logic_blake3: logic_norm,
                region: region_norm,
                created_at: now,
                matched: Some(my_resp.clone()),
            });
            return my_resp;
        }

        let ticket_id = format!("qp_{}", Uuid::new_v4().simple());
        qp.push(QuickPlayTicket {
            ticket_id: ticket_id.clone(),
            display_name,
            logic_blake3: logic_norm,
            region: region_norm,
            created_at: now,
            matched: None,
        });
        let queue_depth = qp.iter().filter(|t| t.matched.is_none()).count();
        QuickPlayTicketResponse::Queued {
            ticket_id,
            queue_depth,
        }
    }

    pub async fn get_quickplay_ticket(&self, ticket_id: &str) -> QuickPlayTicketResponse {
        let qp = self.quickplay.read().await;
        let Some(entry) = qp.iter().find(|t| t.ticket_id == ticket_id) else {
            return QuickPlayTicketResponse::Expired;
        };
        if let Some(ref matched) = entry.matched {
            return matched.clone();
        }
        let age = std::time::Instant::now()
            .saturating_duration_since(entry.created_at)
            .as_secs();
        if age > QUICKPLAY_TTL_SECS {
            return QuickPlayTicketResponse::Expired;
        }
        let queue_depth = qp.iter().filter(|t| t.matched.is_none()).count();
        QuickPlayTicketResponse::Queued {
            ticket_id: entry.ticket_id.clone(),
            queue_depth,
        }
    }

    pub async fn cancel_quickplay_ticket(&self, ticket_id: &str) -> bool {
        let mut qp = self.quickplay.write().await;
        let before = qp.len();
        qp.retain(|t| t.ticket_id != ticket_id);
        qp.len() != before
    }

    pub async fn record_match_result(&self, req: ReportMatchRequest) -> MatchRecord {
        let p1_name = normalize_player_name(&req.p1_name, "P1");
        let p2_name = normalize_player_name(&req.p2_name, "P2");
        let p1_key = p1_name.to_ascii_lowercase();
        let p2_key = p2_name.to_ascii_lowercase();

        let mut elo_delta_p1 = 0i32;
        {
            let mut lb = self.leaderboard.write().await;
            let p1_elo = lb
                .entry(p1_key.clone())
                .or_insert_with(|| LeaderboardEntry {
                    player_name: p1_name.clone(),
                    elo: INITIAL_ELO,
                    wins: 0,
                    losses: 0,
                    wo_losses: 0,
                })
                .elo;
            let p2_elo = lb
                .entry(p2_key.clone())
                .or_insert_with(|| LeaderboardEntry {
                    player_name: p2_name.clone(),
                    elo: INITIAL_ELO,
                    wins: 0,
                    losses: 0,
                    wo_losses: 0,
                })
                .elo;

            match req.winner_side {
                Some(0) => {
                    let delta = compute_elo_delta(p1_elo, p2_elo);
                    elo_delta_p1 = delta;
                    if let Some(e1) = lb.get_mut(&p1_key) {
                        e1.elo += delta;
                        e1.wins += 1;
                    }
                    if let Some(e2) = lb.get_mut(&p2_key) {
                        e2.elo = (e2.elo - delta).max(100);
                        e2.losses += 1;
                        if req.is_wo {
                            e2.wo_losses += 1;
                        }
                    }
                }
                Some(1) => {
                    let delta = compute_elo_delta(p2_elo, p1_elo);
                    elo_delta_p1 = -delta;
                    if let Some(e2) = lb.get_mut(&p2_key) {
                        e2.elo += delta;
                        e2.wins += 1;
                    }
                    if let Some(e1) = lb.get_mut(&p1_key) {
                        e1.elo = (e1.elo - delta).max(100);
                        e1.losses += 1;
                        if req.is_wo {
                            e1.wo_losses += 1;
                        }
                    }
                }
                _ => {}
            }
        }

        let id = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let timestamp_unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let record = MatchRecord {
            id,
            p1_name,
            p2_name,
            p1_fighter: req.p1_fighter,
            p2_fighter: req.p2_fighter,
            winner_side: req.winner_side,
            p1_rounds: req.p1_rounds,
            p2_rounds: req.p2_rounds,
            elo_delta_p1,
            is_wo: req.is_wo,
            timestamp_unix,
        };
        let mut hist = self.history.write().await;
        hist.insert(0, record.clone());
        if hist.len() > MAX_HISTORY_RECORDS {
            hist.truncate(MAX_HISTORY_RECORDS);
        }
        let hist_snap = hist.clone();
        drop(hist);
        let lb_snap = self.leaderboard.read().await.clone();
        let next_seq = self.seq.load(Ordering::Relaxed);
        self.total_matches_reported.fetch_add(1, Ordering::Relaxed);
        let p1_f = record.p1_fighter.clone();
        let p2_f = record.p2_fighter.clone();
        let is_wo = record.is_wo;
        {
            let mut ec = self.event_counts.write().await;
            *ec.entry("signal:online_match".to_owned()).or_insert(0) += 1;
        }
        self.total_events_ingested.fetch_add(1, Ordering::Relaxed);
        let ec_snap = self.event_counts.read().await.clone();
        self.store.persist_ecosystem_event(store::EcosystemEventPayload {
            source: "signal".to_owned(),
            event_name: "online_match".to_owned(),
            session_id: String::new(),
            locale: "en".to_owned(),
            os: std::env::consts::OS.to_owned(),
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            meta: serde_json::json!({
                "p1_fighter": p1_f,
                "p2_fighter": p2_f,
                "is_wo": is_wo,
            }),
        });
        self.store
            .persist_snapshot(lb_snap, hist_snap, next_seq, Some(record.clone()), ec_snap);
        record
    }

    pub async fn get_leaderboard(&self) -> Vec<LeaderboardEntry> {
        let lb = self.leaderboard.read().await;
        let mut out: Vec<LeaderboardEntry> = lb.values().cloned().collect();
        out.sort_by(|a, b| {
            b.elo
                .cmp(&a.elo)
                .then_with(|| b.wins.cmp(&a.wins))
                .then_with(|| a.player_name.cmp(&b.player_name))
        });
        out
    }

    pub async fn get_history(&self) -> Vec<MatchRecord> {
        self.history.read().await.clone()
    }

    pub async fn ingest_ecosystem_event(
        &self,
        mut payload: store::EcosystemEventPayload,
    ) -> Result<(), StatusCode> {
        let source = payload.source.trim().to_ascii_lowercase();
        if !matches!(source.as_str(), "site" | "launcher" | "game" | "signal") {
            return Err(StatusCode::BAD_REQUEST);
        }
        let event_name = payload.event_name.trim().to_ascii_lowercase();
        let valid_name = (2..=64).contains(&event_name.len())
            && event_name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
        if !valid_name {
            return Err(StatusCode::BAD_REQUEST);
        }
        let meta_serialized = serde_json::to_string(&payload.meta).unwrap_or_default();
        if meta_serialized.len() > 2048 {
            return Err(StatusCode::PAYLOAD_TOO_LARGE);
        }

        payload.source = source.clone();
        payload.event_name = event_name.clone();
        payload.session_id = payload.session_id.trim().chars().take(64).collect();
        payload.locale = {
            let loc: String = payload.locale.trim().chars().take(16).collect();
            if loc.is_empty() { "en".to_owned() } else { loc }
        };
        payload.os = payload.os.trim().chars().take(24).collect();
        payload.app_version = payload.app_version.trim().chars().take(24).collect();

        let key = format!("{source}:{event_name}");
        let ec_snap = {
            let mut counts = self.event_counts.write().await;
            *counts.entry(key).or_insert(0) += 1;
            counts.clone()
        };
        self.total_events_ingested.fetch_add(1, Ordering::Relaxed);

        let lb_snap = self.leaderboard.read().await.clone();
        let hist_snap = self.history.read().await.clone();
        let next_seq = self.seq.load(Ordering::Relaxed);
        self.store
            .persist_snapshot(lb_snap, hist_snap, next_seq, None, ec_snap);
        self.store.persist_ecosystem_event(payload);
        Ok(())
    }

    pub async fn get_insights(&self) -> SignalInsightsSnapshot {
        let active_rooms = self.rooms.read().await.len();
        let lobbies = self.lobbies.read().await;
        let active_lobbies = lobbies.len();
        let active_lobby_players: usize = lobbies.values().map(|l| l.members.len()).sum();
        drop(lobbies);
        let quickplay_queue_len = self
            .quickplay
            .read()
            .await
            .iter()
            .filter(|t| t.matched.is_none())
            .count();
        let leaderboard_players = self.leaderboard.read().await.len();
        let history_matches = self.history.read().await.len();
        let event_counts = self.event_counts.read().await.clone();
        SignalInsightsSnapshot {
            uptime_secs: current_unix_secs().saturating_sub(self.started_at_unix),
            active_rooms,
            active_lobbies,
            active_lobby_players,
            quickplay_queue_len,
            total_rooms_created: self.total_rooms_created.load(Ordering::Relaxed),
            total_lobbies_created: self.total_lobbies_created.load(Ordering::Relaxed),
            total_matches_reported: self.total_matches_reported.load(Ordering::Relaxed),
            total_events_ingested: self.total_events_ingested.load(Ordering::Relaxed),
            leaderboard_players,
            history_matches,
            supabase_connected: self.store.is_supabase_configured(),
            event_counts,
        }
    }

    pub async fn lobby_count(&self) -> usize {
        self.lobbies.read().await.len()
    }

    pub async fn join_lobby(
        &self,
        raw_code: &str,
        display_name: Option<&str>,
        spectate_only: bool,
    ) -> Result<(String, PeerId, mpsc::UnboundedReceiver<LobbyServerMsg>), StatusCode> {
        let code = normalize_room_code(raw_code).ok_or(StatusCode::BAD_REQUEST)?;
        let peer_id = PeerId(Uuid::new_v4());
        let (tx, rx) = mpsc::unbounded_channel();

        let mut lobbies = self.lobbies.write().await;
        let Some(lobby) = lobbies.get_mut(&code) else {
            return Err(StatusCode::NOT_FOUND);
        };
        if lobby.members.len() >= lobby.max_players {
            return Err(StatusCode::CONFLICT);
        }

        let clean_name = display_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(24).collect::<String>())
            .unwrap_or_else(|| {
                let idx = lobby.members.len() + 1;
                format!("Player {idx}")
            });

        if lobby.host_id.is_none() {
            lobby.host_id = Some(peer_id);
        }
        lobby.members.insert(
            peer_id,
            LobbyPeer {
                tx: tx.clone(),
                display_name: clean_name,
            },
        );
        if spectate_only {
            lobby.spectators.insert(peer_id);
        } else {
            lobby.challenger_queue.push_back(peer_id);
        }

        let started_pair = lobby.try_fill_match_slots();
        let snap = lobby.snapshot();
        let _ = tx.send(LobbyServerMsg::Welcome {
            peer_id,
            snapshot: snap.clone(),
        });
        for (&other_id, peer) in &lobby.members {
            if other_id != peer_id {
                let _ = peer.tx.send(LobbyServerMsg::LobbyStateSync {
                    snapshot: snap.clone(),
                });
            }
        }
        if let Some([p1, p2]) = started_pair
            && (p1 == peer_id || p2 == peer_id)
        {
            let match_room_code = self.generate_room_code();
            let seed = self.seq.fetch_add(1, Ordering::Relaxed) ^ 0x4B41_4952_4F53_1000;
            lobby.broadcast(&LobbyServerMsg::MatchStart {
                p1,
                p2,
                match_room_code,
                seed,
            });
        }

        Ok((code, peer_id, rx))
    }

    pub async fn handle_lobby_message(
        &self,
        code: &str,
        sender: PeerId,
        msg: LobbyClientMsg,
    ) {
        let mut lobbies = self.lobbies.write().await;
        let Some(lobby) = lobbies.get_mut(code) else {
            return;
        };
        if !lobby.members.contains_key(&sender) {
            return;
        }

        match msg {
            LobbyClientMsg::JoinQueue => {
                lobby.spectators.remove(&sender);
                let in_match = lobby
                    .active_match
                    .is_some_and(|[p1, p2]| p1 == sender || p2 == sender);
                if !in_match && !lobby.challenger_queue.contains(&sender) {
                    lobby.challenger_queue.push_back(sender);
                }
                let newly_matched = lobby.active_match.is_none()
                    && lobby.try_fill_match_slots().is_some();
                lobby.broadcast_state_sync();
                if newly_matched && let Some([p1, p2]) = lobby.active_match {
                    let match_room_code = self.generate_room_code();
                    let seed = self.seq.fetch_add(1, Ordering::Relaxed) ^ 0x4B41_4952_4F53_2000;
                    lobby.broadcast(&LobbyServerMsg::MatchStart {
                        p1,
                        p2,
                        match_room_code,
                        seed,
                    });
                }
            }
            LobbyClientMsg::LeaveQueue => {
                lobby.challenger_queue.retain(|id| *id != sender);
                lobby.broadcast_state_sync();
            }
            LobbyClientMsg::ToggleSpectate => {
                if lobby.spectators.contains(&sender) {
                    lobby.spectators.remove(&sender);
                } else {
                    lobby.spectators.insert(sender);
                    lobby.challenger_queue.retain(|id| *id != sender);
                    if let Some([p1, p2]) = lobby.active_match
                        && (p1 == sender || p2 == sender)
                    {
                        let survivor = if p1 == sender { p2 } else { p1 };
                        lobby.active_match = None;
                        if lobby.champion == Some(sender) {
                            lobby.champion = None;
                            lobby.win_streak = 0;
                        }
                        if lobby.members.contains_key(&survivor)
                            && !lobby.spectators.contains(&survivor)
                        {
                            lobby.challenger_queue.push_front(survivor);
                        }
                        let _ = lobby.try_fill_match_slots();
                    }
                }
                lobby.broadcast_state_sync();
            }
            LobbyClientMsg::MatchStart { seed } => {
                if lobby.host_id == Some(sender)
                    && let Some([p1, p2]) = lobby.active_match.or_else(|| lobby.try_fill_match_slots())
                {
                    let match_room_code = self.generate_room_code();
                    lobby.broadcast(&LobbyServerMsg::MatchStart {
                        p1,
                        p2,
                        match_room_code,
                        seed,
                    });
                }
            }
            LobbyClientMsg::MatchResult {
                winner,
                p1_rounds,
                p2_rounds,
            } => {
                let Some([p1, p2]) = lobby.active_match else {
                    return;
                };
                let authorized = lobby.host_id == Some(sender) || sender == p1 || sender == p2;
                if !authorized || (winner != p1 && winner != p2) {
                    return;
                }
                let loser = if winner == p1 { p2 } else { p1 };
                lobby.active_scores = [p1_rounds, p2_rounds];
                let streak = if lobby.champion == Some(winner) {
                    lobby.win_streak.saturating_add(1)
                } else {
                    1
                };
                lobby.win_streak = streak;
                lobby.champion = Some(winner);

                let rotated_winner = lobby
                    .max_win_streak
                    .is_some_and(|cap| streak >= cap && !lobby.challenger_queue.is_empty());

                lobby.active_match = None;
                if lobby.members.contains_key(&loser) && !lobby.spectators.contains(&loser) {
                    lobby.challenger_queue.push_back(loser);
                }
                if rotated_winner {
                    lobby.champion = None;
                    lobby.win_streak = 0;
                    if lobby.members.contains_key(&winner) && !lobby.spectators.contains(&winner) {
                        lobby.challenger_queue.push_back(winner);
                    }
                }

                let next_pair = lobby.try_fill_match_slots();
                lobby.broadcast(&LobbyServerMsg::MatchResult {
                    winner,
                    win_streak: streak,
                    rotated_winner,
                });
                lobby.broadcast_state_sync();
                if let Some([np1, np2]) = next_pair {
                    let match_room_code = self.generate_room_code();
                    let seed = self.seq.fetch_add(1, Ordering::Relaxed) ^ 0x4B41_4952_4F53_3000;
                    lobby.broadcast(&LobbyServerMsg::MatchStart {
                        p1: np1,
                        p2: np2,
                        match_room_code,
                        seed,
                    });
                }
            }
            LobbyClientMsg::KickPeer { target } => {
                if lobby.host_id != Some(sender) {
                    if let Some(peer) = lobby.members.get(&sender) {
                        let _ = peer.tx.send(LobbyServerMsg::Error {
                            message: "only host can kick peers".to_owned(),
                        });
                    }
                    return;
                }
                if target == sender || !lobby.members.contains_key(&target) {
                    return;
                }
                if let Some(kicked) = lobby.members.get(&target) {
                    let _ = kicked.tx.send(LobbyServerMsg::Kicked {
                        reason: "removed by lobby host".to_owned(),
                    });
                }
                lobby.remove_peer(target);
                let _ = lobby.try_fill_match_slots();
                lobby.broadcast_state_sync();
            }
            LobbyClientMsg::ChatPreset { code: preset } => {
                let clean: String = preset.chars().take(32).collect();
                lobby.broadcast(&LobbyServerMsg::ChatPreset {
                    sender,
                    code: clean,
                });
            }
            LobbyClientMsg::Ping { client_ts_ms } => {
                if let Some(peer) = lobby.members.get(&sender) {
                    let _ = peer.tx.send(LobbyServerMsg::Pong {
                        client_ts_ms,
                        server_ts_ms: current_unix_ms(),
                    });
                }
            }
            LobbyClientMsg::SpectatorBatch(batch) => {
                for &spec_id in &lobby.spectators {
                    if let Some(peer) = lobby.members.get(&spec_id) {
                        let _ = peer.tx.send(LobbyServerMsg::SpectatorBatch(batch.clone()));
                    }
                }
            }
        }
    }

    pub async fn leave_lobby(&self, code: &str, peer_id: PeerId) {
        let mut wo_report: Option<ReportMatchRequest> = None;
        {
            let mut lobbies = self.lobbies.write().await;
            let Some(lobby) = lobbies.get_mut(code) else {
                return;
            };
            let forfeit = lobby.remove_peer(peer_id);
            if lobby.members.is_empty() {
                lobbies.remove(code);
            } else {
                if let Some(ref f) = forfeit {
                    lobby.broadcast(&LobbyServerMsg::MatchForfeit {
                        winner: f.winner,
                        disconnected: peer_id,
                        disconnected_name: f.disconnected_name.clone(),
                        win_streak: f.win_streak,
                        rotated_winner: f.rotated_winner,
                    });
                    wo_report = Some(ReportMatchRequest {
                        p1_name: f.winner_name.clone(),
                        p2_name: f.disconnected_name.clone(),
                        p1_fighter: "arcade".to_owned(),
                        p2_fighter: "arcade".to_owned(),
                        winner_side: Some(0),
                        p1_rounds: 2,
                        p2_rounds: 0,
                        is_wo: true,
                    });
                }
                let next_pair = lobby.try_fill_match_slots();
                lobby.broadcast_state_sync();
                if forfeit.is_some()
                    && let Some([np1, np2]) = next_pair
                {
                    let match_room_code = self.generate_room_code();
                    let seed = self.seq.fetch_add(1, Ordering::Relaxed) ^ 0x4B41_4952_4F53_4000;
                    lobby.broadcast(&LobbyServerMsg::MatchStart {
                        p1: np1,
                        p2: np2,
                        match_room_code,
                        seed,
                    });
                }
            }
        }
        if let Some(report) = wo_report {
            let _ = self.record_match_result(report).await;
        }
    }
}

pub fn compute_elo_delta(winner_elo: i32, loser_elo: i32) -> i32 {
    let diff = (loser_elo - winner_elo).clamp(-400, 400);
    // Deterministic integer expected score percentage in [10..=90]
    let expected_winner_pct = (50 - (diff * 40) / 400).clamp(10, 90);
    ((32 * (100 - expected_winner_pct)) / 100).max(4)
}

fn normalize_player_name(raw: &str, fallback: &str) -> String {
    let clean: String = raw.trim().chars().take(24).collect();
    if clean.is_empty() {
        fallback.to_owned()
    } else {
        clean
    }
}

pub fn normalize_room_code(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_ascii_uppercase();
    if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Some(trimmed)
    } else {
        None
    }
}

async fn cors_middleware(req: Request<Body>, next: Next) -> Response {
    if req.method() == Method::OPTIONS {
        return Response::builder()
            .status(StatusCode::NO_CONTENT)
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
            .header(
                header::ACCESS_CONTROL_ALLOW_METHODS,
                "GET, POST, DELETE, OPTIONS",
            )
            .header(header::ACCESS_CONTROL_ALLOW_HEADERS, "Content-Type")
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::NO_CONTENT.into_response());
    }
    let mut resp = next.run(req).await;
    let headers = resp.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".parse().unwrap());
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        "GET, POST, DELETE, OPTIONS".parse().unwrap(),
    );
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        "Content-Type".parse().unwrap(),
    );
    resp
}

fn current_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn current_unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

async fn handle_ping() -> Json<PingResponse> {
    Json(PingResponse {
        ok: true,
        ts_ms: current_unix_ms(),
    })
}

pub fn build_router(state: SignalState) -> Router {
    Router::new()
        .route("/rooms", post(handle_create_room))
        .route("/ws/{room_code}", get(handle_ws_upgrade))
        .route("/lobbies", post(handle_create_lobby))
        .route("/lobbies/public", get(handle_list_public_lobbies))
        .route("/lobbies/{room_code}", get(handle_get_lobby))
        .route("/ws/lobby/{room_code}", get(handle_lobby_ws_upgrade))
        .route("/quickplay/join", post(handle_quickplay_join))
        .route("/quickplay/ticket/{ticket_id}", get(handle_quickplay_status))
        .route("/quickplay/ticket/{ticket_id}", delete(handle_quickplay_cancel))
        .route("/leaderboard", get(handle_leaderboard))
        .route("/history", get(handle_history))
        .route("/matches/report", post(handle_report_match))
        .route("/insights", get(handle_get_insights))
        .route("/insights/event", post(handle_ingest_insight_event))
        .route("/ping", get(handle_ping))
        .route("/health", get(|| async { "ok" }))
        .route("/healthz", get(|| async { "ok" }))
        .layer(middleware::from_fn(cors_middleware))
        .with_state(state)
}

async fn handle_list_public_lobbies(
    State(state): State<SignalState>,
) -> Json<Vec<PublicLobbySummary>> {
    Json(state.list_public_lobbies().await)
}

async fn handle_quickplay_join(
    State(state): State<SignalState>,
    Json(req): Json<QuickPlayJoinRequest>,
) -> Json<QuickPlayTicketResponse> {
    Json(state.join_quickplay(req).await)
}

async fn handle_quickplay_status(
    Path(ticket_id): Path<String>,
    State(state): State<SignalState>,
) -> Json<QuickPlayTicketResponse> {
    Json(state.get_quickplay_ticket(&ticket_id).await)
}

async fn handle_quickplay_cancel(
    Path(ticket_id): Path<String>,
    State(state): State<SignalState>,
) -> StatusCode {
    if state.cancel_quickplay_ticket(&ticket_id).await {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::NOT_FOUND
    }
}

async fn handle_leaderboard(State(state): State<SignalState>) -> Json<Vec<LeaderboardEntry>> {
    Json(state.get_leaderboard().await)
}

async fn handle_history(State(state): State<SignalState>) -> Json<Vec<MatchRecord>> {
    Json(state.get_history().await)
}

async fn handle_report_match(
    State(state): State<SignalState>,
    Json(req): Json<ReportMatchRequest>,
) -> Json<MatchRecord> {
    Json(state.record_match_result(req).await)
}

async fn handle_get_insights(State(state): State<SignalState>) -> Json<SignalInsightsSnapshot> {
    Json(state.get_insights().await)
}

async fn handle_ingest_insight_event(
    State(state): State<SignalState>,
    Json(payload): Json<store::EcosystemEventPayload>,
) -> StatusCode {
    match state.ingest_ecosystem_event(payload).await {
        Ok(()) => StatusCode::ACCEPTED,
        Err(status) => status,
    }
}

async fn handle_create_room(State(state): State<SignalState>) -> Json<CreateRoomResponse> {
    let room_code = state.create_room().await;
    let ws_path = format!("/ws/{room_code}");
    Json(CreateRoomResponse { room_code, ws_path })
}

async fn handle_create_lobby(
    State(state): State<SignalState>,
    Json(req): Json<CreateLobbyRequest>,
) -> (StatusCode, Json<CreateLobbyResponse>) {
    let created = state.create_lobby(req).await;
    (StatusCode::CREATED, Json(created))
}

async fn handle_get_lobby(
    Path(room_code): Path<String>,
    State(state): State<SignalState>,
) -> impl IntoResponse {
    let Some(snapshot) = state.get_lobby_snapshot(&room_code).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    Json(snapshot).into_response()
}

async fn handle_lobby_ws_upgrade(
    Path(room_code): Path<String>,
    Query(query): Query<JoinLobbyQuery>,
    ws: WebSocketUpgrade,
    State(state): State<SignalState>,
) -> impl IntoResponse {
    if normalize_room_code(&room_code).is_none() {
        return (StatusCode::BAD_REQUEST, "room code must be 6 alphanumeric characters")
            .into_response();
    }
    ws.on_upgrade(move |socket| handle_lobby_socket(socket, room_code, query, state))
}

async fn handle_lobby_socket(
    socket: WebSocket,
    room_code: String,
    query: JoinLobbyQuery,
    state: SignalState,
) {
    let Ok((code, peer_id, mut out_rx)) = state
        .join_lobby(
            &room_code,
            query.name.as_deref(),
            query.spectate.unwrap_or(false),
        )
        .await
    else {
        return;
    };

    let (mut ws_tx, mut ws_rx) = socket.split();
    let send_task = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            if let Ok(json) = serde_json::to_string(&msg)
                && ws_tx.send(Message::Text(json.into())).await.is_err()
            {
                break;
            }
        }
    });

    while let Some(msg_res) = ws_rx.next().await {
        match msg_res {
            Ok(Message::Text(txt)) => {
                if let Ok(client_msg) = serde_json::from_str::<LobbyClientMsg>(&txt) {
                    state.handle_lobby_message(&code, peer_id, client_msg).await;
                }
            }
            Ok(Message::Close(_)) | Err(_) => break,
            Ok(_) => {}
        }
    }

    state.leave_lobby(&code, peer_id).await;
    send_task.abort();
}

async fn handle_ws_upgrade(
    Path(room_code): Path<String>,
    ws: WebSocketUpgrade,
    State(state): State<SignalState>,
) -> impl IntoResponse {
    if normalize_room_code(&room_code).is_none() {
        return (StatusCode::BAD_REQUEST, "room code must be 6 alphanumeric characters").into_response();
    }
    ws.on_upgrade(move |socket| handle_peer_socket(socket, room_code, state))
}

async fn handle_peer_socket(socket: WebSocket, room_code: String, state: SignalState) {
    let Ok((code, peer_id, mut out_rx)) = state.join_room(&room_code).await else {
        return;
    };

    let (mut ws_tx, mut ws_rx) = socket.split();

    let send_task = tokio::spawn(async move {
        while let Some(evt) = out_rx.recv().await {
            if let Ok(json) = serde_json::to_string(&evt)
                && ws_tx.send(Message::Text(json.into())).await.is_err()
            {
                break;
            }
        }
    });

    while let Some(msg_res) = ws_rx.next().await {
        match msg_res {
            Ok(Message::Text(txt)) => {
                if let Ok(req) = serde_json::from_str::<JsonPeerRequest>(&txt) {
                    state.relay_signal(&code, peer_id, req).await;
                }
            }
            Ok(Message::Close(_)) | Err(_) => break,
            Ok(_) => {}
        }
    }

    state.leave_room(&code, peer_id).await;
    send_task.abort();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_6_char_alphanumeric_codes() {
        let state = SignalState::new();
        for _ in 0..32 {
            let code = state.generate_room_code();
            assert_eq!(code.len(), 6);
            assert!(code.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
        }
    }

    #[tokio::test]
    async fn creates_relays_webrtc_signals_and_cleans_up_empty_room() {
        let state = SignalState::new();
        let code = state.create_room().await;
        assert_eq!(state.room_count().await, 1);

        let (norm_code, p1_id, mut p1_rx) = state.join_room(&code).await.expect("p1 joins");
        assert_eq!(norm_code, code);
        assert!(matches!(p1_rx.recv().await, Some(PeerEvent::IdAssigned(id)) if id == p1_id));

        let (_, p2_id, mut p2_rx) = state.join_room(&code).await.expect("p2 joins");
        assert!(matches!(p2_rx.recv().await, Some(PeerEvent::IdAssigned(id)) if id == p2_id));
        assert!(matches!(p1_rx.recv().await, Some(PeerEvent::NewPeer(id)) if id == p2_id));

        // Third peer rejected with 409 Conflict
        let third = state.join_room(&code).await;
        assert!(matches!(third, Err(StatusCode::CONFLICT)));

        // Signal relay P1 -> P2
        state
            .relay_signal(
                &code,
                p1_id,
                PeerRequest::Signal {
                    receiver: p2_id,
                    data: serde_json::json!({ "Offer": "sdp" }),
                },
            )
            .await;
        match p2_rx.recv().await {
            Some(PeerEvent::Signal { sender, data }) => {
                assert_eq!(sender, p1_id);
                assert_eq!(data["Offer"], "sdp");
            }
            other => panic!("expected relayed Signal, got {other:?}"),
        }

        // Disconnect removes both peers and deletes empty room automatically
        state.leave_room(&code, p2_id).await;
        assert!(matches!(p1_rx.recv().await, Some(PeerEvent::PeerLeft(id)) if id == p2_id));
        assert_eq!(state.peer_count(&code).await, 1);

        state.leave_room(&code, p1_id).await;
        assert_eq!(state.room_count().await, 0);
    }

    #[tokio::test]
    async fn arcade_lobby_8_players_winner_stays_and_logic_hash_propagation() {
        let state = SignalState::new();
        let expected_hash = "ab12cd34ef567890ab12cd34ef567890ab12cd34ef567890ab12cd34ef567890".to_owned();
        let req = CreateLobbyRequest {
            max_players: 8,
            required_logic_hash: expected_hash.clone(),
            required_mods: vec![RequiredModDescriptor {
                mod_id: "base".into(),
                version: "1.0.0".into(),
                blake3_hash: expected_hash.clone(),
                download_url: "https://hub.kairos.example/mods/base.kpack".into(),
                is_logic: true,
            }],
            max_win_streak: Some(2),
            lobby_name: "Tokyo Dojo 16p".into(),
            is_public: true,
            region: "apac".into(),
            host_ping_ms: 42,
        };
        let created = state.create_lobby(req).await;
        assert_eq!(created.max_players, 8);
        assert_eq!(created.required_logic_hash, expected_hash);

        let mut peers = Vec::new();
        for i in 0..8 {
            let (norm, pid, mut rx) = state
                .join_lobby(&created.room_code, Some(&format!("P{i}")), false)
                .await
                .expect("player joins 8-slot lobby");
            assert_eq!(norm, created.room_code);
            let welcome = rx.recv().await.expect("welcome");
            match welcome {
                LobbyServerMsg::Welcome { peer_id, snapshot } => {
                    assert_eq!(peer_id, pid);
                    assert_eq!(snapshot.required_logic_hash, expected_hash);
                    assert_eq!(snapshot.required_mods.len(), 1);
                    assert_eq!(snapshot.required_mods[0].mod_id, "base");
                }
                other => panic!("expected Welcome, got {other:?}"),
            }
            peers.push((pid, rx));
        }

        // 9th player rejected (max_players == 8)
        assert!(matches!(
            state.join_lobby(&created.room_code, Some("Extra"), false).await,
            Err(StatusCode::CONFLICT)
        ));

        let snap = state.get_lobby_snapshot(&created.room_code).await.unwrap();
        assert_eq!(snap.active_match, Some([peers[0].0, peers[1].0]));
        assert_eq!(snap.challenger_queue.len(), 6);
        assert_eq!(snap.host_id, peers[0].0);

        // Non-host cannot kick; host stays authoritative
        state
            .handle_lobby_message(
                &created.room_code,
                peers[2].0,
                LobbyClientMsg::KickPeer { target: peers[3].0 },
            )
            .await;
        assert_eq!(
            state.get_lobby_snapshot(&created.room_code).await.unwrap().members.len(),
            8
        );

        // Match 1: P0 wins (streak 1 -> P0 stays, P1 goes to back, P2 becomes challenger!)
        state
            .handle_lobby_message(
                &created.room_code,
                peers[0].0,
                LobbyClientMsg::MatchResult {
                    winner: peers[0].0,
                    p1_rounds: 2,
                    p2_rounds: 0,
                },
            )
            .await;
        let snap1 = state.get_lobby_snapshot(&created.room_code).await.unwrap();
        assert_eq!(snap1.win_streak, 1);
        assert_eq!(snap1.active_match, Some([peers[0].0, peers[2].0]));
        assert_eq!(snap1.challenger_queue.back().copied(), Some(peers[1].0));

        // Match 2: P0 wins again -> hits max_win_streak (2), rotates both out so P3 vs P4 play next!
        state
            .handle_lobby_message(
                &created.room_code,
                peers[0].0,
                LobbyClientMsg::MatchResult {
                    winner: peers[0].0,
                    p1_rounds: 2,
                    p2_rounds: 1,
                },
            )
            .await;
        let snap2 = state.get_lobby_snapshot(&created.room_code).await.unwrap();
        assert_eq!(snap2.win_streak, 0);
        assert_eq!(snap2.active_match, Some([peers[3].0, peers[4].0]));

        // Clean up all peers -> lobby auto-removed
        for (pid, _) in peers {
            state.leave_lobby(&created.room_code, pid).await;
        }
        assert_eq!(state.lobby_count().await, 0);
    }

    #[tokio::test]
    async fn public_lobbies_quickplay_anti_ragequit_wo_and_elo_work() {
        let state = SignalState::new();
        let hash_a = "aaaa111122223333444455556666777788889999aaaabbbbccccddddeeeeffff".to_owned();
        let hash_b = "bbbb111122223333444455556666777788889999aaaabbbbccccddddeeeeffff".to_owned();

        // 1. Public vs private lobby listing
        let pub_lobby = state
            .create_lobby(CreateLobbyRequest {
                lobby_name: "Open Ranked Room".into(),
                is_public: true,
                required_logic_hash: hash_a.clone(),
                max_players: 8,
                ..Default::default()
            })
            .await;
        let _priv_lobby = state
            .create_lobby(CreateLobbyRequest {
                lobby_name: "Secret Lab".into(),
                is_public: false,
                required_logic_hash: hash_a.clone(),
                ..Default::default()
            })
            .await;
        let public = state.list_public_lobbies().await;
        assert_eq!(public.len(), 1);
        assert_eq!(public[0].room_code, pub_lobby.room_code);

        // 2. Quick Play only pairs matching logic_blake3 digests
        let q1 = state
            .join_quickplay(QuickPlayJoinRequest {
                display_name: "KuroMain".into(),
                logic_blake3: hash_a.clone(),
                region: "br".into(),
            })
            .await;
        let t1_id = match q1 {
            QuickPlayTicketResponse::Queued { ticket_id, .. } => ticket_id,
            other => panic!("expected Queued, got {other:?}"),
        };
        let q_mismatch = state
            .join_quickplay(QuickPlayJoinRequest {
                display_name: "OtherMod".into(),
                logic_blake3: hash_b,
                region: "br".into(),
            })
            .await;
        assert!(matches!(q_mismatch, QuickPlayTicketResponse::Queued { .. }));

        let q2 = state
            .join_quickplay(QuickPlayJoinRequest {
                display_name: "KazeRush".into(),
                logic_blake3: hash_a.clone(),
                region: "br".into(),
            })
            .await;
        match q2 {
            QuickPlayTicketResponse::Matched {
                player_side,
                opponent_name,
                ..
            } => {
                assert_eq!(player_side, 1);
                assert_eq!(opponent_name, "KuroMain");
            }
            other => panic!("expected Matched for P2, got {other:?}"),
        }
        assert!(matches!(
            state.get_quickplay_ticket(&t1_id).await,
            QuickPlayTicketResponse::Matched { player_side: 0, .. }
        ));

        // 3. Anti-Ragequit W.O. awards win, advances challenger queue, and updates ELO/history
        let (_, p1_id, mut p1_rx) = state
            .join_lobby(&pub_lobby.room_code, Some("Alpha"), false)
            .await
            .expect("p1");
        let (_, p2_id, _p2_rx) = state
            .join_lobby(&pub_lobby.room_code, Some("RageQuitter"), false)
            .await
            .expect("p2");
        let (_, p3_id, mut p3_rx) = state
            .join_lobby(&pub_lobby.room_code, Some("Challenger"), false)
            .await
            .expect("p3");

        // Drain initial Welcome/Sync/MatchStart
        while p1_rx.try_recv().is_ok() {}
        while p3_rx.try_recv().is_ok() {}

        // P2 disconnects mid-match!
        state.leave_lobby(&pub_lobby.room_code, p2_id).await;

        let mut saw_forfeit = false;
        while let Ok(msg) = p1_rx.try_recv() {
            if let LobbyServerMsg::MatchForfeit {
                winner,
                disconnected,
                win_streak,
                ..
            } = msg
            {
                assert_eq!(winner, p1_id);
                assert_eq!(disconnected, p2_id);
                assert_eq!(win_streak, 1);
                saw_forfeit = true;
            }
        }
        assert!(saw_forfeit, "MatchForfeit must broadcast on mid-match disconnect");

        let snap = state.get_lobby_snapshot(&pub_lobby.room_code).await.unwrap();
        assert_eq!(snap.active_match, Some([p1_id, p3_id]));

        let lb = state.get_leaderboard().await;
        assert_eq!(lb[0].player_name, "Alpha");
        assert!(lb[0].elo > INITIAL_ELO);
        let rq = lb.iter().find(|e| e.player_name == "RageQuitter").unwrap();
        assert_eq!(rq.wo_losses, 1);
        assert_eq!(state.get_history().await[0].is_wo, true);
    }

    #[tokio::test]
    async fn local_json_persistence_ping_and_ws_pong_roundtrip_cleanly() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "kairos_sig_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let json_path = tmp_dir.join("signal_state.json");

        {
            let state = SignalState::with_store(store::SignalStore::with_json_path(&json_path));
            let rec = state
                .record_match_result(ReportMatchRequest {
                    p1_name: "PersistAlpha".into(),
                    p2_name: "PersistBeta".into(),
                    p1_fighter: "kuro".into(),
                    p2_fighter: "tetsuo".into(),
                    winner_side: Some(0),
                    p1_rounds: 2,
                    p2_rounds: 1,
                    is_wo: false,
                })
                .await;
            assert!(rec.elo_delta_p1 > 0);
        }

        // Reload fresh SignalState from disk and verify ELO + history survived restart
        let reloaded = SignalState::with_store(store::SignalStore::with_json_path(&json_path));
        let lb = reloaded.get_leaderboard().await;
        let alpha = lb
            .iter()
            .find(|e| e.player_name == "PersistAlpha")
            .expect("persisted winner");
        assert!(alpha.elo > INITIAL_ELO);
        assert_eq!(reloaded.get_history().await.len(), 1);

        // Verify /ping handler and WS Ping -> Pong
        let ping_resp = handle_ping().await.0;
        assert!(ping_resp.ok);
        assert!(ping_resp.ts_ms > 0);

        let created = reloaded.create_lobby(CreateLobbyRequest::default()).await;
        let (_, p1_id, mut rx) = reloaded
            .join_lobby(&created.room_code, Some("PingUser"), false)
            .await
            .expect("join");
        reloaded
            .handle_lobby_message(&created.room_code, p1_id, LobbyClientMsg::Ping { client_ts_ms: 987654 })
            .await;
        let mut saw_pong = false;
        while let Ok(msg) = rx.try_recv() {
            if let LobbyServerMsg::Pong {
                client_ts_ms,
                server_ts_ms,
            } = msg
            {
                assert_eq!(client_ts_ms, 987654);
                assert!(server_ts_ms > 0);
                saw_pong = true;
            }
        }
        assert!(saw_pong, "WS Ping must emit immediate Pong with client_ts_ms");

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[tokio::test]
    async fn insights_ingest_validates_aggregates_and_persists() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "kairos_sig_insights_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let json_path = tmp_dir.join("signal_state.json");
        {
            let state = SignalState::with_store(store::SignalStore::with_json_path(&json_path));
            let _ = state.create_room().await;
            let _ = state.create_lobby(CreateLobbyRequest::default()).await;

            assert_eq!(
                state
                    .ingest_ecosystem_event(store::EcosystemEventPayload {
                        source: "launcher".into(),
                        event_name: "game_launch".into(),
                        session_id: "anon_123".into(),
                        locale: "pt-BR".into(),
                        os: "windows".into(),
                        app_version: "1.0.4".into(),
                        meta: serde_json::json!({ "profile": "default" }),
                    })
                    .await,
                Ok(())
            );
            assert_eq!(
                state
                    .ingest_ecosystem_event(store::EcosystemEventPayload {
                        source: "invalid_source".into(),
                        event_name: "page_view".into(),
                        session_id: String::new(),
                        locale: "en".into(),
                        os: String::new(),
                        app_version: String::new(),
                        meta: serde_json::json!({}),
                    })
                    .await,
                Err(StatusCode::BAD_REQUEST)
            );
            assert_eq!(
                state
                    .ingest_ecosystem_event(store::EcosystemEventPayload {
                        source: "site".into(),
                        event_name: "bad event!".into(),
                        session_id: String::new(),
                        locale: "en".into(),
                        os: String::new(),
                        app_version: String::new(),
                        meta: serde_json::json!({}),
                    })
                    .await,
                Err(StatusCode::BAD_REQUEST)
            );

            let snap = state.get_insights().await;
            assert_eq!(snap.active_rooms, 1);
            assert_eq!(snap.active_lobbies, 1);
            assert_eq!(snap.total_rooms_created, 1);
            assert_eq!(snap.total_lobbies_created, 1);
            assert_eq!(snap.total_events_ingested, 1);
            assert_eq!(snap.event_counts.get("launcher:game_launch").copied(), Some(1));
        }

        let reloaded = SignalState::with_store(store::SignalStore::with_json_path(&json_path));
        let snap2 = reloaded.get_insights().await;
        assert_eq!(snap2.total_events_ingested, 1);
        assert_eq!(snap2.event_counts.get("launcher:game_launch").copied(), Some(1));
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
