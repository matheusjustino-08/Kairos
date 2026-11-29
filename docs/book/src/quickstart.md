# Quickstart: Creating Your First 3D Arena Fighter

Follow these steps to create a playable fighter mod using `/mods/template/` as your starting point.

## 1. Copy the Template

Copy `mods/template/` to `mods/my_fighter/` and update `manifest.toml`:

```toml
id = "my_fighter"
name = "My Arena Fighter"
version = "0.1.0"
mod_api = 1
priority = 10
type = "logic"
dependencies = ["base"]
```

## 2. Configure Movement & Resources (`stats.toml`)

Tune `run_speed`, `jump_velocity`, `dash_speed`, `dash_cancel_frame`, `max_stamina`, and `max_guard_gauge`.
All decimal values must be quoted strings (`"0.098"`).

## 3. Author Moves & Triggers (`moves/*.toml` + `triggers.toml`)

Each `.toml` in `moves/` defines frame data (`startup_frames`, `active_frames`, `recovery_frames`), `kind` (`"Melee"` or `"Projectile"`), `tracking_frames`, 3D hitbox capsules (`hitbox_a`, `hitbox_b`, `hitbox_radius`), and projectile parameters.

Then map inputs in `triggers.toml`:

```toml
[[triggers]]
button = "Light"
context = "Ground"
move_id = "jab"
priority = 10
```

## 4. Add a `.glb` / `.fbx` Rig & Bake 60 Hz Root Motion

Import any `.glb` or Mixamo `.fbx` character + animation folder with one command:

```powershell
cargo run -j 2 -p kairos-mod --bin import-fighter -- --fighter my_fighter --input path/to/character.fbx --anims path/to/anims/
```

The CLI invokes headless Blender (`tools/mixamo_to_glb.py`) when given `.fbx` or `--anims`, runs GPU budget checks, maps Mixamo/Quaternius/KayKit track aliases or optional `anim_map.toml`, safely falls back to `idle` for missing clips across all 24 slots, and writes `baked_motion.bin` in `I48F16` fixed-point. See [Character Import Pipeline](reference/import_pipeline.md).

## 5. Profile & Localize (`profile.toml` + `locales/{en,pt-BR,es}.toml`)

Add an optional `profile.toml` (`archetype`, `accent_color`, `[ratings]`) for Character Select and HUD styling, plus `en.toml` (mandatory fallback), `pt-BR.toml`, and `es.toml` (`name`, `title`, `bio`, `moves.<id>.{name,description}`) so your fighter appears cleanly in every supported language without affecting the online BLAKE3 logic hash. See [Fighter Profile & Locales](reference/profile.md).
