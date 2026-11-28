# Visuals & Client Shaders (`visuals.toml`)

`visuals.toml` customizes **Toon outlines**, **multi-band Cel-Shading**, and **screen-space post-processing presets** at the mod-pack root (`mods/<id>/visuals.toml`).

> **Online Determinism Guarantee:** `visuals.toml`, `profile.toml`, `locales/`, `settings.toml`, and `controls.toml` are strictly excluded from the **BLAKE3 Logic-Mod Handshake** in `kairos-net`. Players can tune visual presets and outline colors freely online without causing mod mismatches or desyncs.

## Schema Reference

```toml
# Inverted-hull Toon outline pass
outline_enabled = true
outline_thickness = 0.022      # Clamped to 0.0 ..= 0.08 world units
outline_color = "#0A0D14"      # Hex RGB

# Cel-Shading & Fresnel rim lighting (skin_shader.wgsl)
cel_bands = 3                  # Clamped to 2 ..= 6 lighting bands
cel_smoothness = 0.08          # Clamped to 0.0 ..= 0.5 step transition softness
rim_strength = 0.32            # Clamped to 0.0 ..= 1.0 Fresnel edge highlight
shadow_intensity = 0.35        # Clamped to 0.0 ..= 1.0 deep shadow contrast

# Screen-space post-process pass (post_shader.wgsl, runs before egui overlay)
filter_preset = "swiss_brutalist"
```

## Available `filter_preset` Values

| Value | Visual Style |
|---|---|
| `"none"` | Raw linear cel-shaded scene output without full-screen filtering |
| `"swiss_brutalist"` | Crisp architectural contrast, restrained edge ink, and subtle corner vignette (default) |
| `"anime_cel"` | Vivid color saturation, lifted highlights, and sharp Sobel dark-ink outlines |
| `"comic_halftone"` | Angled comic dot screen in shadow/midtone regions with bold ink outlines |

## Live In-Game Tuning

Open the **In-Game Editor (`F1`)** in Local/Training mode and expand **Visuals & Shaders (`visuals.toml`)** to adjust every parameter in real time and write changes back to disk via **Save `visuals.toml`**.
