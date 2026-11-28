---
title: Fases 1–2 Concluídas — Pivô 3D Arena Fighter, Rede P2P e Replay Takeover
date: 2026-11-28
phase: FASE 2
locale: pt-BR
media: /media/arena-360-telemetry.svg
mediaAlt: Diagrama do núcleo 3D Arena Fighter 360° do KAIROS, barra de frame data e handshake P2P BLAKE3
summary: Refatoração completa do KAIROS para 3D Arena Fighter Competitivo com movimentação livre em 360°, câmera local behind-the-shoulder, rede WebRTC via matchbox_socket + axum, handshake BLAKE3 e replays .krep bit-idênticos.
---

O **KAIROS** concluiu o pivô completo para o gênero **3D Arena Fighter Competitivo** em **Rust (`Edition 2024`)**, unindo liberdade espacial em 360° e combate aéreo com *frame data* honesta e *rollback netcode* P2P determinístico em ponto fixo (`I48F16`).

### Entregas Principais (Checkpoints 0–2)

- **Núcleo Arena Fighter 360° (`kairos-sim`):** Corrida livre em 360° relativa ao *lock-on* de cada lutador, pulo com gravidade e *air drift* determinísticos, Dash Direcional / Homing Dash cancelável com custo de *stamina*, Defesa com *Guard Gauge* e quebra de guarda real, Esquiva/Substituição com janela de punição e array fixo de Projéteis 3D (`[Projectile; 8]`).
- **Skinning GPU & Câmera Behind-the-Shoulder (`kairos-render`):** 11 animações no `.glb` assadas a 60 Hz (`baked_motion.bin`), câmera local centrada atrás do ombro do próprio lutador (P1 atrás do P1; P2 atrás do P2), *dithering* ordenado Bayer 4×4 e trava anti-cheat visual (`online_visual_lock`) no online.
- **Online P2P & Replays `.krep` (`kairos-signal` + `kairos-net`):** Servidor de sinalização em `axum` com salas de 6 caracteres, `matchbox_socket` + `ggrs`, Handshake **BLAKE3** exclusivo para Logic Mods (ignorando Cosmetic Mods e idiomas), medidor de Ping/Jitter em tempo real, gravação automática `.krep`, **Replay Takeover** com retorno em 1 botão e exportação completa de **Desync Report**.
