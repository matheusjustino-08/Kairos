# Stateless WASM API (`wasmi`) & Fuel Metering

KAIROS executes custom `.wasm` / `.wat` character logic via `wasmi` with **strict fuel metering** and **zero persistent VM state**.

## Rollback-Safe Stateless Execution

Between hooks (`on_tick`, `on_move_start`, `on_hit`), the WASM instance is discarded completely:
1. A fresh `Store` is created with `fuel = 50,000` (configurable via `DEFAULT_FUEL_PER_HOOK`).
2. The fighter's `custom_data: [u8; 4096]` slice from `GameState` is copied into WASM linear `"memory"` at offset `0`.
3. The exported hook function is invoked.
4. On success, bytes `[0..4096]` are copied back into `GameState.fighters[p].custom_data` and queued host commands are applied deterministically.
5. On `TrapCode::OutOfFuel` or any trap, the script is aborted cleanly with a diagnostic identifying `mod_id` and `hook` — **no engine panic, no state corruption**.

## Exported Hooks (Optional per Module)

- `on_tick(player: i32, frame: i32)`
- `on_move_start(player: i32, move_id: i32)`
- `on_hit(player: i32, defender: i32, move_id: i32, damage: i32)`
- `(memory (export "memory") 1)` — required 1-page memory containing `custom_data`.

## Host Functions (`"env"` module)

All positions, velocities, and offsets use raw **`I48F16` signed 64-bit bits** (`1.0 == 65536`).

| Import Name | Signature | Description |
| :--- | :--- | :--- |
| `kairos_get_frame` | `() -> i32` | Current simulation frame. |
| `kairos_get_pos_x` / `_y` / `_z` | `(player: i32) -> i64` | Fighter position axis in `I48F16` bits. |
| `kairos_get_hp` | `(player: i32) -> i32` | Fighter current HP. |
| `kairos_get_stamina` | `(player: i32) -> i32` | Fighter current Stamina. |
| `kairos_get_guard` | `(player: i32) -> i32` | Fighter current Guard Gauge. |
| `kairos_apply_impulse` | `(vx: i64, vy: i64, vz: i64)` | Adds fixed-point velocity impulse to local fighter. |
| `kairos_spawn_projectile` | `(ox: i64, oy: i64, oz: i64, speed: i64, radius: i64, damage: i32, lifetime: i32) -> i32` | Spawns deterministic 3D projectile. |
| `kairos_emit_event` | `(code: i32, payload: i32)` | Emits `SimEventKind::ModCustom` (deduplicated across rollbacks). |
