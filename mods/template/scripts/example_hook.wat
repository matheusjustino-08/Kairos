;; KAIROS Stateless WASM Hook Example (WebAssembly Text Format)
;; Rules:
;; 1. Zero persistent globals/heap between ticks: all custom per-fighter state lives in
;;    linear memory bytes [0..4096], automatically copied from/to GameState.fighters[p].custom_data.
;; 2. Bounded by deterministic fuel metering (default 50,000 fuel per hook).
;; 3. Fixed-point I48F16 values cross the ABI as raw 64-bit integers (1.0 == 65536).

(module
    ;; Host imports from kairos-mod::wasm
    (import "env" "kairos_emit_event" (func $emit (param i32 i32)))
    (import "env" "kairos_apply_impulse" (func $impulse (param i64 i64 i64)))

    ;; Required 1-page (64 KiB) linear memory holding custom_data at offset 0..4096
    (memory (export "memory") 1)

    ;; Called every simulation frame (outside hitstop)
    ;; Increments a persistent rollback-safe u32 counter at custom_data[0..4]
    (func (export "on_tick") (param $player i32) (param $frame i32)
        (i32.store
            (i32.const 0)
            (i32.add (i32.load (i32.const 0)) (i32.const 1))
        )
    )

    ;; Called when a move begins; emits custom event code 500 with move_id payload
    (func (export "on_move_start") (param $player i32) (param $move_id i32)
        (call $emit (i32.const 500) (local.get $move_id))
    )

    ;; Called on unblocked hit; grants a tiny deterministic hop (+0.0625m/frame = 4096 raw bits)
    (func (export "on_hit") (param $player i32) (param $defender i32) (param $move_id i32) (param $damage i32)
        (call $impulse (i64.const 0) (i64.const 4096) (i64.const 0))
    )
)
