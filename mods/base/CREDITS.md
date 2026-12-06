# Third-Party Asset Credits (`mods/base`)

All logic definitions, simulation rules, TOML schemas, and engine systems in **KAIROS** are original to this project.

## Core Pack 3D Character Models & Animations (4 Archetypes)

- **Fighters:**
  - `kuro` (`Knight.glb`) — All-Rounder
  - `kaze` (`Rogue_Hooded.glb`) — Rushdown
  - `tetsuo` (`Barbarian.glb`) — Heavy Grappler
  - `vex` (`Mage.glb`) — Aerial Zoner
- **Author:** Kay Lousberg ([kaylousberg.com](https://www.kaylousberg.com))
- **Source Pack:** [KayKit Character Pack: Adventures 1.0](https://github.com/KayKit-Game-Assets/KayKit-Character-Pack-Adventures-1.0)
- **License:** **CC0 1.0 Universal (Public Domain Dedication)** — `https://creativecommons.org/publicdomain/zero/1.0/`
- **Integration Notes:** Imported into KAIROS Core Pack with explicit canonical animation mapping (24 combat tracks + `intro` / `victory` clips), normalized rig heights, `+90°` forward `+X` facing alignment, and joint-bound rigid attachments (`Knight_*`, `Rogue_*`, `Barbarian_*`, `Mage_*`).

## Combat & UI Sound Effects

- **Files:** `audio/sfx/{whoosh_light,whoosh_heavy,hit_light,hit_medium,hit_heavy,block,perfect_parry,guard_break,snap_step,kairos_cancel,round_announce,fight_slash,ko_boom,ui_hover,ui_confirm}.wav`
- **Author:** KAIROS Audio Synth (`crates/kairos-app/src/sfx_synth.rs`, generated via `gen_base_sfx`)
- **License:** **CC0 1.0 Universal / Project Original** — `44.1 kHz / 16-bit mono` layered sub-bass + modal transient + controlled tail clips conditioned at `-1.5 dB` peak with zero DC offset.

## Soundtrack / BGM Tracks (CC0)

- **Menu & Victory Theme (`audio/bgm/bgm_menu_01.ogg`) & Arena Battle Theme (`audio/bgm/bgm_arena_01.ogg`)**
  - **Author:** Centurion_of_war (`zuujis-cc0/opengameart-music` / OpenGameArt CC0 archive)
  - **Source:** `80s-hidden-lab` (`Level 1.ogg`, `Level 2.ogg`)
  - **License:** **CC0 1.0 Universal (Public Domain Dedication)** — `https://creativecommons.org/publicdomain/zero/1.0/`
