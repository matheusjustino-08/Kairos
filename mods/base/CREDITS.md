# Third-Party Asset Credits (`mods/base`)

All logic definitions, simulation rules, TOML schemas, and engine systems in **KAIROS** are original to this project.

## Core Pack 3D Character Models & Animations

- **Fighters:** `kuro` (`Knight.glb`) & `kaze` (`Rogue_Hooded.glb`)
- **Author:** Kay Lousberg ([kaylousberg.com](https://www.kaylousberg.com))
- **Source Pack:** [KayKit Character Pack: Adventures 1.0](https://github.com/KayKit-Game-Assets/KayKit-Character-Pack-Adventures-1.0)
- **License:** **CC0 1.0 Universal (Public Domain Dedication)** — `https://creativecommons.org/publicdomain/zero/1.0/`
- **Integration Notes:** Imported into KAIROS Core Pack via `import-fighter` with explicit 24-slot animation mapping, normalized rig heights (`1.78m` Kuro / `1.73m` Kaze), `+90°` forward `+X` facing alignment, and joint-bound rigid gear (`Knight_Helmet`, `Knight_Cape`, `1H_Sword`, `Badge_Shield`, `Rogue_Cape`, `Knife`, `Knife_Offhand`).

## Combat & UI Sound Effects

- **Files:** `audio/sfx/{whoosh_light,whoosh_heavy,hit_light,hit_medium,hit_heavy,block,perfect_parry,guard_break,snap_step,kairos_cancel,round_announce,fight_slash,ko_boom,ui_hover,ui_confirm}.wav`
- **Author:** KAIROS Audio Synth (`crates/kairos-app/src/sfx_synth.rs`, generated via `gen_base_sfx`)
- **License:** **CC0 1.0 Universal / Project Original** — `44.1 kHz / 16-bit mono` layered sub-bass + modal transient + controlled tail clips conditioned at `-1.5 dB` peak with zero DC offset.

## Soundtrack / BGM Tracks (CC0)

- **Menu & Victory Theme (`audio/bgm/bgm_menu_01.ogg`) & Arena Battle Theme (`audio/bgm/bgm_arena_01.ogg`)**
  - **Author:** Centurion_of_war (`zuujis-cc0/opengameart-music` / OpenGameArt CC0 archive)
  - **Source:** `80s-hidden-lab` (`Level 1.ogg`, `Level 2.ogg`)
  - **License:** **CC0 1.0 Universal (Public Domain Dedication)** — `https://creativecommons.org/publicdomain/zero/1.0/`
