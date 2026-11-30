---
title: Release Candidate v0.1 — IA de CPU, Bucle al Mejor de 3, Arena 3D y Luchadores CC0
date: 2026-11-30
phase: RELEASE CANDIDATE v0.1
locale: es
media: /media/arena-360-telemetry.svg
mediaAlt: KAIROS Release Candidate v0.1 con IA determinista, bucle al Mejor de 3, arena 3D Swiss Brutalist y modelos CC0
summary: KAIROS alcanza Release Candidate v0.1 como aplicación jugable completa con IA de CPU determinista, combate al Mejor de 3 con KO dramático, arena 3D Swiss Brutalist con sombras de contacto, modelos 3D reales CC0 para Kuro y Kaze y empaquetado portátil Windows/Linux.
---

Con los Checkpoints 1–5 completados, **KAIROS v0.1** cierra el ciclo completo de juego ejecutable manteniendo determinismo exacto en `I48F16` tanto en modo local como en rollback P2P.

### Novedades de RC v0.1

- **Oponente CPU Determinista (`kairos-sim::ai`):** `CpuController` opera 100% en enteros y punto fijo (`I48F16` + SplitMix64 determinista), con tres niveles (`Fácil` / `Normal` / `Difícil`), tiempos de reacción calibrados, *Perfect Parry*, castigos de *whiff*, presión con proyectiles y *Kairós Cancel*.
- **Bucle al Mejor de 3 y KO Dramático:** Transiciones por `RoundPhase::{Intro, Fighting, Ko, MatchOver}` con reloj regresivo de 99s (`5940` cuadros), conservación del 25% de barra Kairós entre asaltos, regeneración automática en Entrenamiento, SFX de Round/Fight/KO, cámara lenta local (`0.35x`) + zoom + *Impact Frames*, y pantalla final de Victoria con métricas y Revancha inmediata.
- **Arena 3D Swiss Brutalist y Sombras de Contacto (`kairos-render`):** Geometría procedural desde `cfg.arena` con cuadrícula métrica, anillos espaciales (`3m`, `6m`, `9m`), bordillos y pilares tintados por `EdgeProp` con *dither* Bayer cerca de la cámara, niebla atmosférica y sombras de contacto dinámicas según la altura del salto.
- **Modelos 3D Reales CC0 para Kuro y Kaze:** Integración de `Knight.glb` y `Rogue_Hooded.glb` (KayKit Adventures CC0, atribuidos en `mods/base/CREDITS.md`) vía `import-fighter` con colores de paleta en vértice, armas y capas ancladas a huesos (`attachments`), altura normalizada (`1.78m` / `1.73m`), frente `+X` y las 24 pistas de animación mapeadas.
- **Empaquetado Portátil:** `tools/package_release.ps1` y `tools/package_release.sh` generan paquetes autónomos en `dist/kairos-v0.1-{windows,linux}` listos para distribuir.
