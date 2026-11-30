# KAIROS — Roadmap de Execução

## Fase 1: Vertical Slice Jogável + Presença Online (Concluída)
- [x] Setup do Cargo Workspace (`kairos-math`, `kairos-sim`, `kairos-mod`, `kairos-render`, `kairos-app`).
- [x] `kairos-math`: `Fix` (`I48F16`), `Vec3Fix`, `Capsule3D`, colisão cápsula-cápsula e LUT `sin`/`cos`.
- [x] `kairos-sim`: núcleo **3D Arena Fighter Competitivo** (movimentação livre 360°, lock-on dinâmico, pulo + física aérea, dash/dash-cancel com stamina, guarda + guard break, esquiva/substituição e projéteis 3D em array fixo + arena poligonal 2D + `InputBuffer` com SOCD).
- [x] Combate carregado de `/mods/base/` (`moves/jab.toml`, `moves/energy_blast.toml`), *hitstop*, *hitstun*, *blockstun* e *guard break*.
- [x] `kairos-render`: janela `winit`, grid 3D no chão, cápsulas *wireframe* de debug e câmera local *behind-the-shoulder*.
- [x] **Site v1 (Next.js + TypeScript + Tailwind CSS + GSAP + Lenis):** Design autoral editorial/brutalista cinético, Hero interativo de Frame Data/Arena 360°, Devlog `.md` tipado, i18n (`en`/`pt-BR`/`es`) e seção de Doações (PIX com QR/cópia instantânea, Apoia.se, Ko-fi, GitHub Sponsors).
- [x] Internacionalização (i18n) completa (`en`, `pt-BR`, `es`) na Engine (`/locales/`), Mods (`/mods/base/locales/`) e Site v1 (`site/src/locales/`).
- [ ] **Critério de Saída:** Site v1 hospedado publicamente no ar (build estático + testes BLAKE3/GGRS locais já 100% validados).

## Fase 2: Modelos 3D, Editor In-Game, Treino, Online P2P & Replays
- [x] Importação `.glb` (`gltf`) + skinning na GPU + **Asset Baker** de *Root Motion* em ponto fixo (`I48F16`) + câmera local *behind-the-shoulder* com *dithering* Bayer.
- [x] Editor In-Game com `egui` (timeline 60Hz, gizmos 3D de hitbox/hurtbox, parâmetros de Arena Fighter, hot-reload via `notify`).
- [x] Modo Treino: Save/Load State (1 botão), overlay de Frame Data + Stamina/Guard Gauge e Dummy gravável em 5 slots.
- [x] `kairos-net` + `kairos-signal`: `matchbox_socket` (WebRTC P2P) + servidor de sinalização `axum` (salas de 6 caracteres) + *handshake* BLAKE3 (Logic vs Cosmetic) + trava anti-cheat visual.
- [x] Replays determinísticos (`.krep` em `postcard`) + Replay Player + Replay Takeover + *Desync Report*.

## Fase 3: Ultra-Modabilidade Completa & Distribuição Inicial
- [x] Runtime `wasmi` *stateless* com *fuel metering* + VFS com patching granular (`ModVfs`, `mod_api = 1`, dependências e erros i18n).
- [x] Core Pack Oficial (2 lutadores balanceados como régua de ouro: `Kuro` All-Rounder/Zoner e `Kaze` Rushdown em `mods/base/fighters/`, modelos 3D reais CC0 *KayKit* importados via `import-fighter` com 24 animações + anexos rígidos + `target_height`/`yaw_offset_deg` + [`mods/base/CREDITS.md`](../mods/base/CREDITS.md), fichas `profile.toml`, menus/HUD *Swiss Brutalist* e menu de seleção com CPU *Random*).
- [x] Loop completo de Partida & Oponente CPU Determinístico: FSM `CpuController` (`Easy`/`Normal`/`Hard`) 100% em `I48F16`/inteiros, *Best-of-3* (`RoundPhase::{Intro, Fighting, Ko, MatchOver}`), cronômetro de 99s (`5940` frames), retenção de 25% do medidor Kairós entre rounds, regras infinitas de Treino, KO dramático (slow-mo local/zoom/Impact Frames), banners, áudio SFX e tela de Resumo/Revanche.
- [x] Arena 3D **Swiss Brutalist** (`arena.rs` + `arena_shader.wgsl`): piso métrico procedural, anéis espaciais (`3m`/`6m`/`9m`), meios-fios e pilares coloridos por `EdgeProp` com dithering Bayer na câmera, névoa atmosférica e sombras de contato responsivas à altura (`pos.y`).
- [x] Controles **Mouse + Teclado** 100% configuráveis (`WASD`, câmera no Mouse com captura `winit`, ataques LMB/RMB/MMB, habilidades `Z/X/C/V/F`), Menu completo de Configurações em 4 abas (`settings.toml` + `controls.toml`, FPS desacoplado/VSync/Gráficos/Áudio/HUD), inércia 360° e Game Feel de impacto (InputBuffer imune a hitstop, hitstop proporcional, camera trauma, FOV dinâmico no dash e VFX 3D).
- [x] Renderização Toon / Cel-Shading + Contornos *inverted-hull* + Presets de Pós-Processamento configuráveis em `visuals.toml` e editáveis ao vivo no Editor `F1` (isolados do hash BLAKE3).
- [x] Pipeline de Importação de Personagens em 1 Comando (`cargo run -p kairos-mod --bin import-fighter`, modo interativo assistido com sanitização de aspas/`& `, script *headless* `tools/mixamo_to_glb.py`, aliases automáticos Mixamo/Quaternius/KayKit, `anim_map.toml` e fallback seguro para 24 faixas).
- [x] Identidade de Combate Assinatura **KAIROS** + Áudio Procedural: *Snap-Step* (`12–16f`), Magnetismo + *Per-Hit Lunge*, Postura + *Perfect Parry* (`5f`), *Kairós Cancel* Universal (`Q`), câmera híbrida estilo *Armored Core VI*, crossfade pose-a-pose (`0.07s`), *Impact Frames* + VFX dedicados e motor de áudio procedural nativo (`cpal`, 13 SFX a `44.1 kHz` guiados por `SimEvent`).
- [x] Documentação completa de modding em `mdBook` (`docs/book/`) + lutador Template comentado (`/mods/template/`) + `README.md` raiz.
- [x] Empacotamento portátil de Release Candidate v0.1 (`tools/package_release.ps1` / `.sh` gerando `dist/kairos-v0.1-{windows,linux}`), CI no GitHub Actions (`.github/workflows/ci.yml`) e site (`site/`) sincronizado com Elenco Base, Fase 3 RC v0.1 e Devlog.
- [ ] Distribuição inicial de builds via **itch.io** (Windows + Linux — depende de publicação externa/conta).

## Fase 4: Ecossistema Completo
- [ ] Launcher próprio em **Tauri** (perfis de modpack, protocolo `kairos://`, auto-updater).
- [ ] Hub de Mods no site (Cloudflare R2 + validação no backend + download automático no lobby).
- [ ] Fallback TURN (`coturn`), salas de fliperama (8–16 jogadores) e Modo Espectador.
