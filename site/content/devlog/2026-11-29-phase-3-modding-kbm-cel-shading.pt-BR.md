---
title: Fase 3 Concluída — Sandbox WASM, Controles Mouse+Teclado, Menus Autorais e Cel-Shading
date: 2026-11-29
phase: FASE 3
locale: pt-BR
media: /media/arena-360-telemetry.svg
mediaAlt: Arquitetura ultra-modável da Fase 3 do KAIROS com sandbox wasmi, controles Mouse + Teclado e pipeline Cel-Shading
summary: O KAIROS conclui a Fase 3 (Ultra-Modabilidade) junto com controles completos de Mouse + Teclado configuráveis, movimentação 360° fluida com Game Feel de impacto, menus Swiss-Brutalist autorais e Cel-Shading + Contornos Toon + pós-processamento editáveis em tempo real.
---

A **Fase 3 (Ultra-Modabilidade)** e a grande atualização de controles e estética de combate chegaram ao workspace, validadas por **71 testes passando** e determinismo bit-idêntico em BLAKE3.

### Principais Entregas

- **Sandbox WASM Stateless & VFS (`kairos-mod`):** Mods executam scripts `.wasm`/`.wat` via `wasmi` com **Fuel Metering** rígido (`50.000` instruções por hook) operando apenas sobre `custom_data: [u8; 4096]`, além de `ModVfs` com patching granular TOML e tabela declarativa `triggers.toml`.
- **Elenco Base (`Kuro` & `Kaze`) + Perfis Modáveis:** Dois lutadores completos no `/mods/base/` com `.glb` próprios, *root motion* a 60 Hz, fichas `profile.toml` (arquétipo, cor tema e atributos) e textos em `en` / `pt-BR` / `es`, junto ao modelo comentado em `/mods/template/`.
- **Mouse + Teclado Configuráveis & Game Feel 360°:** Controles modernos de PC (`WASD`, câmera no Mouse com trava de cursor durante o combate, `LMB`/`RMB`/`MMB`, habilidades em `F/Z/X/C/V`, `Espaço` Pulo, `Shift` Dash), tela completa de Configurações em 4 abas (`Vídeo & FPS`, `Áudio`, `Interface`, `Controles`), FPS de renderização desacoplado (`60/120/144/Ilimitado` sem afetar os 60 Hz da simulação), aceleração/desaceleração 360° em `I48F16`, `InputBuffer` imune ao *hitstop*, *hitstop* por peso, *camera shake*, FOV dinâmico no dash e VFX 3D geométricos.
- **Cel-Shading, Contornos Toon e Filtros (`kairos-render` + `visuals.toml`):** Iluminação Cel-Shading configurável com *Fresnel rim light*, contornos *inverted-hull* e presets de pós-processamento (`Nenhum`, `SwissBrutalist`, `AnimeCel`, `ComicHalftone`) ajustáveis ao vivo no Editor `F1` e ignorados no hash BLAKE3 do modo online.
