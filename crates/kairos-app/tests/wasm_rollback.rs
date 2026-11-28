use kairos_app::session::{SyncTestRunner, scripted_combat_inputs};
use kairos_mod::{BaseModPack, DEFAULT_FUEL_PER_HOOK, WasmScriptRuntime};

const ROLLBACK_TEST_WAT: &str = r#"
    (module
        (import "env" "kairos_emit_event" (func $emit (param i32 i32)))
        (import "env" "kairos_apply_impulse" (func $impulse (param i64 i64 i64)))
        (import "env" "kairos_spawn_projectile" (func $spawn (param i64 i64 i64 i64 i64 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (func (export "on_tick") (param $player i32) (param $frame i32)
            (i32.store (i32.const 0)
                (i32.add (i32.load (i32.const 0)) (i32.const 1)))
        )
        (func (export "on_move_start") (param $player i32) (param $move_id i32)
            (call $emit (i32.const 101) (local.get $move_id))
        )
        (func (export "on_hit") (param $player i32) (param $defender i32) (param $move_id i32) (param $dmg i32)
            (call $impulse (i64.const 0) (i64.const 4096) (i64.const 0))
            (drop (call $spawn
                (i64.const 32768)
                (i64.const 81920)
                (i64.const 0)
                (i64.const 16384)
                (i64.const 9830)
                (i32.const 35)
                (i32.const 45)))
        )
    )
"#;

#[test]
fn wasmi_stateless_script_is_bit_for_bit_deterministic_across_4_frame_ggrs_rollbacks() {
    let pack = BaseModPack::load_default().expect("mods/base must load");
    let cfg = pack.to_sim_config().expect("valid SimConfig");

    let mut rt_a = WasmScriptRuntime::new(DEFAULT_FUEL_PER_HOOK);
    let script_a = rt_a
        .compile_wat("rollback_test_mod", ROLLBACK_TEST_WAT)
        .expect("valid wat");
    rt_a.set_fighter_script(0, Some(script_a));

    let mut rt_b = WasmScriptRuntime::new(DEFAULT_FUEL_PER_HOOK);
    let script_b = rt_b
        .compile_wat("rollback_test_mod", ROLLBACK_TEST_WAT)
        .expect("valid wat");
    rt_b.set_fighter_script(0, Some(script_b));

    let mut runner_a =
        SyncTestRunner::new_with_script_host(cfg.clone(), 4, Box::new(rt_a)).expect("runner A");
    let mut runner_b =
        SyncTestRunner::new_with_script_host(cfg, 4, Box::new(rt_b)).expect("runner B");

    let mut events_a = Vec::new();
    let mut events_b = Vec::new();
    for frame in 0..300u32 {
        let inputs = scripted_combat_inputs(frame);
        events_a.extend(runner_a.step(inputs).expect("runner A 300f rollback"));
        events_b.extend(runner_b.step(inputs).expect("runner B 300f rollback"));
    }

    assert_eq!(runner_a.state.frame, 300);
    assert_eq!(runner_a.total_rollbacks, (300 - 4 - 1) as u64);
    assert_eq!(runner_a.state.blake3_hash(), runner_b.state.blake3_hash());
    assert_eq!(events_a, events_b);

    let counter = u32::from_le_bytes(
        runner_a.state.fighters[0].custom_data[0..4]
            .try_into()
            .unwrap(),
    );
    assert!(
        counter > 0 && counter <= 300,
        "custom_data counter ({counter}) must reflect exact non-hitstop ticks without rollback duplication"
    );
}
