use std::net::SocketAddr;
use std::time::{Duration, Instant};

use kairos_mod::BaseModPack;
use kairos_net::{
    NetError, OnlinePhase, OnlineSessionManager, compute_logic_mods_hash,
};
use kairos_sim::{GameState, RawInput};
use matchbox_socket::RtcIceServerConfig;

async fn spawn_ephemeral_signaling_server() -> (SocketAddr, tokio::task::JoinHandle<()>, kairos_signal::SignalState) {
    let state = kairos_signal::SignalState::new();
    let router = kairos_signal::build_router(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral signaling port");
    let addr = listener.local_addr().expect("local_addr");
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    (addr, handle, state)
}

fn scripted_loopback_input(frame: u32, player: usize) -> RawInput {
    match (player, frame % 30) {
        (0, 0..=8) => RawInput(RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT),
        (0, 10) => RawInput(RawInput::DASH),
        (0, 15) => RawInput(RawInput::ATTACK_LIGHT),
        (0, 22) => RawInput(RawInput::ATTACK_PROJECTILE),
        (1, 0..=6) => RawInput(RawInput::MOVE_LEFT),
        (1, 12..=18) => RawInput(RawInput::GUARD),
        (1, 24) => RawInput(RawInput::DODGE),
        _ => RawInput::NONE,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webrtc_loopback_handshake_and_input_sync_zero_desyncs() {
    let pack = BaseModPack::load_default().expect("mods/base must load");
    let cfg = pack.to_sim_config().expect("valid SimConfig");
    let (logic_hash, logic_mods) =
        compute_logic_mods_hash(&[pack.root_dir.as_path()]).expect("logic hash");

    let (addr, server_task, signal_state) = spawn_ephemeral_signaling_server().await;
    let room_code = signal_state.create_room().await;
    let ws_url = format!("ws://{addr}");
    let seed = 0x5745_4252_5443_0001u64;

    let mut p1 = OnlineSessionManager::new(cfg.clone(), seed, logic_hash, logic_mods.clone());
    let mut p2 = OnlineSessionManager::new(cfg.clone(), seed, logic_hash, logic_mods);

    let loopback_ice = RtcIceServerConfig {
        urls: Vec::new(),
        username: None,
        credential: None,
    };

    p1.connect_with_ice_servers(&ws_url, &room_code, seed, Some(loopback_ice.clone()));
    // Slight stagger ensures deterministic Offerer/Answerer ordering on localhost signaling.
    tokio::time::sleep(Duration::from_millis(50)).await;
    p2.connect_with_ice_servers(&ws_url, &room_code, seed, Some(loopback_ice));

    let deadline = Instant::now() + Duration::from_secs(20);
    let mut handshake_completed = false;

    while Instant::now() < deadline {
        let f1 = p1.state.frame;
        let f2 = p2.state.frame;
        p1.poll_and_step(scripted_loopback_input(f1, 0));
        p2.poll_and_step(scripted_loopback_input(f2, 1));

        if let OnlinePhase::Failed(err) = &p1.phase {
            panic!("P1 failed unexpectedly: {err}");
        }
        if let OnlinePhase::Failed(err) = &p2.phase {
            panic!("P2 failed unexpectedly: {err}");
        }

        if matches!(p1.phase, OnlinePhase::Running { .. })
            && matches!(p2.phase, OnlinePhase::Running { .. })
        {
            handshake_completed = true;
        }

        if handshake_completed && p1.state.frame >= 90 && p2.state.frame >= 90 {
            break;
        }

        tokio::time::sleep(Duration::from_millis(8)).await;
    }

    assert!(
        handshake_completed,
        "WebRTC loopback handshake did not reach Running phase in time (p1={:?}, p2={:?})",
        p1.phase, p2.phase
    );
    assert_ne!(
        p1.local_player_index(),
        p2.local_player_index(),
        "peers must receive complementary local player indices (0 and 1)"
    );
    assert!(p1.state.frame >= 90 && p2.state.frame >= 90);
    assert!(p1.detected_desync.is_none(), "P1 reported GGRS desync: {:?}", p1.detected_desync);
    assert!(p2.detected_desync.is_none(), "P2 reported GGRS desync: {:?}", p2.detected_desync);

    assert!(p1.recorded_inputs.len() >= 60 && p2.recorded_inputs.len() >= 60);
    assert_eq!(
        p1.recorded_inputs[..60],
        p2.recorded_inputs[..60],
        "exchanged inputs over WebRTC/GGRS must match identically on both peers"
    );

    // Re-simulate recorded inputs deterministically and verify identical BLAKE3 state
    let mut replay_a = GameState::new_with_seed(&cfg, seed);
    let mut replay_b = GameState::new_with_seed(&cfg, seed);
    for pair in &p1.recorded_inputs[..60] {
        replay_a.advance_frame(&cfg, [RawInput(pair[0]), RawInput(pair[1])]);
    }
    for pair in &p2.recorded_inputs[..60] {
        replay_b.advance_frame(&cfg, [RawInput(pair[0]), RawInput(pair[1])]);
    }
    assert_eq!(replay_a.blake3_hash(), replay_b.blake3_hash());

    p1.disconnect();
    p2.disconnect();
    server_task.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webrtc_loopback_rejects_mismatched_logic_mod_hash() {
    let pack = BaseModPack::load_default().expect("mods/base must load");
    let cfg = pack.to_sim_config().expect("valid SimConfig");
    let (logic_hash, logic_mods) =
        compute_logic_mods_hash(&[pack.root_dir.as_path()]).expect("logic hash");
    let mut tampered_hash = logic_hash;
    tampered_hash[0] ^= 0xFF;

    let (addr, server_task, signal_state) = spawn_ephemeral_signaling_server().await;
    let room_code = signal_state.create_room().await;
    let ws_url = format!("ws://{addr}");
    let seed = 0x5745_4252_5443_0002u64;

    let mut p1 = OnlineSessionManager::new(cfg.clone(), seed, logic_hash, logic_mods.clone());
    let mut p2 = OnlineSessionManager::new(cfg, seed, tampered_hash, logic_mods);

    let loopback_ice = RtcIceServerConfig {
        urls: Vec::new(),
        username: None,
        credential: None,
    };

    p1.connect_with_ice_servers(&ws_url, &room_code, seed, Some(loopback_ice.clone()));
    tokio::time::sleep(Duration::from_millis(50)).await;
    p2.connect_with_ice_servers(&ws_url, &room_code, seed, Some(loopback_ice));

    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        p1.poll_and_step(RawInput::NONE);
        p2.poll_and_step(RawInput::NONE);
        if matches!(p1.phase, OnlinePhase::Failed(NetError::ModMismatch { .. }))
            && matches!(p2.phase, OnlinePhase::Failed(NetError::ModMismatch { .. }))
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    assert!(
        matches!(p1.phase, OnlinePhase::Failed(NetError::ModMismatch { .. })),
        "expected P1 ModMismatch failure, got {:?}",
        p1.phase
    );
    assert!(
        matches!(p2.phase, OnlinePhase::Failed(NetError::ModMismatch { .. })),
        "expected P2 ModMismatch failure, got {:?}",
        p2.phase
    );

    p1.disconnect();
    p2.disconnect();
    server_task.abort();
}
