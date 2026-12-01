use kairos_mod::BaseModPack;
use kairos_net::{
    LobbyClientMsg as ClientMsg, LobbyServerMsg as ClientServerMsg, SpectatorFrameBatch,
    SpectatorSession, SpectatorSyncStatus,
};
use kairos_signal::{CreateLobbyRequest, LobbyClientMsg, SignalState};
use kairos_sim::{GameState, RawInput};

fn scripted_spectator_input(frame: u32, player: usize) -> RawInput {
    match (player, frame % 36) {
        (0, 0..=8) => RawInput(RawInput::MOVE_FORWARD | RawInput::MOVE_RIGHT),
        (0, 10) => RawInput(RawInput::DASH),
        (0, 15) => RawInput(RawInput::ATTACK_LIGHT),
        (0, 26) => RawInput(RawInput::ATTACK_PROJECTILE),
        (1, 0..=6) => RawInput(RawInput::MOVE_LEFT),
        (1, 13..=19) => RawInput(RawInput::GUARD),
        (1, 28) => RawInput(RawInput::ATTACK_GUARD_BREAK),
        _ => RawInput::NONE,
    }
}

#[tokio::test]
async fn spectator_300_frame_input_relay_matches_players_blake3_hash() {
    let pack = BaseModPack::load_default().expect("mods/base");
    let cfg = pack.to_sim_config_for("kuro", "kaze").expect("cfg");
    let seed = 0x5350_4543_0300_u64;

    let signal = SignalState::new();
    let created = signal
        .create_lobby(CreateLobbyRequest {
            max_players: 8,
            required_logic_hash: String::new(),
            required_mods: Vec::new(),
            max_win_streak: None,
        })
        .await;

    let (_, p1_id, mut _p1_rx) = signal
        .join_lobby(&created.room_code, Some("P1"), false)
        .await
        .expect("p1");
    let (_, _p2_id, mut _p2_rx) = signal
        .join_lobby(&created.room_code, Some("P2"), false)
        .await
        .expect("p2");
    let (_, _spec_id, mut spec_rx) = signal
        .join_lobby(&created.room_code, Some("Spectator"), true)
        .await
        .expect("spectator");
    let _welcome = spec_rx.recv().await.expect("welcome");

    // Simulate 300 frames on P1/P2 side, emitting compact 6-frame batches via kairos-signal
    let mut players_state = GameState::new_with_seed(&cfg, seed);
    let mut batch_inputs = Vec::new();
    let mut batch_start = 0u32;

    for frame in 0..300u32 {
        let inputs = [
            scripted_spectator_input(frame, 0),
            scripted_spectator_input(frame, 1),
        ];
        players_state.advance_frame(&cfg, inputs);
        batch_inputs.push([inputs[0].0, inputs[1].0]);

        if batch_inputs.len() == 6 || frame == 299 {
            let end_frame = players_state.frame;
            let cp = if end_frame % 60 == 0 || frame == 299 {
                Some((end_frame, players_state.blake3_hash()))
            } else {
                None
            };
            let wire_out = serde_json::to_string(&ClientMsg::SpectatorBatch(SpectatorFrameBatch {
                start_frame: batch_start,
                inputs: std::mem::take(&mut batch_inputs),
                state_hash_checkpoint: cp,
            }))
            .expect("serialize SpectatorBatch");
            let server_in: LobbyClientMsg =
                serde_json::from_str(&wire_out).expect("wire compat client -> signal");
            signal
                .handle_lobby_message(&created.room_code, p1_id, server_in)
                .await;
            batch_start = end_frame;
        }
    }

    let mut spectator = SpectatorSession::new(&created.room_code, cfg, seed, 8);
    while let Ok(msg) = spec_rx.try_recv() {
        let wire_in = serde_json::to_string(&msg).expect("serialize LobbyServerMsg");
        if let Ok(ClientServerMsg::SpectatorBatch(batch)) =
            serde_json::from_str::<ClientServerMsg>(&wire_in)
        {
            spectator.push_batch(batch);
        }
    }
    assert_eq!(spectator.buffered_frames(), 300);

    // Step spectator locally across all 300 frames
    for _ in 0..300 {
        assert!(spectator.step_one_frame().is_some());
    }

    assert_eq!(spectator.state.frame, 300);
    assert_eq!(
        spectator.state.blake3_hash(),
        players_state.blake3_hash(),
        "spectator simulation must match active players BLAKE3 hash bit-for-bit after 300 frames"
    );
    assert_eq!(
        spectator.status,
        SpectatorSyncStatus::Synced {
            last_verified_frame: 300
        }
    );
}
