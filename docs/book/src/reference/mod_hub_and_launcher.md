# Mod Hub, `validate-mod`, `kairos://` URIs & Tauri v2 Launcher

## Package Validation (`validate-mod`)

Validate any local mod folder or `.kpack`/`.zip` package before publishing to the Mod Hub or Cloudflare R2:

```powershell
cargo run -j 2 -p kairos-mod --bin validate-mod -- mods/base --json
```

`validate-mod` enforces:
1. Valid `manifest.toml` with `mod_api = 1`.
2. Triangle budget cap (`<= 30,000` triangles across `.glb` files).
3. Strict archive path traversal protection (*anti-zip-slip*: rejects `..`, NUL bytes, leading `/` or `\`, and Windows drive prefixes).
4. Canonical `logic_blake3` (ignoring `locales/`, `profile.toml`, `visuals.toml`, `anim_map.toml`, `settings.toml`, `controls.toml`, and `model.glb`) and `package_blake3`.

## Sandboxed Lobby Auto-Download & `kairos://` Protocol

- **Auto-Download:** When joining a P2P/Arcade room whose Logic Mods differ locally, `kairos-app` opens a confirmation modal, fetches the package from the catalog, verifies BLAKE3 **before** writing any files, unpacks inside `mods/downloaded/<mod_id>/`, remounts `ModVfs`, and connects.
- **`kairos://` Protocol:** Both `kairos-app --uri <uri>` and the Tauri v2 Launcher parse `kairos://join/<ROOM_CODE>` and `kairos://mod/<MOD_ID>` safely. OS registration templates live in `deploy/kairos-uri-windows.reg.example` and `deploy/kairos-uri-linux.desktop.example`.

## Swiss-Brutalist Tauri v2 Launcher (`launcher/`)

Run `launcher/` to manage Modpack Profiles (`mods/profiles/*.toml`) with live combined BLAKE3 digests, reorder VFS priority stacks, invoke `import-fighter`, browse `mods-index.json`, dispatch `kairos://` URIs, launch `kairos-app --profile <name> --lang <lang>`, and check `latest.json` updates (`deploy/latest.json.example`).
