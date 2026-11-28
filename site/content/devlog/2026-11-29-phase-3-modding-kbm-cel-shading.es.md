---
title: Fase 3 Completa — Sandbox WASM, Ratón + Teclado Configurables, UI Propia y Cel-Shading
date: 2026-11-29
phase: FASE 3
locale: es
media: /media/arena-360-telemetry.svg
mediaAlt: Arquitectura ultra-modificable Fase 3 de KAIROS con sandbox wasmi, controles de Ratón + Teclado y pipeline Cel-Shading
summary: KAIROS completa la Fase 3 (Ultra-Modabilidad) junto con controles configurables de Ratón + Teclado, movimiento 360° fluido con Game Feel de impacto, menús Swiss-Brutalist de autor y Cel-Shading + Contornos Toon + filtros de post-proceso editables en vivo.
---

La **Fase 3 (Ultra-Modabilidad)** y la renovación completa de controles y acabado visual ya están integradas y verificadas con **71 pruebas superadas** en el workspace y determinismo BLAKE3 exacto.

### Entregas Principales

- **Sandbox WASM Stateless y VFS (`kairos-mod`):** Los mods ejecutan `.wasm`/`.wat` con `wasmi` y **Fuel Metering** (`50.000` instrucciones por hook) operando únicamente sobre `custom_data: [u8; 4096]`, junto con `ModVfs` para parches TOML granulares y tabla declarativa `triggers.toml`.
- **Plantilla Base (`Kuro` & `Kaze`) + Fichas Modificables:** Dos luchadores jugables en `/mods/base/` con modelos `.glb` propios, *root motion* a 60 Hz, perfiles `profile.toml` y textos en `en` / `pt-BR` / `es`, además de `/mods/template/`.
- **Ratón + Teclado Configurables y Game Feel 360°:** Esquema moderno para PC (`WASD`, cámara con Ratón y captura de cursor en combate, `LMB`/`RMB`/`MMB`, habilidades `F/Z/X/C/V`, `Espacio` salto, `Shift` dash), menú completo de Ajustes en 4 pestañas (`Vídeo y FPS`, `Audio`, `Interfaz`, `Controles`), límite de FPS desacoplado (`60/120/144/Ilimitado` manteniendo 60 Hz de simulación), inercia 360° en `I48F16`, `InputBuffer` inmune al *hitstop*, sacudida de cámara, FOV dinámico en dash y VFX 3D geométricos.
- **Cel-Shading, Contornos Toon y Filtros (`kairos-render` + `visuals.toml`):** Cel-Shading multibanda con luz *Fresnel rim*, contornos *inverted-hull* y presets de post-proceso (`Ninguno`, `SwissBrutalist`, `AnimeCel`, `ComicHalftone`) ajustables en vivo desde el Editor `F1` y excluidos del hash BLAKE3 en línea.
