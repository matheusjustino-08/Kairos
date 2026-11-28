use kairos_app::session::{SyncTestRunner, scripted_combat_inputs};
use kairos_mod::BaseModPack;

#[test]
fn ggrs_synctest_1200_frames_zero_desyncs_with_4_frame_rollback() {
    let pack = BaseModPack::load_default().expect("mods/base must load");
    let cfg = pack.to_sim_config().expect("arena must validate");
    assert!(
        cfg.moves[0].root_motion_len > 0,
        "baked 60Hz Root Motion must be loaded into SimMoveData"
    );

    let mut runner_a =
        SyncTestRunner::new(cfg.clone(), 4).expect("SyncTestSession creation must succeed");
    let mut runner_b =
        SyncTestRunner::new(cfg, 4).expect("second SyncTestSession creation must succeed");

    let mut events_a = Vec::new();
    let mut events_b = Vec::new();

    for frame in 0..1200u32 {
        let inputs = scripted_combat_inputs(frame);
        events_a.extend(
            runner_a
                .step(inputs)
                .expect("SyncTestSession A must finish 1200 frames with zero desyncs"),
        );
        events_b.extend(
            runner_b
                .step(inputs)
                .expect("SyncTestSession B must finish 1200 frames with zero desyncs"),
        );
    }

    assert_eq!(runner_a.state.frame, 1200);
    assert_eq!(
        runner_a.total_rollbacks,
        (1200 - 4 - 1) as u64,
        "expected 1 rollback reload per frame after check_distance=4 warmup, got {}",
        runner_a.total_rollbacks
    );

    // Deduplicated unique event count must match the simulation's total emitted event counter.
    assert_eq!(
        runner_a.total_unique_events,
        runner_a.state.events.total_emitted() as u64,
        "rollback re-simulation must not duplicate SimEvents"
    );
    assert_eq!(events_a, events_b);
    assert_eq!(runner_a.state.blake3_hash(), runner_b.state.blake3_hash());
}
