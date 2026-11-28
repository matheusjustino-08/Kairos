# Manifest, VFS & Granular Patching

## `manifest.toml` Schema

```toml
id = "balance_patch_v1"
name = "Competitive Balance Patch"
version = "0.1.0"
mod_api = 1
priority = 20
type = "logic" # or "cosmetic"
dependencies = ["base"]
```

| Field | Type | Description |
| :--- | :--- | :--- |
| `id` | `string` | Unique mod identifier (used in VFS ordering and dependencies). |
| `name` | `string` | Fallback display name if no `locales/*.toml` entry matches. |
| `version` | `string` | Semantic version string included in `.krep` replays and P2P handshakes. |
| `mod_api` | `u32` | Must equal `1`. Incompatible versions return structured i18n error `errors.mod_api_incompatible`. |
| `priority` | `i32` | Mount order: layers sort ascending by `(priority, id)`. Higher priority wins. |
| `type` | `"logic" \| "cosmetic"` | `"logic"` participates in BLAKE3 online validation; `"cosmetic"` does not. |
| `dependencies` | `string[]` | List of required mod `id`s. Missing dependencies or cycles fail cleanly with i18n keys. |

## Layered VFS & Granular TOML Patching

When `ModVfs` mounts multiple mods, TOML files are **deep-merged recursively** across layers in ascending `(priority, id)` order.

This means a balance mod does **not** need to copy an entire fighter! To nerf Kuro's jab damage from `80` to `70`, create a mod with `priority = 10` containing only:

`mods/my_patch/fighters/kuro/moves/jab.toml`:
```toml
damage = 70
```

Every other field (`startup_frames`, `hitbox_a`, etc.) and every other move in `mods/base/` stays intact.
