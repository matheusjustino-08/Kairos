---
title: Fase 1 — Vertical Slice y GGRS SyncTest de 1.200 Cuadros
date: 2026-11-28
phase: FASE 1
locale: es
media: /media/phase1-wireframe.svg
media_alt: Cápsulas 3D wireframe, límites de arena octogonal y eje orbital de sidestep
summary: Simulación determinista en I48F16, frame data del jab en TOML, renderizador wireframe en wgpu y verificación de rollback con 0 desincronizaciones.
---

El *vertical slice* de la **Fase 1** del motor **KAIROS** compila y opera de principio a fin a través de cinco crates Rust aislados (`Edition 2024`).

### Sistemas Implementados

- **Matemática de Punto Fijo (`kairos-math`):** `Fix = I48F16`, `Vec2Fix`, `Vec3Fix`, colisión exacta `Capsule3D` en `i128` y tabla LUT `const fn` de `sin`/`cos`. Cero `f32` o `f64` en simulación.
- **Mod Base Basado en Datos (`kairos-mod`):** Estadísticas, arena octogonal convexa y `jab.toml` cargados desde `/mods/base/` directamente a punto fijo, con soporte opcional de idiomas en `mods/base/locales/`.
- **Combate Orbital a 60 Hz (`kairos-sim`):** Eje orbital dinámico P1-P2 en XZ, *sidestep* lateral, bloqueo de *tracking* en *startup* (`homing = false`), limpieza SOCD, `InputBuffer` de 60 cuadros, *hitstop*/*hitstun*/*blockstun* y transferencia de *pushback* en pared.
- **Renderizador Wireframe y Rollback (`kairos-render` + `kairos-app`):** Cápsulas 3D en `wgpu 30` y `GGRS SyncTestSession` (`check_distance = 4`) con deduplicación de `SimEvent`.

### Verificación de Determinismo

```text
KAIROS SyncTest OK: frames=1200, check_distance=4, rollbacks=1195, unique_events=39
blake3=6ab9f62386b5e39f95904c0ae35055271e8290d1474d20bbc2baecbcb63b29a1
```

Siguiente hito: publicar el Sitio v1 estático y avanzar hacia la **Fase 2** (importación `.glb` + Asset Baker, editor in-game `egui` y red P2P WebRTC).
