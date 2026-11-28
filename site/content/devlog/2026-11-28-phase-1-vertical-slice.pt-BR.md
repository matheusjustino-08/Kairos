---
title: Fase 1 — Vertical Slice e GGRS SyncTest de 1.200 Frames
date: 2026-11-28
phase: FASE 1
locale: pt-BR
media: /media/phase1-wireframe.svg
media_alt: Cápsulas 3D wireframe, limites da arena octogonal e eixo orbital de sidestep
summary: Simulação determinística em I48F16, frame data do jab em TOML, renderizador wireframe em wgpu e verificação de rollback com 0 dessincronizações.
---

O *vertical slice* da **Fase 1** da engine **KAIROS** já compila e roda de ponta a ponta dividido em cinco crates Rust isolados (`Edition 2024`).

### Sistemas Entregues

- **Matemática em Ponto Fixo (`kairos-math`):** `Fix = I48F16`, `Vec2Fix`, `Vec3Fix`, colisão cápsula-cápsula `Capsule3D` em `i128` e tabela LUT `const fn` de `sin`/`cos`. Zero `f32` ou `f64` na simulação.
- **Mod Base Orientado a Dados (`kairos-mod`):** Status do lutador, arena octogonal convexa e `jab.toml` carregados diretamente de `/mods/base/` para ponto fixo, com traduções opcionais em `mods/base/locales/`.
- **Combate Orbital a 60 Hz (`kairos-sim`):** Eixo orbital dinâmico P1-P2 no plano XZ, *sidestep* lateral, trava de *tracking* no *startup* (`homing = false`), limpeza SOCD, `InputBuffer` de 60 frames, *hitstop*/*hitstun*/*blockstun* e transferência de *pushback* na parede.
- **Renderizador Wireframe & Rollback (`kairos-render` + `kairos-app`):** Cápsulas 3D em `wgpu 30` e `GGRS SyncTestSession` (`check_distance = 4`) com deduplicação de `SimEvent`.

### Verificação de Determinismo

```text
KAIROS SyncTest OK: frames=1200, check_distance=4, rollbacks=1195, unique_events=39
blake3=6ab9f62386b5e39f95904c0ae35055271e8290d1474d20bbc2baecbcb63b29a1
```

Próximo passo: colocar o Site v1 estático no ar e iniciar a **Fase 2** (importação `.glb` + Asset Baker determinístico, editor in-game `egui` e WebRTC P2P).
