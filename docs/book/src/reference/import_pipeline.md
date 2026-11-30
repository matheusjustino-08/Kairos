# 1-Command Character Import Pipeline (`import-fighter` & Blender)

KAIROS supports importing external 3D humanoid rigs and animation packs (Mixamo, Quaternius, KayKit, or custom `.glb`/`.fbx` exports) with a single command via `import-fighter` and headless Blender script [`tools/mixamo_to_glb.py`](../../../../tools/mixamo_to_glb.py).

## Interactive Wizard Mode (Recommended on Windows)

Running `import-fighter` without `--fighter` / `--input` (or double-clicking `import-fighter.exe` in Windows Explorer) launches the localized interactive wizard (`en`, `pt-BR`, `es`):

1. Prompts for the target Fighter ID (e.g. `ronin`), automatically scaffolding missing `stats.toml`, `triggers.toml`, `profile.toml`, `moves/`, and `locales/` from [`mods/template/`](../../../../mods/template) if it is a new fighter.
2. Prompts for the `.glb`, `.gltf`, or `.fbx` path (automatically strips surrounding quotes and PowerShell drag-and-drop `& ` prefixes).
3. Prompts for an optional extra `.fbx` animation folder (`Enter` to skip).
4. Auto-detects `blender.exe` on Windows (`BLENDER_BIN`, `PATH`, or `C:\Program Files\Blender Foundation\Blender 4.x`) when `.fbx`/`.gltf`/`--anims` conversion is required.
5. Prints the full geometry + 24-track animation report and waits for `Enter` before exiting.

## CLI Usage

```powershell
# Import a ready .glb directly and bake 60Hz Root Motion
cargo run -j 2 -p kairos-mod --bin import-fighter -- `
  --fighter kuro `
  --input path/to/character.glb

# Convert a base .fbx + folder of animation .fbx clips headlessly via Blender, then bake
cargo run -j 2 -p kairos-mod --bin import-fighter -- `
  --fighter kaze `
  --input path/to/character.fbx `
  --anims path/to/mixamo_anims/ `
  --blender-path "C:\Program Files\Blender Foundation\Blender 4.2\blender.exe"
```

Optional `--mods-dir <path>` targets any custom mod root instead of `mods/base`.

## What `tools/mixamo_to_glb.py` Automates Headlessly

1. Clears the scene cleanly and imports the base `.fbx`/`.glb` character.
2. Normalizes total height to ~`1.75 m` (`--height`), anchors the origin cleanly at the feet (`Z = 0` in Blender / `Y = 0` in glTF), and aligns character front (`-Y` -> `+X` for `kairos-render`).
3. When `--anims` is supplied, imports every animation file in the folder, pushes each `Action` onto the base armature as an **NLA Track** named after the file stem, and discards duplicate meshes.
4. Checks the triangle budget (`30,000` tris default); if exceeded, runs non-destructive or applied `Decimate` (`Collapse`) while keeping skinning intact.
5. Exports a single self-contained `.glb`.

## Smart Animation Mapping & `anim_map.toml`

Both the **Asset Baker** (`kairos-mod`) and **GPU Skinning Loader** (`kairos-render`) automatically map common Mixamo, Quaternius, and KayKit track names (e.g., `Standing Idle` -> `idle`, `Running` -> `run`, `Jump_Full_Long` -> `jump`, `1H_Melee_Attack_Chop` / `Punch` -> `jab`, `Standing Block Idle` / `Block` -> `guard`, `Hit Reaction` -> `hitstun`) across the **24 canonical KAIROS animation slots**.

For custom packs, add an optional `anim_map.toml` inside the fighter folder:

```toml
[aliases]
"Custom Intro Idle" = "idle"
"Boss Heavy Overhead" = "guard_crusher"
```

Any of the 24 slots still unmapped fall back cleanly to the closest animation family or `idle` without panicking, and `import-fighter` prints a full geometry & track resolution report.
