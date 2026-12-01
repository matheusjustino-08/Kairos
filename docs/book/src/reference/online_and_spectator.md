# Arcade Lobbies, TURN Fallback & Deterministic Spectator

## ICE / STUN / TURN (`coturn`) Configuration

To guarantee P2P connectivity behind symmetric NATs, configure STUN/TURN servers via environment variables or `settings.toml` (`[network]`):

- `KAIROS_TURN_URLS` (comma-separated, e.g. `turn:turn.kairos.example:3478?transport=udp`)
- `KAIROS_TURN_USER`
- `KAIROS_TURN_PASS`

A production-ready template ships in `deploy/coturn.conf.example`.

## 8–16 Player Arcade Lobbies (*Winner-Stays*)

`kairos-signal` and `kairos-net` support multi-cabinet rooms (`8` to `16` players max) with deterministic queue rotation (`Winner-Stays`), automatic BLAKE3 Logic Mod checks per room, and live latency/seat telemetry inside `F4`.

## Deterministic Spectator Mode (`SpectatorSession`)

Spectators receive confirmed `[u16; 2]` per-frame input streams and step an isolated fixed-point `GameState` locally at 60 Hz (`SpectatorSession`), achieving bit-identical BLAKE3 digests without receiving heavy state snapshots.

- **Hotkeys:** `1` (P1 Shoulder), `2` (P2 Shoulder), `3` (`CameraMode::Broadcast` wide arena angle), `Esc` (leave stream / return to lobby).
- Visual debug overlays remain strictly disabled (`online_visual_lock = true`) during live streams.
