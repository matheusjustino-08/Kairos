---
title: KAIROS v1.0 — Game Feel Calibrado, Salas Arcade, Espectador, Mod Hub y Launcher Tauri
date: 2026-12-01
phase: KAIROS v1.0
locale: es
media: /media/arena-360-telemetry.svg
mediaAlt: Lanzamiento KAIROS v1.0 con interpolación visual alpha, Salas Arcade de 16 jugadores, Espectador determinista, Mod Hub y Launcher Tauri v2
summary: KAIROS alcanza la versión v1.0 uniendo un Game Feel 360° calibrado (interpolación alpha, cámara anti-cross-up, máx. 1 Air-Dash por salto e IA con compromiso humano) con el ecosistema completo de la Fase 4 (respaldo TURN coturn, Salas Arcade 8–16 jugadores, Espectador determinista, Hub R2, protocolo kairos:// y Launcher Tauri v2).
---

Con la **Parte I (Game Feel)** y la **Parte II (Ecosistema de Fase 4)** completadas, **KAIROS v1.0** pasa de Release Candidate a un ecosistema completo de lucha 3D en arena determinista.

### Parte I — Game Feel y Combate Preciso

- **Frame-Pacing Fluido (Interpolación `alpha`):** `kairos-app` limita `dt` a `0.05s` y hasta `2` pasos lógicos por cuadro mientras interpola posición y rotación visual vía `alpha = accumulator / (1.0 / 60.0)`, ofreciendo fluidez de 60/120/144Hz sin alterar el núcleo fijo `I48F16`.
- **Cámara Anti-Cross-Up:** Amortiguación exponencial independiente de FPS estabiliza el encuadre (`lerp(p1, p2, 0.62)`), protege el suelo (`y >= 0.6m`), frena giros bruscos en cruces `< 1.1m` y alterna entre Soft Lock-On y Cámara Libre 360° con `Tab`.
- **Controles Simplificados y Corrección del Air-Dash:** Controles centrados en `WASD`, `Ratón`, `LMB` (Ataque/Combo), `RMB` (Guardia/Parry 5f), `Shift` (Snap-Step), `Space` (Salto), `F` (Pesado/Ruptura), `E` (Especial), `Q` (Kairós Cancel) y `Tab`. `FighterState` permite como máximo **1 Air Snap-Step horizontal por salto**, reiniciándose solo al tocar suelo (`grounded == true`).
- **IA con Compromiso Humano:** `CpuController` sostiene intenciones durante `15–35` cuadros con latencia calibrada y enfriamiento mínimo de `90` cuadros entre proyectiles.

### Parte II — Ecosistema Completo de Fase 4

- **Respaldo TURN (`coturn`) y Salas Arcade (8–16 jugadores):** `kairos-net` y `kairos-signal` incorporan servidores ICE/TURN (`deploy/coturn.conf.example`) y colas *Winner-Stays*.
- **Modo Espectador Determinista (`SpectatorSession`):** Simula flujos de entrada `[u16; 2]` a 60 Hz con `CameraMode::Broadcast` (`1`/`2`/`3`/`Esc`), validado bit a bit en loopback de 300 cuadros.
- **Mod Hub, `validate-mod`, `kairos://` y Descarga Segura en Sandbox:** CLI `validate-mod`, cliente Cloudflare R2 S3 SigV4 (`site/src/lib/r2.ts`), catálogo `/mods`, extracción protegida contra *zip-slip* en `mods/downloaded/` y URIs `kairos://`.
- **Launcher Swiss-Brutalist en Tauri v2 (`launcher/`):** Perfiles de modpack con hash BLAKE3 en vivo, botón **JUGAR**, integración `import-fighter`, Mod Hub, enlaces `kairos://` y lector de `latest.json`.
