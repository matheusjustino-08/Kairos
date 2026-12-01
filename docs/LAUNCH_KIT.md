# KAIROS v1.0 — Launch Kit & Positioning Playbook

## 1. Core Product Positioning (EN & PT-BR)

- **English:**  
  **KAIROS** is an open-architecture 3D Rollback Arena Fighter written in Rust (`60Hz` fixed-point `I48F16` determinism). Bring your own rigged `.glb` fighters, build custom movesets and stateless WASM mechanics, layer `.ogg`/`.wav` soundtracks and geometric VFX via `ModVfs`, watch pure **CPU vs CPU** exhibitions, organize **4- or 8-player Tournaments**, or battle online in **16-player WebRTC Rollback Arcade Lobbies** verified by **BLAKE3**.

- **Português (Brasil):**  
  **KAIROS** é a arena de luta 3D definitiva com rollback 60Hz em Rust (`I48F16` determinístico) feita para colocar seus personagens favoritos para lutar, jogar com eles no modo Versus/Online ou disputar **Torneios de 4/8 lutadores** e assistir batalhas **CPU vs CPU**. Importe lutadores `.glb`, customize trilhas sonoras e efeitos visuais via `ModVfs`, e compartilhe pacotes `.kpack` verificados por **BLAKE3**.

---

## 2. 45-Second Launch Trailer Script & Storyboard

| Time | Visual / Shot | On-Screen Kinetic Copy | Audio / Rhythm |
| :--- | :--- | :--- | :--- |
| `00:00 – 00:06` | Fast cold open: Kuro & Kaze dash-clash in `Octagon Dojo`, Neo-Tactical wireframe sweep morphing into Cel-Shading + `#FF4F17` Impact Frame freeze on hit. | `60HZ FIXED-POINT 3D ARENA` | Heavy low hit + crisp Kairos Cancel chime |
| `00:06 – 00:15` | Rapid showcase of 360° Soft Lock-On movement, 3-hit melee combo -> Air-Dash -> Perfect Parry Sparkburst -> Wall-Splat into Forced Knockdown (showing anti-infinite scaling). | `ZERO FLOAT DRIFT // ANTI-INFINITE COMBOS` | Fast electronic CC0 battle OST (`bgm_arena_01`) |
| `00:15 – 00:25` | Terminal / Launcher clip: running `import-fighter`, switching `ModVfs` priority stack, toggling `soundtrack_example.kpack` & `vfx_sfx_example.kpack` -> particles turn starburst Signal Orange mid-showcase. | `IMPORT .GLB · SWAP OST · REMIX VFX` | Track crossfades cleanly to `battle_theme_loop.ogg` |
| `00:25 – 00:35` | Split view: **Tournament Bracket (4/8)** advancing to Grand Final + **Watch Mode (CPU vs CPU)** Broadcast camera + **16-Player Arcade Lobby** spectator HUD (`BLAKE3 OK`). | `FIGHT · WATCH CPU VS CPU · RUN TOURNAMENTS` | Crowd / announcer stinger + KO boom |
| `00:35 – 00:45` | Obsidian `#0B0C0E` end card with Signal Orange `#FF4F17` CTA, download badges (Windows/Linux portable, `.kpack` starter examples, GitHub MIT/CC0 Mod SDK). | `KAIROS v1.0 — BRING YOUR ROSTER TO THE ARENA` | Clean cutoff on menu loop chord |

---

## 3. Capture & GIF Checklist

Record clean 1080p60 MP4 + compressed 720p30 GIF loops (`< 8 MB` for GitHub/Discord/X) of:
1. **`01_parry_to_kairos_cancel.gif`:** Standing guard -> Perfect Parry cyan-white cross burst -> `[Q]` Kairos Cancel freeze -> 3-hit punish ending in Knockdown.
2. **`02_cpu_vs_cpu_tournament.gif`:** Clicking **Tournament (4 / 8)** -> Bracket view highlighting active match -> launching Broadcast camera **CPU vs CPU** duel.
3. **`03_mod_examples_live_swap.gif`:** Installing `vfx_sfx_example.kpack` + `soundtrack_example.kpack` in the Neo-Tactical Launcher -> entering arena with custom starburst VFX & zero BLAKE3 hash change.
4. **`04_arcade_spectator_16p.gif`:** Spectating an active Arcade Lobby match, toggling `[1]` P1 Shoulder -> `[2]` P2 Shoulder -> `[3]` Broadcast seamlessly.

---

## 4. Modder Onboarding Pitch (5-Minute Quickstart)

> Want to bring your own 3D character, soundtrack, or hit-spark pack into a deterministic 60Hz rollback fighter?
>
> Download our 3 ready-to-edit starter packages right from the Mod Hub:
> - `template_fighter.kpack` — commented stats, framedata moves, `anim_map.toml`, `sfx.toml`/`vfx.toml`, and a stateless `.wat` script.
> - `soundtrack_example.kpack` — drop `.ogg`/`.wav` music into `audio/` and map menu/select/arena/fighter themes with zero online desyncs.
> - `vfx_sfx_example.kpack` — customize geometric particle shapes (`ring`, `diamond`, `cross`, `starburst`), colors, Impact Frame strength, and CC0 combat audio.
>
> Validate and pack your folder in one line:  
> `validate-mod mods/my_mod --pack my_mod-1.0.0.kpack --json`
