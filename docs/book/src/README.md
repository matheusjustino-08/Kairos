# KAIROS Modding Guide

Welcome to **KAIROS**, a competitive **3D Arena Fighter** engine built in Rust with **60 Hz fixed-point (`I48F16`) determinism**, rollback netcode (`ggrs` + WebRTC), and three-layer modding.

## The 3 Modding Layers

1. **Layer 1 — Data & In-Game Editor (`TOML` + `.glb`):**
   Covers ~85% of character, move, trigger, and arena creation without writing any code.
   Edit live in-game with `F1` and hot-reload instantaneously via `notify`.
2. **Layer 2 — Declarative Trigger Tables (`triggers.toml`) & Layered VFS:**
   Bind buttons (`Light`, `Projectile`, `GuardBreak`) and fighter states (`Ground`, `Air`, `Dash`, `Combo`, `Any`) to moves with priority ordering, or ship lightweight balance patches that override a single property.
3. **Layer 3 — Stateless WebAssembly (`wasmi` + Fuel Metering):**
   Write custom character mechanics, hooks (`on_tick`, `on_move_start`, `on_hit`), and projectiles in `.wasm` / `.wat` with hard instruction fuel limits and rollback-safe `custom_data[4096]` memory.

## Golden Rules for Modders

- **Zero bare floats in logic TOMLs:** Always quote fixed-point numbers (`"0.095"`, `"-1.25"`) so Windows, Linux, and macOS parse identical `I48F16` bits.
- **Logic vs. Cosmetic Mods:**
  - `type = "logic"` enters the pre-match **BLAKE3 handshake** (`stats.toml`, `arena.toml`, `triggers.toml`, `moves/*.toml`, `baked_motion.bin`, `scripts/*.wasm`).
  - `type = "cosmetic"` and `locales/*.toml` are excluded from the logic hash so players can use different languages and client-side skins online.
