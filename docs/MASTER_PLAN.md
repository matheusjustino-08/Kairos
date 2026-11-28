# KAIROS — Master Plan

## Visão
Engine própria **3D Arena Fighter Competitivo** construída em **Rust**, unindo a liberdade espacial em 360° e câmera atrás do ombro do gênero (*Naruto Storm 4 / Jump Force*) com **frame data real, neutral justo, zero *jank* e *rollback netcode* P2P determinístico**. Projetada desde o dia 1 como uma **máquina virtual de luta ultra modável**.

## Stack Oficial
- **Linguagem:** Rust (Edition 2024)
- **Matemática Simulação:** `fixed` (`I48F16`) + LUTs determinísticas (`const fn`)
- **Matemática Render:** `glam` (`f32`) — isolada estritamente fora de `kairos-math` e `kairos-sim`
- **Gráficos 3D:** `wgpu` (Vulkan / DX12 / Metal) + `gltf` (`.glb`), skinning na GPU, Cel-Shading + *Fresnel rim* + contornos Toon *inverted-hull*, filtros pós-processamento em tela cheia (`visuals.toml`), câmera *behind-the-shoulder* por cliente local com *dithering* Bayer e VFX geométricos 3D (com FPS de render desacoplado de 60 Hz a Ilimitado + VSync)
- **Janela / Input / UI:** `winit` (com captura de cursor em combate ativo), `gilrs` (gamepad), roteador configurável Mouse + Teclado (`controls.toml`), `egui` + `egui-wgpu` + `egui-winit` (Menus/HUD/Configurações Swiss Brutalist em `ui.painter()` + Editor Técnico `F1`)
- **Rollback & Rede:** `ggrs` + `matchbox_socket` (WebRTC P2P) + servidor de sinalização (`crates/kairos-signal` em `axum` + WebSockets) + handshake BLAKE3 + fallback TURN (`coturn` na Fase 4)
- **Replays & Diagnóstico:** Formato binário `.krep` (`postcard`) com *Replay Takeover* e exportação de *Desync Report*
- **Modding:** `serde` + `toml` + `notify` (hot-reload) + `wasmi` (WASM *stateless* com *fuel metering* na Fase 3) + `blake3`
- **Internacionalização (i18n):** `en` (fallback), `pt-BR` e `es` em arquivos externos TOML (`/locales/`, `mods/*/locales/*.toml`) para Engine e Mods, e dicionários TypeScript estritos no Site (sempre fora de `kairos-sim`)
- **Site v1 (`site/`):** **Next.js (App Router) + React + TypeScript (`strict: true`) + Tailwind CSS + GSAP (ScrollTrigger) + Lenis**, compilado com `output: 'export'` para hospedagem estática instantânea (Cloudflare Pages / Vercel)
- **Launcher (Fase 4):** Tauri (Rust) + protocolo `kairos://`
- **Hub de Mods (Fase 4):** Cloudflare R2 (zero egress) + validação no backend + integração com o Launcher

## Licenciamento (Source-Available, Não Comercial)
- **Engine, Launcher e Servidor:** PolyForm Noncommercial License 1.0.0 (apenas o autor detém direitos comerciais).
- **Contribuições:** CLA obrigatório via GitHub para preservar direitos comerciais do autor.
- **SDK, Templates de Mods e Exemplos:** MIT / CC0 (máxima liberdade para a comunidade criar mods).
- **Assets Base Oficiais:** CC BY-NC-SA 4.0.
