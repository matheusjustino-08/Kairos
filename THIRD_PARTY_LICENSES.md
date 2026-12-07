# Third-Party Licenses & Credits

KAIROS incorporates open-licensed creative assets and open-source software libraries. We gratefully acknowledge every creator and maintainer below.

---

## 1. 3D Models, Audio & Typography Assets

| Asset | Author / Source | License | Where Used |
|---|---|---|---|
| **KayKit Character Pack: Adventures 1.0** (`Knight.glb`, `Rogue_Hooded.glb`, `Barbarian.glb`, `Mage.glb`) | Kay Lousberg (`kaylousberg.com`) | CC0 1.0 Universal | `mods/base/fighters/{kuro,kaze,tetsuo,vex}/` |
| **Arena BGM Loops** (`bgm_menu_01.ogg`, `bgm_arena_01.ogg`) | Centurion_of_war (`80s-hidden-lab`, OpenGameArt CC0 archive) | CC0 1.0 Universal | `mods/base/audio/bgm/` |
| **Combat & UI SFX** (15 synthesized `.wav` effects) | KAIROS Audio Synth (`gen_base_sfx`) | CC0 1.0 Universal | `mods/base/audio/sfx/` |
| **Big Shoulders Display** (Black / ExtraBold) | Patric King / Xotype | SIL Open Font License 1.1 | `assets/fonts/`, `site/public/fonts/`, `launcher/public/fonts/` |
| **Chakra Petch** (Medium / SemiBold) | Cadson Demak | SIL Open Font License 1.1 | `assets/fonts/`, `site/public/fonts/`, `launcher/public/fonts/` |
| **JetBrains Mono** (Medium / Bold) | JetBrains s.r.o. | SIL Open Font License 1.1 | `assets/fonts/`, `site/public/fonts/`, `launcher/public/fonts/` |

---

## 2. Core Rust Crates & Runtime Libraries

| Crate | Purpose in KAIROS | License |
|---|---|---|
| `fixed` | Fixed-point `I48F16` deterministic physics & math | MIT OR Apache-2.0 |
| `blake3` | Fast cryptographic hashing for Logic Mod verification & determinism checks | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception |
| `wgpu` | Cross-platform Vulkan / DirectX 12 / Metal GPU rendering | MIT OR Apache-2.0 |
| `winit` | Window management and raw keyboard/mouse input | Apache-2.0 |
| `egui` / `egui-wgpu` / `egui-winit` | Immediate-mode menus, HUD, Settings, and In-Game Editor UI | MIT OR Apache-2.0 |
| `ggrs` / `matchbox_socket` | Deterministic rollback netcode and WebRTC P2P data channels | MIT OR Apache-2.0 |
| `wasmi` | Stateless WebAssembly sandbox runtime with fuel metering for Logic Mods | MIT OR Apache-2.0 |
| `cpal` / `hound` / `lewton` | Cross-platform audio output + `.wav` / Ogg Vorbis decoding | Apache-2.0 / MIT |
| `gilrs` | Gamepad input and rumble force feedback | MIT OR Apache-2.0 |
| `axum` / `tokio` | Lightweight signaling HTTP + WebSocket server (`kairos-signal`) | MIT |
| `tauri` | Desktop launcher shell & native `.kpack` IPC bridge (`launcher/src-tauri`) | MIT OR Apache-2.0 |
| `serde` / `serde_json` / `toml` / `postcard` / `zip` | Serialization, manifests, replays (`.krep`), and `.kpack` packaging | MIT OR Apache-2.0 |

---

## 3. Web Frontend (`site/` & `launcher/`)

| Package | Purpose | License |
|---|---|---|
| Next.js & React | Static site export (`site/`) | MIT |
| Tailwind CSS | Utility styling system | MIT |
| GSAP & Lenis | Scroll choreography and smooth scroll | Standard GSAP No-Charge / MIT |
| Vite & TypeScript | Launcher frontend toolchain (`launcher/`) | MIT / Apache-2.0 |
