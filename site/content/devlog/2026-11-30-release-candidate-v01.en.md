---
title: Release Candidate v0.1 — CPU AI, Best-of-3 Match Loop, 3D Arena & CC0 Fighters
date: 2026-11-30
phase: RELEASE CANDIDATE v0.1
locale: en
media: /media/arena-360-telemetry.svg
mediaAlt: KAIROS Release Candidate v0.1 featuring CPU AI, Best-of-3 match loop, procedural Swiss-Brutalist 3D arena, and CC0 fighter models
summary: KAIROS reaches Release Candidate v0.1 as a complete, self-contained playable 3D Arena Fighter with deterministic CPU AI, Best-of-3 match loop, procedural Swiss-Brutalist 3D arena with contact shadows, real KayKit CC0 3D models for Kuro and Kaze, and standalone Windows/Linux release packaging.
---

With Checkpoints 1–5 complete, **KAIROS v0.1** closes the playable desktop application loop while preserving bit-exact `I48F16` determinism across offline, Training, and P2P rollback sessions.

### What Shipped in RC v0.1

- **Deterministic CPU Opponent (`kairos-sim::ai`):** `CpuController` runs inside `kairos-sim` using zero floats (`I48F16` distances + SplitMix64 deterministic PRNG), calibrated reaction delays across `Easy` / `Normal` / `Hard`, calibrated Perfect Parry timing, whiff punishes, projectile zoning bias, and Kairós Cancels.
- **Best-of-3 Tournament Loop & Dramatic KO:** Matches progress cleanly through `RoundPhase::{Intro, Fighting, Ko, MatchOver}` with a 99-second countdown timer (`5940` frames), 25% Kairós meter carryover between rounds, Training infinite/auto-regeneration rules, synthesized round/fight/KO audio, local KO slow-motion (`0.35x`) + FOV zoom + Impact Frames, and an interactive Victory Summary screen with telemetry stats and 1-click Rematch.
- **Swiss-Brutalist 3D Arena & Contact Shadows (`kairos-render`):** `arena.rs` procedurally builds the fighting platform from `cfg.arena`, rendering 1m/3m metric concrete grids, spatial distance rings (`3m`, `6m`, `9m`), `EdgeProp`-tinted perimeter curbs and corner pylons (with Bayer camera dithering), horizon fog, and height-scaled ground contact shadows.
- **Real CC0 3D Models for Kuro & Kaze:** Imported `Knight.glb` and `Rogue_Hooded.glb` (KayKit Adventures CC0, attributed in `mods/base/CREDITS.md`) through `import-fighter`, complete with baked palette vertex colors, joint-bound rigid weapons/armor (`attachments`), normalized height (`1.78m` / `1.73m`) & `+X` facing, and 24/24 canonical animation tracks.
- **Portable Packaging:** `tools/package_release.ps1` and `tools/package_release.sh` assemble self-contained `dist/kairos-v0.1-{windows,linux}` distributions ready to run out of the box.
