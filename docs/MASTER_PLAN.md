# KAIROS — Master Plan

## Visão
Engine própria **3D Arena Fighter Competitivo** construída em **Rust**, unindo a liberdade espacial em 360° e câmera atrás do ombro do gênero (*Naruto Storm 4 / Jump Force*) com **frame data real, neutral justo, zero *jank* e *rollback netcode* P2P determinístico**. Projetada desde o dia 1 como uma **máquina virtual de luta ultra modável**.

## Stack Oficial
- **Linguagem:** Rust (Edition 2024)
- **Matemática Simulação:** `fixed` (`I48F16`) + LUTs determinísticas (`const fn`)
- **Matemática Render:** `glam` (`f32`) — isolada estritamente fora de `kairos-math` e `kairos-sim`
- **Gráficos 3D:** `wgpu` (Vulkan / DX12 / Metal) + `gltf` (`.glb`), skinning na GPU com crossfade pose-a-pose (`0.07s`), Cel-Shading + *Fresnel rim* + contornos Toon *inverted-hull*, filtros pós-processamento (`visuals.toml`) + **Impact Frames**, câmera híbrida estilo *Armored Core VI* com *dithering* Bayer e VFX geométricos 3D (FPS desacoplado de 60 Hz a Ilimitado + VSync)
- **Áudio Procedural:** `cpal` (`0.18.2`) sintetizando SFX industriais/brutalistas em memória a `44.1 kHz` guiados por `SimEvent`s deduplicados (zero arquivos `.wav`/`.ogg` e fallback silencioso *headless*)
- **Janela / Input / UI:** `winit` (com captura de cursor em combate ativo), `gilrs` (gamepad), roteador configurável Mouse + Teclado (`controls.toml`, incluindo **Kairós Cancel** em `Q`), `egui` + `egui-wgpu` + `egui-winit` (Menus/HUD com barras de **Postura** e **Kairós** em `ui.painter()` + Editor Técnico `F1`)
- **Rollback & Rede:** `ggrs` + `matchbox_socket` (WebRTC P2P) + servidor de sinalização (`crates/kairos-signal` em `axum` + WebSockets) + handshake BLAKE3 + fallback TURN (`coturn` na Fase 4)
- **Replays & Diagnóstico:** Formato binário `.krep` (`postcard`) com *Replay Takeover* e exportação de *Desync Report*
- **Modding:** `serde` + `toml` + `notify` (hot-reload) + `wasmi` (WASM *stateless* com *fuel metering* na Fase 3) + `blake3`
- **Internacionalização (i18n):** `en` (fallback), `pt-BR` e `es` em arquivos externos TOML (`/locales/`, `mods/*/locales/*.toml`) para Engine e Mods, e dicionários TypeScript estritos no Site (sempre fora de `kairos-sim`)
- **Site v1 (`site/`):** **Next.js (App Router) + React + TypeScript (`strict: true`) + Tailwind CSS + GSAP (ScrollTrigger) + Lenis**, compilado com `output: 'export'` para hospedagem estática instantânea (Cloudflare Pages / Vercel)
- **Launcher (v1.0):** Tauri v2 (`launcher/`) em Rust + TypeScript *Swiss-Brutalist* com perfis de modpack, protocolo `kairos://` (`--uri` / `--profile`) e verificação de atualização (`deploy/latest.json.example`)
- **Hub de Mods & Rede v1.0:** Cloudflare R2 (`site/src/lib/r2.ts`, `/mods`), validador `validate-mod`, download automático seguro no lobby contra *zip-slip* + verificação BLAKE3, fallback TURN (`coturn` + `deploy/coturn.conf.example`), Salas Arcade (8–16 jogadores) e Modo Espectador determinístico (`SpectatorSession`)

## Licenciamento (Source-Available, Não Comercial)
- **Engine, Launcher e Servidor:** PolyForm Noncommercial License 1.0.0 (apenas o autor detém direitos comerciais).
- **Contribuições:** CLA obrigatório via GitHub para preservar direitos comerciais do autor.
- **SDK, Templates de Mods e Exemplos:** MIT / CC0 (máxima liberdade para a comunidade criar mods).
- **Assets Base Oficiais:** CC BY-NC-SA 4.0.
