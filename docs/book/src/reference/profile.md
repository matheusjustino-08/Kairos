# Fighter Profile & Locales (`profile.toml`)

Every playable fighter supports an optional `profile.toml` file plus per-fighter localization files (`locales/{en,pt-BR,es}.toml`) used exclusively by the menu, Character Select, and HUD layers (`kairos-app`). Because these files are purely presentational, **they are excluded from the deterministic simulation and from the online BLAKE3 logic handshake** (`kairos-net`).

## Schema (`profile.toml`)

Place `profile.toml` inside `fighters/<id>/profile.toml` (or mod root for single-fighter mods such as `/mods/template/`):

```toml
archetype = "rushdown"       # "all_rounder" | "rushdown" | "zoner" | "grappler"
accent_color = "#E63946"     # Hex RGB theme accent used in menus, Character Select & HUD
# portrait = "portrait.png"  # Optional relative path; if omitted, a geometric monogram emblem is drawn

[ratings]
speed = 5                    # Integer clamped to 1..=5
range = 2
damage = 4
defense = 2
```

### Fallback Rules
- If `profile.toml` is omitted, KAIROS fills safe defaults (`archetype = "all_rounder"`, `accent_color = "#00D4AA"`, `portrait = None`, all ratings `= 3`).
- Any rating outside `1..=5` is automatically clamped to `[1, 5]`.
- An invalid `accent_color` string safely falls back to `[0, 212, 170]` (`#00D4AA`).
- If `portrait` is omitted, `kairos-app` renders a high-contrast Swiss-Brutalist geometric monogram emblem using the fighter's initials, archetype label, and `accent_color`.

## Per-Fighter Locales (`fighters/<id>/locales/<lang>.toml`)

Each fighter can ship localized `en.toml`, `pt-BR.toml`, and `es.toml` files (checked before mod-root `locales/<lang>.toml`, with automatic fallback to `en`):

```toml
[fighter]
name = "Kaze"
title = "The Crimson Gale"
bio = "Relentless close-quarters specialist built around 5-frame startups and aggressive dash chains."

[moves.jab]
name = "Arena Strike"
description = "Rapid 5-frame close-quarters starter opening Kaze's rushdown chains."
```
