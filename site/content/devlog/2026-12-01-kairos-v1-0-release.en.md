---
title: KAIROS v1.0 — Game Feel Calibration, Arcade Lobbies, Spectator, Mod Hub & Tauri Launcher
date: 2026-12-01
phase: KAIROS v1.0
locale: en
media: /media/arena-360-telemetry.svg
mediaAlt: KAIROS v1.0 release with smooth fixed-timestep interpolation, 16-player Arcade Lobbies, deterministic Spectator, Mod Hub, and Tauri v2 Launcher
summary: KAIROS reaches v1.0, combining calibrated 360-degree Game Feel (fixed-timestep alpha interpolation, anti-cross-up camera damping, 1 air Snap-Step per jump, human-committed CPU AI) with the complete Phase 4 ecosystem (TURN fallback, 8–16 player Arcade Lobbies, deterministic Spectator, R2 Mod Hub, kairos:// protocol, and Tauri v2 Launcher).
---

With **Part I (Game Feel)** and **Part II (Phase 4 Ecosystem)** complete, **KAIROS v1.0** graduates from Release Candidate to a full deterministic 3D Arena Fighter ecosystem.

### Part I — Game Feel & Precision Combat

- **Smooth Frame-Pacing (`alpha` Interpolation):** `kairos-app` caps `dt` to `0.05s` and `2` sim steps per redraw while interpolating visual fighter positions and yaws via `alpha = accumulator / (1.0 / 60.0)` for silk-smooth 60/120/144Hz output without touching fixed-point `I48F16` determinism.
- **Anti-Cross-Up Camera:** Exponential FPS-independent damping stabilizes duel framing (`lerp(p1, p2, 0.62)`), locks floor height (`y >= 0.6m`), dampens close-range `< 1.1m` cross-up yaw flips, and supports `Tab` toggle between Soft Lock-On and 360° Free Orbit.
- **Streamlined Controls & Air-Dash Fix:** Default bindings focus on `WASD`, `Mouse`, `LMB` (Attack/Combo), `RMB` (Guard/5f Perfect Parry), `Shift` (Snap-Step), `Space` (Jump), `F` (Heavy/Break), `E` (Special), `Q` (Kairós Cancel), and `Tab`. `FighterState` enforces at most **1 horizontal Air Snap-Step per jump**, resetting exclusively on landing (`grounded == true`).
- **Human-Committed CPU AI:** `CpuController` holds tactical intents for `15–35` frames with difficulty-calibrated reaction latency and projectile spacing cooldowns.

### Part II — Complete Phase 4 Ecosystem

- **TURN Fallback (`coturn`) & 16-Player Arcade Lobbies:** `kairos-net` and `kairos-signal` support `STUN`/`TURN` ICE injection (`deploy/coturn.conf.example`) and 8–16 player *Winner-Stays* cabinets.
- **Deterministic Spectator (`SpectatorSession`):** Spectators simulate confirmed `[u16; 2]` input streams locally at 60 Hz with `CameraMode::Broadcast` (`1`/`2`/`3`/`Esc`), verified bit-identical by a 300-frame BLAKE3 loopback E2E test.
- **Mod Hub, `validate-mod`, `kairos://` & Sandboxed Auto-Download:** Added `validate-mod` CLI, Cloudflare R2 S3 adapter (`site/src/lib/r2.ts`), `/mods` catalog pages, BLAKE3-verified anti-*zip-slip* extraction into `mods/downloaded/`, and `kairos://` URI routing (`--uri`).
- **Swiss-Brutalist Tauri v2 Launcher (`launcher/`):** Standalone desktop launcher managing Modpack Profiles + live combined BLAKE3 digests, `PLAY`, `import-fighter`, Mod Hub installs, `kairos://` dispatch, and `latest.json` update checks.
