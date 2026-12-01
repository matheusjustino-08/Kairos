---
title: KAIROS v1.0 — Game Feel Calibrado, Salas Arcade, Espectador, Hub de Mods e Launcher Tauri
date: 2026-12-01
phase: KAIROS v1.0
locale: pt-BR
media: /media/arena-360-telemetry.svg
mediaAlt: Lançamento KAIROS v1.0 com interpolação de frame-pacing, Salas Arcade para 16 jogadores, Espectador determinístico, Hub de Mods e Launcher Tauri v2
summary: O KAIROS chega à versão v1.0 unindo Game Feel calibrado em 360 graus (interpolação visual alpha, câmera com proteção de cross-up, máx. 1 Air-Dash por pulo e IA com compromisso humano) ao ecossistema completo da Fase 4 (fallback TURN coturn, Salas de Fliperama 8–16 jogadores, Espectador determinístico, Hub R2, protocolo kairos:// e Launcher em Tauri v2).
---

Com a **Parte I (Game Feel)** e a **Parte II (Ecossistema da Fase 4)** concluídas, o **KAIROS v1.0** deixa o estado de Release Candidate e passa a entregar o ecossistema completo de jogo, rede multi-sala e modding verificado.

### Parte I — Game Feel & Combate Preciso

- **Frame-Pacing Liso (Interpolação `alpha`):** O loop em `kairos-app` limita `dt` a `0.05s` e no máximo `2` passos lógicos por quadro enquanto interpola posição e rotação visuais via `alpha = accumulator / (1.0 / 60.0)`, entregando fluidez real em monitores 60/120/144Hz sem tocar no determinismo `I48F16`.
- **Câmera Anti-Cross-Up:** Amortecimento exponencial independente de FPS estabiliza o enquadramento de duelo (`lerp(p1, p2, 0.62)`), trava o piso (`y >= 0.6m`), suaviza giros em cruzamentos `< 1.1m` e alterna entre Soft Lock-On e Câmera Livre 360° no `Tab`.
- **Controles Enxutos & Fim do Voo no Air-Dash:** Mapeamento padrão focado em `WASD`, `Mouse`, `LMB` (Ataque/Combo), `RMB` (Defesa/Parry 5f), `Shift` (Snap-Step), `Space` (Pulo), `F` (Pesado/Quebra), `E` (Especial), `Q` (Kairós Cancel) e `Tab`. O `FighterState` limita a no máximo **1 Air Snap-Step horizontal por pulo**, resetando apenas ao tocar o chão (`grounded == true`).
- **IA com Ritmo Humano:** O `CpuController` mantém compromissos de `15–35` frames por intenção tática com latência real por dificuldade e recarga mínima de `90` frames para projéteis.

### Parte II — Ecossistema Completo da Fase 4

- **Fallback TURN (`coturn`) & Salas Arcade (8–16 jogadores):** `kairos-net` e `kairos-signal` suportam injeção STUN/TURN (`deploy/coturn.conf.example`) e filas *Winner-Stays* com propagação automática de hash BLAKE3.
- **Modo Espectador Determinístico (`SpectatorSession`):** Espectadores simulam fluxos confirmados `[u16; 2]` a 60 Hz com `CameraMode::Broadcast` (`1`/`2`/`3`/`Esc`), validados bit a bit em teste loopback de 300 frames.
- **Mod Hub, `validate-mod`, `kairos://` & Download Seguro em Sandbox:** Novo binário `validate-mod`, adaptador Cloudflare R2 S3 SigV4 (`site/src/lib/r2.ts`), catálogo `/mods` no site, extração protegida contra *zip-slip* em `mods/downloaded/` e protocolo `kairos://`.
- **Launcher Swiss-Brutalist em Tauri v2 (`launcher/`):** Gerenciamento de perfis com digest BLAKE3 ao vivo, botão **JOGAR**, atalho `import-fighter`, aba Mod Hub, despachante `kairos://` e checagem de `latest.json`.
