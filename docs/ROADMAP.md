# KAIROS — Roadmap de Execução

## Fase 1: Vertical Slice Jogável + Presença Online (Concluída)
- [x] Setup do Cargo Workspace (`kairos-math`, `kairos-sim`, `kairos-mod`, `kairos-render`, `kairos-app`).
- [x] `kairos-math`: `Fix` (`I48F16`), `Vec3Fix`, `Capsule3D`, colisão cápsula-cápsula e LUT `sin`/`cos`.
- [x] `kairos-sim`: núcleo **3D Arena Fighter Competitivo** (movimentação livre 360°, lock-on dinâmico, pulo + física aérea, dash/dash-cancel com stamina, guarda + guard break, esquiva/substituição e projéteis 3D em array fixo + arena poligonal 2D + `InputBuffer` com SOCD).
- [x] Combate carregado de `/mods/base/` (`moves/jab.toml`, `moves/energy_blast.toml`), *hitstop*, *hitstun*, *blockstun* e *guard break*.
- [x] `kairos-render`: janela `winit`, grid 3D no chão, cápsulas *wireframe* de debug e câmera local *behind-the-shoulder*.
- [x] **Site v1 (Next.js + TypeScript + Tailwind CSS + GSAP + Lenis):** Design autoral editorial/brutalista cinético, Hero interativo de Frame Data/Arena 360°, Devlog `.md` tipado, i18n (`en`/`pt-BR`/`es`) e seção de Doações (PIX com QR/cópia instantânea, Apoia.se, Ko-fi, GitHub Sponsors).
- [x] Internacionalização (i18n) completa (`en`, `pt-BR`, `es`) na Engine (`/locales/`), Mods (`/mods/base/locales/`) e Site v1 (`site/src/locales/`).
- [x] **Critério de Saída (Código):** Site v1 estático (`output: 'export'`, Next.js + Tailwind + GSAP + Mod Hub SSG) pronto para hospedagem pública (deploy de DNS/CDN externo pendente de publicação).

## Fase 2: Modelos 3D, Editor In-Game, Treino, Online P2P & Replays
- [x] Importação `.glb` (`gltf`) + skinning na GPU + **Asset Baker** de *Root Motion* em ponto fixo (`I48F16`) + câmera local *behind-the-shoulder* com *dithering* Bayer.
- [x] Editor In-Game com `egui` (timeline 60Hz, gizmos 3D de hitbox/hurtbox, parâmetros de Arena Fighter, hot-reload via `notify`).
- [x] Modo Treino: Save/Load State (1 botão), overlay de Frame Data + Stamina/Guard Gauge e Dummy gravável em 5 slots.
- [x] `kairos-net` + `kairos-signal`: `matchbox_socket` (WebRTC P2P) + servidor de sinalização `axum` (salas de 6 caracteres) + *handshake* BLAKE3 (Logic vs Cosmetic) + trava anti-cheat visual.
- [x] Replays determinísticos (`.krep` em `postcard`) + Replay Player + Replay Takeover + *Desync Report*.

## Fase 3: Ultra-Modabilidade Completa & Distribuição Inicial
- [x] Runtime `wasmi` *stateless* com *fuel metering* + VFS com patching granular (`ModVfs`, `mod_api = 1`, dependências e erros i18n).
- [x] Core Pack Oficial (2 lutadores balanceados como régua de ouro: `Kuro` All-Rounder/Zoner e `Kaze` Rushdown em `mods/base/fighters/`, modelos 3D reais CC0 *KayKit* importados via `import-fighter` com 24 animações + anexos rígidos + `target_height`/`yaw_offset_deg` + [`mods/base/CREDITS.md`](../mods/base/CREDITS.md), fichas `profile.toml`, menus/HUD *Swiss Brutalist* e menu de seleção com CPU *Random*).
- [x] Loop completo de Partida & Oponente CPU Determinístico: FSM `CpuController` (`Easy`/`Normal`/`Hard`, compromisso humano de 15–35f) 100% em `I48F16`/inteiros, *Best-of-3* (`RoundPhase::{Intro, Fighting, Ko, MatchOver}`), cronômetro de 99s (`5940` frames), retenção de 25% do medidor Kairós entre rounds, regras infinitas de Treino, KO dramático (slow-mo local/zoom/Impact Frames), banners, áudio SFX e tela de Resumo/Revanche.
- [x] Arena 3D **Swiss Brutalist** (`arena.rs` + `arena_shader.wgsl`): piso métrico procedural, anéis espaciais (`3m`/`6m`/`9m`), meios-fios e pilares coloridos por `EdgeProp` com dithering Bayer na câmera, névoa atmosférica e sombras de contato responsivas à altura (`pos.y`).
- [x] Controles **Mouse + Teclado** simplificados e configuráveis (`WASD`, câmera no Mouse com proteção *cross-up*, `LMB` Ataque/Combo, `RMB` Defesa/*Perfect Parry*, `Shift` *Snap-Step* com máx. 1 air-dash por pulo, `Space` Pulo, `F` Pesado/Quebra de Guarda, `E` Especial, `Q` *Kairós Cancel*, `Tab` Lock-on), Configurações (`settings.toml` + `controls.toml`), frame-pacing com interpolação `alpha`, inércia 360° e Game Feel de impacto em camadas.
- [x] Renderização Toon / Cel-Shading + Contornos *inverted-hull* + Presets de Pós-Processamento configuráveis em `visuals.toml` e editáveis ao vivo no Editor `F1` (isolados do hash BLAKE3).
- [x] Pipeline de Importação de Personagens em 1 Comando (`cargo run -p kairos-mod --bin import-fighter`, modo interativo assistido com sanitização de aspas/`& `, script *headless* `tools/mixamo_to_glb.py`, aliases automáticos Mixamo/Quaternius/KayKit, `anim_map.toml` e fallback seguro para 24 faixas).
- [x] Identidade de Combate Assinatura **KAIROS** + Áudio Procedural: *Snap-Step* (`12–16f`), Magnetismo + *Per-Hit Lunge*, Postura + *Perfect Parry* (`5f`), *Kairós Cancel* Universal (`Q`), câmera híbrida estilo *Armored Core VI*, crossfade pose-a-pose (`0.05s`/`0.08s`), *Impact Frames* + VFX dedicados e motor de áudio procedural nativo (`cpal`, 13 SFX a `44.1 kHz` guiados por `SimEvent`).
- [x] Documentação completa de modding em `mdBook` (`docs/book/`) + lutador Template comentado (`/mods/template/`) + `README.md` raiz.
- [x] Empacotamento portátil v1.0 (`tools/package_release.ps1` / `.sh` gerando `dist/kairos-v1.0-{windows,linux}`), CI no GitHub Actions (`.github/workflows/ci.yml`) e site (`site/`) sincronizado.
- [ ] Distribuição externa em **itch.io** / GitHub Releases (artefatos locais `dist/` prontos; publicação requer conta/tag externa).

## Fase 4: Ecossistema Completo (Concluída — KAIROS v1.0)
- [x] Sistema anti-combo infinito em `I48F16` (*Hitstun Decay*, *Gravity Scaling*, *Proration* com piso 20% e *Knockdown* forçado + *wakeup invuln* de 12f).
- [x] Motor de áudio híbrido `.ogg`/`.wav` + BGM contínuo via `ModVfs` (`hound` + `lewton`), VFX/SFX data-driven (`soundtrack.toml`, `sfx.toml`, `vfx.toml`), assets reais CC0 e 3 mods exemplo empacotáveis em `.kpack`.
- [x] Modos **Assistir (`CPU vs CPU`)** e **Torneio (`4` ou `8` lutadores)** + redesign **Neo-Tactical Kinetic** unificado no Jogo, Site e Launcher.
- [x] Launcher próprio em **Tauri v2** (`launcher/`, estética *Neo-Tactical* em Rust + TypeScript, perfis de modpack com hash BLAKE3 ao vivo, barra de progresso, filtros BGM/SFX+VFX, botão **JOGAR**, atalho `import-fighter`, aba Mod Hub, protocolo `kairos://` e verificador de `latest.json`).
- [x] Hub de Mods no site (`site/` `/mods` e `/[locale]/mods` com adaptador Cloudflare R2 S3 SigV4 `site/src/lib/r2.ts` + CLI `validate-mod --pack` em `kairos-mod` + modal de download automático em sandbox anti *zip-slip* + validação BLAKE3 antes de montar no `ModVfs`).
- [x] Fallback TURN (`coturn` configurável + `deploy/coturn.conf.example`), Salas de Fliperama (8–16 jogadores com fila *Winner-Stays* e rotação determinística em `kairos-signal`/`kairos-net`) e Modo Espectador determinístico (`SpectatorSession`, `CameraMode::Broadcast`, hotkeys `1`/`2`/`3`/`Esc`, testado em loopback BLAKE3 300f).
- [x] Automação de Infraestrutura `R$ 0` (`deploy/signal/{Dockerfile,render.yaml,fly.toml}`, `deploy/r2/publish_mod.*`, `.github/workflows/{release,deploy-site}.yml`, `docs/DEPLOY_FREE_GUIDE.md` e `docs/LAUNCH_KIT.md`).

## Fase 5: Fechamento Comercial (Prompt 17 — Concluída)
- [x] **CP1 — Design System Único:** `design/tokens.json` como fonte única consumida por `kairos-app/src/ui_theme.rs` (teste de paridade `design_tokens_json_matches_rust_theme_constants`), `site/src/lib/designTokens.ts` e `launcher/src/tokens.ts`.
- [x] **CP2 — Site Comercial:** navegação enxuta (`JOGO`/`MODS`/`ONLINE & TORNEIOS`/`DEVLOG`/`BAIXAR`), vitrine dos 4 lutadores, bloco de Apoio, `/download` (detecção de SO, Launcher + Pacote Portátil, aviso SmartScreen), `/engine` com detalhes técnicos, rodapé em 4 colunas, Hub `/mods` com versionamento, dependências, envio de mod e Reportar/DMCA, links do Discord.
- [x] **CP3 — Conta Unificada:** `deploy/supabase/schema.sql` (`profiles`, `player_stats`, `match_history`, `cloud_modpacks`), telas de Criar Conta/Entrar/Recuperar Senha + gancho Google OAuth no Site e no Launcher (ativados por env var), Modo Convidado em 1 clique e repasse `--user` ao `kairos-app`.
- [x] **CP4 — Conteúdo:** lutadores **Tetsuo** (grappler) e **Vex** (zoner/aéreo) com modelos CC0, 3 arenas (`octagon_dojo`, `sky_platform`, `grand_hall`), presets de regras (`rules.toml`: 1-Hit KO, Baixa Gravidade, Kairós Infinito), Tutorial interativo de 5 lições e Replay Theater (`.krep` KRP2 com metadados, salvamento automático, pular round, overlays de debug).
- [x] **CP5 — Gamepad, Debug Pro & Crash:** remapeamento de gamepad + vibração com toggle, Suíte Debug Pro (`F3`: hurt/hit/pushboxes, projéteis, vetor de velocidade, linha do tempo de 60f, fita de 15 inputs, dano/proration/decay, `F5`–`F9` pausar/avançar/câmera lenta/salvar/carregar) e `logs/crash.log` via `std::panic::set_hook`.
- [x] **CP6 — Online Competitivo:** `kairos-signal` com salas públicas, Partida Rápida pareada por hash BLAKE3, W.O. por desconexão (anti-ragequit) e ELO/histórico; `net_ui.rs` com Ping/Rollback/Estabilidade e confirmação acima de 140 ms.
- [x] **CP7 — Mod Studio no Launcher:** aba `MOD STUDIO` (lutador `.glb` + stats + frame data/hitbox, SFX/BGM, cores de VFX, template de Arena e de Regras) com backend Tauri `studio_create_and_export_mod` validando e exportando `.kpack` com hash BLAKE3.
- [x] **CP8 — Validação & Docs:** hashes do pacote base atualizados para `v1.1.0` em `site/public/mods-index.json`, gates finais verdes (workspace, determinismo 2× headless, higiene, site, launcher) e documentação atualizada (`README.md`, `docs/DEPLOY_FREE_GUIDE.md`, `docs/AGENT_LOG.md`).

## Fase 6: Fechamento Definitivo do Combate, Produção & Release v1.0 (Prompt 19 — Concluída)
- [x] **CP1 — Agarrão & Throw Tech (`kairos-sim` + `kairos-app` + `mods/base/`):** agarrão direcional (`G` / `LMB+RMB`) vencendo guarda, wall-splat em back-throw, janela determinística de Throw Tech (`7f`) e Command Grab (`titan_suplex`) para Tetsuo.
- [x] **CP2 — Launchers, Ground Bounce & Trade:** flags `launcher`, `anti_air` e `ground_bounce` (máx. 1/combo), prioridade determinística `Super > Pesado/EX > Médio > Leve` com `SimEvent::Trade` simultâneo e repertório ampliado nos 4 lutadores.
- [x] **CP3 — Economia Kairós 25/50/100:** retenção de 25% entre rounds, `25%` Especial EX (`Shift+E`/`E+F`), `50%` Kairós Cancel (`Q`) e `100%` Super Ataque (`E+Q`) com super flash de 14f, zoom dinâmico e `SuperFlash` VFX/SFX.
- [x] **CP4 — IA Adaptativa, Record/Playback & Modos Solo:** 7 perfis de IA (`ai.rs`) com leitura anti-spam dos últimos 6 golpes, gravação/loop de 300 frames (`F10`/`F11`) no Treino e modos **Arcade**, **Combo Trials** (4/lutador) e **Sobrevivência** (+25% HP e recorde salvo).
- [x] **CP5 — Produção & Site Blindado:** persistência Supabase/JSON em `kairos-signal` (`signal_leaderboard`/`signal_match_history`), RTT ping real + warm-up `/healthz`, `/download` à prova de 404 via API de Releases, ocultação de links não configurados, Cloudflare Worker R2 (`deploy/workers/mod-submit/`) e fallback via GitHub Issue pré-preenchida.
- [x] **CP6 — Visual 3D, Mod Studio Multi-Golpes, Gamepad & Instalador:** silhueta (`width_scale`) e tint cosméticos para Kuro/Kaze/Tetsuo/Vex em `skinned.rs` + `anim_map.toml`, calibração ao vivo de Gamepad (deadzone + eixos + *Test Rumble*), flags `--mod`/`--mode`/`--fighter`, Mod Studio com múltiplos golpes + cancel chains + *"Testar no Treino"* e instalador Windows Inno Setup (`KAIROS-Setup-v1.0.exe`).
- [x] **CP7 & CP8 — Scripts Interativos & Validação v1.0:** `tools/{setup_prod,doctor,publish_v1}.{ps1,sh}`, hash `mods/base` sincronizado para `v1.2.0`, 5 portões finais 100% verdes e `AGENT_LOG.md` atualizado.

> **Nota Operacional (Infraestrutura Externa):** Todo o código, instalador e automações das Fases 1–6 estão implementados e testados. Para ativar as contas externas (Supabase/R2/Render/links) e publicar a tag pública `v1.0.0`, basta executar `tools/setup_prod.ps1`, `tools/doctor.ps1` e `tools/publish_v1.ps1`.
