---
title: Fases 1–2 Completadas — Pivote 3D Arena Fighter, Red P2P y Replay Takeover
date: 2026-11-28
phase: FASE 2
locale: es
media: /media/arena-360-telemetry.svg
mediaAlt: Diagrama del núcleo 3D Arena Fighter 360° de KAIROS, barra de frame data y handshake P2P BLAKE3
summary: Refactorización completa de KAIROS hacia 3D Arena Fighter Competitivo con movimiento libre 360°, cámara local behind-the-shoulder, red WebRTC con matchbox_socket + axum, handshake BLAKE3 y replays .krep idénticos bit a bit.
---

**KAIROS** ha completado su pivote hacia el género **3D Arena Fighter Competitivo** en **Rust (`Edition 2024`)**, combinando libertad espacial de 360° y combate aéreo con *frame data* real y *rollback netcode* P2P determinista en punto fijo (`I48F16`).

### Entregas Principales (Checkpoints 0–2)

- **Núcleo Arena Fighter 360° (`kairos-sim`):** Carrera libre en 360°, salto con gravedad y *air drift* deterministas, Dash Direccional / Homing Dash cancelable con coste de *stamina*, Guardia 360° con *Guard Gauge* y ruptura real, Esquiva/Sustitución punible y arreglo fijo de Proyectiles 3D (`[Projectile; 8]`).
- **Skinning GPU y Cámara Behind-the-Shoulder (`kairos-render`):** 11 animaciones en `.glb` horneadas a 60 Hz (`baked_motion.bin`), cámara local detrás del hombro de cada cliente (P1 ve P1; P2 ve P2), *dithering* Bayer 4×4 y bloqueo visual anti-trampas en partidas en línea.
- **Online P2P y Replays `.krep` (`kairos-signal` + `kairos-net`):** Servidor de señalización `axum` con códigos de 6 caracteres, `matchbox_socket` + `ggrs`, Handshake **BLAKE3** exclusivo para Logic Mods (ignorando Cosmetic Mods e idiomas), telemetría Ping/Jitter, replays automáticos `.krep`, **Replay Takeover** y exportación de **Desync Report**.
