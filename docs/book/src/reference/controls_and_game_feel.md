# Controls, Camera & Game Feel (v1.0)

KAIROS v1.0 uses a streamlined, tournament-calibrated Mouse + Keyboard layout alongside full Gamepad support. All bindings are customizable in `controls.toml` and in the in-game Settings menu.

## Streamlined Default Controls

| Action | Default Binding | Notes |
|---|---|---|
| Move 360° | `WASD` | Fast acceleration (3–4f) and crisp stop (2–3f) |
| Camera Look / Soft Lock-On Offset | `Mouse` | `±40°` yaw / `±12°` pitch offset in Soft Lock-On; auto-decays after `1.0s` idle |
| Attack / 3-Hit Combo | `LMB` | Chains `Hit 1 -> Hit 2 -> Hit 3` cleanly through active + 8f recovery |
| Guard / Perfect Parry | `RMB` | Raises frame 1 outside recovery; **Perfect Parry** triggers on 5f impact window |
| Snap-Step Dash | `Shift` | Directional burst (`12–16f`), max **1 air Snap-Step per jump** (zero height gain) |
| Jump | `Space` | Resets `air_dashes_used` only upon touching ground (`pos.y == 0`) |
| Heavy / Guard Break | `F` | High-posture breaker / finisher |
| Signature Special | `E` | Fighter signature move (e.g. Kuro projectile / Kaze lunge) |
| Kairós Cancel | `Q` | Universal Offensive / Defensive Guard Push / Step cancel |
| Toggle Camera Mode | `Tab` / `MMB` | Toggles Soft Lock-On duel camera and Free 360° Orbit |

## Frame-Pacing, Camera Damping & Layered Impact

- **Visual Interpolation (`alpha`):** Simulation runs strictly at fixed `60 Hz` (`I48F16`), while `kairos-render` interpolates fighter transforms via `alpha = accumulator / (1.0 / 60.0)` for smooth 60/120/144Hz output.
- **Anti-Cross-Up Camera Damping:** Exponential smoothing `1.0 - (-k * dt).exp()` locks floor height (`cam_pos.y >= 0.6`) and dampens automatic yaw rotation inside `1.1m` close-range cross-ups so the camera never violently flips 180°.
- **Layered Impact:** Calibrated hitstop (`3f` Light, `5f` Medium, `7f` Heavy, `10–12f` Parry/Break/KO), defender-only `2–4 cm` hit-shake during hitstop, `0.05s` attack / `0.08s` locomotion skeletal crossfading, and distinct Whiff / Block / Hit / Perfect Parry VFX & SFX.
