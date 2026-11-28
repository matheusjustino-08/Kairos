---
title: Phase 1–2 Complete — 3D Arena Fighter Pivot, WebRTC P2P & Replay Takeover
date: 2026-11-28
phase: PHASE 2
locale: en
media: /media/arena-360-telemetry.svg
mediaAlt: KAIROS 3D Arena Fighter 360-degree core architecture, frame data bar, and BLAKE3 P2P handshake diagram
summary: Complete refactor of KAIROS into a Competitive 3D Arena Fighter with free 360-degree movement, behind-the-shoulder local cameras, Matchbox WebRTC P2P + Axum signaling, BLAKE3 Logic-Mod handshakes, and bit-identical .krep replays.
---

KAIROS has pivoted cleanly from its initial rigid orbital-plane prototype into a **Competitive 3D Arena Fighter** engine written in pure **Rust (`Edition 2024`)**, uniting 360° spatial freedom with deterministic fixed-point (`I48F16`) *frame data* and P2P rollback.

### Key Deliverables Across Checkpoints 0–2

- **360° Arena Combat Core (`kairos-sim`):** Free camera/lock-on 360° running, jump physics with fixed-point gravity and air drift, stamina-gated Directional and Homing Dashes (cancelable on frame 4 or on hit), active 360° Guard with Guard Gauge & Guard Break, invulnerable Dodge + Hitstun Substitution escapes, and inline 3D Projectiles (`[Projectile; 8]`).
- **GPU Skinning & Camera (`kairos-render`):** 11 skeletal tracks baked at 60 Hz (`baked_motion.bin`), local **Behind-the-Shoulder** cameras per client (P1 sees behind P1; P2 sees behind P2), 4×4 Bayer ordered proximity dithering, and a hard-enforced `online_visual_lock` anti-cheat flag.
- **P2P Rollback & Signaling (`kairos-signal` + `kairos-net`):** Lightweight `axum` + WebSocket room signaling with 6-character codes paired with `matchbox_socket` WebRTC + `ggrs`, pre-match **BLAKE3 Logic-Mod Handshake** (ignoring Cosmetic Mods and locale translations), live RFC 3550 Ping/Jitter telemetry, `.krep` Replays (`postcard`), **Replay Takeover**, and automated **Desync Report** bundles.
