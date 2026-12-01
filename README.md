# KAIROS — Competitive 3D Arena Fighter Engine

> **360° Arena Freedom · Fixed-Point `I48F16` Determinism · Ultra-Moddable (`TOML` + `ModVfs` + Stateless `wasmi`) · WebRTC P2P Rollback (`GGRS` + `Matchbox`)**

**KAIROS** is a purpose-built **3D Arena Fighter** engine written in **Rust (`Edition 2024`)**. It pairs 360° spatial combat, camera-relative movement, aerial drift, stamina-gated homing dashes, guard pressure, and 3D projectiles with strict fixed-point determinism (`I48F16`), P2P rollback netcode, a Swiss-Brutalist UI + Cel-Shaded/Toon rendering pipeline, and data-first modding.

---

## Core Architectural Laws

1. **Zero Floating-Point in Simulation:** `kairos-math` and `kairos-sim` contain zero `f32`, `f64`, `std::time`, `HashMap`, or non-deterministic RNG. All 360° movement, **Snap-Step** dashes (`12–16f`), melee magnetism + **Per-Hit Lunge**, **Posture** (*Stagger*) + 5-frame **Perfect Parry**, universal **Kairós Cancel** (Offensive / Defensive / Neutral), air physics, projectiles, and `Capsule3D` swept collisions run in fixed-point `I48F16` at a locked **60 Hz** tick rate.
2. **Decoupled Render & Procedural Audio:** Rendering (`kairos-render`) runs at `60`, `120`, `144`, or `Unlimited` FPS with `VSync` toggle, an **Armored Core VI** hybrid camera (continuous 360° mouse orbit + smooth duel framing lock-on), `70ms` skeletal pose-to-pose `slerp` crossfading, multi-band Cel-Shading, inverted-hull Toon outlines, Bayer proximity dithering, **Impact Frames** & geometric 3D VFX (`PerfectParry`, `KairosCancel`), and native procedural SFX synthesis (`cpal`, zero external `.wav`/`.ogg` files) triggered exclusively by deduplicated `SimEvent`s without touching `GameState`.
3. **Flat Rollback-Safe State:** `GameState` is `Clone`-able without heap pointers; mod runtime state lives inside fixed `custom_data: [u8; 4096]` per fighter.
4. **Logic Mods vs. Client Presentation:** Only deterministic gameplay mods (`type = "logic"`, excluding `locales/`, `profile.toml`, `visuals.toml`, `settings.toml`, and `controls.toml`) contribute to the pre-match **BLAKE3 handshake** in `kairos-net`.
5. **Full Internationalization (`en`, `pt-BR`, `es`):** All user-facing text in the engine (`locales/`), mods (`mods/*/locales/`), and landing site (`site/src/locales/`) supports English, Brazilian Portuguese, and Spanish with automatic `en` fallback.

---

## Workspace Architecture (7 Core Crates + Tauri v2 Launcher)

| Crate / App | Purpose | Key Stack |
|---|---|---|
| `kairos-math` | Fixed-point `I48F16` scalars, `Vec2Fix`, `Vec3Fix`, swept `Capsule3D`, `const fn` trig LUTs | `fixed`, `i128` |
| `kairos-sim` | 60 Hz 360° Arena combat, freeze-aware `InputBuffer` (SOCD), 1-air-dash limit, human-commitment `CpuController` AI FSM, Best-of-3 `RoundPhase`, weight-scaled hitstop | zero floats, `blake3` |
| `kairos-mod` | Priority-ordered `ModVfs`, `wasmi` stateless VM (`50,000` fuel/hook), `.glb` Asset Baker (`import-fighter`), package validator (`validate-mod`), `.kpack` sandbox downloader, `kairos://` URI & Mod Profiles | `wasmi`, `gltf`, `zip`, `ureq`, `blake3` |
| `kairos-render` | `wgpu` GPU skinning (`alpha` visual interp), procedural Swiss-Brutalist 3D Arena + contact shadows, Cel-Shading + Toon outlines, damped duel/broadcast camera + anti-cross-up | `wgpu`, `glam`, `bytemuck` |
| `kairos-signal` | WebSocket signaling server (`axum`) for 6-char P2P rooms + 8–16 player **Arcade Lobbies** (*Winner-Stays*, Spectator streams) & ICE/TURN discovery | `axum`, `tokio` |
| `kairos-net` | `matchbox_socket` WebRTC (`STUN`/`TURN` `coturn`) + `ggrs` P2P rollback, Arcade Lobby state, deterministic `SpectatorSession`, BLAKE3 mod handshake, `.krep` Takeover | `ggrs`, `matchbox_socket`, `postcard` |
| `kairos-app` | `winit` desktop host (`--profile`, `--uri`), Swiss-Brutalist UI/HUD, 13 procedural SFX (`cpal`), KBM + Gamepad, Missing-Mods auto-download modal, Editor `F1`, Training `F2`, Replay `F3`, Lobby `F4`, Broadcast Spectator (`1`/`2`/`3`/`Esc`) | `winit`, `egui`, `gilrs`, `cpal` |
| `kairos-launcher` | Standalone **Tauri v2** Swiss-Brutalist Launcher (`launcher/`): Modpack Profiles + live BLAKE3, PLAY, `import-fighter`, Mod Hub browser, `kairos://` dispatcher, `latest.json` updater | `tauri 2`, TypeScript, Vite |

---

## Official Core Pack (`/mods/base/`)

Two balanced archetypes ship in [`mods/base/`](mods/base) using real CC0 3D humanoid models & 24 mapped animations ([`mods/base/CREDITS.md`](mods/base/CREDITS.md)) alongside [`mods/template/`](mods/template):

- **Kuro** (`all_rounder`, `#00D4AA`) — *The Kinetic Sentinel*: Armored tactical fighter (`Knight.glb`) with ranged kinetic blasts (`energy_blast`), solid guard integrity, and clean dash-cancels.
- **Kaze** (`rushdown`, `#E63946`) — *The Crimson Gale*: Dual-knife close-range specialist (`Rogue_Hooded.glb`) built around 5-frame starters, high-momentum dash chains, dive kicks, and upward combo launchers.
- **Modes & Match Loop:** **Versus CPU** (`Easy` / `Normal` / `Hard` deterministic AI + `RANDOM` pick), **Local Versus** Best-of-3 (99s timer, 25% Kairós carryover between rounds, dramatic KO slow-mo/zoom/Impact Frames, and Victory Summary + Rematch), **Training Mode** (auto-regen, save/load states, 5-slot dummy, live Frame Data), **Online P2P** (`F4`), and **Replays** (`F3`).

---

## Default Controls (100% Configurable in Settings)

| Action | Keyboard + Mouse (P1 Default) | Gamepad (Standard) |
|---|---|---|
| Move 360° | `W` / `A` / `S` / `D` | Left Stick / D-Pad |
| Camera Orbit / Soft Lock-On Offset | **Mouse Move** (captured during active fight) | — |
| Attack / 3-Hit Combo | **Left Mouse Button (`LMB`)** | West / Face Left |
| Guard / 5f Perfect Parry | **Right Mouse Button (`RMB`)** | R1 / RB |
| Snap-Step Dash (Max 1 Air-Dash/Jump) | `Left Shift` | L1 / LB |
| Jump | `Space` | South / Face Down |
| Heavy / Guard Break | `F` | Triggers / North |
| Signature Special | `E` | East / Face Right |
| Kairós Cancel (Offense / Guard Push / Step) | `Q` | L2 / LT |
| Toggle Soft Lock-On / 360° Free Camera | `Tab` (or `MMB`) | — |
| Spectator Camera (`1` P1 / `2` P2 / `3` Broadcast) | `1` / `2` / `3` / `Esc` | — |
| Pause / Menus | `Esc` | Start |

Technical overlays (local / offline): `F1` In-Game Editor (moves, stats, 3D capsules, **Visuals & Shaders**), `F2` Training Mode, `F3` Replay Player & Takeover, `F4` Online P2P / Arcade Lobby, `F10` Fighter Select, `F12` Live Telemetry Overlay.

---

## Quick Start

### Build & Run (Engine)

> **Windows Note:** Use `-j 2` when building or testing the full workspace to stay well within Windows pagefile limits.

```powershell
# Run full workspace test suite (unit + GGRS rollback + wasmi rollback + WebRTC loopback E2E)
cargo test -j 2 --workspace

# Launch KAIROS GUI client
cargo run -j 2 -p kairos-app

# Run 1,200-frame headless determinism fuzz check (PT-BR / EN / ES)
cargo run -j 2 -p kairos-app -- --headless-check 1200 --fuzz --seed 424242 --lang pt-BR

# Start local WebRTC signaling server (for Online P2P)
cargo run -j 2 -p kairos-signal

# Validate any mod folder or .kpack archive before publishing to the Mod Hub
cargo run -j 2 -p kairos-mod --bin validate-mod -- mods/base --json

# Test Tauri v2 Launcher backend + frontend
npm --prefix launcher ci && npm --prefix launcher run build
cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml

# Build standalone portable v1.0 release bundle (Windows / Linux)
powershell -ExecutionPolicy Bypass -File tools/package_release.ps1
# Or on Linux/macOS bash:
./tools/package_release.sh
```

### Modding, 1-Command Character Import & Visual Configuration

- Import external `.glb` or Mixamo/FBX characters + animation folders with 1 command:
  ```powershell
  cargo run -j 2 -p kairos-mod --bin import-fighter -- --fighter kuro --input path/to/character.fbx --anims path/to/anims/
  ```
  Powered by [`tools/mixamo_to_glb.py`](tools/mixamo_to_glb.py) (Blender headless normalization, `+X` front alignment, NLA track packing, auto-decimate above `30k` tris) and smart Mixamo/Quaternius/KayKit animation aliasing + optional [`anim_map.toml`](docs/book/src/reference/import_pipeline.md) with safe `idle` fallback across all 24 slots.
- Fighter definitions live under `mods/<mod_id>/fighters/<id>/` (`stats.toml`, `profile.toml`, `triggers.toml`, `anim_map.toml`, `moves/*.toml`, `model.glb`, `locales/*.toml`) or at root for single-fighter mods (`/mods/template/`).
- Client-side shaders and post-processing live in `visuals.toml` (Toon outline toggle/thickness/color, Cel-Shading bands/smoothness, Fresnel rim strength, shadow intensity, and post-process presets: `none`, `swiss_brutalist`, `anime_cel`, `comic_halftone`), editable live in the `F1` Editor.
- Local player settings and bindings are saved in `settings.toml` and `controls.toml`.
- Complete modding documentation is maintained in [`docs/book/`](docs/book/src/SUMMARY.md) and [`docs/MODDING_SPEC.md`](docs/MODDING_SPEC.md).

### Landing Site (`site/`)

```powershell
cd site
npm ci
npm run typecheck
npm run build
```

Static production artifacts export directly to `site/out/`.

---

## Repository & License

- **Repository:** <https://github.com/matheusjustino-08/Kairos>
- **Engine, Signaling Server & Tooling:** PolyForm Noncommercial License 1.0.0 ([`LICENSE-ENGINE`](LICENSE-ENGINE))
- **Modding SDK, Templates & Docs:** MIT / CC0 ([`LICENSE-SDK-MIT`](LICENSE-SDK-MIT))
- **Base Assets (`/mods/base/`):** CC BY-NC-SA 4.0 ([`LICENSE-ASSETS`](LICENSE-ASSETS))
