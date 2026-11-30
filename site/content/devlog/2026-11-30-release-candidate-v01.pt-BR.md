---
title: Release Candidate v0.1 — IA de CPU, Loop Melhor de 3, Arena 3D & Lutadores CC0
date: 2026-11-30
phase: RELEASE CANDIDATE v0.1
locale: pt-BR
media: /media/arena-360-telemetry.svg
mediaAlt: KAIROS Release Candidate v0.1 com IA determinística, loop Melhor de 3, arena 3D Swiss Brutalist e lutadores CC0
summary: KAIROS atinge o Release Candidate v0.1 como jogo desktop completo e empacotável, unindo oponente CPU determinístico, loop Melhor de 3 com KO dramático, arena 3D Swiss Brutalist com sombras de contato, modelos 3D reais CC0 para Kuro e Kaze e scripts de distribuição Windows/Linux.
---

Com os Checkpoints 1–5 concluídos, o **KAIROS v0.1** fecha o ciclo completo de aplicativo jogável preservando determinismo bit a bit em `I48F16` tanto offline quanto em rollback P2P.

### Novidades do RC v0.1

- **IA de CPU Determinística (`kairos-sim::ai`):** Oponente `CpuController` executado 100% em ponto fixo e inteiros (zero `f32`/`f64`), com três dificuldades (`Fácil` / `Normal` / `Difícil`), janelas de reação calibradas, tentativas de *Perfect Parry*, punições de *whiff*, zoneamento por projéteis e *Kairós Cancel*.
- **Loop Melhor de 3, Cronômetro & KO Dramático:** Partidas avançam por `RoundPhase::{Intro, Fighting, Ko, MatchOver}` com relógio regressivo de 99s (`5940` frames), retenção de 25% do medidor Kairós entre rounds, auto-regeneração dedicada no Modo Treino, SFX procedurais de Round/Fight/KO, câmera lenta local no KO (`0.35x`) com zoom + *Impact Frames* e tela final de Vitória com estatísticas de combate e Revanche em 1 clique.
- **Arena 3D Swiss Brutalist & Sombras de Contato (`kairos-render`):** Piso arquitetônico procedural gerado de `cfg.arena` com malha métrica de 1m/3m, anéis espaciais (`3m`, `6m`, `9m`), meios-fios e pilares coloridos por `EdgeProp` (com *dither* Bayer perto da câmera), névoa atmosférica e sombras de contato em `y = 0.012` responsivas à altura do salto.
- **Modelos 3D Reais CC0 para Kuro & Kaze:** Personagens `Knight.glb` e `Rogue_Hooded.glb` (KayKit Adventures CC0, creditados em `mods/base/CREDITS.md`) integrados via `import-fighter` com cores de paleta assadas em vértice, armas/capas acopladas diretamente aos ossos (`attachments`), altura normalizada (`1,78m` / `1,73m`), frente em `+X` e todas as 24 animações canônicas mapeadas.
- **Empacotamento Portátil:** Scripts `tools/package_release.ps1` e `tools/package_release.sh` produzem pacotes autônomos em `dist/kairos-v0.1-{windows,linux}` validados fora da raiz Cargo.
