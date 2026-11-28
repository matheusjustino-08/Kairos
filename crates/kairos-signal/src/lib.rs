use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use futures::{SinkExt, StreamExt};
use matchbox_protocol::{JsonPeerEvent, JsonPeerRequest, PeerEvent, PeerId, PeerRequest};
use serde::Serialize;
use tokio::sync::{RwLock, mpsc};
use uuid::Uuid;

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Clone, Debug, Serialize)]
pub struct CreateRoomResponse {
    pub room_code: String,
    pub ws_path: String,
}

#[derive(Default)]
struct Room {
    peers: BTreeMap<PeerId, mpsc::UnboundedSender<JsonPeerEvent>>,
}

#[derive(Clone, Default)]
pub struct SignalState {
    rooms: Arc<RwLock<HashMap<String, Room>>>,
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
        .route("/health", get(|| async { "ok" }))
        .with_state(state)
}

async fn handle_create_room(State(state): State<SignalState>) -> Json<CreateRoomResponse> {
    let room_code = state.create_room().await;
    let ws_path = format!("/ws/{room_code}");
    Json(CreateRoomResponse { room_code, ws_path })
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
}
