---
title: Phase 1 — Vertical Slice & 1,200-Frame GGRS SyncTest
date: 2026-11-28
phase: PHASE 1
locale: en
media: /media/phase1-wireframe.svg
media_alt: Wireframe 3D fighter capsules, octagon arena bounds, and dynamic orbital sidestep axis
summary: Deterministic I48F16 simulation, TOML-driven jab frame data, wgpu wireframe renderer, and 0-desync 4-frame rollback verification.
---

Phase 1 of the **KAIROS** engine vertical slice is compiling and verified end-to-end across five isolated Rust crates (`Edition 2024`).

### Implemented Systems

- **Fixed-Point Math (`kairos-math`):** `Fix = I48F16`, `Vec2Fix`, `Vec3Fix`, `Capsule3D` exact `i128` segment collision, and a compile-time `const fn` sine/cosine LUT. Zero `f32` or `f64` inside math or simulation crates.
- **Data-Driven Base Mod (`kairos-mod`):** Fighter stats, octagonal convex arena, and `jab.toml` load directly from `/mods/base/` into fixed-point structures, with optional localized strings under `mods/base/locales/`.
- **60 Hz Orbital Combat (`kairos-sim`):** Dynamic P1-P2 XZ orbital axis, lateral *sidestep*, startup tracking lock (`homing = false`), SOCD input cleaning, 60-frame `InputBuffer`, hitstop/hitstun/blockstun, and corner wall pushback transfer.
- **Wireframe Renderer & Rollback (`kairos-render` + `kairos-app`):** Real-time `wgpu 30` wireframe capsules and `GGRS SyncTestSession` (`check_distance = 4`).

### Determinism Verification

```text
KAIROS SyncTest OK: frames=1200, check_distance=4, rollbacks=1195, unique_events=39
blake3=6ab9f62386b5e39f95904c0ae35055271e8290d1474d20bbc2baecbcb63b29a1
```

Next engineering milestone: completing the static Site v1 deployment and preparing Phase 2 (`gltf` `.glb` Asset Baker, `egui` in-game frame editor, and WebRTC P2P netcode).
