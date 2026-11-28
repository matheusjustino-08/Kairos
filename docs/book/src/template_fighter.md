# Template Fighter Walkthrough (`/mods/template/`)

The `/mods/template/` directory provides a complete, heavily commented starter mod demonstrating every subsystem in KAIROS v0.1:

```text
mods/template/
├── manifest.toml              # mod_api = 1, dependencies = ["base"]
├── stats.toml                 # Fixed-point movement, stamina, guard, capsules
├── profile.toml               # Optional archetype, accent_color, ratings (UI-only)
├── arena.toml                 # Convex octagon arena vertices & edge properties
├── triggers.toml              # Declarative Ground / Air / Dash / GuardBreak / Projectile
├── model.glb                  # 10-bone humanoid mesh + animations
├── baked_motion.bin           # 60 Hz I48F16 root motion baked from model.glb
├── locales/
│   ├── en.toml
│   ├── pt-BR.toml
│   └── es.toml
├── moves/
│   ├── jab.toml
│   ├── air_strike.toml
│   ├── dash_strike.toml
│   ├── guard_break_strike.toml
│   └── energy_orb.toml
└── scripts/
    └── example_hook.wat       # Commented stateless WASM hook using custom_data[0..4]
```

## Testing Your Mod

1. **Automated Validation:** `BaseModPack::load_from_dir` validates `mod_api`, positive gauges, convex arena geometry, move frame data, and glTF bone/triangle budgets.
2. **Hot-Reload (`F1`):** Launch `kairos-app`, edit any `.toml` or `.glb` file, and observe live reloads within 150 ms.
3. **Determinism Check:** Run `cargo run -j 2 -p kairos-app -- --headless-check 1200 --fuzz --seed 424242` to verify zero rollback desyncs under 4-frame prediction rollback.
