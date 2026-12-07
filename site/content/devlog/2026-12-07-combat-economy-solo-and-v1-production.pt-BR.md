---
title: KAIROS v1.0.1 — Combate Completo (Agarrão, EX & Super), IA Adaptativa, Modos Solo & Infraestrutura Persistente
date: 2026-12-07
phase: KAIROS v1.0.1
locale: pt-BR
media: /media/arena-360-telemetry.svg
mediaAlt: KAIROS v1.0.1 com sistema de agarrão e Throw Tech, barra Kairós 25/50/100, modos Arcade/Combo Trials/Sobrevivência, Mod Studio multi-golpes e persistência Postgres
summary: O KAIROS fecha o ciclo completo de combate e produto: agarrões com Throw Tech de 7 frames, Command Grab do Tetsuo, Launchers + Ground Bounce, economia 25/50/100 da Barra Kairós com Super de 14f, 7 perfis de IA adaptativa, Arcade/Combo Trials/Sobrevivência, gravação de Dummy 300f, diferenciação visual 3D dos 4 lutadores, calibração ao vivo de Gamepad, Mod Studio multi-golpes, instalador Windows (.exe) e ranking ELO persistente no Supabase.
---

Com este pacote de fechamento, o **KAIROS** evolui do Vertical Slice v1.0 para um jogo de luta 3D completo em **combate, conteúdo solo, ferramentas de modding e infraestrutura online R$ 0 (sem cartão de crédito)**.

### Sistema de Combate, Economia Kairós & Modos Solo

- **Agarrão, Throw Tech & Command Grab:** Novo agarrão direcional (`G` ou `LMB+RMB`, `6f` de startup) que vence a guarda comum (`RMB`), gera *Wall-Splat* na borda ao jogar para trás e traz janela determinística de escape (**Throw Tech** em `7f`), além do **Command Grab (`titan_suplex`)** do Tetsuo imune a Tech comum.
- **Launchers, Antiaéreos, Ground Bounce & Trade:** Golpes com `launcher`, `anti_air` e `ground_bounce` (limitado a 1 por combo para respeitar o sistema anti-infinito) e prioridade determinística (`Super > Pesado/EX > Médio > Leve`) com **Trade** simultâneo.
- **Economia Completa da Barra Kairós (`25 / 50 / 100`):** Retenção de `25%` entre rounds e 3 usos táticos: **`25%` Especial EX** (`Shift+E` / `E+F`), **`50%` Kairós Cancel** (`Q`) e **`100%` Super Ataque** (`E+Q`) com *Super Flash* de `14f` e zoom dinâmico.
- **IA Adaptativa, Record/Playback & Solo:** 7 perfis de CPU (`Balanced`, `Aggressive`, `Defensive`, `Technical`, `Grappler`, `Zoner`, `Unpredictable`) com leitura dos últimos 6 ataques contra repetição; gravação/loop do Dummy no Treino (`F10`/`F11`, até `300f`); e novos modos **Arcade** (escada de 4 lutas), **Combo Trials** (16 desafios ao vivo) e **Sobrevivência** (`+25%` HP + recorde salvo).

### Visual 3D, Ferramentas & Infraestrutura Persistente

- **Elenco Visualmente Distinto & Calibração de Gamepad:** Suporte a `width_scale` e `palette_tint` cosméticos diferenciando **Kuro**, **Kaze** (`Rogue_Hooded.glb` ágil), **Tetsuo** (`Barbarian.glb` `1.96m` / `1.24x` + machado 2M) e **Vex** (`Mage.glb` `1.72m` / `0.88x` + cajado 2M e grimório), além de calibração ao vivo de controle (`gamepad_deadzone`, radar de analógico e **Testar Vibração**).
- **Mod Studio Multi-Golpes & Instalador `.exe`:** Criação de múltiplos golpes e cadeias de cancel (`triggers.toml`), flags visuais, botão direto **Testar no Modo Treino** (`--mod --mode training --fighter`) e gerador **Inno Setup** (`KAIROS-Setup-v1.0.exe`).
- **Online Persistente R$ 0:** `kairos-signal` no Render com medição real de RTT (`/ping`), aquecimento automático (`/healthz`), persistência de ELO/histórico no **Supabase Postgres** e submissão de mods no `/mods` funcionando imediatamente via GitHub Issue pré-preenchida (zero necessidade de cartão).

### Métricas Verificadas

- **`cargo test -j 2 --workspace`:** **152 testes passando**, `0` falhas, `0` warnings (`+3` testes unitários do Launcher Tauri e `6/6` no `kairos-signal` com chaves `sb_secret_`).
- **Determinismo 1.200 frames (`--headless-check 1200`):** digest BLAKE3 bit-a-bit idêntico `b0d1910df0dc061d9f5f16844beafeabe3aa9ea34e8903a74a6c1d75ab207e5b` e `mods/base` validado (`v1.2.0`).
