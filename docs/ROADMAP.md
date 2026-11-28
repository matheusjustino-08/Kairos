# KAIROS — Roadmap de Execução

## Fase 1: Vertical Slice Jogável + Presença Online (Foco Atual)
- [x] Setup do Cargo Workspace (`kairos-math`, `kairos-sim`, `kairos-mod`, `kairos-render`, `kairos-app`).
- [x] `kairos-math`: `Fix` (`I48F16`), `Vec3Fix`, `Capsule3D`, colisão cápsula-cápsula e LUT `sin`/`cos`.
- [x] `kairos-sim`: `GameState` plano, eixo orbital, *walk*, *sidestep*, *pushbox*, arena poligonal 2D, `InputBuffer` + SOCD.
- [x] Combate básico: máquina de estados, 1 golpe carregado de `/mods/base/moves/jab.toml`, *hitstop*, *hitstun*, *blockstun*.
- [x] `kairos-render`: janela `winit`, grid 3D no chão, cápsulas *wireframe* e câmera orbital.
- [x] **Site v1 (Estático — limite de 1 a 2 dias):** Landing page institucional com manifesto do projeto, seção de **Devlog** (GIFs/vídeos curtos do progresso), link do repositório e página de **Doações** (PIX, Apoia.se, Ko-fi, GitHub Sponsors).
- [x] Internacionalização (i18n) completa (`en`, `pt-BR`, `es`) na Engine (`/locales/`), Mods (`/mods/base/locales/`) e Site v1 (`site/locales/`).
- [ ] **Critério de Saída:** `GGRS` em `SyncTestSession` rodando 1.000+ frames com 0 dessincronizações + teste de determinismo com hash BLAKE3 + Site v1 no ar.

## Fase 2: Modelos 3D, Editor In-Game e Online P2P
- [ ] Importação `.glb` (`gltf`) + skinning na GPU + **Asset Baker** de *Root Motion* em ponto fixo.
- [ ] Editor In-Game com `egui` (timeline 60Hz, gizmos 3D de hitbox/hurtbox, hot-reload via `notify`).
- [ ] Modo Treino: Save/Load State (1 botão), overlay de Frame Data e Dummy gravável.
- [ ] `kairos-net`: `matchbox_socket` (WebRTC P2P) + servidor de sinalização `axum` + *handshake* BLAKE3.
- [ ] Replays determinísticos + Replay Takeover + *Desync Report*.

## Fase 3: Ultra-Modabilidade Completa & Distribuição Inicial
- [ ] Runtime `wasmi` *stateless* com *fuel metering* + VFS com patching granular.
- [ ] Core Pack Oficial (2 a 4 lutadores balanceados como régua de ouro).
- [ ] Documentação completa de modding em `mdBook` integrada ao site + lutador Template comentado.
- [ ] Distribuição inicial de builds via **itch.io** (Windows + Linux) + CI no GitHub Actions com fuzzing de determinismo.

## Fase 4: Ecossistema Completo
- [ ] Launcher próprio em **Tauri** (perfis de modpack, protocolo `kairos://`, auto-updater).
- [ ] Hub de Mods no site (Cloudflare R2 + validação no backend + download automático no lobby).
- [ ] Fallback TURN (`coturn`), salas de fliperama (8–16 jogadores) e Modo Espectador.
