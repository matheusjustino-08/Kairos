---
title: Phase 3 Complete — WASM Sandbox, Configurable KBM, Swiss-Brutalist UI & Cel-Shading
date: 2026-11-29
phase: PHASE 3
locale: en
media: /media/arena-360-telemetry.svg
mediaAlt: KAIROS Phase 3 ultra-moddable Core Pack architecture with wasmi sandbox, KBM camera/combat controls, and Cel-Shading pipeline
summary: KAIROS completes Phase 3 Ultra-Moddability along with full Mouse + Keyboard arena controls, fluid 360-degree acceleration and Game Feel, commercial Swiss-Brutalist menus, and live Cel-Shading + Toon Outlines + screen-space post-filters.
---

Phase 3 (**Ultra-Moddability**) and our combat usability overhaul are now live across the workspace, backed by **71 passing workspace tests** and verified cross-frame BLAKE3 determinism.

### What Shipped

- **Stateless WASM Sandbox & VFS (`kairos-mod`):** Mods can run `.wasm`/`.wat` gameplay hooks via `wasmi` with hard **Fuel Metering** (`50,000` instructions/hook) operating strictly inside per-fighter `custom_data: [u8; 4096]`, paired with priority-ordered `ModVfs` granular TOML patching and `triggers.toml` declarative move dispatch.
- **Core Pack Roster (`Kuro` & `Kaze`) + Mod Profiles:** Two balanced fighters ship inside `/mods/base/` with custom `.glb` meshes, 60 Hz baked root motion, `profile.toml` ratings/accent colors, and localized `en` / `pt-BR` / `es` move lists alongside `/mods/template/`.
- **Configurable KBM + Fluid 360° Game Feel:** Ergonomic default PC controls (`WASD` move, Mouse Camera Look with `winit` lock in live combat, `LMB`/`RMB`/`MMB` attacks/guard/lock-on, `F/Z/X/C/V` skills, `Space` jump, `Shift` dash) plus a full 4-tab Settings screen (`Video & FPS`, `Audio`, `Interface`, `Controls`), decoupled render FPS (`60/120/144/Unlimited` while simulation remains locked at 60 Hz), smooth 360° ground inertia in `I48F16`, freeze-aware `InputBuffer`, weight-scaled hitstop, camera trauma, and geometric 3D combat VFX.
- **Cel-Shading, Toon Outlines & Post-Process Filters (`kairos-render` + `visuals.toml`):** Multi-band Cel-Shading with Fresnel rim light, inverted-hull Toon outlines, and offscreen post-process presets (`None`, `SwissBrutalist`, `AnimeCel`, `ComicHalftone`) tunable live in the `F1` Editor and excluded from online BLAKE3 logic-mod hashes.
