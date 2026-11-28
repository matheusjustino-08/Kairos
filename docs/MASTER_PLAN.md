# KAIROS — Master Plan

## Visão
Engine própria 3D de jogo de luta com profundidade e esquiva lateral (*sidestep*), construída em **Rust**, projetada desde o dia 1 como uma **máquina virtual de luta ultra modável** com *rollback netcode* (P2P).

## Stack Oficial
- **Linguagem:** Rust (Edition 2024)
- **Matemática Simulação:** `fixed` (`I48F16`) + `cordic` / LUTs determinísticas
- **Matemática Render:** `glam` (`f32`)
- **Gráficos 3D:** `wgpu` (Vulkan / DX12 / Metal) + `gltf` (`.glb`)
- **Janela / Input / UI:** `winit`, `gilrs`, `egui` + `egui-wgpu`
- **Rollback & Rede:** `ggrs` + `matchbox_socket` (WebRTC P2P) + servidor de sinalização (`axum`) + fallback TURN (`coturn`)
- **Modding:** `serde` + `toml` + `notify` (hot-reload) + `wasmi` (WASM com *fuel metering*) + `blake3`
- **Internacionalização (i18n):** `en` (fallback), `pt-BR` e `es` em arquivos externos TOML/JSON para Engine (`/locales/`), Mods (`locales/*.toml`) e Site v1 (sempre fora de `kairos-sim`)
- **Launcher (Fase 4):** Tauri (Rust) + protocolo `kairos://`
- **Site v1 (Fase 1):** Estático em `site/` (Landing, Devlog `.md` e Doações com destaque regional: PIX / Apoia.se / Ko-fi / GitHub Sponsors)
- **Hub de Mods (Fase 4):** Cloudflare R2 (zero egress) + validação no backend + integração com o Launcher

## Licenciamento (Source-Available, Não Comercial)
- **Engine, Launcher e Servidor:** PolyForm Noncommercial License 1.0.0 (apenas o autor detém direitos comerciais).
- **Contribuições:** CLA obrigatório via GitHub para preservar direitos comerciais do autor.
- **SDK, Templates de Mods e Exemplos:** MIT / CC0 (máxima liberdade para a comunidade criar mods).
- **Assets Base Oficiais:** CC BY-NC-SA 4.0.
