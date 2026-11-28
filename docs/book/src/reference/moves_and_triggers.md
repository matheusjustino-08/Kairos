# Moves (`moves/*.toml`) & Declarative Triggers (`triggers.toml`)

## Move Schema (`moves/<id>.toml`)

- `id`: Unique move ID (matches clip name in `model.glb` / `baked_motion.bin`).
- `kind`: `"Melee"` or `"Projectile"`.
- `air_ok`: `bool` — whether the move may execute while airborne.
- `tracking_frames`: `u16` — initial frames that re-align `facing` toward the opponent before locking direction so timely side-evades beat attacks cleanly.
- `cancel_into_dash_on_hit`: `bool` — allows dash-cancel after connecting.
- `startup_frames`, `active_frames`, `recovery_frames`: 60 Hz frame timings (`active_frames >= 1`).
- `damage`, `chip_damage`, `guard_damage`, `stamina_cost`: integer combat values.
- `hitstop_frames`, `hitstun_frames`, `blockstun_frames`: freeze & stun durations.
- `pushback_on_hit`, `pushback_on_block`, `launch_vel_y`: fixed-point `I48F16` displacement/launch.
- `[hitbox_a]`, `[hitbox_b]`, `hitbox_radius`: local-space 3D melee capsule (`+X` forward, `+Y` up, `+Z` right).
- `projectile_speed`, `projectile_radius`, `projectile_lifetime_frames`, `[projectile_spawn_offset]`: 3D projectile config.

## Declarative Trigger Table (`triggers.toml`)

Each `[[triggers]]` entry binds an input button + fighter state context to a `move_id`:

```toml
[[triggers]]
button = "Light"       # "Light" | "Projectile" | "GuardBreak"
context = "Combo"      # "Any" | "Ground" | "Air" | "Dash" | "Combo"
move_id = "cross_slash"
from_move = "jab"      # Optional: only required for "Combo" chains
priority = 30          # Higher priority evaluated first
```

### Evaluation Order
1. Exact context matches (`Combo` on hit-connect, `Dash` after `dash_cancel_frame`, `Ground`, or `Air`) are checked first in descending `priority` order.
2. General fallbacks (`Any`, or `Ground`/`Air` during `Dash`) are checked only if no exact-context trigger matched.
3. The input buffer is consumed only if the selected move satisfies `air_ok` and `stamina_cost`.
