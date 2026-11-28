# Fighter Stats (`stats.toml`)

Every fighter has a `stats.toml` file defining health, competitive gauges, 360° movement physics, dashes, dodges, and 3D collision capsules.

> **Important:** All fractional values MUST be quoted strings representing fixed-point `I48F16` decimals (e.g. `"0.095"`).

## Fields

| Field | Type | Meaning |
| :--- | :--- | :--- |
| `fighter_id` | `string` | Unique fighter key (matches `fighters/<id>/` and `locales/*.toml`). |
| `display_name` | `string` | Fallback display name. |
| `max_hp` | `i32` | Starting and maximum health points. |
| `max_stamina` | `i32` | Maximum stamina pool (used by Dash, Dodge, Substitution, and Specials). |
| `stamina_regen_per_frame` | `i32` | Stamina recovered per neutral/guard frame at 60 Hz. |
| `max_guard_gauge` | `i32` | Maximum guard shield durability before `GuardBreak`. |
| `guard_regen_per_frame` | `i32` | Guard gauge recovered per non-blocking frame. |
| `guard_break_stun_frames` | `u16` | Punishable stun duration when guard gauge reaches `0`. |
| `run_speed` | `Fix` | 360° ground run speed (meters/frame). |
| `jump_velocity` | `Fix` | Initial upward Y velocity on jump. |
| `gravity` | `Fix` | Downward Y acceleration per airborne frame. |
| `air_drift_accel` | `Fix` | Horizontal air steering acceleration per frame. |
| `max_air_horizontal_speed` | `Fix` | Cap on horizontal speed in mid-air. |
| `dash_speed` | `Fix` | Burst speed during directional/homing dash. |
| `dash_duration_frames` | `u16` | Total dash duration. |
| `dash_cancel_frame` | `u16` | Earliest frame where dash can cancel into attack, jump, guard, or dodge. |
| `dash_stamina_cost` | `i32` | Stamina consumed when starting a dash. |
| `dodge_duration_frames` | `u16` | Total dodge animation duration. |
| `dodge_invuln_frames` | `u16` | Invulnerability window at start of dodge (recovery frames remain punishable). |
| `dodge_speed` | `Fix` | Lateral displacement speed during dodge. |
| `dodge_stamina_cost` | `i32` | Stamina cost for neutral/guard dodge. |
| `substitution_stamina_cost` | `i32` | High stamina cost to escape `Hitstun` behind the opponent. |
| `pushbox_radius` / `pushbox_height` | `Fix` | 3D character separation capsule dimensions. |
| `hurtbox_radius` / `hurtbox_bottom_y` / `hurtbox_top_y` | `Fix` | 3D vulnerable hurtbox capsule dimensions. |
