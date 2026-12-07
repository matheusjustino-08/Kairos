---
title: KAIROS v1.0.1 — Combate Completo (Agarres, EX y Super), IA Adaptativa, Modos Solo e Infraestructura Persistente
date: 2026-12-07
phase: KAIROS v1.0.1
locale: es
media: /media/arena-360-telemetry.svg
mediaAlt: KAIROS v1.0.1 con agarres y Throw Tech, barra Kairós 25/50/100, modos Arcade/Combo Trials/Supervivencia, Mod Studio multigolpe y persistencia en Postgres
summary: KAIROS completa su ciclo de combate 3D y ecosistema de producto: agarres direccionales con Throw Tech de 7 cuadros, Command Grab de Tetsuo, Launchers + Ground Bounce, economía 25/50/100 de Barra Kairós con Super de 14f, 7 perfiles de IA adaptativa, modos Arcade/Combo Trials/Supervivencia, grabación de Dummy de 300f, diferenciación visual 3D de los 4 luchadores, calibración en vivo de mando, Mod Studio multigolpe, instalador Windows (.exe) y ranking ELO persistente en Supabase.
---

Con este cierre, **KAIROS** pasa del Vertical Slice inicial a un ecosistema completo de Arena 3D tanto en **profundidad de combate y modos individuales** como en **herramientas visuales de creación e infraestructura en línea sin coste**.

### Combate, Economía Kairós y Modos Solo

- **Agarres, Throw Tech y Command Grab:** Agarre direccional rápido (`G` o `LMB+RMB`, `6f` de startup) que supera la guardia (`RMB`), provoca *Wall-Splat* hacia atrás y ofrece una ventana determinista de escape (**Throw Tech** en `7f`), junto al **Command Grab (`titan_suplex`)** de Tetsuo.
- **Launchers, Antiaéreos, Ground Bounce y Trade:** Soporte en `moves/*.toml` para `launcher`, `anti_air` y `ground_bounce` (máx. 1 por combo), además de prioridad determinista (`Super > Pesado/EX > Medio > Ligero`) con **Trade** simultáneo.
- **Economía Completa (`25 / 50 / 100`):** Retiene `25%` entre rondas para **`25%` Especial EX** (`Shift+E` / `E+F`), **`50%` Kairós Cancel** (`Q`) y **`100%` Super Ataque** (`E+Q`) con *Super Flash* de `14f` y zoom dinámico.
- **IA Adaptativa, Grabación 300f y Modos Solo:** 7 perfiles en `CpuProfile` leen repeticiones en los últimos 6 ataques; el Entrenamiento (`F2`) graba/reproduce al Dummy hasta `300f` (`F10`/`F11`); y se suman **Arcade** (4 combates), **Combo Trials** (16 desafíos en vivo) y **Supervivencia** (`+25%` HP y récord guardado).

### Diferenciación Visual 3D, Modding e Infraestructura Gratuita

- **Siluetas 3D Distintas y Calibración de Mando:** `width_scale` y `palette_tint` cosméticos distinguen claramente a **Kuro**, **Kaze**, **Tetsuo** (`1.96m` / `1.24x` + hacha 2M) y **Vex** (`1.72m` / `0.88x` + báculo 2M y grimorio), junto al calibrador en vivo (`gamepad_deadzone`, radar de stick y **Probar Vibración**).
- **Mod Studio Multigolpe e Instalador `.exe`:** Edición de varios golpes, cadenas de cancel en `triggers.toml`, botón directo **Probar en Entrenamiento** (`--mod --mode training --fighter`) e instalador **Inno Setup** (`KAIROS-Setup-v1.0.exe`).
- **Producción Gratuita sin Tarjeta:** `kairos-signal` en Render con RTT real (`/ping`), precalentamiento (`/healthz`), persistencia de ELO en **Supabase Postgres** y envío de mods vía GitHub Issue prellenada sin necesidad de tarjeta bancaria.

### Métricas Verificadas

- **`cargo test -j 2 --workspace`:** **152 pruebas aprobadas**, `0` fallos, `0` advertencias (`+3/3` en `kairos-launcher` y `6/6` en `kairos-signal` con soporte `sb_secret_`).
- **Determinismo Headless 1.200 cuadros:** hash BLAKE3 idéntico `b0d1910df0dc061d9f5f16844beafeabe3aa9ea34e8903a74a6c1d75ab207e5b` con `mods/base` `v1.2.0` validado.
