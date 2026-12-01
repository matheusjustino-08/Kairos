pub mod lobby;

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use futures::{SinkExt, StreamExt};
pub use lobby::{
    ArcadeLobbySnapshot, CreateLobbyRequest, CreateLobbyResponse, LobbyClientMsg, LobbyMemberInfo,
    LobbyServerMsg, MAX_LOBBY_PLAYERS, MIN_LOBBY_PLAYERS, RequiredModDescriptor,
    SpectatorFrameBatch,
};
use lobby::{ArcadeLobby, LobbyPeer};
use matchbox_protocol::{JsonPeerEvent, JsonPeerRequest, PeerEvent, PeerId, PeerRequest};
use serde::{Deserialize, Serialize};
use tokio::sync::{RwLock, mpsc};
use uuid::Uuid;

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

#[derive(Clone, Default)]
pub struct SignalState {
    rooms: Arc<RwLock<HashMap<String, Room>>>,
    lobbies: Arc<RwLock<HashMap<String, ArcadeLobby>>>,
    seq: Arc<AtomicU64>,
}

impl SignalState {
    pub fn new() -> Self {
        Self::default()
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
                return resp;
            }
        }
    }

    pub async fn get_lobby_snapshot(&self, raw_code: &str) -> Option<ArcadeLobbySnapshot> {
        let code = normalize_room_code(raw_code)?;
        self.lobbies.read().await.get(&code).map(ArcadeLobby::snapshot)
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
        let mut lobbies = self.lobbies.write().await;
        let Some(lobby) = lobbies.get_mut(code) else {
            return;
        };
        lobby.remove_peer(peer_id);
        if lobby.members.is_empty() {
            lobbies.remove(code);
        } else {
            let _ = lobby.try_fill_match_slots();
            lobby.broadcast_state_sync();
        }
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

pub fn build_router(state: SignalState) -> Router {
    Router::new()
        .route("/rooms", post(handle_create_room))
        .route("/ws/{room_code}", get(handle_ws_upgrade))
        .route("/lobbies", post(handle_create_lobby))
        .route("/lobbies/{room_code}", get(handle_get_lobby))
        .route("/ws/lobby/{room_code}", get(handle_lobby_ws_upgrade))
        .route("/health", get(|| async { "ok" }))
        .route("/healthz", get(|| async { "ok" }))
        .with_state(state)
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
}
