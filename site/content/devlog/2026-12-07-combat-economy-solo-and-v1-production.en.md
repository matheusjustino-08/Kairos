---
title: KAIROS v1.0.1 — Full Combat Loop (Throws, EX & Super), Adaptive AI, Solo Modes & Persistent Cloud Stack
date: 2026-12-07
phase: KAIROS v1.0.1
locale: en
media: /media/arena-360-telemetry.svg
mediaAlt: KAIROS v1.0.1 featuring Throw/Throw Tech, 25/50/100 Kairos Meter, Arcade/Combo Trials/Survival, multi-move Mod Studio and Postgres persistence
summary: KAIROS completes its full 3D Arena combat loop and production ecosystem: directional Throws with a 7-frame Throw Tech window, Tetsuo Command Grab, Launchers & Ground Bounce, 25/50/100 Kairos Meter with 14f Super Flash, 7 adaptive CPU profiles, Arcade/Combo Trials/Survival solo modes, 300f Training Record/Playback, distinct 3D fighter silhouettes, live Gamepad calibration, multi-move Mod Studio, Windows .exe installer, and Postgres-backed ELO persistence.
---

With this milestone, **KAIROS** expands from the initial v1.0 vertical slice into a complete 3D competitive Arena Fighter across **combat depth, solo replayability, visual modding, and zero-cost persistent online infrastructure**.

### Combat System, Kairos Economy & Solo Modes

- **Throws, Throw Tech & Command Grabs:** Fast (`6f`) directional throws (`G` or `LMB+RMB`) break regular guard (`RMB`), trigger back-throw wall-splats at the arena edge, and allow a deterministic `7f` **Throw Tech** escape—paired with Tetsuo's untechable **Command Grab (`titan_suplex`)**.
- **Launchers, Anti-Airs, Ground Bounce & Trade:** Move schemas support `launcher`, `anti_air`, and `ground_bounce` (strictly capped at 1 per combo for anti-infinite integrity), while simultaneous hits resolve cleanly by priority (`Super > Heavy/EX > Medium > Light`) with mutual **Trades**.
- **Full Kairos Meter Economy (`25 / 50 / 100`):** Carries `25%` between rounds and powers **`25%` EX Specials** (`Shift+E` / `E+F`), **`50%` Kairos Cancel** (`Q`), and **`100%` Super Attacks** (`E+Q`) with `14f` Super Flash freeze and dynamic camera zoom.
- **Adaptive AI, Record/Playback & Solo Content:** Seven `CpuProfile` personalities track the last 6 player attacks to counter repetition; Training Mode (`F2`) supports `300f` (`5s`) dummy record/loop playback (`F10`/`F11`); and Solo adds **Arcade** (4-stage ladders), **Combo Trials** (16 live event-verified trials), and **Survival** (`+25%` HP carry + saved best streak).

### 3D Differentiation, Modding & Zero-Card Production

- **Distinct 3D Roster Silhouettes & Live Gamepad Calibration:** Cosmetic `width_scale` and `palette_tint` clearly separate **Kuro**, **Kaze** (`Rogue_Hooded.glb` 0.90x agile frame), **Tetsuo** (`Barbarian.glb` `1.96m` / `1.24x` width + 2H Axe), and **Vex** (`Mage.glb` `1.72m` / `0.88x` + 2H Staff & Spellbook), alongside a live Gamepad Calibration widget (`gamepad_deadzone`, stick radar, and **Test Rumble**).
- **Multi-Move Mod Studio & Windows Installer:** Create and chain multiple moves in `triggers.toml`, toggle combat flags, launch directly into Training Mode (`--mod --mode training --fighter`), and build `KAIROS-Setup-v1.0.exe` via Inno Setup CI.
- **Zero-Card Persistent Online Stack:** `kairos-signal` on Render exposes real `/ping` RTT measurement, `/healthz` pre-warming, **Supabase Postgres** ELO/match persistence, and zero-404 `/download` + pre-filled GitHub Issue flows on `/mods`.

### Measured Verification Gates

- **`cargo test -j 2 --workspace`:** **152 passed**, `0` failed, `0` warnings (plus `3/3` in `kairos-launcher` and `6/6` in `kairos-signal` including `sb_secret_` compatibility).
- **1,200-Frame Headless Determinism:** identical BLAKE3 hash `b0d1910df0dc061d9f5f16844beafeabe3aa9ea34e8903a74a6c1d75ab207e5b` with `mods/base` `v1.2.0` validated cleanly.
