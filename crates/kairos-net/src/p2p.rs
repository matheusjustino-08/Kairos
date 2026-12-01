use std::collections::VecDeque;
use std::time::{Duration, Instant};

use ggrs::{DesyncDetection, GgrsEvent, GgrsRequest, P2PSession, PlayerType, SessionBuilder};
use kairos_sim::{GameState, RawInput, SimConfig, SimEvent, SimEventKind};
use matchbox_socket::{PeerId, PeerState, RtcIceServerConfig, WebRtcSocket, WebRtcSocketBuilder};

use crate::NetError;
use crate::handshake::{
    ENGINE_PROTOCOL_VERSION, HandshakePacket, LogicModEntry, decode_handshake_packet,
    encode_handshake_packet, verify_handshake,
};

pub struct KairosOnlineGgrsConfig;

impl ggrs::Config for KairosOnlineGgrsConfig {
    type Input = RawInput;
    type InputPredictor = ggrs::PredictRepeatLast;
    type State = GameState;
    type Address = PeerId;
}

const CHANNEL_RELIABLE_HANDSHAKE: usize = 0;
const CHANNEL_UNRELIABLE_GGRS: usize = 1;
const EVENT_DEDUP_CAPACITY: usize = 256;

/// Anti-cheat visual lock: debug overlays (capsules, hurtboxes, hitbox gizmos, frame data)
/// are hard-disabled whenever an online session is active.
#[inline]
pub const fn is_online_anticheat_locked(online_active: bool) -> bool {
    online_active
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct NetMetrics {
    pub ping_ms: u32,
    pub jitter_ms: f32,
    prev_rtt_ms: Option<f32>,
}

impl NetMetrics {
    /// Updates ping & smoothed RFC 3550 jitter from a newly measured RTT sample in milliseconds.
    pub fn record_rtt(&mut self, rtt_ms: f32) {
        let clamped = rtt_ms.max(0.0);
        self.ping_ms = clamped.round() as u32;
        if let Some(prev) = self.prev_rtt_ms {
            let delta = (clamped - prev).abs();
            self.jitter_ms += (delta - self.jitter_ms) / 16.0;
        }
        self.prev_rtt_ms = Some(clamped);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlinePhase {
    Idle,
    WaitingPeer { room_code: String },
    Handshaking { room_code: String },
    Running { local_player: usize },
    Failed(NetError),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DesyncNotice {
    pub frame: i32,
    pub local_checksum: u128,
    pub remote_checksum: u128,
}

pub struct OnlineSessionManager {
    pub phase: OnlinePhase,
    pub metrics: NetMetrics,
    pub state: GameState,
    pub cfg: SimConfig,
    pub logic_hash: [u8; 32],
    pub logic_mods: Vec<LogicModEntry>,
    pub detected_desync: Option<DesyncNotice>,
    pub recorded_inputs: Vec<[u32; 2]>,
    socket: Option<WebRtcSocket>,
    p2p_session: Option<P2PSession<KairosOnlineGgrsConfig>>,
    remote_peer: Option<PeerId>,
    remote_handle: Option<usize>,
    local_handle: usize,
    sent_hello: bool,
    remote_hello: Option<HandshakePacket>,
    start_instant: Instant,
    last_ping_sent: Instant,
    ping_seq: u64,
    seen_events: VecDeque<(u32, u32, SimEventKind)>,
}

impl OnlineSessionManager {
    pub fn new(
        cfg: SimConfig,
        seed: u64,
        logic_hash: [u8; 32],
        logic_mods: Vec<LogicModEntry>,
    ) -> Self {
        Self {
            phase: OnlinePhase::Idle,
            metrics: NetMetrics::default(),
            state: GameState::new_with_seed(&cfg, seed),
            cfg,
            logic_hash,
            logic_mods,
            detected_desync: None,
            recorded_inputs: Vec::new(),
            socket: None,
            p2p_session: None,
            remote_peer: None,
            remote_handle: None,
            local_handle: 0,
            sent_hello: false,
            remote_hello: None,
            start_instant: Instant::now(),
            last_ping_sent: Instant::now(),
            ping_seq: 0,
            seen_events: VecDeque::with_capacity(EVENT_DEDUP_CAPACITY),
        }
    }

    pub fn is_active(&self) -> bool {
        !matches!(self.phase, OnlinePhase::Idle | OnlinePhase::Failed(_))
    }

    pub fn local_player_index(&self) -> usize {
        match self.phase {
            OnlinePhase::Running { local_player } => local_player,
            _ => 0,
        }
    }

    pub fn connect(&mut self, ws_base_url: &str, room_code: &str, seed: u64) {
        let resolved = crate::ice::NetworkIceConfig::default().with_env_overrides();
        self.connect_with_ice_servers(
            ws_base_url,
            room_code,
            seed,
            Some(resolved.to_rtc_ice_config()),
        );
    }

    pub fn connect_with_network_config(
        &mut self,
        room_code: &str,
        seed: u64,
        net_cfg: &crate::ice::NetworkIceConfig,
    ) {
        let resolved = net_cfg.with_env_overrides();
        self.connect_with_ice_servers(
            &resolved.signaling_url,
            room_code,
            seed,
            Some(resolved.to_rtc_ice_config()),
        );
    }

    pub fn connect_with_ice_servers(
        &mut self,
        ws_base_url: &str,
        room_code: &str,
        seed: u64,
        ice_servers: Option<RtcIceServerConfig>,
    ) {
        let clean_base = ws_base_url.trim_end_matches('/');
        let normalized_code = room_code.trim().to_ascii_uppercase();
        let room_url = format!("{clean_base}/ws/{normalized_code}");

        let mut builder = WebRtcSocketBuilder::new(room_url);
        if let Some(ice) = ice_servers {
            builder = builder.ice_server(ice);
        }
        let (socket, loop_fut) = builder
            .add_reliable_channel()
            .add_unreliable_channel()
            .build();

        std::thread::spawn(move || {
            let _ = futures::executor::block_on(loop_fut);
        });

        self.socket = Some(socket);
        self.p2p_session = None;
        self.remote_peer = None;
        self.remote_handle = None;
        self.sent_hello = false;
        self.remote_hello = None;
        self.detected_desync = None;
        self.recorded_inputs.clear();
        self.state = GameState::new_with_seed(&self.cfg, seed);
        self.seen_events.clear();
        self.metrics = NetMetrics::default();
        self.start_instant = Instant::now();
        self.last_ping_sent = Instant::now();
        self.phase = OnlinePhase::WaitingPeer {
            room_code: normalized_code,
        };
    }

    pub fn disconnect(&mut self) {
        self.socket = None;
        self.p2p_session = None;
        self.remote_peer = None;
        self.remote_handle = None;
        self.phase = OnlinePhase::Idle;
    }

    /// Polls signaling/WebRTC socket events, drives BLAKE3 Logic-Mod handshake on Channel 0,
    /// and advances P2P GGRS rollback when running.
    pub fn poll_and_step(&mut self, local_input: RawInput) -> Vec<SimEvent> {
        let mut emitted = Vec::new();
        self.poll_channel0_handshake();

        if let Some(session) = &mut self.p2p_session {
            session.poll_remote_clients();

            if let Some(r_handle) = self.remote_handle
                && let Ok(stats) = session.network_stats(r_handle)
                && stats.ping > 0
            {
                self.metrics.record_rtt(stats.ping as f32);
            }

            for evt in session.events() {
                if let GgrsEvent::DesyncDetected {
                    frame,
                    local_checksum,
                    remote_checksum,
                    ..
                } = evt
                {
                    self.detected_desync = Some(DesyncNotice {
                        frame,
                        local_checksum,
                        remote_checksum,
                    });
                }
            }

            if session.current_state() != ggrs::SessionState::Running {
                return emitted;
            }

            if let Err(err) = session.add_local_input(self.local_handle, local_input) {
                if !matches!(err, ggrs::GgrsError::NotSynchronized) {
                    self.phase = OnlinePhase::Failed(NetError::Ggrs(err.to_string()));
                }
                return emitted;
            }

            match session.advance_frame() {
                Ok(requests) => {
                    for request in requests {
                        match request {
                            GgrsRequest::SaveGameState { cell, frame } => {
                                let checksum = self.state.blake3_checksum_u128();
                                cell.save(frame, Some(self.state.clone()), Some(checksum));
                            }
                            GgrsRequest::LoadGameState { cell, .. } => {
                                if let Some(loaded) = cell.load() {
                                    self.state = loaded;
                                }
                            }
                            GgrsRequest::AdvanceFrame { inputs } => {
                                let target_event_frame = self.state.frame;
                                let pair = [inputs[0].0, inputs[1].0];
                                let raw_pair = [pair[0].0, pair[1].0];
                                let idx = target_event_frame as usize;
                                if idx < self.recorded_inputs.len() {
                                    self.recorded_inputs[idx] = raw_pair;
                                } else if idx == self.recorded_inputs.len() {
                                    self.recorded_inputs.push(raw_pair);
                                }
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
                                        emitted.push(evt);
                                    }
                                }
                            }
                        }
                    }
                }
                Err(ggrs::GgrsError::PredictionThreshold | ggrs::GgrsError::NotSynchronized) => {
                    // Wait cleanly during initial sync or remote packet delay.
                }
                Err(err) => {
                    self.phase = OnlinePhase::Failed(NetError::Ggrs(err.to_string()));
                }
            }
        }

        emitted
    }

    fn poll_channel0_handshake(&mut self) {
        let Some(socket) = &mut self.socket else {
            return;
        };

        for (peer, peer_state) in socket.update_peers() {
            if matches!(peer_state, PeerState::Connected) {
                self.remote_peer = Some(peer);
                if let OnlinePhase::WaitingPeer { room_code } = &self.phase {
                    self.phase = OnlinePhase::Handshaking {
                        room_code: room_code.clone(),
                    };
                }
            } else if matches!(peer_state, PeerState::Disconnected) {
                self.phase = OnlinePhase::Failed(NetError::Socket("remote peer disconnected".into()));
                self.p2p_session = None;
                return;
            }
        }

        let local_hello = HandshakePacket::Hello {
            engine_version: ENGINE_PROTOCOL_VERSION.to_owned(),
            mod_api_version: 1,
            logic_hash: self.logic_hash,
            logic_mods: self.logic_mods.clone(),
        };

        if let Some(remote_id) = self.remote_peer {
            if !self.sent_hello
                && let Ok(bytes) = encode_handshake_packet(&local_hello)
            {
                socket
                    .channel_mut(CHANNEL_RELIABLE_HANDSHAKE)
                    .send(bytes.into(), remote_id);
                self.sent_hello = true;
            }

            // Periodic RTT Ping over Channel 0
            if self.last_ping_sent.elapsed() >= Duration::from_millis(500) {
                self.last_ping_sent = Instant::now();
                self.ping_seq = self.ping_seq.wrapping_add(1);
                let sent_ms = self.start_instant.elapsed().as_millis() as u64;
                if let Ok(bytes) = encode_handshake_packet(&HandshakePacket::Ping {
                    seq: self.ping_seq,
                    sent_ms,
                }) {
                    socket
                        .channel_mut(CHANNEL_RELIABLE_HANDSHAKE)
                        .send(bytes.into(), remote_id);
                }
            }

            let incoming = socket
                .channel_mut(CHANNEL_RELIABLE_HANDSHAKE)
                .receive();
            for (sender, payload) in incoming {
                if sender != remote_id {
                    continue;
                }
                match decode_handshake_packet(&payload) {
                    Ok(pkt @ HandshakePacket::Hello { .. }) => {
                        self.remote_hello = Some(pkt);
                    }
                    Ok(HandshakePacket::Ping { seq, sent_ms }) => {
                        if let Ok(pong) = encode_handshake_packet(&HandshakePacket::Pong { seq, sent_ms })
                        {
                            socket
                                .channel_mut(CHANNEL_RELIABLE_HANDSHAKE)
                                .send(pong.into(), sender);
                        }
                    }
                    Ok(HandshakePacket::Pong { sent_ms, .. }) => {
                        let now_ms = self.start_instant.elapsed().as_millis() as u64;
                        let rtt = now_ms.saturating_sub(sent_ms) as f32;
                        self.metrics.record_rtt(rtt);
                    }
                    Err(e) => {
                        self.phase = OnlinePhase::Failed(e);
                        return;
                    }
                }
            }
        }

        // Verify BLAKE3 Logic-Mod Handshake before booting GGRS P2PSession.
        if self.p2p_session.is_none()
            && let Some(ref remote) = self.remote_hello
            && let Some(socket) = &mut self.socket
        {
            if let Err(err) = verify_handshake(&local_hello, remote) {
                self.phase = OnlinePhase::Failed(err);
                return;
            }

            let players = socket.players();
            if players.len() < 2 {
                return;
            }

            let mut local_idx = 0usize;
            let mut remote_idx = None;
            let mut builder = SessionBuilder::<KairosOnlineGgrsConfig>::new()
                .with_num_players(2)
                .expect("2 players valid")
                .with_fps(60)
                .expect("60 fps valid")
                .with_input_delay(2)
                .with_max_prediction_window(8)
                .with_desync_detection_mode(DesyncDetection::On { interval: 30 });

            for (handle, pt) in players.iter().enumerate() {
                match pt {
                    PlayerType::Local => {
                        local_idx = handle;
                        builder = builder.add_player(PlayerType::Local, handle).unwrap();
                    }
                    PlayerType::Remote(peer_id) => {
                        remote_idx = Some(handle);
                        builder = builder
                            .add_player(PlayerType::Remote(*peer_id), handle)
                            .unwrap();
                    }
                    PlayerType::Spectator(peer_id) => {
                        builder = builder
                            .add_player(PlayerType::Spectator(*peer_id), handle)
                            .unwrap();
                    }
                }
            }

            match socket.take_channel(CHANNEL_UNRELIABLE_GGRS) {
                Ok(ggrs_channel) => match builder.start_p2p_session(ggrs_channel) {
                    Ok(session) => {
                        self.local_handle = local_idx;
                        self.remote_handle = remote_idx;
                        self.p2p_session = Some(session);
                        self.phase = OnlinePhase::Running {
                            local_player: local_idx,
                        };
                    }
                    Err(err) => {
                        self.phase = OnlinePhase::Failed(NetError::Ggrs(err.to_string()));
                    }
                },
                Err(err) => {
                    self.phase = OnlinePhase::Failed(NetError::Socket(err.to_string()));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handshake::compute_logic_mods_hash;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_tmp(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        std::env::temp_dir().join(format!("{name}_{nanos}"))
    }

    #[test]
    fn logic_mods_affect_blake3_hash_while_cosmetic_mods_and_locales_do_not() {
        let root = unique_tmp("kairos_net_mods");
        let logic_dir = root.join("logic_mod");
        let cosmetic_dir = root.join("cosmetic_mod");
        fs::create_dir_all(logic_dir.join("moves")).unwrap();
        fs::create_dir_all(logic_dir.join("locales")).unwrap();
        fs::create_dir_all(&cosmetic_dir).unwrap();

        fs::write(
            logic_dir.join("manifest.toml"),
            "id = \"base\"\nname = \"Base\"\nversion = \"0.1.0\"\nmod_api = 1\npriority = 0\ntype = \"logic\"\n",
        )
        .unwrap();
        fs::write(logic_dir.join("stats.toml"), "max_hp = 1000\n").unwrap();
        fs::write(logic_dir.join("locales").join("pt-BR.toml"), "name = \"Base\"\n").unwrap();

        fs::write(
            cosmetic_dir.join("manifest.toml"),
            "id = \"neon_skin\"\nname = \"Neon\"\nversion = \"1.0.0\"\nmod_api = 1\npriority = 10\ntype = \"cosmetic\"\n",
        )
        .unwrap();
        fs::write(cosmetic_dir.join("stats.toml"), "ignored = true\n").unwrap();

        let (hash_logic_only, entries_a) = compute_logic_mods_hash(&[&logic_dir]).unwrap();
        let (hash_with_cosmetic, entries_b) =
            compute_logic_mods_hash(&[&logic_dir, &cosmetic_dir]).unwrap();
        assert_eq!(hash_logic_only, hash_with_cosmetic);
        assert_eq!(entries_a, entries_b);
        assert_eq!(entries_a.len(), 1);

        // Editing client-only locales inside a Logic Mod does not alter the BLAKE3 hash.
        fs::write(
            logic_dir.join("locales").join("pt-BR.toml"),
            "name = \"Traducao Local Diferente\"\n",
        )
        .unwrap();
        let (hash_after_locale, _) = compute_logic_mods_hash(&[&logic_dir]).unwrap();
        assert_eq!(hash_logic_only, hash_after_locale);

        // Editing local/cosmetic config files (visuals.toml, settings.toml, controls.toml)
        // or visual meshes/anim_map.toml must never alter the deterministic BLAKE3 logic hash.
        fs::write(
            logic_dir.join("visuals.toml"),
            "outline_thickness = 0.06\ncel_bands = 5\nfilter_preset = \"comic_halftone\"\n",
        )
        .unwrap();
        fs::write(logic_dir.join("settings.toml"), "quality = \"Low\"\n").unwrap();
        fs::write(logic_dir.join("controls.toml"), "mouse_sensitivity = 2.5\n").unwrap();
        fs::write(logic_dir.join("model.glb"), b"visual-glb-variant-bytes").unwrap();
        fs::write(
            logic_dir.join("anim_map.toml"),
            "[aliases]\n\"Standing Idle\" = \"idle\"\n",
        )
        .unwrap();
        let (hash_after_visuals, _) = compute_logic_mods_hash(&[&logic_dir]).unwrap();
        assert_eq!(hash_logic_only, hash_after_visuals);

        // Editing simulation stats inside a Logic Mod MUST change the BLAKE3 hash.
        fs::write(logic_dir.join("stats.toml"), "max_hp = 1200\n").unwrap();
        let (hash_after_logic_edit, _) = compute_logic_mods_hash(&[&logic_dir]).unwrap();
        assert_ne!(hash_logic_only, hash_after_logic_edit);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn handshake_packet_postcard_roundtrip_and_mismatch_error() {
        let a = HandshakePacket::Hello {
            engine_version: ENGINE_PROTOCOL_VERSION.to_owned(),
            mod_api_version: 1,
            logic_hash: [0xAB; 32],
            logic_mods: vec![LogicModEntry {
                id: "base".into(),
                version: "0.1.0".into(),
                priority: 0,
                blake3_hash: [0xCD; 32],
            }],
        };
        let bytes = encode_handshake_packet(&a).expect("encode handshake");
        let decoded = decode_handshake_packet(&bytes).expect("decode handshake");
        assert_eq!(a, decoded);
        assert!(verify_handshake(&a, &decoded).is_ok());

        let b = HandshakePacket::Hello {
            engine_version: ENGINE_PROTOCOL_VERSION.to_owned(),
            mod_api_version: 1,
            logic_hash: [0x11; 32],
            logic_mods: vec![],
        };
        let err = verify_handshake(&a, &b).unwrap_err();
        assert!(matches!(err, NetError::ModMismatch { .. }));
    }

    #[test]
    fn net_metrics_computes_rfc3550_jitter_and_anticheat_visual_lock() {
        let mut metrics = NetMetrics::default();
        metrics.record_rtt(20.0);
        metrics.record_rtt(36.0);
        assert_eq!(metrics.ping_ms, 36);
        assert!((metrics.jitter_ms - 1.0).abs() < 1e-4);

        assert!(is_online_anticheat_locked(true));
        assert!(!is_online_anticheat_locked(false));
    }
}
