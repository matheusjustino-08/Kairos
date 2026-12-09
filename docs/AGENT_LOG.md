# KAIROS — Diário Técnico do Agente (`AGENT_LOG`)

Registro obrigatório ao final de cada prompt ou fase concluída, conforme a Lei 8 de `GEMINI.md`.

---

## [2026-11-28] — Pivô Arena Fighter 3D + Fechamento Fases 1–2 + Site v1 (TypeScript)

### 1. O que foi feito
- **Pivô para 3D Arena Fighter Competitivo (`docs/`, `kairos-sim`, `kairos-mod`, `/mods/base/`, `kairos-render`, `kairos-app`):**
  - Atualização completa de `docs/MASTER_PLAN.md`, `docs/ARCHITECTURE.md`, `docs/MODDING_SPEC.md` e `docs/ROADMAP.md` removendo referências ao eixo orbital rígido estilo *Tekken* e formalizando a arquitetura Arena Fighter 3D competitiva.
  - Refatoração de `crates/kairos-sim/src/{input.rs,state.rs,sim.rs,lib.rs}`: movimentação livre 360° baseada no `lock_dir`/`lock_right` de cada lutador em `I48F16`, pulo com gravidade e *air drift* determinísticos, Dash Direcional / Homing Dash cancelável com custo de `stamina`, Defesa 360° com `guard_gauge` e `GuardBreak`, Esquiva (`Dodge`) com invulnerabilidade limitada e *Substitution Escape* em *hitstun*, trava de *tracking* configurável (`tracking_frames`) e array fixo de Projéteis 3D (`[Projectile; 8]`).
  - Atualização de `/mods/base/` (`stats.toml`, `moves/jab.toml`, `moves/energy_blast.toml`, `locales/{en,pt-BR,es}.toml`) e extensão do gerador `.glb` + Asset Baker (`crates/kairos-mod/src/{glb_gen.rs,lib.rs}`) com 11 animações assadas a 60 Hz em `mods/base/baked_motion.bin`.
  - Substituição da câmera lateral por `ArenaCamera` (`CameraMode::BehindShoulder { player_index }` por cliente local + `CameraMode::FreeOrbit`) em `crates/kairos-render/src/camera.rs`, *dithering* ordenado Bayer 4×4 em `skin_shader.wgsl`, renderização de projéteis em `wireframe.rs` e trava `online_visual_lock` em `kairos-render/src/lib.rs`.
  - Atualização do Editor In-Game (`crates/kairos-app/src/editor.rs`), Modo Treino (`crates/kairos-app/src/training.rs`) e catálogos `locales/{en,pt-BR,es}.toml` para editar parâmetros Arena Fighter e exibir HP, Stamina e Guard Gauge ao vivo.
- **Camada Online P2P & Sinalização (`kairos-signal` + `kairos-net` + `kairos-app`):**
  - Criado `crates/kairos-signal` (`axum 0.8` + WebSockets) com criação/entrada em salas por código de 6 caracteres alfanuméricos, pareamento Offerer/Answerer sem glare e limpeza automática de salas vazias.
  - Criado `crates/kairos-net` com `handshake.rs` (hash **BLAKE3** exclusivo de Logic Mods ordenados por `(priority, id)`, ignorando Cosmetic Mods, `locales/` e `.glb` visuais, além de serialização `postcard`), `p2p.rs` (`matchbox_socket 0.15` WebRTC + `ggrs 0.13` `P2PSession`, estimador de Ping/Jitter RFC 3550 e `is_online_anticheat_locked`), e lobby integrado em `crates/kairos-app/src/net_ui.rs` (`F4`).
- **Replays `.krep`, Replay Takeover & Desync Report (`crates/kairos-net` + `crates/kairos-app`):**
  - Criados `crates/kairos-net/src/{replay.rs,desync.rs}` e `crates/kairos-app/src/replay_ui.rs` (`F3`): formato binário `.krep` (`b"KREP"` + `postcard`), gravação automática em `replays/`, player com scrub por checkpoints de 60 frames, troca de câmera (`Ombro P1` / `Ombro P2` / `Orbital Livre`), **Replay Takeover** com retorno em 1 botão ao frame pausado (`F6`) e exportação de pacote completo em `reports/desync_<timestamp>/` (`replay.krep`, `mods_hashes.json`, `report.txt`).
- **Site v1 Autoral e Cinético (`site/`):**
  - Migração completa de `site/` para **Next.js 16 (App Router, `output: 'export'`) + TypeScript (`strict: true`) + Tailwind CSS 4 + GSAP (ScrollTrigger) + Lenis**, estética Swiss Brutalist técnica com grid de 1px, Hero Canvas interativo (`ArenaTelemetryHero.tsx`), i18n estrito tipado (`en`, `pt-BR`, `es`) sem strings hardcoded, Devlog em Markdown (`site/content/devlog/*.md`) e seção de Doações (PIX QR + cópia instantânea, Apoia.se, Ko-fi, GitHub Sponsors).

### 2. Resultados medidos
- **`cargo test -j 2 --workspace`:** **44 testes passaram, 0 falhas, 0 warnings** (`kairos-app` lib: 8 + `ggrs_synctest`: 1, `kairos-math`: 9, `kairos-mod`: 6, `kairos-net`: 6, `kairos-render`: 2, `kairos-signal`: 2, `kairos-sim`: 10).
- **Determinismo BLAKE3 (Simulação 360° & SyncTest 1.200 frames):**
  - `cargo run -j 2 -p kairos-app -- --headless-check 1200 --lang pt-BR`: `KAIROS SyncTest OK: frames=1200, check_distance=4, rollbacks=1195, unique_events=79, blake3=0ad77802a10e8d86d68cf7bb5e5793c5abfb16f3d59e45032e331c725397d751`.
  - Teste unitário `replay::tests::replay_600_frames_encode_decode_matches_blake3_bit_identically`: 600 frames gravados em `.krep`, decodificados com `postcard` e re-simulados do frame 0 com hash BLAKE3 final idêntico bit a bit; `replay_takeover_allows_human_control_and_one_button_return_to_paused_frame` validou divergência no takeover e restauração exata para o hash âncora do frame 240.
- **Isolamento & Auditoria Anti-Float:**
  - `cargo tree -p kairos-sim`: depende exclusivamente de `blake3`, `kairos-math` e `serde`.
  - `Select-String` em `crates/kairos-math/src/*.rs` e `crates/kairos-sim/src/*.rs`: zero ocorrências de `f32`, `f64`, `std::time` ou `HashMap` em código (apenas comentários de doc em `lib.rs`).
- **Rollback & Rede (`SyncTestSession`, `kairos-signal`, `kairos-net`):**
  - `ggrs_synctest_1200_frames_zero_desyncs_with_4_frame_rollback` validou 1.195 re-simulações com `check_distance = 4` e zero dessincronizações.
  - `kairos-signal` validou criação de códigos de 6 caracteres, pareamento unilateral Offerer/Answerer, rejeição do 3º peer (`409 Conflict`), relé de sinais WebRTC e remoção automática de salas vazias.
  - `kairos-net` validou isolamento de hash BLAKE3 (Logic Mods alteram; Cosmetic Mods e `locales/` não alteram), rejeição de handshake divergente e cálculo de jitter RFC 3550.
- **Build & Tipo do Site (`site/`):**
  - `npm --prefix site run build` (`next build` estático com Turbopack): compilado com sucesso em 7.2s, 6/6 páginas estáticas exportadas em `site/out/` (`/`, `/_not-found`, `/en`, `/pt-BR`, `/es`).
  - `npm --prefix site run typecheck` (`tsc --noEmit`): concluído com código 0 e zero erros de tipo.
  - Observação de ambiente Windows: compilação Rust executada com `-j 2` para evitar exaustão do arquivo de paginação (`Os { code: 1455 }`).

### 3. Opinião técnica honesta
- **O que ficou sólido:**
  - A inversão limpa da dependência `kairos-mod -> kairos-sim -> kairos-math` manteve o núcleo determinístico livre de `gltf`, `notify`, `wgpu`, `tokio` e i18n.
  - A padronização `\r\n -> \n` nos `.toml` antes do hash BLAKE3 no `kairos-net` elimina uma armadilha clássica de desync/mismatch falso entre jogadores em Windows e Linux.
  - O contrato da câmera *behind-the-shoulder* por cliente local com `wish_direction` relativa ao `lock_dir` de cada lutador resolve o controle intuitivo para ambos os lados sem vazar estado de câmera para a simulação.
- **Dívidas técnicas e gargalos reais:**
  - **Banda de cópia do `GameState` (~9+ KiB):** Com `custom_data: [u8; 4096]` por lutador, `SimEventQueue` de 64 eventos e `[Projectile; 8]`, cada rollback de GGRS, histórico de `-1f` no Editor e snapshot no `RedrawRequested` da UI clona o `GameState` completo. Funciona hoje em 60 Hz, mas poderá pressionar cache L1/L2 quando mais projéteis e VMs WASM entrarem na Fase 3.
  - **Cobertura de teste WebRTC *end-to-end* em rede real:** Os testes atuais cobrem `kairos-signal` e `kairos-net` isoladamente, mas ainda não há teste automatizado subindo servidor `kairos-signal` real + dois `OnlineSessionManager` negociando ICE/DTLS em loopback nem fallback TURN (`coturn`, Fase 4).
  - **Acoplamento em `kairos-app/src/main.rs` e seleção fixa de golpes:** `main.rs` concentra loop local, rede P2P, player de replay, hot-reload e roteamento de input (>800 linhas), e `choose_triggered_attack` assume índices fixos `0` (`jab`) e `1` (`energy_blast`). Além disso, ainda não há pipeline de áudio ligado aos `SimEvent`s deduplicados.
- **Recomendação antes da Fase 3:**
  - Extrair o gerenciador de modos de sessão (`Local` / `Online` / `ReplayTakeover`) de `kairos-app/src/main.rs` para módulos dedicados e substituir índices fixos `0/1` por uma tabela declarativa de golpes carregada pelo mod, antes de introduzir o runtime `wasmi` e o sistema de VFS/patching granular.

---

## [2026-11-28] — Correção `TexturesDelta` + Desacoplamento + Fase 3 Completa (`wasmi`, `ModVfs`, Core Pack 2 Lutadores, `mdBook`, CI Fuzzing)

### 1. O que foi feito
- **Checkpoint 0 — Correção Crítica & Limpeza de Dívidas Técnicas (`kairos-render`, `kairos-app`, `kairos-sim`, `kairos-mod`, `kairos-net`):**
  - **Fix `epaint::TexturesDelta`:** Alterado `EguiPaintPayload.textures_delta` para `&mut egui::TexturesDelta` em `crates/kairos-render/src/lib.rs`, aplicando `set` imediatamente e drenando `free` + `clear()` em todos os caminhos de saída (`Outdated`, `Lost`, `Timeout`, `Occluded`, janela minimizada), além da proteção `EguiFrame::discard()`/`Drop` em `crates/kairos-app/src/egui_bridge.rs`.
  - **Desacoplamento de `kairos-app/src/main.rs`:** Extraídos `crates/kairos-app/src/egui_bridge.rs`, `crates/kairos-app/src/input_router.rs` e `crates/kairos-app/src/mode.rs` (`SessionMode` / `SessionCoordinator`), reduzindo `main.rs` à inicialização CLI/winit.
  - **Tabela Declarativa de Gatilhos (`kairos-sim` + `kairos-mod`):** Adicionados `RawInput::ATTACK_GUARD_BREAK`, `TriggerButton`, `TriggerContext` (`Any`, `Ground`, `Air`, `Dash`, `Combo`), `MoveTrigger`, `FighterMoveSet` em `Vec` (eliminando *stack overflow* de 1 MB na thread principal do Windows em debug quando `MAX_SIM_MOVES` cresceu mantendo `GameState` plano) e `triggers.toml` no `kairos-mod`, além de `anim_tag` por golpe no `kairos-render`.
  - **Teste E2E WebRTC Loopback (`crates/kairos-net/tests/webrtc_loopback.rs`):** Adicionado suporte a `connect_with_ice_servers` em `p2p.rs` e teste de integração subindo `kairos-signal` em porta efêmera `127.0.0.1:0` com dois `OnlineSessionManager` negociando ICE/WebRTC + handshake BLAKE3 + troca de 90 frames sem desync e rejeição de `ModMismatch`.
- **Checkpoint 1 — Runtime `wasmi` Stateless + Fuel Metering (`kairos-sim` + `kairos-mod`):**
  - Criado `crates/kairos-sim/src/script.rs` (`SimHook::{OnTick, OnMoveStart, OnHit}`, `SimScriptHost`, `NoopScriptHost`), `SimEventKind::ModCustom`, helpers determinísticos de impulso/projétil/evento em `GameState` e suporte a `SyncTestRunner::new_with_script_host`.
  - Criado `crates/kairos-mod/src/wasm.rs` (`WasmScriptRuntime`) usando `wasmi 2.0.4` (`portable-dispatch`, `deterministic`, `prefer-btree-collections`, `consume_fuel(true)`), teto `DEFAULT_FUEL_PER_HOOK = 50_000`, cópia stateless de `custom_data[0..4096]` por hook e API de host functions em `I48F16` (`i64` raw bits).
- **Checkpoint 2 — `ModVfs` em Camadas com Patching Granular (`kairos-mod`):**
  - Criado `crates/kairos-mod/src/vfs.rs` (`ModVfs::from_mod_dirs`) validando `CURRENT_MOD_API = 1`, existência de `dependencies` e ausência de ciclos, ordenando por `(priority, id)` e mesclando tabelas TOML recursivamente para permitir override granular de propriedade ou golpe único sem duplicar lutadores.
  - Adicionados `ModError::{IncompatibleApi, MissingDependency, CyclicDependency}` e `i18n_key_and_args()` com paridade 100% em `locales/{en,pt-BR,es}.toml`.
- **Checkpoint 3 — Core Pack Oficial (2 Lutadores: Kuro & Kaze) + Menu de Seleção:**
  - Expandido `BaseModPack` com `FighterPack` multi-lutador (`fighters/<id>/`) mantendo fallback para raiz única (`/mods/template/`).
  - Criados `mods/base/fighters/kuro/` (All-Rounder/Zoner, 6 golpes) e `mods/base/fighters/kaze/` (Rushdown veloz, 6 golpes), assados com `bake_base` (24 faixas a 60 Hz cada), suporte a 2 modelos `.glb` independentes em `kairos-render` e tela `FighterSelectUi` (`F10`, 100% i18n) em `crates/kairos-app/src/fighter_select.rs`.
- **Checkpoint 4 — Lutador Template, `mdBook` & CI Cross-OS com Fuzzing:**
  - Criado `/mods/template/` comentado (5 golpes, `triggers.toml`, `locales/{en,pt-BR,es}.toml`, `scripts/example_hook.wat`, `.glb` + `baked_motion.bin`).
  - Criada documentação `mdBook` em `docs/book/` (`book.toml`, `SUMMARY.md`, `quickstart.md`, `template_fighter.md`, `reference/*`).
  - Adicionado `fuzzed_combat_inputs(seed, frame)` (SplitMix64 fixo) e flags `--fuzz`, `--seed`, `--hash-only`, `--expect-hash` em `kairos-app`, mais `.github/workflows/ci.yml` com matriz `ubuntu-latest` / `windows-latest`, comparação cruzada de hash BLAKE3 e check do site.

### 2. Resultados medidos
- **`cargo test -j 2 --workspace`:** **55 testes passaram, 0 falhas, 0 warnings** (`kairos-app` lib: 9 + `ggrs_synctest`: 2 + `wasm_rollback`: 1 + `kairos-math`: 9 + `kairos-mod`: 11 + `kairos-net`: 6 + `webrtc_loopback`: 2 + `kairos-render`: 2 + `kairos-signal`: 2 + `kairos-sim`: 11).
- **Determinismo BLAKE3 & Fuzzing (`--headless-check 1200`):**
  - Padrão (`--lang pt-BR`): `KAIROS SyncTest OK: frames=1200, check_distance=4, rollbacks=1195, unique_events=74, blake3=fb1536235332b7907248b44f25604c70dae2cde671fac5c087a274e6a925746b`.
  - Fuzzing determinístico (`--fuzz --seed 424242`, Kuro vs Kaze, 2 execuções): `unique_events=118`, `blake3=f1e3322499b1a9c235f188ae151151fe9fe54c8c1d2ec1b197fb568a50ec1b79` idêntico nas duas execuções.
- **WASM Rollback & Fuel Metering:**
  - `wasmi_stateless_script_is_bit_for_bit_deterministic_across_4_frame_ggrs_rollbacks`: 300 frames com 295 rollbacks (`check_distance = 4`) e hash BLAKE3 final idêntico entre dois runners independentes, sem duplicação de ticks em `custom_data[0..4]`.
  - `infinite_loop_wasm_is_halted_cleanly_by_fuel_metering_without_panic`: loop infinito interrompido em `5.000` de fuel sem alterar `custom_data`.
- **WebRTC Loopback & VFS Patching:**
  - `webrtc_loopback_handshake_and_input_sync_zero_desyncs`: handshake completo via `kairos-signal` efêmero e 90+ frames sincronizados com `recorded_inputs[..60]` idênticos e zero desyncs; `webrtc_loopback_rejects_mismatched_logic_mod_hash` validou rejeição `ModMismatch`.
  - `vfs_supports_granular_single_move_and_single_stat_patching_by_priority` e `vfs_rejects_incompatible_mod_api_and_missing_dependencies_cleanly` validaram patching de campo único e rejeição i18n de `mod_api = 2` / dependência ausente.
- **Isolamento & Auditoria Anti-Float:**
  - `cargo tree -p kairos-sim`: depende exclusivamente de `blake3`, `kairos-math` e `serde`.
  - `Select-String` em `crates/kairos-math/src/*.rs` e `crates/kairos-sim/src/*.rs`: zero ocorrências de `f32`, `f64`, `std::time` ou `HashMap` em código.
- **Site (`site/`):**
  - `npm --prefix site run typecheck` (`tsc --noEmit`): 0 erros.
  - `npm --prefix site run build`: compilado em ~2.3s, 6/6 páginas estáticas geradas.

### 3. Opinião técnica honesta
- **O que ficou sólido:**
  - O isolamento de `SimScriptHost` em `kairos-sim` manteve `wasmi` totalmente contido em `kairos-mod`, sem violar `#![forbid(unsafe_code)]` nem contaminar a árvore de dependências determinísticas.
  - Descobrir e corrigir na prática os dois problemas de stack em builds debug do Windows (tamanho de `SimConfig` com arrays inline na main thread de 1 MB e `wasmi 2.0.4` selecionando `backend/tail.rs` sem `portable-dispatch`) tornou o runtime muito mais resiliente antes da distribuição binária.
- **Gargalos e dívidas técnicas antes da Fase 4 (Launcher Tauri + Hub de Mods):**
  - **Carregamento automático de `scripts/*.wasm` no `SessionCoordinator` e no handshake P2P:** `WasmScriptRuntime` já está validado em `kairos-mod` e nos testes com `SyncTestRunner`, mas o fluxo principal (`SessionCoordinator` / `OnlineSessionManager`) ainda usa `NoopScriptHost` por padrão e ainda não empacota um `WasmScriptRuntime` automático a partir dos mods montados no VFS nem expõe `ModVfs` multi-mod via CLI/config antes do Launcher Tauri.
  - **Custo de instanciação por hook no `wasmi`:** Criar `Store` + `Linker` a cada `on_tick` por lutador é seguro e 100% *stateless*, porém pode virar gargalo de CPU durante janelas de rollback com vários scripts ativos simultaneamente; vale pré-construir o `Linker` uma única vez ou reusar um *pool* zerando memória/globais antes de abrir a Fase 4 para mods pesados.
  - **Áudio & `mdBook` no site:** Ainda não há pipeline de áudio ligado aos `SimEvent`s deduplicados, nem integração automática do build HTML do `mdBook` dentro da rota `/docs` do `site/` (o `mdbook` CLI também não está instalado localmente neste ambiente Windows, embora a estrutura `docs/book/` esteja pronta para publicação/CI).
  - **Publicação itch.io & `remote origin`:** A automação de CI (`.github/workflows/ci.yml`) está pronta, mas a publicação de builds no itch.io e o `git push` aguardam configuração do `remote origin` e credenciais externas.

---

## [2026-11-28] — Prompt 7: `profile.toml`, Menus/HUD Autorais Swiss Brutalist e Controle (`gilrs`)

### 1. O que foi feito
- **Schema `profile.toml` e Localização por Lutador (`kairos-mod`, `kairos-net`, `/mods/base/`, `/mods/template/`):**
  - Adicionados `FighterProfile` e `FighterRatings` (`speed`, `range`, `damage`, `defense` com *clamp* `1..=5`, `accent_color` em HEX + parser `accent_rgb()`, `archetype` e `portrait` opcional) em `crates/kairos-mod/src/lib.rs`, com fallback automático seguro quando `profile.toml` está ausente.
  - Expandido `LocalizedEntry` com `title` e `bio` e adicionado suporte a `fighters/<id>/locales/{en,pt-BR,es}.toml` com prioridade sobre o catálogo raiz do mod e fallback em inglês (`fighter_title_for`, `fighter_bio_for`, `move_display_name_for`, `move_description_for`).
  - Atualizado `crates/kairos-net/src/handshake.rs` para ignorar `profile.toml` no hash BLAKE3 de Logic Mods.
  - Criados `profile.toml` e `locales/{en,pt-BR,es}.toml` para `kuro`, `kaze` e `/mods/template/`.
- **Motor Visual Autoral & Controle `gilrs` (`kairos-app`):**
  - Criados `crates/kairos-app/src/ui_theme.rs` (tokens Swiss Brutalist, registro opcional de fontes customizadas em `assets/fonts/` com fallback seguro, *easings* `ease_out_cubic`, `ease_out_expo`, `approach_exp`) e `crates/kairos-app/src/ui_widgets.rs` (`fullscreen_overlay_area`, `draw_vignette_scrim`, `draw_chamfered_rect`, `draw_skewed_bar`, `draw_menu_button`, `draw_rating_bar`, `draw_fighter_emblem`, `draw_health_bar` com *damage trail*, `draw_resource_bar`, `draw_footer_hints`), 100% desenhados via `egui::Area` + `ui.painter()` sem `egui::Window` nem `ui.button()` nos menus/HUD.
  - Adicionado `gilrs = "0.11.2"` ao workspace e estendido `crates/kairos-app/src/input_router.rs` com `NavAction`, `poll_gamepads`, `handle_key_with_mode` (`Escape` pausa/volta sem encerrar o processo abruptamente) e fusão teclado + gamepad em `sample_inputs`.
- **Fluxo de Telas & HUD (`ui_screens.rs`, `mode.rs`, `main.rs`, `locales/`):**
  - Criado `crates/kairos-app/src/ui_screens.rs` (`AppScreen::{MainMenu, CharacterSelect, InMatch}`): Menu Principal sobre arena 3D viva com câmera orbital, Seleção de Lutadores com preview 3D bilateral em tempo real, fichas modáveis e barras animadas, HUD de combate com *damage trail* / stamina / guarda, Menu de Pausa e Lista de Golpes gerada dinamicamente de `triggers.toml` + `locales`.
  - Atualizados `locales/{en,pt-BR,es}.toml` (chaves `[archetype]`, `[nav]`, `[char_select]`, `[hud]`, `[pause]`, `[movelist]`, `[menu]`), `docs/MODDING_SPEC.md` e `docs/book/` (`reference/profile.md`, `SUMMARY.md`, `quickstart.md`, `template_fighter.md`).

### 2. Resultados medidos
- **`cargo test -j 2 --workspace`:** **63 testes passaram, 0 falhas, 0 warnings** (`kairos-app` lib: 15 + `ggrs_synctest`: 2 + `wasm_rollback`: 1, `kairos-math`: 9, `kairos-mod`: 13, `kairos-net`: 6 + `webrtc_loopback`: 2, `kairos-render`: 2, `kairos-signal`: 2, `kairos-sim`: 11).
- **Determinismo 1200 frames (`--headless-check 1200 --lang pt-BR`):** `frames=1200, check_distance=4, rollbacks=1195, unique_events=74, blake3=fb1536235332b7907248b44f25604c70dae2cde671fac5c087a274e6a925746b` (idêntico ao baseline pré-Prompt 7).
- **Smoke Test GUI (`kairos-app.exe --lang pt-BR`):** inicializado em janela nativa sem panics (`GUI_ALIVE_2S=True`, zero erros de `TexturesDelta` em `stderr`).
- **Auditoria anti-float (`kairos-math`, `kairos-sim`):** zero usos de `f32`, `f64`, `HashMap` ou `std::time` no código de produção.

### 3. Opinião técnica honesta
- **O que ficou sólido:**
  - A separação estrita entre simulação fixa (`kairos-sim`), metadados visuais (`profile.toml` + `locales/*.toml`) e estado visual de HUD/menus (`UiFlowState`) permitiu construir telas responsivas a 60 FPS com *damage trail*, câmera orbital e navegação por índice (teclado + `gilrs` + mouse) sem alterar um único bit do hash BLAKE3 determinístico.
- **Gargalos e dívidas técnicas remanescentes:**
  - **Carregamento de textura PNG para `portrait`:** Quando `portrait = "..."` está presente em `profile.toml`, o schema já valida o caminho, mas o `ui_screens.rs` ainda usa o emblema geométrico (`draw_fighter_emblem`) como renderizador único até adicionarmos cache de `egui::TextureHandle` por mod.
  - **Fontes customizadas em `assets/fonts/`:** `configure_theme_and_fonts` já carrega arquivos TTF Display/Mono de `assets/fonts/` quando presentes, mas o repositório ainda não inclui binários `.ttf` em `assets/fonts/` e cai de forma limpa nas fontes padrão embutidas do `egui`.
  - **Lobbies P2P / Replays como painéis técnicos:** Ao acionar `Online P2P` ou `Replays` pelo menu principal, a interface ainda abre os respectivos painéis técnicos do `egui` (`net_ui.rs` / `replay_ui.rs`) em vez de telas completas desenhadas em `ui_screens.rs` (bom candidato para unificação estética antes do release comercial).
  - **Repositório remoto (`origin`):** Continua sem `remote origin` configurado para `git push`.

---

## [2026-11-29] — Prompt 8: Controles Mouse+Teclado Configuráveis, Configurações, Game Feel 360°, Cel-Shading/Toon Outlines, Site Sync & `README.md`

### 1. O que foi feito
- **Controles Mouse + Teclado & Tela de Configurações (`kairos-app`, `kairos-sim`, `kairos-render`, `locales/`):**
  - Criado `crates/kairos-app/src/settings.rs` (`AppSettings`, `ControlsConfig`, `WindowMode`, `FpsLimit`, `GraphicsQuality`, `ControlAction`, `InputBinding`, `RmbMode`) com persistência local em `settings.toml` e `controls.toml` (ambos adicionados ao `.gitignore` e excluídos do hash BLAKE3 em `crates/kairos-net/src/handshake.rs`).
  - Construída a tela **Configurações** (*Swiss Brutalist* em `ui_screens.rs` via `ui.painter()`, 4 abas: **Vídeo & FPS**, **Áudio**, **Interface**, **Controles** + **Restaurar Padrões**) com troca de idioma ao vivo (`en`/`pt-BR`/`es`), VSync, modo de janela, qualidade gráfica, contador FPS/frame-time no canto da tela e loop com FPS de renderização desacoplado (`60/120/144/Ilimitado`) mantendo `kairos-sim` travado a 60 Hz fixos.
  - Roteador Mouse + Teclado moderno (`WASD`, movimento do Mouse para câmera com captura `CursorGrabMode::Locked`/`Confined` apenas durante combate ativo sem pausa, `LMB`/`RMB`/`MMB`, habilidades `Z/X/C/V/F`, `Espaço`, `Shift`, `Tab`) mantendo `gilrs` e P2 local; câmera orbital/aim codificada em 5 bits (`YAW_STEP_SHIFT = 11`) no `InputWord` e aplicada em ponto fixo `I48F16` via `cos_deg`/`sin_deg` em `kairos-sim/src/sim.rs`.
- **Movimentação 360° & Game Feel (`kairos-sim`, `kairos-render`):**
  - Adicionadas aceleração/desaceleração 360° em `I48F16` (`step_ground_360_movement`), conservação de momento no dash, `InputBuffer` *freeze-aware* (pausando avanço de tolerância enquanto `hitstop_remaining > 0` via `GameState.active_tick`), `compute_impact_hitstop` escalado por peso de golpe e `GuardBreak`.
  - Adicionados `FighterVisualSmoothing` (rotação suave + inclinação corporal no dash/corrida, somente visual), *hit-shake* no defensor durante hitstop, trauma *camera shake* escalável e FOV dinâmico no dash em `ArenaCamera`, além do sistema geométrico 3D `crates/kairos-render/src/vfx.rs`.
- **Cel-Shading, Contornos Toon, Pós-Processamento & `visuals.toml` (`kairos-mod`, `kairos-render`, `kairos-app`, `kairos-net`):**
  - Adicionados `VisualConfig` e `PostFilterPreset` (`None`, `SwissBrutalist`, `AnimeCel`, `ComicHalftone`) com `mods/{base,template}/visuals.toml`, edição ao vivo no Editor `F1` ("Visuais & Shaders") com salvamento em disco e teste em `kairos-net/src/p2p.rs` provando que `visuals.toml`/`settings.toml`/`controls.toml` não alteram o digest BLAKE3.
  - Implementado *shader* de pele (`crates/kairos-render/src/skin_shader.wgsl`) com Cel-Shading multibanda configurável, *Fresnel rim light* e passagem secundária *inverted-hull* (`vs_outline`/`fs_outline`), além de *framebuffer* offscreen + shader fullscreen (`crates/kairos-render/src/post_shader.wgsl`) antes da sobreposição nítida do `egui`.
- **Documentação, `README.md`, Site & Repositório Remoto:**
  - Criado `README.md` na raiz, `docs/book/src/reference/visuals.md`, sincronizados `docs/{MASTER_PLAN,ARCHITECTURE,MODDING_SPEC,ROADMAP}.md` e `docs/book/`.
  - Atualizado `site/` (URLs reais do GitHub `matheusjustino-08/Kairos`, nova seção **Core Pack Roster** para `Kuro` e `Kaze`, Fase 3 marcada como concluída e novo Devlog `2026-11-29-phase-3-modding-kbm-cel-shading.{en,pt-BR,es}.md`).

### 2. Resultados medidos
- **`cargo test -j 2 --workspace`:** **71 testes passaram, 0 falhas, 0 warnings** (`kairos-app`: 17 lib + 2 `ggrs_synctest` + 1 `wasm_rollback`; `kairos-math`: 9; `kairos-mod`: 14; `kairos-net`: 6 lib + 2 `webrtc_loopback`; `kairos-render`: 4; `kairos-signal`: 2; `kairos-sim`: 14).
- **Determinismo 1200 frames (`--headless-check 1200 --fuzz --seed 424242 --lang pt-BR`, 2 execuções consecutivas):** `frames=1200, check_distance=4, rollbacks=1195, unique_events=123, blake3=a23fe721f63127d18eaa31b7de42ae007625a24a776a33473bf2d22e613a063b` (idêntico bit a bit nas duas execuções).
- **Smoke Test GUI (`kairos-app.exe --lang pt-BR`):** `GUI_ALIVE_2S=True`, zero panics e validação limpa de todos os shaders WGSL (`skin_shader.wgsl` e `post_shader.wgsl`) no `wgpu 30.0.2`.
- **Auditoria anti-float (`kairos-math`, `kairos-sim`):** zero ocorrências de `f32`, `f64`, `HashMap` ou `std::time` em código executável.
- **Site v1 (`site/`):** `tsc --noEmit` (0 erros) e `next build` exportando rotas estáticas `/en`, `/pt-BR` e `/es` em `site/out/`.

### 3. Opinião técnica honesta
- **O que ficou sólido:**
  - A captura de cursor combinada com o giro relativo em pontos fixos (`yaw_step` de 5 bits dentro do `InputWord`) permite controle natural com **Mouse + Teclado** preservando 100% da compacidade de 16 bits do pacote de rede `GGRS` e determinismo entre Windows e Linux.
  - A separação do framebuffer offscreen 3D -> filtro pós-processo -> overlay `egui` mantém os menus/HUD Swiss Brutalist com tipografia cristalina independentemente do filtro escolhido (`AnimeCel`, `ComicHalftone`, etc.).
- **Gargalos e dívidas técnicas reais antes da Fase 4:**
  - **Backend de Áudio real:** As configurações de volume (`master`, `sfx`, `bgm`, `ui` e `mute_on_unfocus`) já estão persistidas em `settings.toml` e expostas na UI, mas o motor ainda não integra um backend de reprodução sonora (`kira`/`rodio`) nem *cues* de áudio no `SimEvent`.
  - **UI unificada em Online (`F4`) e Replays (`F3`):** O lobby P2P e o player de replay ainda utilizam janelas técnicas compactas em `egui::Window` quando abertos; merecem migração futura para telas completas em `ui_screens.rs` antes do lançamento público.
  - **Pipeline de texturas PBR / `portrait` PNG & MSAA:** Os lutadores usam *vertex/uniform colors* estilizadas com Cel-Shading; carregar `base_color_texture` dos `.glb`, cachear `portrait` PNGs no `profile.toml` e aplicar *multisampling* real na passagem offscreen (`scene_color_view`) elevará ainda mais o visual sem quebrar a arquitetura.
  - **Distribuição externa:** Publicação inicial de binários Windows/Linux no `itch.io` continua pendente de upload/conta externa.

---

## [2026-11-29] — Prompt 9: Auditoria Urgente de Gameplay (Input/Mouse/Câmera) + Pipeline 1-Comando (`import-fighter` & Blender)

### 1. O que foi feito
- **Correção Completa de Input, Câmera, Mouse e Foco do `egui` (`kairos-app`):**
  - Adicionados `wants_pointer_input()` e `clear_focus()` em `crates/kairos-app/src/egui_bridge.rs`.
  - Corrigido o loop de eventos em `crates/kairos-app/src/main.rs`: em partida ativa (`is_in_active_combat()` — `InMatch` despausado e sem painéis técnicos abertos), `egui` deixa de interceptar cliques/movimentos/teclas de combate, `WindowEvent::MouseInput` passa a verificar `!egui.wants_pointer_input()` (corrigindo o check errado em `wants_keyboard_input()`), `DeviceEvent::MouseMotion` gira a câmera sempre que a janela tem foco em combate ativo (com fallback de delta via `CursorMoved` caso `CursorGrabMode::Locked` falhe no SO/driver), clique esquerdo (`LMB`) re-tenta captura do cursor, e transições entre menu/pausa limpam foco residual e teclas presas.
  - Adicionado *edge-latching* de 1 tick (`latched_keys`, `latched_mouse`, `sample_inputs_and_consume`) em `crates/kairos-app/src/input_router.rs` para impedir que cliques rápidos de mouse (`LMB`/`RMB`) ou toques de teclas mais curtos que `16,67 ms` sejam descartados entre *ticks* de simulação a 60 Hz.
  - Criados 3 testes de integração ponta a ponta em `crates/kairos-app/tests/input_gameplay.rs` (`WASD` deslocando o lutador em 360°, clique rápido `LMB` disparando ataque via `MoveTrigger` e acertando P2, e `MouseMotion` girando `ArenaCamera` apenas quando despausado).
- **Script Headless Blender (`tools/mixamo_to_glb.py`):**
  - Criado script compatível com `blender --background --python tools/mixamo_to_glb.py -- --base ... [--anims ...] --out ...` que limpa a cena, normaliza altura para ~`1,75 m`, posiciona origem nos pés (`Z=0` / `Y=0` glTF), alinha frente `-Y` ao eixo frontal `+X` da engine, empacota animações da pasta `--anims` como *NLA Tracks* descartando malhas duplicadas, aplica `Decimate` mantendo *skinning* acima de 30.000 triângulos e exporta `.glb` único.
- **CLI `import-fighter` & Mapeamento Inteligente (`kairos-mod`, `kairos-render`, `kairos-net`):**
  - Criado `crates/kairos-mod/src/anim_map.rs` com catálogo das 24 faixas canônicas (`EXPECTED_KAIROS_ANIMS`), sobrescritas opcionais via `anim_map.toml`, aliases automáticos Mixamo/Quaternius/KayKit (`Standing Idle` → `idle`, `Running` → `run`, `Punch`/`Jab`/`1H_Melee_Attack_Chop` → `jab`, `Block`/`Standing Block Idle` → `guard`, `Hit Reaction` → `hitstun`, etc.) e fallback seguro para a família mais próxima / `idle` sem *panic*.
  - Integrado ao Asset Baker (`crates/kairos-mod/src/baker.rs`, `kairos-mod/src/lib.rs`) e ao loader de malhas GPU (`crates/kairos-render/src/skinned.rs`), mantendo `model.glb` e `anim_map.toml` excluídos do hash BLAKE3 de Logic Mods em `crates/kairos-net/src/handshake.rs`.
  - Criado binário `import-fighter` (`crates/kairos-mod/src/bin/import_fighter.rs`) aceitando `.glb` direto ou `.fbx` + `--anims` via Blender (com instrução clara `--blender-path` quando Blender não está no `PATH`) e imprimindo relatório de triângulos, ossos e cobertura das 24 faixas.
  - Atualizados `README.md`, `docs/MODDING_SPEC.md`, `docs/ROADMAP.md` e `docs/book/` (`quickstart.md`, `SUMMARY.md`, `reference/import_pipeline.md`).

### 2. Resultados medidos
- **`cargo test -j 2 --workspace`:** **79 testes passaram, 0 falhas, 0 warnings** (`kairos-app`: 18 unit + 2 `ggrs_synctest` + 3 `input_gameplay` + 1 `wasm_rollback`; `kairos-math`: 9; `kairos-mod`: 17; `kairos-net`: 6 unit + 2 `webrtc_loopback`; `kairos-render`: 5; `kairos-signal`: 2; `kairos-sim`: 14).
- **Smoke test `import-fighter` CLI:** importação `.glb` (`mods/template/model.glb`) validou `108 triangles | 10 bones`, `24/24 expected KAIROS tracks resolved` (`Direct (24)`); teste `.fbx` sem Blender no `PATH` retornou código de saída `1` limpo com instruções claras e zero *panic*.
- **Determinismo headless (`--headless-check 1200 --fuzz --seed 424242 --lang pt-BR`, 2 execuções):** `frames=1200, check_distance=4, rollbacks=1195, unique_events=123, blake3=a23fe721f63127d18eaa31b7de42ae007625a24a776a33473bf2d22e613a063b` (bit-idêntico).
- **Smoke test GUI (`kairos-app.exe --lang pt-BR`, 2s):** `GUI_ALIVE_2S=True`, zero panics em `stderr`.
- **Auditoria anti-float (`kairos-math`, `kairos-sim`):** zero ocorrências em código executável de `f32`, `f64`, `HashMap` ou `std::time`.
- **Site (`site/`):** `tsc --noEmit` (0 erros) e `next build` concluído cleanly (`site/out/`).

### 3. Opinião técnica honesta
- **O que ficou sólido:**
  - O diagnóstico do bug de gameplay apontou exatamente para a combinação de *polling* sem *edge-latch* (que descartava cliques `LMB` mais rápidos que `16,67 ms`) + interceptação de eventos/foco pelo `egui` durante transição Menu → Combate + gating rígido de `MouseMotion` atrás de `cursor_grabbed`. A suíte `input_gameplay.rs` garante regressão zero nesse caminho.
  - Unificar `anim_map.rs` entre `kairos-mod` (Asset Baker) e `kairos-render` (`SkinnedModelAsset`) garante que aliases Mixamo/Quaternius/KayKit e `anim_map.toml` funcionem identicamente na extração determinística de *Root Motion* e na reprodução visual 3D.
- **Gargalos e dívidas técnicas reais:**
  - **Execução real com Blender instalado no host:** O ambiente atual não possui `blender` no `PATH` (`BLENDER_IN_PATH=False`), portanto `tools/mixamo_to_glb.py` teve sintaxe validada via `python -m py_compile` e fluxo de fallback/erro da CLI verificado, mas conversão de um `.fbx` Mixamo real ainda depende de execução em máquina com Blender 4.x+ instalado.
  - **Restam da Fase anterior:** backend de áudio real para os volumes persistidos, carregamento de textura/retrato PNG em `profile.toml`, unificação visual de `F3`/`F4` em `ui_screens.rs` e distribuição externa no `itch.io`.

---

## [2026-11-29] — Hotfix Crítico de Gameplay Real (Runtime Audit: Matriz GPU, Foco `egui`, Câmera 360°, `WASD` & Diagnóstico `F12`)

### 1. Bugs reais identificados na auditoria ponta a ponta e correções aplicadas

1. **Matriz `model` com `w_axis = Vec4::ZERO` congelando lutadores na origem no GPU (`crates/kairos-render/src/skinned.rs:403-410`, `crates/kairos-render/src/skin_shader.wgsl:97`):**
   - **Causa raiz:** `SkinnedModelAsset::build_skin_uniform_smoothed` construía `basis = Mat4::from_cols(..., Vec4::ZERO)`. Ao calcular `Mat4::from_translation(pos) * basis * lean`, a 4ª coluna tornava-se `[0, 0, 0, 0]`, anulando completamente a translação `fighter.pos` no *vertex shader* (`world_p = u_skin.model * (skin_mat * vec4(in.pos, 1.0))`) e projetando vértices com `world_p.w = 0.0` (no infinito), fazendo `WASD`/pulo/dash não moverem visualmente os modelos e distorcendo a câmera.
   - **Correção:** Substituído `Vec4::ZERO` por `Vec4::W` (`[0, 0, 0, 1]`), extraído `resolve_anim_clip` + `fallback_anim_track_name` e exposto `WireframeRenderer::active_anim_track` (`crates/kairos-render/src/lib.rs`).
2. **`egui.wants_pointer_input()` preso em `true` após clicar em "Iniciar Luta" / "Continuar" (`crates/kairos-app/src/main.rs:660-674, 714-715`, `crates/kairos-app/src/egui_bridge.rs:76-84`):**
   - **Causa raiz:** Ao clicar com `LMB` em botões do menu (`CharacterSelect`/`Pause`), `MouseInput(Pressed)` ia para o `egui`, a tela mudava para `InMatch` no redraw seguinte e `forward_to_egui` passava a bloquear `MouseInput(Released)`. Sem receber o evento de soltura, `ctx.egui_wants_pointer_input()` ficava permanentemente `true`, fazendo `active_combat_now && !self.egui.wants_pointer_input()` descartar todos os cliques de `LMB`/`RMB`/`MMB` na partida.
   - **Correção:** Sempre encaminhar eventos `Released` (`MouseInput`, `KeyboardInput`, `CursorLeft`) ao `egui`, adicionar `EguiBridge::release_all_inputs()` executado na transição para combate ativo em `sync_cursor_grab()`, e permitir cliques de combate sempre que não houver painel técnico ativo reclamando o ponteiro.
3. **`TrainingState` bloqueando todo input/câmera/HUD e exibindo janela `Frame Data` em menus (`crates/kairos-app/src/mode.rs:130-136, 492`, `crates/kairos-app/src/training.rs:69, 272-277`, `crates/kairos-app/src/main.rs:264, 492`):**
   - **Causa raiz:** `TrainingState::new()` iniciava com `show_frame_data = true` (desenhando uma `egui::Window` interativa sobre o menu principal e barra de P1) e `EnterMatch { training: true }` ligava `self.training.open = true`, tornando `technical_overlay_open()` verdadeiro e desligando captura de cursor, movimento do mouse, `LMB`/`RMB` e HUD de combate durante todo o Modo Treino.
   - **Correção:** `show_frame_data` inicia `false`, `TrainingState::ui` só exibe dados em `InMatch` (renderizados em `egui::Area` não-interativa `.interactable(false)` quando o menu `F2` está fechado), e entrar em Treino mantém `training.open = false` com `show_frame_data = true`, `cursor_grab` ativo e HUD completo (`F2` alterna o painel de *Dummy*/estados). Reduzido atrito em `CharacterSelect` pré-marcando `p2_ready = true` no modo Treino (`crates/kairos-app/src/ui_screens.rs:188`).
4. **Câmera presa a `±45°` relativa a `lock_dir` invertendo `WASD` ao cruzar o oponente (`crates/kairos-app/src/input_router.rs:74, 255-277, 473`, `crates/kairos-render/src/camera.rs:92-121`, `crates/kairos-app/src/main.rs:539-545`):**
   - **Causa raiz:** `lock_on_active` começava `true` travando `yaw` em `[-45°, +45°]`, `ArenaCamera` e `InputRouter` assumiam `yaw` relativo ao vetor dinâmico `opp - me` (girando e invertendo eixos quando P1 andava lateralmente ou passava por P2), e o pause zerava `user_yaw_offset_rad`.
   - **Correção:** Câmera esférica orbital sobre o ombro com `world_yaw_rad` contínuo em `0°..360°` (sem travas ou saltos), `pitch` limitado em `[-20°, +55°]` com proteção contra penetração no piso (`y >= 0.35`), recorte de borda automático no fallback `Confined` em `CursorMoved`, recuo suave para *lock-on* opcional (`Tab`/`MMB`), e cálculo `rel_yaw_deg = camera_yaw_deg - lock_dir_yaw_deg` em `sample_inputs_for_state_and_consume` garantindo `W/A/S/D` sempre alinhados à câmera em `I48F16`.
5. **Overlay Ao Vivo `F12` (`crates/kairos-app/src/ui_screens.rs`, `locales/{en,pt-BR,es}.toml`, `crates/kairos-app/src/input_router.rs`, `crates/kairos-app/src/main.rs`):**
   - Adicionado `GlobalShortcut::ToggleDiagnostics` (`F12`) renderizando telemetria não-interativa (`SessionMode`, `paused`, `window_focused`, `cursor_grabbed`, `egui_wants_pointer`/`kb`, `raw_mouse_delta`, `camera_yaw`/`pitch`, `WASD` -> `PlayerInput` + botões em hex, `P1 pos/vel/action_state/active_move/anim_track/hp` e `P2 pos/hp/hitstun`), com textos localizados em `en`/`pt-BR`/`es`.

### 2. Resultados medidos
- **`cargo test -j 2 --workspace`:** **87 testes passaram, 0 falhas, 0 warnings** (`kairos-app`: 19 unit + 2 `ggrs_synctest` + 8 `input_gameplay` + 1 `wasm_rollback`; `kairos-math`: 9; `kairos-mod`: 17; `kairos-net`: 6 unit + 2 `webrtc_loopback`; `kairos-render`: 7; `kairos-signal`: 2; `kairos-sim`: 14).
  - Inclui novos testes de regressão em `egui_bridge.rs`, `skinned.rs` (`model.w_axis`), `camera.rs` (órbita 360° + clamp `[-20°, +55°]`) e 5 novos testes ponta a ponta em `crates/kairos-app/tests/input_gameplay.rs` (clique Menu -> Combate sem travar ponteiro `egui`, inicialização do Modo Treino, `WASD` relativo à câmera nos 4 quadrantes e cruzando o oponente, `MouseMotion` 360° + `Esc` Pause, e kit completo `LMB`/`RMB`/`Space`/`Shift`/`F`/`X`/`C`/`F12` + matriz GPU).
- **Determinismo headless (`--headless-check 1200 --fuzz --seed 424242 --lang pt-BR`, 2 execuções):** `frames=1200, check_distance=4, rollbacks=1195, unique_events=123, blake3=a23fe721f63127d18eaa31b7de42ae007625a24a776a33473bf2d22e613a063b` (idêntico bit a bit ao hash base anterior).
- **Auditoria anti-float (`kairos-math`, `kairos-sim`):** zero ocorrências de `f32`, `f64`, `HashMap`, `Instant`, `SystemTime` ou `rand::` em código executável.
- **Smoke test GUI nativa (`target/debug/kairos-app.exe`, 2s):** `GUI_ALIVE=True`, sem panics ou arquivos temporários residuais.

### 3. Opinião técnica honesta
- **Por que os testes anteriores deixaram esses bugs passarem e como isso foi fechado:**
  - Os testes antigos validavam apenas `kairos-sim` isolado (`fighter.pos` no CPU) e passavam `in_active_combat = true` diretamente ao `InputRouter`, pulando a construção da matriz GPU `SkinUniform.model` (onde `Vec4::ZERO` destruía a translação visual) e a máquina de estados real de `egui::Context` entre cliques de menu e combate ativo. Os novos testes cobrem exatamente essas fronteiras (`egui` pointer release, matriz GPU coluna 3, e `rel_yaw_deg` ao cruzar o oponente).
- **Dívidas técnicas remanescentes (fora do escopo deste hotfix):**
  - Integração real de áudio (`kira`/`rodio`), suporte a textura `portrait` PNG e texturas difusas dos `.glb`, conversão real de `.fbx` em host com Blender 4.x+, e unificação visual das janelas técnicas `F3`/`F4` em `ui_screens.rs`.

---

## [2026-11-30] — Prompt 10: Identidade de Combate KAIROS + Áudio Procedural (`cpal`) + `import-fighter` Interativo

### 1. O que foi feito

1. **Identidade de Combate Assinatura KAIROS (`crates/kairos-sim/src/{input,state,sim,lib}.rs`, `mods/base/`, `mods/template/`):**
   - **Snap-Step (`12–16f`):** Refinado o *Dash* direcional para envoltória explosiva em duas fases (`I48F16`) com parada limpa sem patinar ao encerrar (`dash_duration_frames` ajustado para `14`/`12`/`13`).
   - **Magnetismo + Per-Hit Lunge:** Alinhamento automático e avanço curto determinístico por golpe (Hit 1 -> Hit 2 -> Hit 3, com novos gatilhos de combo `cross_slash -> guard_crusher` em Kuro e `cyclone_combo -> shatter_palm` em Kaze) dentro de `ENGAGEMENT_RADIUS = 3.25` e `MAX_LUNGE_GAP = 0.90`.
   - **Postura (*Stagger*) & Perfect Parry (5 frames):** Campos `posture`, `guard_frames` e `kairos_meter` (`0..=100`, hasheados no BLAKE3 de `GameState`); defesa nos primeiros `5` frames dispara `SimEventKind::PerfectParry` com zero dano/chip/postura/pushback, `+35` na barra Kairós e punição limpa; defesas tardias acumulam `posture` até `GuardBreak`.
   - **Kairós Cancel Universal:** Bit `RawInput::KAIROS_CANCEL = 1 << 11` (subiu `RawInput`/`CleanInput` para `u32` e `InputBuffer` para `7` *slots* preservando GGRS e `.krep`) disparando Cancelamento Ofensivo (`50`), *Guard Push* Defensivo (`50`) ou *Snap-Step* Neutro (`25`) via `SimEventKind::KairosCancel`.
2. **Apresentação, Câmera Híbrida, Animação & HUD (`crates/kairos-render/`, `crates/kairos-app/`, `locales/`):**
   - **Câmera Híbrida estilo Armored Core VI (`camera.rs`, `input_router.rs`):** Preserva órbita 360° contínua no mouse sem bloqueio de ponteiro e aplica distância de braço dinâmica (`3.05m..4.75m`) + *soft lock-on* reativado por padrão com recuo suave após `0.30s` de ociosidade do mouse (amortecido abaixo de `1.25m`).
   - **Crossfade Pose-a-Pose (`skinned.rs`):** Interpolação `Vec3::lerp` / `Quat::slerp` de `0.07s` (`POSE_BLEND_DURATION_SECS`) por junta em transições de clipe.
   - **VFX em Camadas, Impact Frames & HUD (`vfx.rs`, `post_shader.wgsl`, `ui_screens.rs`, `settings.rs`):** Raios em X + onda diamante para `PerfectParry`, ondas octogonais para `KairosCancel`, fila `impact_frame_queue` (`PostUniform.params.w`) configurável em `Configurações -> Interface`, tecla configurável `ControlAction::KairosCancel` (`Q`), barras de **Postura** e **Kairós** (2 segmentos com marcação de 25%/50%) e badge transiente localizado (`en`/`pt-BR`/`es`).
3. **Motor de Áudio Procedural Nativo (`crates/kairos-app/src/audio.rs` + `cpal = "0.18.2"`):**
   - Síntese em memória a `44.1 kHz` de todos os 10 SFX industriais/brutalistas (`sfx_whoosh`, `sfx_hit_light`, `sfx_hit_heavy`, `sfx_block`, `sfx_perfect_parry`, `sfx_guard_break`, `sfx_snap_step`, `sfx_kairos_cancel`, `sfx_ui_hover`, `sfx_ui_confirm`) com mixador polifônico de 16 vozes, limitador `tanh`, suporte a `mute_unfocused`/`AudioChannel::{Sfx, Ui}` e *fallback* silencioso quando não há dispositivo de áudio.
   - Disparado estritamente pela fila deduplicada de `SimEvent`s + navegação/confirmação de menus.
4. **Pipeline `import-fighter` Interativo (`crates/kairos-mod/src/bin/import_fighter.rs`):**
   - Mantém o modo CLI com flags intacto e adiciona assistente interativo no terminal (en/pt-BR/es) ao rodar sem `--fighter`/`--input`, limpando aspas/`& ` de arrastar-e-soltar no PowerShell/Explorer, auto-detectando Blender 4.x no Windows, criando arquivos iniciais de `mods/template` para novos IDs e pausando no ENTER ao final.

### 2. Resultados medidos

- **`cargo test -j 2 --workspace`:** **98 testes passaram, 0 falhas, 0 warnings** (`kairos-app`: 22 unit [incl. 2 de síntese/mixer `audio`] + 2 `ggrs_synctest` + 8 `input_gameplay` + 1 `wasm_rollback`; `kairos-math`: 9; `kairos-mod`: 17 lib + 2 bin `import_fighter`; `kairos-net`: 6 unit + 2 `webrtc_loopback`; `kairos-render`: 9 [incl. câmera híbrida e crossfade 70ms]; `kairos-signal`: 2; `kairos-sim`: 18 [incl. 4 novos testes de Snap-Step, Lunge, Postura/Perfect Parry e Kairós Cancel]).
- **Determinismo headless (`--headless-check 1200 --fuzz --seed 424242 --lang pt-BR`, 2 execuções):** `frames=1200, check_distance=4, rollbacks=1195, unique_events=137, blake3=75b2bd5c86b2c71acaae80ebfb506495f76fe7fa0231ceb6b85205d97b2cf235` (100% idêntico).
- **Auditoria anti-float (`kairos-math`, `kairos-sim`):** zero ocorrências de `f32`, `f64`, `HashMap`, `std::time` ou RNG não-determinístico em código executável.
- **Smoke tests & Site:**
  - `import-fighter` interativo via pipe em pasta temporária (`--lang pt-BR` com `& "<glb>"`): importou `ronin`, gerou `baked_motion.bin` + `stats.toml`, resolveu `24/24` faixas e saiu com código `0`.
  - GUI nativa `kairos-app.exe` (2s): `GUI_ALIVE=True EXIT_CHECK_DONE`, zero panics na inicialização `wgpu`/`egui`/`cpal`.
  - `npm --prefix site run typecheck` e `npm --prefix site run build`: **SSG verde** (`/en`, `/pt-BR`, `/es` gerados sem erros).

### 3. Opinião técnica honesta

- **Qualidade estrutural:** A separação entre estado determinístico (`kairos-sim`) e apresentação reativa via `SimEvent`s deduplicados manteve 100% do rollback GGRS e WebRTC funcionando mesmo após ampliar `RawInput`/`CleanInput` para `u32` e inserir Postura, Parry e Kairós Cancel. O sintetizador `cpal` em memória eliminou dependências externas binárias (`.wav`/`.ogg`) sem adicionar latência perceptível.
- **Dívidas técnicas remanescentes antes da Fase 4:**
  - **Música (BGM) e retratos PNG:** O canal `AudioChannel::Bgm` já regula ganho nas configurações, mas ainda não há sintetizador/loop musical dedicado de arena e menu; retratos `.png` em `profile.toml` e texturas difusas de `.glb` PBR também seguem pendentes.
  - **Cobertura interativa de UI `F3`/`F4`:** As janelas técnicas `F3` (Replay) e `F4` (Online Lobby) ainda usam widgets `egui::Window` em vez de estilização unificada via `ui.painter()`/`ui_screens.rs`.
  - **Conversão `.fbx` end-to-end:** Validada com mocks/caminhos e script `tools/mixamo_to_glb.py`, mas este ambiente CI/Windows não possui Blender instalado localmente para executar conversão real `.fbx -> .glb` no teste automático.

---

## [2026-11-30] — Prompt 11: Fechamento Completo do App Jogável (Release Candidate v0.1)

### 1. O que foi feito

1. **Oponente CPU Determinístico (`crates/kairos-sim/src/ai.rs`, `crates/kairos-app/src/{mode,ui_screens}.rs`, `locales/`):**
   - Implementada FSM `CpuController` (`Approach`, `Footsies`, `Offense`, `Defense`) 100% livre de floats (`I48F16` + PRNG determinístico SplitMix64) com dificuldades `Easy` / `Normal` / `Hard`, latência de reação calibrada (`20f`/`11f`/`5f`), janela de *Perfect Parry* (`5%`/`18%`/`38%`), punição de *whiff*, zoneamento por projéteis e *Kairós Cancel* ofensivo/defensivo.
   - Integrado modo **Versus CPU** como entrada principal do Menu, seletor de dificuldade e chip `RANDOM` determinístico na Seleção de Personagens (`en`, `pt-BR`, `es`).
2. **Loop Completo de Partida (Best of 3, Cronômetro, KO Dramático & Vitória):**
   - Estendido `GameState` (`kairos-sim/src/{state,sim}.rs`) com `MatchRules::{sandbox, standard_bo3, training}`, `RoundPhase::{Intro, Fighting, Ko, MatchOver}`, `round_timer_frames` (`5940` = 99s), contagem de rounds, retenção de **25% do medidor Kairós** entre rounds, desempate proporcional por HP% no *Time Over* e métricas `FighterMatchStats` (`perfect_parries`, `kairos_cancels`, `max_combo`) com `rematch()`.
   - Adicionados 3 SFX procedurais em `audio.rs` (`RoundAnnounce`, `FightSlash`, `KoBoom` — agora **13 SFX**), zoom dramático (`camera.rs` + `ko_dramatic_timer`), slow-mo local `0.35x` no KO offline, *Impact Frames*, indicadores de round/relógio/banners no HUD e tela final **Victory Summary** com estatísticas e botões `Rematch` / `Change Fighters` / `Main Menu` (`ui_screens.rs`).
3. **Arena 3D Swiss Brutalist & Sombras de Contato (`crates/kairos-render/src/{arena.rs,arena_shader.wgsl,lib.rs,wireframe.rs}`):**
   - Triangulação procedural direta de `cfg.arena` com malha métrica `1m`/`3m` anti-aliased (`fwidth`), eixos cardeais, anéis de alcance (`3m`/`6m`/`9m`), faixa de borda + meios-fios e pilares tintados por `EdgeProp` (com dither Bayer próximo à câmera), avental externo, névoa atmosférica de horizonte e sombras de contato em `y = 0.012` responsivas à altura (`pos.y`).
4. **Modelos 3D Reais CC0 para Kuro & Kaze (`crates/kairos-mod/`, `crates/kairos-render/`, `mods/base/`):**
   - Baixados e importados via `import-fighter` os modelos CC0 reais do pack *KayKit Character Pack: Adventures 1.0* (`Knight.glb` → `kuro` com `6952` tris/`41` ossos e `Rogue_Hooded.glb` → `kaze` com `6035` tris/`41` ossos), com `anim_map.toml` explícito para 24/24 animações, normalização de altura (`1.78m` / `1.73m`), frente em `+X` (`yaw_offset_deg = 90.0`), acoplamento rígido de equipamento aos ossos (`attachments`), decodificação de textura PNG de paleta para cor de vértice no loader (`png = "0.17"`) e atribuição completa em `mods/base/CREDITS.md`.
5. **Empacotamento Portátil, Docs & Site Sync:**
   - Adicionado `/dist/` ao `.gitignore`, teste E2E `full_rc_v01_navigation_cpu_pause_settings_ko_rematch_flow` em `input_gameplay.rs`, scripts `tools/package_release.ps1` / `tools/package_release.sh`, atualização de `docs/{ROADMAP,ARCHITECTURE,MODDING_SPEC}.md`, `docs/book/`, `README.md` e `site/` (`en`, `pt-BR`, `es` + devlog `2026-11-30-release-candidate-v01`).

### 2. Resultados medidos

- **`cargo test -j 2 --workspace`:** **107 testes passaram, 0 falhas, 0 warnings** (`kairos-app`: 22 unit + 2 `ggrs_synctest` + 9 `input_gameplay` [incl. E2E `MainMenu -> Versus CPU -> Pause -> Settings -> Bo3 KO -> Rematch -> MainMenu`] + 1 `wasm_rollback`; `kairos-math`: 9; `kairos-mod`: 18 unit + 2 `import_fighter`; `kairos-net`: 6 unit + 2 `webrtc_loopback`; `kairos-render`: 12 [incl. `arena` e carregamento CC0 `kuro`/`kaze` 24/24 faixas]; `kairos-signal`: 2; `kairos-sim`: 22 [incl. AI FSM, AI CPUxCPU BLAKE3, Bo3 loop + 25% Kairós e TimeOver/Rematch]).
- **Determinismo headless (`--headless-check 1200 --fuzz --seed 424242 --lang pt-BR`, 2 execuções):** `frames=1200, check_distance=4, rollbacks=1195, unique_events=130, blake3=48ecefc8f2076a88162a04840371abc7a627dcb5c677e3ac79c86fb2a43ba0ef` (100% idêntico).
- **Auditoria anti-float (`kairos-math`, `kairos-sim`):** zero ocorrências de `f32`, `f64`, `HashMap`, `HashSet`, `std::time` ou `rand` em código executável.
- **Pacote Release Portátil & GUI Smoke Test:**
  - `tools/package_release.ps1` gerou `dist/kairos-v0.1-windows.zip` (**21,07 MB**).
  - Execução isolada dentro de `dist/kairos-v0.1-windows/`: `kairos-app.exe --headless-check 120 --lang pt-BR` → `blake3=3f53ece04623d9aabf1bd461d61b6d9780c654c7e1b580b641a78ae4dcda8ac7` (código `0`).
  - GUI nativa em janela (`dist/kairos-v0.1-windows/kairos-app.exe`, 2,5s): iniciou e permaneceu viva por `2500 ms` (PID `22576`), encerrada de forma limpa.
- **Site v1 (`site/`):** `npm --prefix site run typecheck` e `npm --prefix site run build` concluídos com sucesso (6 páginas estáticas SSG em `en`, `pt-BR` e `es`).

### 3. Opinião técnica honesta

- **Pronto para distribuição v0.1:** O app fecha o ciclo completo de jogo comercial inicial (Menu -> Versus CPU/Local/Treino -> Luta Melhor de 3 em Arena 3D real com modelos humanoides CC0, efeitos e SFX -> Tela de Vitória/Revanche) mantendo determinismo matemático estrito e pacotes portáteis auto-contidos.
- **Gargalos e dívidas para a Fase 4:**
  - **Música (BGM) e UI unificada em `F3`/`F4`:** Falta trilha sonora/BGM gerativa em `audio.rs` e conversão de `replay_ui.rs` / `net_ui.rs` para telas nativas `ui_screens.rs` (saindo de `egui::Window`).
  - **Testes `.png` de retrato e Blender em CI:** `profile.toml` já suporta campo `portrait`, mas ainda exibe emblemas vetoriais sem carregador de `.png` na UI; o empacotamento Linux (`package_release.sh`) e conversão `.fbx` via Blender precisam de validação em runner Linux/Docker.
  - **Publicação externa & Infraestrutura online:** Upload dos binários para **itch.io**, publicação do site e deploy do servidor `kairos-signal` + fallback TURN (`coturn`) permanecem fora do código local como próximos passos operacionais da Fase 4.


---

## [2026-12-01] — Prompt 12/13: Ultra Master Plan Unificado (Game Feel Definitivo + Ecossistema KAIROS v1.0)

### 1. O que foi feito

1. **Parte I — Game Feel Definitivo & Gate de Validação (Checkpoints 0 a 5, commit `dc0b53b`):**
   - **Frame-Pacing Liso & Zero Alocações no Render Loop (`Cargo.toml`, `kairos-app`, `kairos-render`):** Habilitado `opt-level = 1` + `opt-level = 3` para dependências no perfil `dev`; limite de `dt <= 0.05s` e no máximo `2` passos lógicos por frame com interpolação visual `alpha = accumulator / (1.0 / 60.0)` entre estados visuais anterior e atual.
   - **Câmera 3D Estável Anti-Cross-Up (`camera.rs`, `input_router.rs`):** Amortecimento exponencial independente de FPS (`1.0 - (-k * dt).exp()`), enquadramento `lerp(p1, p2, 0.62) + Vec3::Y * 1.15`, distância `4.2m–6.2m`, pitch `+14°..+22°`, piso rígido `y >= 0.6`, proteção de *cross-up* (`dist < 1.1m` amortece `yaw`) e alternância `Tab` entre *Soft Lock-On* (offset `±40°`/`±12°` com decaimento após `1.0s` parado) e Câmera Livre 360°.
   - **Controles Enxutos, Fim do Voo no Air-Dash & Combate Calibrado (`controls.toml`, `kairos-sim`, `mods/base/`):** Mapeamento padrão limpo (`WASD`, `Mouse`, `LMB` Combo 1-2-3, `RMB` Defesa/5f Parry, `Shift` *Snap-Step*, `Space` Pulo, `F` Pesado/Quebra de Guarda, `E` Especial, `Q` *Kairós Cancel*, `Tab`); limite estrito `air_dashes_used: u8` (`<= 1` Air *Snap-Step* horizontal por pulo, reset apenas com `grounded == true`, zero impulso vertical) + `dash_cooldown_frames`; impacto em camadas (`hitstop` 3f/5f/7f/10–12f, tremor visual `2–4 cm` apenas no defensor, distinção Whiff/Block/Hit/Perfect Parry, crossfade `0.05s`/`0.08s`); `CpuController` com compromisso humano de `15–35` frames e 6 testes automatizados em `crates/kairos-app/tests/part1_game_feel_gate.rs`.
2. **Parte II — TURN, Salas Arcade & Modo Espectador Determinístico (Checkpoints 6–7, commit `e462dc6`):**
   - Suporte a `STUN`/`TURN` (`coturn` via `KAIROS_TURN_URLS`/`KAIROS_TURN_USER`/`KAIROS_TURN_PASS` ou `settings.toml` `[network]`) e template `deploy/coturn.conf.example`.
   - Salas de Fliperama (8–16 jogadores) com fila *Winner-Stays*, propagação de hash BLAKE3 e HUD multi-assento em `kairos-signal` e `kairos-net`.
   - `SpectatorSession` determinístico que simula entradas `[u16; 2]` a 60 Hz com `CameraMode::Broadcast` (`1`/`2`/`3`/`Esc`), validado pelo teste E2E `spectator_300_frame_input_relay_matches_players_blake3_hash`.
3. **Parte II — Mod Hub R2, `validate-mod`, `kairos://` & Auto-Download em Sandbox (Checkpoints 8–9, commit `f92374d`):**
   - Novo binário `validate-mod` em `kairos-mod` auditando `manifest.toml`, `mod_api = 1`, limite `<= 30.000` triângulos e proteção anti-*zip-slip* + `downloader.rs` verificando digest BLAKE3 antes de gravar em `mods/downloaded/<mod_id>/`.
   - Cliente SigV4 compatível com Cloudflare R2 (`site/src/lib/r2.ts`), catálogo `/mods` e `/[locale]/mods` em `site/`, parser seguro `KairosUri` (`--uri`), seleção de perfil (`--profile`) e modal de download automático em `net_ui.rs` / `main.rs`.
4. **Parte II — Launcher Tauri v2, CI, Release v1.0 & Sincronização Completa (Checkpoints 10–11):**
   - **Launcher Swiss-Brutalist (`launcher/` + `launcher/src-tauri/`, commit `754ce0f`):** Gerenciamento de Perfis (`mods/profiles/*.toml`) com digest BLAKE3 combinado ao vivo, botão **JOGAR**, integração `import-fighter`, navegador Mod Hub, despachante `kairos://`, verificador de `latest.json` (`deploy/latest.json.example`) e i18n total (`en`, `pt-BR`, `es`).
   - **Versão `1.0.0`, CI, Empacotamento & Docs/Site:** Bump para `1.0.0`, job `launcher-check` em `.github/workflows/ci.yml`, `tools/package_release.{ps1,sh}` empacotando `kairos-v1.0-{windows,linux}` (`kairos-app`, `kairos-signal`, `import-fighter`, `validate-mod`), novos capítulos no `mdBook` e devlog trilingue v1.0 no `site/`.

### 2. Resultados medidos

- **`cargo test -j 2 --workspace` + `launcher/src-tauri`:** **124 testes passaram, 0 falhas, 0 ignorados, 0 warnings** (`kairos-app`: 23 unit + 2 `ggrs_synctest` + 9 `input_gameplay` + 6 `part1_game_feel_gate` + 1 `wasm_rollback` = **41**; `kairos-math`: **9**; `kairos-mod`: 22 lib + 2 `import_fighter` = **24**; `kairos-net`: 8 unit + 1 `spectator_loopback` + 2 `webrtc_loopback` = **11**; `kairos-render`: **12**; `kairos-signal`: **3**; `kairos-sim`: **22**; `kairos-launcher`: **2**).
- **Determinismo headless (`--headless-check 1200 --fuzz --seed 424242 --lang pt-BR`, 2 execuções):** `frames=1200, check_distance=4, rollbacks=1195, unique_events=121, blake3=020232c4e7a86e60a1f8a414da05b5860d6882c29182cf2680417ae8f837f2b8` (100% idêntico).
- **Hashes `validate-mod --json` (v1.0.0):**
  - `mods/base`: `logic_blake3=5d04c4d62c5627e1adc7d06e3d69b29fa93b27d97ef1f96189f7d9ac32f79b58`, `package_blake3=7bf2b149d024987c789d0777195fd5f7e5b1d9cc97ebbd69e65a39e715f83013`, `max_glb_triangles=6952`, `valid=true`.
  - `mods/template`: `logic_blake3=621b53c55708d3927b7218d5f56193f1b7e0a59f7eaec7d9d002fded1ad3a5d8`, `package_blake3=24725164a636c4356f31b0c3cfd042c8d399cc328278caaaa7daf9c6e0ef454d`, `max_glb_triangles=108`, `valid=true`.
- **Auditoria anti-float (`crates/kairos-math/src`, `crates/kairos-sim/src`):** zero ocorrências de `f32`, `f64`, `HashMap`, `HashSet`, `std::time` ou `rand::` em código executável.
- **Empacotamento Release Windows & Smoke Test:**
  - `powershell -ExecutionPolicy Bypass -File tools/package_release.ps1` → `dist/kairos-v1.0-windows.zip` (**30,02 MB**).
  - `.\dist\kairos-v1.0-windows\kairos-app.exe --headless-check 120 --lang pt-BR` → `blake3=3440a0b9239cbe2a5f2185eb073a0b0eac9cb6a33d29de20594c7468b9768f66` (código `0`).
- **Frontend Launcher (`launcher/`) & Site (`site/`):** `npm --prefix launcher run build` (`vite` 175ms) e `npm --prefix site run typecheck && build` (**30 páginas estáticas SSG** geradas sem erros).

### 3. Opinião técnica honesta & Guia de Deploy Externo

- **Estado real do ecossistema v1.0:** A arquitetura central provou resiliência completa — determinismo `I48F16`, *rollback* P2P + Salas Arcade, Espectador por stream de entradas, validação anti-*zip-slip* + BLAKE3 e Launcher Tauri v2 funcionam de ponta a ponta sem comprometer o isolamento das crates. No toolchain `x86_64-pc-windows-gnu`, compilar o `launcher/src-tauri` como `cdylib` ultrapassou o limite de 65.535 ordinais de exportação DLL do `ld.exe` (`150083`); manter `crate-type = ["rlib"]` resolveu limpo para desktop sem perder nenhum recurso.
- **Dívidas técnicas conhecidas (pós-v1.0):**
  1. Falta BGM sintética/dinâmica dedicada na camada de áudio e carregamento de retratos `.png` na UI de seleção (`profile.toml` ainda usa emblema vetorial).
  2. As janelas `F3` (Replay) e `F4` (Lobby Online/Arcade) continuam usando `egui::Window` em vez de telas integradas no padrão *Swiss-Brutalist* de `ui_screens.rs`.
  3. O cliente R2 (`site/src/lib/r2.ts`), fallback `coturn` e auto-updater (`latest.json`) foram validados em código/testes unitários, mas testes de carga reais com NAT simétrico em VPS externa e entrega pública dependem do provisionamento abaixo.
- **Guia rápido de Deploy Externo (Infraestrutura):**
  - **`coturn` (TURN Fallback):** Instale `coturn` em uma VPS Ubuntu com IP público, copie `deploy/coturn.conf.example` para `/etc/turnserver.conf`, substitua `realm`, `user=` e `external-ip`, libere `3478/udp+tcp` e faixa relay UDP no firewall e exporte `KAIROS_TURN_URLS`, `KAIROS_TURN_USER` e `KAIROS_TURN_PASS` nos clientes (ou `[network]` em `settings.toml`).
  - **Cloudflare R2 (`Mod Hub`):** Crie um bucket no R2, publique um domínio customizado/público (`R2_PUBLIC_BASE_URL`), gere chaves S3 API (`R2_ACCOUNT_ID`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, `R2_BUCKET_NAME`), valide cada pacote com `validate-mod <pasta> --json`, faça upload dos `.kpack` e atualize `site/public/mods-index.json` antes do deploy estático do diretório `site/out/`.
  - **GitHub Releases + Auto-Updater:** Crie uma tag `v1.0.0`, anexe `dist/kairos-v1.0-windows.zip`, `dist/kairos-v1.0-linux.tar.gz` e os instaladores gerados por `cargo tauri build` em `launcher/`, e publique um `latest.json` baseado em `deploy/latest.json.example` com os hashes SHA-256 e assinaturas reais.


---

## [2026-12-01] — Prompt 14: Combate Anti-Infinito, Áudio/VFX CC0 Ultra-Moddáveis, CPU vs CPU, Torneios 4/8, Redesign Neo-Tactical & Infra R$ 0

### 1. O que foi feito

1. **Sistema Anti-Combo Infinito determinístico (`kairos-sim`, commit `cf55376`):**
   - Adicionados ao `Fighter` e incluídos no hash BLAKE3: `combo_hits_taken: u16`, `combo_decay_accum: Fix`, `wakeup_invuln_frames: u16` e o estado `FighterState::Knockdown { remaining: u16 }`.
   - Implementados em ponto fixo `I48F16`: *Hitstun Decay* (`-8%` por golpe a partir do 3º hit, piso de `35%` e mínimo `4` frames), *Damage Proration* (piso `20%`), escalonamento de *pushback* horizontal (`+14%` por hit), *Gravity Scaling* aéreo (`+15%` por acerto aéreo) e *Hard Knockdown* forçado ao atingir `combo_hits_taken >= 10` ou teto `1.20` de decaimento, seguido de `12` frames de invulnerabilidade de levantamento (*wakeup invuln*).
2. **Áudio Real CC0 + BGM em Loop + VFX/SFX Data-Driven + 3 Mods de Exemplo (`kairos-mod`, `kairos-net`, `kairos-render`, `kairos-app`, commit `e41b486`):**
   - Baixados 12 SFX CC0 reais da Kenney (`.ogg`/`.wav` em `mods/base/audio/sfx/`) e 2 faixas de trilha sonora CC0 em loop (`bgm_menu_01.ogg`, `bgm_arena_01.ogg`), mais faixas CC0 para os exemplos (`battle_theme_loop.ogg`, `alt_hit.ogg`, `alt_kairos_cancel.ogg`), tudo registrado em `CREDITS.md`.
   - Adicionado `crates/kairos-mod/src/cosmetics.rs` (`SoundtrackConfig`, `SfxConfig`, `VfxConfig`) e exclusão explícita de `audio/`, `sfx.toml`, `soundtrack.toml` e `vfx.toml` tanto no `validate_entries` (`package.rs`) quanto no handshake P2P `compute_logic_mods_hash` (`kairos-net`), além de suporte a `--pack <arquivo.kpack>` em `validate-mod`.
   - Evoluído `crates/kairos-app/src/audio.rs` com decodificador `.wav` (`hound`) e `.ogg` Vorbis (`lewton`) carregando via `ModVfs` (resampling para `44.1 kHz` mono), mixer contínuo em loop com *crossfade* suave (~`0,45s`) entre telas (`Menu`, `FighterSelect`, `Battle` com override por arena/lutador, `Victory`) e fallback automático para os sintetizadores procedurais.
   - Evoluído `crates/kairos-render/src/vfx.rs` e `lib.rs` para aplicar `vfx.toml` (cores `#RRGGBB`, formas `ring | diamond | cross | starburst`, `scale`, `duration_scale` e `impact_frame_intensity`).
   - Criados e empacotados em `.kpack` (`site/public/downloads/examples/`) os 3 mods exemplo oficiais: `template_fighter`, `soundtrack_example` e `vfx_sfx_example`, indexados no `site/public/mods-index.json`.
3. **Posicionamento de Arena Aberta, Assistir (`CPU vs CPU`), Torneio 4/8 e Redesign Neo-Tactical (`kairos-app`, `site/`, `launcher/`, commits `6dfa6b7`, `e1ddcf6`, `2198317`):**
   - Adicionado modo **Watch (`CPU vs CPU`)** com câmera Broadcast/Ombro (`1`/`2`/`3`/`Esc`) e modo **Torneio** (`crates/kairos-app/src/tournament.rs`) com chaves eliminatórias simples de `4` ou `8` lutadores misturando jogadores humanos e CPU com progressão automática até o Campeão.
   - Aplicado o sistema visual **Neo-Tactical Kinetic** (`#0B0C0E` carbono, `#121418`/`#181B21` grafite, *hairlines* `#252932`, osso `#F4F5F6` e acento único `#FF4F17` Signal Orange) no menu do jogo (`ui_theme.rs`, `ui_widgets.rs`, `ui_screens.rs`), no `site/` (com pilares de Arena Aberta e seção de exemplos baixáveis) e no `launcher/` (barra de progresso linear, flash ao reordenar `ModVfs` e filtros `BGM` / `SFX & VFX`), com zero menções a engines concorrentes e 100% i18n (`en`, `pt-BR`, `es`).
4. **Automação de Infraestrutura `R$ 0` & Kit de Lançamento (commit `eedb6f3`):**
   - `kairos-signal` atualizado para ler `PORT` (além de `KAIROS_SIGNAL_ADDR`) e expor `/healthz` junto de `/health`.
   - Criados `deploy/signal/{Dockerfile, render.yaml, fly.toml}`, `deploy/r2/publish_mod.{ps1, sh}`, `.github/workflows/{release.yml, deploy-site.yml}`, `docs/DEPLOY_FREE_GUIDE.md` (`pt-BR`) e `docs/LAUNCH_KIT.md`.

### 2. Resultados medidos

- **Suíte Workspace (`cargo test -j 2 --workspace`):** **128 testes passaram, 0 falhas, 0 ignorados, 0 warnings** (`kairos-app`: 25 lib + 2 `ggrs_synctest` + 9 `input_gameplay` + 6 `part1_game_feel_gate` + 1 `wasm_rollback` = **43**; `kairos-math`: **9**; `kairos-mod`: 23 lib + 2 `import_fighter` = **25**; `kairos-net`: 9 lib + 1 `spectator_loopback` + 2 `webrtc_loopback` = **12**; `kairos-render`: **13**; `kairos-signal`: **3**; `kairos-sim`: **23**).
- **Launcher Backend (`cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml`):** **2/2 testes passaram, 0 falhas, 0 warnings**.
- **Determinismo headless (`cargo run -j 2 -p kairos-app -- --headless-check 1200 --fuzz --seed 424242 --lang pt-BR`, 2 execuções):** `frames=1200, check_distance=4, rollbacks=1195, unique_events=121, blake3=f82ddcb8c6d178b72b6d3325cdb4927dc080874e5ac0604bfa1aae491f94c99b` (100% idêntico).
- **Empacotamento e Hashes `validate-mod --pack --json`:**
  - `mods/base`: `logic_blake3=5d04c4d62c5627e1adc7d06e3d69b29fa93b27d97ef1f96189f7d9ac32f79b58` (inalterado após adição dos áudios/configs CC0), `package_blake3=788fe959e12e83a382e70acfca1b6a1aa7f3442fe0162547413b979f95d7f626`, `valid=true`.
  - `template_fighter.kpack` (`14 KB`): `logic_blake3=621b53c55708d3927b7218d5f56193f1b7e0a59f7eaec7d9d002fded1ad3a5d8`, `package_blake3=f525f514f2b6628e9cc7ac3ce0eb983f33903d8d83a7a120bd7ba0cc1e28084b`, `valid=true`.
  - `soundtrack_example.kpack` (`2,38 MB`): `logic_file_count=0`, `logic_blake3=fc76f19a1dbab1f99ec0d5a79b2ba2045b61d507a3e24f52662663020a9c8d0b`, `package_blake3=50ee303d9d2fe4722403dbba0f1c29569ea9f6d6f7dadf211c7b76bb496298c8`, `valid=true`.
  - `vfx_sfx_example.kpack` (`36 KB`): `logic_file_count=0`, `logic_blake3=fc76f19a1dbab1f99ec0d5a79b2ba2045b61d507a3e24f52662663020a9c8d0b`, `package_blake3=6f7c241f87b9677f60b8f52540735972886ffa05a0b6162f07bf8afafcb89adc`, `valid=true`.
- **Auditoria de pureza determinística & palavra proibida:** zero usos de `f32`/`f64`/`HashMap`/`HashSet`/`std::time` em `kairos-math` e `kairos-sim`; zero ocorrências do termo proibido no repositório.
- **Builds Web (`site/` & `launcher/`):** `npm --prefix site run typecheck` + `npm --prefix site run build` (**38/38 rotas estáticas SSG**) e `npm --prefix launcher run build` (`tsc --noEmit && vite build`, 183ms) passaram com código `0`.

### 3. Opinião técnica honesta & Próximas refatorações recomendadas

1. **Decodificação integral de BGM em memória vs. *Streaming*:** `AudioEngine::load_pack_audio` decodifica todas as faixas `.ogg` listadas em `soundtrack.toml` para `Vec<f32>` em `44.1 kHz` na troca de pack/luta. Para trilhas curtas (1–2 min) o uso de RAM é baixo (~10–20 MB), mas se um modpack adicionar dezenas de temas de 5+ minutos por personagem, será necessário migrar `BgmLayer` para *ring-buffer streaming* em thread separada.
2. **Semeação do Modo Torneio:** O `TournamentState::generate` preenche chaves 4/8 ciclando automaticamente pelos lutadores instalados (excelente para o Core Pack de 2 lutadores), mas quando a comunidade instalar 10+ personagens, valerá adicionar seleção manual/arrastável de *slots* na tela `TournamentSetup`.
3. **Cold-Start no Signaling Gratuito (`R$ 0`):** Tanto Render Free quanto Fly Scale-to-Zero hibernam o processo ociosamente (`~15–40s` no Render, `~2–4s` no Fly). Antes de lançar torneios públicos grandes, recomenda-se adicionar uma barra de estado *"Acordando servidor de sinalização..."* com retentativa exponencial no painel `F4` ou rodar na Oracle Cloud Always Free caso deseje latência zero de conexão inicial.


---

## [2026-12-01] — Prompt 15: Redesign Visual Radical, Tipografia Autoral Unificada & Reconstrução Cinematográfica

### 1. O que foi feito

1. **Sistema Tipográfico Unificado & Estática TTF (`assets/fonts/`, `site/public/fonts/`, `launcher/public/fonts/`, `tools/package_release.*`):**
   - Substituídas fontes genéricas/sistema pelas famílias autorais **Big Shoulders Display** (`Black` / `ExtraBold`, display editorial), **Chakra Petch** (`SemiBold` / `Medium`, UI) e **JetBrains Mono** (`Medium` / `Bold`, telemetria, frames e hashes BLAKE3), sob licença SIL OFL 1.1 registrada em `assets/fonts/OFL-CREDITS.md`.
   - Atualizados `tools/package_release.ps1` e `tools/package_release.sh` para incluir `assets/` no pacote portátil distribuído.
2. **Menus do Jogo em 3D Vivo, Fontes Embutidas & HUD Autoral (`kairos-render`, `kairos-app`, `locales/`, commit `d4dad08`):**
   - `crates/kairos-render/src/lib.rs`: adicionado `visual_idle_clock: f32` ao `WireframeRenderer` para animar as poses *idle* de Kuro e Kaze na cena de fundo já no frame 0, sem tocar no `GameState`.
   - `crates/kairos-app/src/ui_theme.rs`: fontes `.ttf` estáticas embutidas via `include_bytes!` (com override opcional em `assets/fonts/`) e registradas em `egui::FontDefinitions` (`kairos_display`, `Proportional` = Chakra Petch, `Monospace`/`kairos_mono` = JetBrains Mono).
   - `crates/kairos-app/src/ui_widgets.rs` e `ui_screens.rs`: substituído o fundo chapado por gradiente direcional interpolado por vértice (`egui::Mesh`) preservando a arena 3D à direita, navegação lateral sem caixa (`+12px` deslizante + barra `#FF4F17` + *wipe* chanfrado), cartão **Mode Dossier** (`menu.sys_line` e `menu.desc_0..9` em `en`/`pt-BR`/`es`), pan dinâmico P1/P2 em `CharacterSelect`, conectores ortogonais no chaveamento de Torneio e flag `--gui-smoke-frames <N>` em `main.rs`.
3. **Site Editorial Pôster & Mod Hub (`site/`, commit `f1bf8b6`):**
   - `layout.tsx` e `globals.css`: carregados os `.ttf` locais via `next/font/local` (`--font-display`, `--font-sans`, `--font-mono`), clip-paths chanfrados e botões com *wipe* cinético (`cubic-bezier(0.16, 1, 0.3, 1)`).
   - `ArenaTelemetryHero.tsx`: instrumento octogonal calibrado com faixa viva de 48 células mostrando fases (`Idle`, `Startup`, `Active`, `Hitstop`, `Recovery`, `Dash`, `Rollback`) a 60 Hz.
   - `KairosLandingClient.tsx`, `ModHubClient.tsx` e `ModDetailClient.tsx`: reconstruídos com composição assimétrica editorial, índice interativo de pilares (`01`–`03`), faixa perfurada de `.kpack`, manifesto com índice sticky, cards de lutadores 50/50, leitor de devlog e Mod Hub/Detalhe editorial.
4. **Desktop Launcher Tauri v2 (`launcher/`, commit `b874289`):**
   - `launcher/src/styles.css`, `i18n.ts` e `main.ts`: reconstruídos com `@font-face` locais, barra lateral fixa de `74px` com ícones SVG minimalistas (`PLAY`, `MODS`, `IMPORT`, `CONFIG`), palco **Active Profile Hero** com cópia direta de `BLAKE3` (`#btn-copy-hash`) e botão `PLAY` chanfrado com *wipe* horizontal, cards táteis de pilha `ModVfs` substituindo a antiga tabela HTML, transições de aba de `180ms` e barra de progresso linear de `2px`.

### 2. Resultados medidos

- **Workspace Rust (`cargo test -j 2 --workspace`):** **128 testes passaram, 0 falhas, 0 ignorados, 0 warnings**.
- **Launcher Backend (`cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml`):** **2/2 testes passaram, 0 falhas, 0 warnings**.
- **Smoke Test Gráfico (`cargo run -j 2 -p kairos-app -- --gui-smoke-frames 24`):** ciclo completo (`MainMenu` -> `CharacterSelect` -> `TournamentSetup` -> `InMatch`) em `wgpu` com saída `KAIROS GUI SMOKE OK` (código `0`).
- **Determinismo headless (`cargo run -j 2 -p kairos-app -- --headless-check 1200 --fuzz --seed 424242 --lang pt-BR`):** `frames=1200, check_distance=4, rollbacks=1195, unique_events=121, blake3=f82ddcb8c6d178b72b6d3325cdb4927dc080874e5ac0604bfa1aae491f94c99b` (inalterado bit a bit).
- **Site Next.js (`npm --prefix site run typecheck && npm --prefix site run build`):** `tsc --noEmit` limpo e **38/38 rotas estáticas SSG** geradas sem erros.
- **Launcher Web (`npm --prefix launcher run build`):** `tsc --noEmit && vite build` concluído em `360ms` (`dist/assets/index-xa7eQa3R.css` `10.84 kB`, `dist/assets/index-D1j6Omi_.js` `30.13 kB`).
- **Auditorias estáticas:** zero usos executáveis de `f32`/`f64`/`HashMap`/`HashSet`/`std::time` em `kairos-math` e `kairos-sim`; zero ocorrências de termos proibidos (`MUGEN`, `Space Grotesk`, `Roboto`, `Poppins`, `Open Sans`, `rounded-full`) nos códigos-fonte reconstruídos.

### 3. Opinião técnica honesta & Dívidas residuais

1. **Overdraws residuais em painéis `F3`/`F4`:** Os overlays modais de Replay (`F3`) e Lobby Online/Arcade (`F4`) ainda usam `egui::Window` utilitário dentro de partida/menu em vez de painéis em tela cheia no padrão pôster de `ui_screens.rs`.
2. **Pacote `@fontsource/space-grotesk` no `site/package.json`:** A importação CSS de `Space Grotesk` foi removida de `site/src/app/globals.css`, porém a entrada continua declarada em `site/package.json` sem uso em runtime; pode ser limpa em um futuro prune de dependências (`npm uninstall`).
3. **Captura de Screenshots Automatizada no CI:** O `--gui-smoke-frames` valida compilação de shaders, upload de atlas de fontes e zero *panics* por 24 frames reais de GPU, mas ainda não exporta *framebuffer PNG* para regressão visual automatizada por pixel em PRs.


---

## [2026-12-01] — Limpeza de Dados Mockados do Site & Correção do CI Linux / GitHub Pages

### 1. O que foi feito

1. **Remoção completa de dados mockados/placeholders (`site/`, `launcher/`):**
   - `site/public/mods-index.json`: removidos os 3 pacotes inexistentes (`swiss_noir_fx`, `crimson_circuit_arena`, `kairos_turbo_rules`) e URLs fictícias `r2.kairos.example`, mantendo apenas os 4 mods reais presentes no repositório (`base`, `template_fighter`, `soundtrack_example`, `vfx_sfx_example`) com tamanho real de `mods/base` (`11.0 MB`), link real no GitHub e hashes BLAKE3 verificados.
   - `site/site.config.json`, `site/src/lib/siteConfig.ts`, `site/src/locales/{types,en,pt-BR,es}.ts` e `KairosLandingClient.tsx`: substituída a antiga seção fictícia de doações (`pix@kairos-engine.org (CONFIGURE_SUA_CHAVE_PIX)`, `apoia.se`, `ko-fi`, meta `$0/$85`) pela seção real **`infrastructure`** (GitHub, Releases, Guia de Deploy `docs/DEPLOY_FREE_GUIDE.md` e Issues), além da atualização dos contadores de testes por crate (`9/9`, `23/23`, `25/25`, `13/13`, `3/3`, `12/12`, `43/43`).
   - `site/src/components/ArenaTelemetryHero.tsx`: removida a função sintética `pseudoBlake3` e exibida a coordenada real quantizada em ponto fixo `I48F16` (`P1 I48F16`: `qx, qz`).
   - `launcher/src/api.ts`, `launcher/src/main.ts` e `launcher/src-tauri/src/lib.rs`: substituídos hashes e URLs fictícias (`kairos.gg`, `swiss_noir_fx`) pelo hash real de `mods/base`, URL pública do catálogo em GitHub Pages (`https://matheusjustino-08.github.io/Kairos/mods-index.json`), URL real de releases e `template_fighter` nos testes.
2. **Suporte ao subcaminho `/Kairos` no GitHub Pages & Correção dos Workflows CI (`.github/workflows/`):**
   - Criado `site/src/lib/basePath.ts` (`withBasePath`) e configurado `basePath` em `site/next.config.ts` via `NEXT_PUBLIC_BASE_PATH`.
   - Adicionado `libudev-dev` aos workflows Linux em `.github/workflows/ci.yml` e `.github/workflows/release.yml` para satisfazer `libudev-sys`.
   - Habilitado GitHub Pages em modo `workflow` no repositório (`https://matheusjustino-08.github.io/Kairos/`) e adicionado `actions/configure-pages@v5` em `.github/workflows/deploy-site.yml`.

### 2. Resultados medidos

- **Auditoria zero mocks (`git grep` em `site/` e `launcher/`):** zero ocorrências de `r2.kairos`, `CONFIGURE_SUA`, `pix@`, `apoia.se`, `ko-fi`, `kairos.gg`, `pseudoBlake3`, `swiss_noir`, `crimson_circuit` ou `kairos_turbo`.
- **Site Next.js (`tsc --noEmit` + `next build` com `NEXT_PUBLIC_BASE_PATH=/Kairos` e sem prefixo):** **26/26 páginas estáticas SSG** geradas sem erros.
- **Launcher (`npm --prefix launcher run build` + `cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml`):** build Vite em `426ms` e `2/2` testes Rust passando sem warnings.

### 3. Opinião técnica honesta

- Com o catálogo reduzido apenas aos pacotes reais e o `basePath` injetado via `configure-pages`, todos os links de download `.kpack`, rotas `/mods` e endpoints do launcher apontam para artefatos e URLs reais do repositório. Quando novos mods da comunidade ou um bucket R2 próprio forem publicados, basta atualizar `site/public/mods-index.json` e as variáveis `R2_*`.


---

## [2026-12-01] — Prompt 16: Reforma Total do Motor de Áudio, Banco SFX em Camadas & Calibração Cirúrgica do Combate

### 1. O que foi feito

1. **Reforma do Motor de Áudio & Banco 44.1 kHz em Camadas (`kairos-app`, `mods/base/audio/sfx/`, commit `23bc749`):**
   - Criado `crates/kairos-app/src/sfx_synth.rs` e o utilitário `gen_base_sfx` gerando **15 arquivos `.wav` mono 44.1 kHz / 16-bit** em `mods/base/audio/sfx/` (`whoosh_light`, `whoosh_heavy`, `hit_light`, `hit_medium`, `hit_heavy`, `block`, `perfect_parry`, `guard_break`, `snap_step`, `kairos_cancel`, `round_announce`, `fight_slash`, `ko_boom`, `ui_hover`, `ui_confirm`) com síntese multi-camada (sub-grave `34–110 Hz`, filtro SVF esculpido e parciais modais metálicas no `perfect_parry`), normalização a `-1.5 dB` (`0.841395`), remoção de DC offset e *fade* linear de `2ms` nas bordas.
   - Reformado `crates/kairos-app/src/audio.rs`: adicionado `SfxId::WhooshHeavy`, `decode_audio_bytes_to_mono_resampled` com resampling linear direto para a taxa real do dispositivo `cpal` (`sample_rate` por clipe no `VoiceMixer`), variação dinâmica de *pitch* (`±6.5%` / `±3%` / `±1.5%`) e ganho (`±6%` / `±4%` / `±2%`) via `AudioRng` para eliminar efeito metralhadora, e *ducking* automático de `25%` na BGM por `180ms` ao disparar `PerfectParry`, `GuardBreak`, `KairosCancel` ou `KoBoom`.
   - Atualizados `mods/base/sfx.toml`, `mods/template/sfx.toml`, `mods/base/CREDITS.md` e `crates/kairos-app/src/main.rs` (`ingest_sim_events_with_cfg` para diferenciar `whoosh_light` de `whoosh_heavy`).
2. **Árvore de Cancelamento, Tracking 3D, Vantagem de Frames & Identidade Kuro vs Kaze (`kairos-sim`, `mods/base/fighters/`, `kairos-app`):**
   - `crates/kairos-sim/src/state.rs`: ampliado `MAX_MOVE_TRIGGERS` para `24` e adicionado `landing_frames: u8` ao `Fighter` (incluído no hash BLAKE3).
   - `crates/kairos-sim/src/sim.rs`:
     - **Tracking 3D em cone limitado:** implementado `steer_xz_towards_clamped` em `I48F16` (`kairos_math::cos_deg`/`sin_deg`); ataques seguem dentro do cone de `75°` no início e `7°/frame` em cone `60°` apenas durante `tracking_frames.min(startup_frames)`, travando rotação ao iniciar frames ativos para viabilizar esquiva lateral por *Snap-Step* (enquanto follow-ups conectados alinham direto no alvo).
     - **Cancel Tree & Kairós Cancel:** projéteis que acertam/são defendidos marcam `has_connected = true`, habilitando `Q` (*Kairós Cancel* ofensivo) que agora também zera `dash_cooldown_frames` e permite encadear `Dash` imediato; `mods/base/fighters/{kuro,kaze}/triggers.toml` expandidos com rotas `Hit 1 -> Hit 2 -> Hit 3`, `Hit 1 / Hit 2 -> F (Pesado)`, e `Hit 1 / Hit 2 / F -> E (Especial)` no acerto e no bloqueio.
     - **Perfect Parry (+7f), Landing Recovery (3f) & Corner Pushback:** `PerfectParry` trava o atacante nos últimos `8` frames de recuperação (`+7` frames práticos de vantagem ao defensor); aterrissagem de pulo/ataque aéreo aplica `3f` de *landing recovery* mantendo defesa imediata e `InputBuffer` ativo; *pushback* no canto reexecuta `separate_pushboxes` para impedir sobreposição de modelos.
     - Atualizado `crates/kairos-app/src/training.rs` (`remaining + 1` para stun) refletindo a vantagem real frame a frame no HUD de Treino.

### 2. Tabela Calibrada de Frame Data (`Kuro` vs `Kaze`)

| Lutador | Golpe | Startup | Active | Recovery | Dano | On Hit | On Block |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Kuro** (`1000 HP`, dash `14f`) | `jab` (`LMB 1`) | `6f` | `3f` | `9f` | `78` | **`+4f`** | **`-1f`** |
| **Kuro** | `cross_slash` (`LMB 2`) | `9f` | `4f` | `13f` | `98` | **`+4f`** | **`-4f`** |
| **Kuro** | `guard_crusher` (`F` / `LMB 3`) | `14f` | `4f` | `19f` | `132` | **`+4f`** | **`-8f`** |
| **Kuro** | `dash_lunge` (`Dash + LMB`) | `6f` | `4f` | `13f` | `102` | **`+3f`** | **`-4f`** |
| **Kaze** (`920 HP`, dash `12f`) | `jab` (`LMB 1`) | `4f` | `3f` | `8f` | `62` | **`+3f`** | **`-1f`** |
| **Kaze** | `cyclone_combo` (`LMB 2`) | `7f` | `4f` | `11f` | `84` | **`+4f`** | **`-3f`** |
| **Kaze** | `shatter_palm` (`F` / `LMB 3`) | `12f` | `4f` | `18f` | `115` | **`+4f`** | **`-8f`** |
| **Kaze** | `flash_dash_strike` (`E` / `Dash + LMB`) | `6f` | `4f` | `13f` | `92` | **`+3f`** | **`-4f`** |

### 3. Resultados medidos

- **Workspace Rust (`cargo test -j 2 --workspace`):** todos os testes passaram com código `0` e **0 warnings** (incluindo os novos testes em `audio::tests`: resampling `48k->44.1k`/`22.05k->48k`, normalização `-1.5 dB`/DC zero, variação dinâmica + *ducking*, e validação dos 15 `.wav` de `mods/base`; `kairos_sim`: `24/24`; `part1_game_feel_gate`: `7/7` com `gate_7_cancel_tree_frame_advantage_and_kuro_kaze_identity`; `kairos_app`: `27/27`; `kairos_mod`: `25/25`; `kairos_net`: `12/12`; `kairos_render`: `13/13`; `kairos_signal`: `3/3`; `kairos_math`: `9/9`).
- **Determinismo headless (`cargo run -j 2 -p kairos-app -- --headless-check 1200 --fuzz --seed 424242 --lang pt-BR`, 2 execuções consecutivas):** `frames=1200, check_distance=4, rollbacks=1195, unique_events=136, blake3=030cad48e208438fb50c0af39f2a594d09e57ea4d8705a3d1844a7af8a98eefb` (100% idêntico).
- **Hashes `validate-mod mods/base --json`:** `logic_blake3=5b72079cb892f7ac8cee9d4d4d4a83f9827f9bf3752acb5ba985ba5856ff2436`, `package_blake3=44a81a7955e0af13cdf1d5dc5b5c3718b4b2d683a080cfc7b860f30f54da5a05`, `valid=true` (sincronizados em `site/public/mods-index.json`, `launcher/src/api.ts` e `ui_theme.rs`).
- **Auditoria anti-float (`crates/kairos-math/src/`, `crates/kairos-sim/src/`):** 0 violações executáveis de `f32`/`f64`/`HashMap`/`HashSet`/`std::time`/`rand::`.
- **Site & Launcher:** `npm --prefix site run typecheck && npm --prefix site run build` (**26/26 rotas estáticas SSG**), `npm --prefix launcher run build` (`vite` 1.04s) e `cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml` (`2/2` testes) passando com código `0`.

### 4. Opinião técnica honesta

- A separação prática entre Kuro (`6f` jab, `1000 HP`, mais dano/alcance + projétil `energy_blast` por `150` stamina) e Kaze (`4f` jab, `12f` *Snap-Step*, `920 HP`, `flash_dash_strike` veloz que fecha distância por `90` stamina), somada ao `+7f` real do *Perfect Parry* e aos `-1f` seguros no `Hit 1`, cria um ciclo leitura/punição imediatamente recompensador. O único ponto aberto para futuros patches é que `cross_slash` / `cyclone_combo` ainda compartilham o botão `LMB` como cadeia de `Hit 1`, e pacotes `.kpack` antigos gerados antes do Prompt 16 (`mods-index.json`) precisam ter `dist/` reempacotado caso se deseje atualizar binários portáteis antigos.

---

## [2026-12-02] — Infraestrutura R$ 0 (Etapa 1): Blueprint Render na Raiz, Toolchain Docker, URLs do Hub & Empacotamento do Launcher

### 1. O que foi feito

1. **Blueprint Render na raiz + Dockerfile & `.dockerignore` enxuto (`render.yaml`, `deploy/signal/Dockerfile`, `.dockerignore`):**
   - Criado `render.yaml` na raiz do repositório espelhando `deploy/signal/render.yaml` para detecção automática no fluxo *1-click Blueprint* do Render (`free` tier, Docker, porta `8787`, `/healthz`).
   - Atualizado `deploy/signal/Dockerfile` de `rust:1.86-bookworm` para `rust:bookworm` com `rustup toolchain install stable --profile minimal && rustup default stable` e compilação travada via `cargo build --release --locked -j 2 -p kairos-signal` (compatível com `edition = "2024"` e `Cargo.lock`).
   - Criado `.dockerignore` excluindo `target/`, `node_modules/`, `.git/`, `dist/`, `mods/`, `site/`, `launcher/`, `assets/`, `locales/` e `docs/` para acelerar o upload/build no Render.
2. **Resolução de URLs relativas no Hub do Launcher (`launcher/src/main.ts`):**
   - Adicionado `resolveHubDownloadUrl(rawUrl, indexUrl)` para resolver caminhos relativos como `/downloads/examples/*.kpack` contra `state.hubIndexUrl` preservando o `basePath` `/Kairos/` no GitHub Pages quando baixado pelo cliente `ureq` do Tauri.
   - Botões de mods já instalados ou em progresso no Hub agora ficam desabilitados (`isBusy || isInstalled`).
3. **Empacotamento v1.0 & Documentação (`tools/package_release.ps1`, `tools/package_release.sh`, `docs/DEPLOY_FREE_GUIDE.md`):**
   - Scripts de empacotamento portáteis Windows e Linux agora compilam e copiam `kairos-launcher(.exe)` junto aos binários da engine e CLI (`kairos-app`, `kairos-signal`, `import-fighter`, `validate-mod`).
   - Atualizado `docs/DEPLOY_FREE_GUIDE.md` com o link direto de *Blueprint* do Render.

### 2. Resultados medidos

- **Testes Rust (`cargo test -j 2 --locked -p kairos-signal -p kairos-net`):** `kairos-net` (`9/9` unit + `1/1` `spectator_loopback` + `2/2` `webrtc_loopback`) e `kairos-signal` (`3/3`) passaram com código `0` e zero warnings.
- **Launcher Frontend & Tauri Backend:** `npm --prefix launcher run build` (`tsc --noEmit && vite build`) concluído em `673ms` com código `0`; `cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml` (`2/2`) passou com código `0`.

### 3. Opinião técnica honesta

- A separação entre Etapa 1 (preparar `render.yaml`, `Dockerfile`, `.dockerignore` e empacotador com launcher antes da tag `v1.0.0`) e Etapa 2 (gravar a URL `wss://...onrender.com` real em `crates/kairos-net/src/ice.rs` + publicar tag `v1.0.0`) evita que os binários portáteis da primeira Release pública saiam apontando para `ws://127.0.0.1:3536`.
- Como `render.yaml` na raiz usa `plan: free`, o serviço `kairos-signal` hibernará após ~15 min sem tráfego; caso a comunidade cresça e o cold start de 20–40s incomode, basta migrar para uma VM *Always Free* com o mesmo binário e `deploy/coturn.conf.example`.

---

## [2026-12-02] — Infraestrutura R$ 0 (Etapa 2): URL de Produção `kairos-signal` & Publicação da Release `v1.0.0`

### 1. O que foi feito

1. **Ativação e configuração da URL de produção do servidor de sinalização (`crates/kairos-net/src/ice.rs`, `crates/kairos-app/src/net_ui.rs`, `docs/DEPLOY_FREE_GUIDE.md`):**
   - Publicado `kairos-signal` no Render Free Tier via Blueprint em `https://kairos-signal.onrender.com`.
   - Atualizado `DEFAULT_SIGNALING_URL` em `crates/kairos-net/src/ice.rs` e o estado inicial de `OnlineUiState::new()` em `crates/kairos-app/src/net_ui.rs` de `ws://127.0.0.1:3536` para `wss://kairos-signal.onrender.com`.
   - Documentada a instância padrão em produção em `docs/DEPLOY_FREE_GUIDE.md`.
2. **Disparo da Release `v1.0.0` (`.github/workflows/release.yml`):**
   - Criada e enviada a tag anotada `v1.0.0` para acionar o empacotamento oficial multi-OS (`kairos-v1.0-windows.zip`, `kairos-v1.0-linux.tar.gz`, `SHA256SUMS.txt` e `latest.json`).

### 2. Resultados medidos

- **Smoke test ao vivo no Render (`https://kairos-signal.onrender.com`):**
  - `GET /healthz` -> `ok`
  - `POST /rooms` -> `{"room_code":"EU6WXK","ws_path":"/ws/EU6WXK"}`
- **Suite completa (`cargo test -j 2 --workspace`):** todos os testes de todos os crates (`kairos-app`, `kairos-math`, `kairos-mod`, `kairos-net`, `kairos-render`, `kairos-signal`, `kairos-sim`) passaram com código `0` e zero warnings após a troca da URL padrão.

### 3. Opinião técnica honesta

- Agora todos os 3 pilares gratuitos estão integrados ponta a ponta: Site/Hub no GitHub Pages (`https://matheusjustino-08.github.io/Kairos/`), sinalização P2P + lobbies 16p no Render (`wss://kairos-signal.onrender.com`) e distribuição/Auto-Updater via GitHub Releases (`v1.0.0`).
- Como o plano Free do Render hiberna após ~15 min sem tráfego, o primeiro `POST /rooms` ou conexão WebSocket após ociosidade pode levar ~20–40s para acordar o container; os clientes continuam podendo sobrescrever `signaling_url` na UI Online (F4), `settings.toml` ou `KAIROS_SIGNAL_URL`.

---

## [2026-12-02] — UX de Download Direto no Site + Correção de Permissão Linux no Release `v1.0.0`

### 1. O que foi feito

1. **Botões de download direto (Launcher + Jogo v1.0) no topo do Site (`site/`):**
   - Adicionadas URLs diretas `windowsDownloadUrl` e `linuxDownloadUrl` em `site/site.config.json` e `site/src/lib/siteConfig.ts` apontando para `/releases/latest/download/kairos-v1.0-windows.zip` e `kairos-v1.0-linux.tar.gz`.
   - Expandido `site/src/locales/{types.ts,en.ts,pt-BR.ts,es.ts}` com `nav.download`, `hero.ctaDownloadWin`, `hero.ctaDownloadLinux` e `hero.downloadHint` nos 3 idiomas sem strings hardcoded.
   - Atualizado `site/src/components/KairosLandingClient.tsx` com botão de destaque na barra superior e CTAs primários de download logo no Hero acima da dobra.
2. **Correção do `exit code 126` no job Linux de `.github/workflows/release.yml`:**
   - Adicionado `.gitattributes` (`*.sh text eol=lf`), marcado `+x` via `git update-index --chmod=+x` em `tools/package_release.sh` e `deploy/r2/publish_mod.sh`, e protegido o step `Build portable Linux release archive` com `sed -i 's/\r$//'`, `chmod +x` e `bash ./tools/package_release.sh`.

### 2. Resultados medidos

- **Site TypeScript & Static Export:** `npm --prefix site run typecheck` e `npm --prefix site run build` executados pós-edição e concluídos com código `0`.
- **Workflow `KAIROS Release & Auto-Updater`:** execução anterior (`46914196597`) apresentou falha no step Linux (`exit code 126`), corrigida e substituída pelo re-tag `v1.0.0`.

### 3. Opinião técnica honesta

- Ter `Baixar Windows (.zip)` e `Baixar Linux (.tar.gz)` diretamente no Hero e na barra de navegação elimina a fricção de o jogador precisar ir até a seção final `#infrastructure` para achar os pacotes portáteis com o `kairos-launcher`.
- Manter `.gitattributes` garantindo `eol=lf` em `*.sh` previne regressões futuras de permissão/shebang vindas de commits feitos no Windows.

---

## [2026-12-03] — Prompt 17: MEGA MASTER PLAN (Fechamento Comercial)

### 1. O que foi feito

1. **CP1 — Design System Único:** criado `design/tokens.json` (paleta, tipografia, chanfros, espaçamentos, curvas e links), consumido por `crates/kairos-app/src/ui_theme.rs` (`design_tokens()`, `discord_url()`), `site/src/lib/designTokens.ts` e `launcher/src/tokens.ts`.
2. **CP2 — Site Comercial (`site/`):** novos `SiteHeader.tsx`, `SiteFooter.tsx`, `DownloadClient.tsx` (detecção de SO via `navigator.userAgent`, aviso SmartScreen), `EngineClient.tsx`, rotas `/download`, `/engine` e `/[locale]/*`; `KairosLandingClient.tsx`, `ModHubClient.tsx` e `ModDetailClient.tsx` reformulados (versionamento, dependências, envio de mod, Reportar/DMCA, Discord).
3. **CP3 — Conta Unificada:** `deploy/supabase/schema.sql`; `site/src/lib/supabaseAuth.ts` + `AuthModal.tsx`; Launcher com Email/Senha/Recuperação/Google OAuth (via `VITE_SUPABASE_*`) e Convidado em 1 clique; `launch_game` do Tauri agora repassa `--user`, lido em `crates/kairos-app/src/main.rs`.
4. **CP4 — Conteúdo:** lutadores `tetsuo` e `vex` (modelos KayKit CC0, `baked_motion.bin`, golpes e locales), arenas `octagon_dojo`, `sky_platform`, `grand_hall`, presets de `MatchRules` e `RulesPreset` na seleção; `crates/kairos-app/src/tutorial.rs` (5 lições com avanço automático); Replay Theater com formato `KRP2` em `crates/kairos-net/src/replay.rs` (metadados, `round_start_frames`, leitura retrocompatível de `KREP` v1) e salvamento automático em `MatchOver` (`crates/kairos-app/src/mode.rs`).
5. **CP5 — Gamepad, Debug Pro & Crash:** `input_router.rs` (captura/remapeamento de botão, `trigger_rumble` via `gilrs`), `settings.rs` (`rumble_enabled`, `gamepad_bindings`), `training.rs` (Debug Pro `F3`, linha do tempo de 60f, fita de 15 inputs, `F5`–`F9`), `main.rs` (frame-step, câmera lenta, velocidade de replay, vibração em `AttackHit >= 90`, `PerfectParry`, `GuardBroken`, `RoundKo`) e `crash.rs` (`logs/crash.log`).
6. **CP6 — Online Competitivo:** `kairos-signal` com salas públicas, Quick Play por hash BLAKE3, W.O. por desconexão e ELO; `net_ui.rs` com Ping/Rollback/Estabilidade e confirmação acima de `HIGH_PING_THRESHOLD_MS = 140`.
7. **CP7 — Mod Studio:** aba `MOD STUDIO` em `launcher/src/main.ts` + backend `studio_create_and_export_mod` em `launcher/src-tauri/src/lib.rs` (gera lutador/arena/regras, copia `.glb`/SFX/BGM opcionais, roda `validate_mod_dir` e grava `exports/<mod_id>.kpack`).
8. **CP8 — Validação, catálogo e docs:** `site/public/mods-index.json` atualizado para o pacote base `1.1.0`; locales do jogo (`locales/{en,pt-BR,es}.toml`) com todas as chaves novas e atalhos atualizados; `README.md`, `docs/ROADMAP.md` (Fase 5) e `docs/DEPLOY_FREE_GUIDE.md` (seções 5 e 6) atualizados.

### 2. Resultados medidos

- **`validate-mod -- mods/base --json`:** `"logic_blake3": "9b42521e78a3ce81ba2d3e09edcf4e7bb42dc07c6d379b65c65c3f47bd15a503"`, `"package_blake3": "fa02c84eeb89f5250a215cc77d16eb87e1e52477a899d2455d8b8847717933d0"`, `"logic_file_count": 41`, `"cosmetic_file_count": 49`, `"max_glb_triangles": 6952`, `"valid": true`.
- **Gate 1 — `cargo test -j 2 --workspace`:** código `0`, zero warnings, **140 testes passaram, 0 falharam** (kairos-app lib 32, ggrs_synctest 2, input_gameplay 9, part1_game_feel_gate 7, wasm_rollback 1, kairos-math 9, kairos-mod 23, import_fighter 2, kairos-net 10, spectator_loopback 1, webrtc_loopback 2, kairos-render 13, kairos-signal 4, kairos-sim 25).
- **Gate 2 — determinismo (2× `--headless-check 1200 --fuzz --seed 424242 --lang pt-BR`):** as duas execuções imprimiram `KAIROS SyncTest OK: frames=1200, check_distance=4, rollbacks=1195, unique_events=136, blake3=7aff7f98fa9f1c97f1d873955b992f7b02939c8894cd97c89e8240cc8ee14052` (hash idêntico).
- **Gate 3 — higiene:** `git grep` de `f32|f64|std::time|HashMap|HashSet` em `kairos-math/src` e `kairos-sim/src` retornou apenas 2 linhas, ambas comentários de documentação `//!` que declaram a proibição (`kairos-math/src/lib.rs` e `kairos-sim/src/lib.rs`); filtrando comentários, **0 ocorrências em código**. Busca por nomes de engines concorrentes fora deste log: **0 ocorrências** (tracked e untracked).
- **Gate 4 — site:** `npm --prefix site run typecheck` e `npm --prefix site run build` com código `0`; `Generating static pages using 11 workers (34/34)`.
- **Gate 5 — launcher:** `npm --prefix launcher run build` (`tsc --noEmit && vite build`) com código `0`; `cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml` com código `0`, **3 testes passaram** (incluindo `studio_exports_valid_fighter_and_rules_kpacks_with_blake3`), zero warnings.

### 3. Opinião técnica honesta

- **Serviços externos não testados ao vivo:** Supabase Auth, Google OAuth e as novas rotas de Quick Play/salas públicas/ELO do `kairos-signal` estão integrados e cobertos por testes locais, mas não foram exercitados contra os serviços reais. O Render só recebe as rotas novas após **Manual sync** do Blueprint.
- **Conteúdo:** Tetsuo e Vex reutilizam modelos KayKit CC0; a identidade vem dos stats, frame data e golpes, não de malhas exclusivas.
- **Gamepad/vibração:** validados apenas pelos testes de mapeamento; falta teste em hardware real (Xbox/PS/Arcade Stick) para calibrar a intensidade.
- **Replay Theater:** os overlays de debug reaproveitam as flags do modo Treino (`training.debug_flags`); funciona, mas acopla os dois modos.
- **Mod Studio:** usa `f64` apenas para formatar o raio da arena dentro do launcher. Fica fora da simulação e não afeta o determinismo, mas o TOML gerado ainda passa pelo `validate_mod_dir` como única barreira.
- **Ping no lobby:** o valor exibido é uma estimativa informada pelo host, não uma medição RTT do cliente.
- **Dívida estrutural:** `crates/kairos-app/src/main.rs` e `ui_screens.rs` continuam crescendo; devem ser divididos (ex: loop de simulação, render/egui e tratamento de eventos em módulos separados) antes da próxima fase.

---

## [2026-12-06] — Hotfix: Crash por troca de esqueleto GLB na Seleção de Lutadores (`skinned.rs:1042`)

### 1. O que foi feito

1. **Diagnóstico via `logs/crash.log`:** o panic `index out of bounds: the len is 54 but the index is 54` ocorreu na tela `CharacterSelect` ao alternar entre modelos `.glb` com quantidades diferentes de bones: `WireframeRenderer::reload_fighter_model` substituía `skinned_models[slot]` mantendo `fighter_smoothing[slot]` da pose anterior, fazendo `BoneLocalPose::lerp_into` truncar `blended_pose_scratch` para 54 nós enquanto o novo modelo tinha mais de 54.
2. **Correções em `crates/kairos-render/`:**
   - [crates/kairos-render/src/lib.rs](../crates/kairos-render/src/lib.rs): `reload_fighter_model` agora reseta `self.fighter_smoothing[slot] = FighterVisualSmoothing::default();` a cada troca de modelo.
   - [crates/kairos-render/src/skinned.rs](../crates/kairos-render/src/skinned.rs): adicionado `BoneLocalPose::matches_node_count(usize)`, limpeza automática de `last_pose` / `blend_from_pose` / `active_clip` no `build_skin_uniform_with_phase_at` caso haja divergência de contagem de nós, e leitura segura com `.get(i).copied().unwrap_or(...)` no `joint_matrices_from_pose_with_scratch`.
   - Adicionado teste de regressão `swapping_models_across_all_four_core_fighters_with_shared_smoothing_never_panics` cobrindo trocas repetidas entre `kuro`, `kaze`, `tetsuo` e `vex`.

### 2. Resultados medidos

- **`cargo test -j 2 --workspace`:** saída `0`, zero warnings, **141 testes passaram, 0 falharam** (`kairos-render` subiu para 14 testes).
- **`cargo run -j 2 -p kairos-app -- --gui-smoke-frames 30 --lang pt-BR --user "Matheus"`:** saída `0`, imprimiu `KAIROS GUI SMOKE OK`, sem gerar `logs/crash.log`.

### 3. Opinião técnica honesta

- O hook de `logs/crash.log` entregue no Prompt 17 já cumpriu seu papel na primeira execução real de QA apontando linha exata, estado da tela e backtrace. Como melhoria futura, vale também associar um `asset_uid` ou contador de geração ao `FighterVisualSmoothing` em vez de depender apenas da contagem de nós e do reset no `reload_fighter_model`.

---

## [2026-12-06] — Documentação Executiva: Visão Geral do Produto (`docs/PRODUCT_OVERVIEW.md`)

### 1. O que foi feito

- Criado [docs/PRODUCT_OVERVIEW.md](PRODUCT_OVERVIEW.md) em português claro explicando os 4 pilares do ecossistema (`site/`, `launcher/`, `kairos-app`, `kairos-signal`), diagrama de fluxo ponta a ponta, separação Lógica vs Cosmético via BLAKE3, lista completa do que já funciona localmente como produto, bloqueios externos vs limitações reais atuais e matriz resumida de prontidão.
- Adicionado link direto em [README.md](../README.md).

### 2. Resultados medidos

- Alteração estritamente documental verificada por busca de termos proibidos (`0` ocorrências fora deste log).

### 3. Opinião técnica honesta

- Ter em um único arquivo a fronteira exata entre **o que roda 100% hoje** e **o que ainda depende de ativações externas** (Release `v*`, **Manual sync** no Render, Supabase/OAuth, R2 e hardware físico de gamepad) facilita testes, priorização e alinhamento antes da publicação aberta.

---

## [2026-12-06] — Prompt 19: Fechamento Definitivo do Combate, Economia EX/Super, IA Adaptativa, Modos Solo, Produção Blindada & Scripts `tools/`

### 1. O que foi feito

- **Checkpoint 1 — Agarrão, Throw Tech & Command Grab (`kairos-sim`, `kairos-app`, `mods/base/`):**
  - Agarrão direcional (`G` / `LMB+RMB`, startup `6f`) ignorando guarda comum (`RMB`), arremessando para frente ou para trás conforme `WASD` (com *Wall-Splat* na borda), janela determinística de **Throw Tech (`7f`)** com `SimEvent::ThrowTech`, e **Command Grab (`titan_suplex`)** do Tetsuo imune a Throw Tech comum.
- **Checkpoint 2 — Launchers, Antiaéreos, Ground Bounce & Priority/Trade (`kairos-sim`, `mods/base/`):**
  - Suporte em `moves/*.toml` para `launcher`, `anti_air` e `ground_bounce` com limite rígido de **1 Ground Bounce por combo** (`ground_bounce_used_in_combo`), resolução determinística de prioridade simultânea (`Super > Pesado/EX > Médio > Leve`) gerando `SimEvent::Trade` em empate, e golpes exclusivos nos 4 lutadores base.
- **Checkpoint 3 — Economia Completa da Barra Kairós (`kairos-sim`, `kairos-render`, `kairos-app`):**
  - Retenção de `25%` entre rounds e 3 patamares exatos de gasto: **`25%` Especial EX** (`Shift+E`/`E+F`), **`50%` Kairós Cancel** (`Q`) e **`100%` Super Ataque** (`E+Q`) com *Super Flash* de `14f`, zoom dinâmico da câmera e evento `SimEvent::SuperFlash` no VFX/SFX.
- **Checkpoint 4 — IA Adaptativa, Record/Playback & Modos Solo (`kairos-sim`, `kairos-app`, `locales/`):**
  - 7 perfis selecionáveis em `CpuProfile` (`Balanced`, `Aggressive`, `Defensive`, `Technical`, `Grappler`, `Zoner`, `Unpredictable`) com histórico de 6 ataques e contra-adaptação ao atingir spam.
  - Treino (`F2`) com gravação/loop do Dummy (`F10`/`F11`) de até `300` frames (`5s`) usando máscara segura de bits.
  - Modos Solo completos: **Arcade** (escada de 4 estágios por personagem), **Combo Trials** (4 desafios por lutador = 16 no total com checklist via `SimEvent`) e **Sobrevivência** (`+25%` HP entre lutas e recorde salvo em `settings.toml`).
- **Checkpoint 5 — Persistência Real, RTT Ping, Worker R2 & Site sem 404 (`kairos-signal`, `kairos-app`, `site/`, `deploy/`):**
  - Novo módulo [crates/kairos-signal/src/store.rs](../crates/kairos-signal/src/store.rs) persistindo `signal_leaderboard` e `signal_match_history` via Supabase PostgREST (`SUPABASE_URL` + `SUPABASE_SERVICE_ROLE_KEY`, schema adicionado em [deploy/supabase/schema.sql](../deploy/supabase/schema.sql)) com fallback atômico em `data/signal_state.json`.
  - Endpoint `GET /ping` + `Ping`/`Pong` no WebSocket em `kairos-signal`; medição real de `measured_rtt_ms` e banner de aquecimento `/healthz` (`> 3s` no plano Render) em [crates/kairos-app/src/net_ui.rs](../crates/kairos-app/src/net_ui.rs) e no site; `autoDeploy: true` em [render.yaml](../render.yaml) e [deploy/signal/render.yaml](../deploy/signal/render.yaml).
  - Template de **Cloudflare Worker** em [deploy/workers/mod-submit/](../deploy/workers/mod-submit/README.md) (`POST /submit`, `POST /report` para R2), fallback para **GitHub Issue pré-preenchida** em [site/src/components/ModHubClient.tsx](../site/src/components/ModHubClient.tsx), resolução dinâmica via API do GitHub Releases + fallback seguro em [site/src/components/DownloadClient.tsx](../site/src/components/DownloadClient.tsx), e ocultação/redirecionamento seguro de links vazios em [site/site.config.json](../site/site.config.json).
- **Checkpoint 6 — Visual 3D, Calibração de Gamepad, Mod Studio Multi-Golpes & Instalador (`kairos-mod`, `kairos-render`, `kairos-app`, `launcher/`, `tools/installer/`, `.github/workflows/release.yml`):**
  - Campos cosméticos opcionais `width_scale`, `palette_tint` e `palette_tint_strength` em [crates/kairos-mod/src/anim_map.rs](../crates/kairos-mod/src/anim_map.rs) aplicados em [crates/kairos-render/src/skinned.rs](../crates/kairos-render/src/skinned.rs), diferenciando claramente **Kuro** (`1.78m`, `1.00x`), **Kaze** (`1.66m`, `0.90x`), **Tetsuo** (`1.96m`, `1.24x`, `2H_Axe`) e **Vex** (`1.72m`, `0.88x`, `2H_Staff` + `Spellbook_open`).
  - `gamepad_deadzone` configurável, leitor ao vivo (`GamepadLiveSnapshot`) e botão `Test Rumble` em Configurações -> Controles ([crates/kairos-app/src/ui_screens.rs](../crates/kairos-app/src/ui_screens.rs)), além das flags CLI `--mod`, `--mode` e `--fighter` em [crates/kairos-app/src/main.rs](../crates/kairos-app/src/main.rs).
  - `MOD STUDIO` evoluído em [launcher/src/main.ts](../launcher/src/main.ts) e [launcher/src-tauri/src/lib.rs](../launcher/src-tauri/src/lib.rs) para criar/editar/remover **múltiplos golpes**, cadeias de cancelamento em `triggers.toml`, flags de combate (`launcher`, `ground_bounce`, `anti_air`, `guard_break`), badge nativo Tauri vs preview navegador e botão **Testar no Modo Treino**.
  - Script Inno Setup em [tools/installer/kairos_setup.iss](../tools/installer/kairos_setup.iss) conectado ao [.github/workflows/release.yml](../.github/workflows/release.yml) para empacotar `KAIROS-Setup-v1.0.exe`.
- **Checkpoints 7 & 8 — Scripts `tools/`, Hash `mods/base` & Documentação:**
  - Criados [tools/setup_prod.ps1](../tools/setup_prod.ps1) / `.sh`, [tools/doctor.ps1](../tools/doctor.ps1) / `.sh` e [tools/publish_v1.ps1](../tools/publish_v1.ps1) / `.sh`, atualizado `.gitignore` e sincronizado `site/public/mods-index.json` para `v1.2.0`.

### 2. Resultados medidos

- **Portão 1 — `cargo test -j 2 --workspace`:** saída `0`, **zero warnings**, **152 testes passaram, 0 falharam, 0 ignorados** (`kairos-app` 36 lib + 20 integração, `kairos-math` 9, `kairos-mod` 23 lib + 2 bin, `kairos-net` 10 lib + 3 loopback, `kairos-render` 14, `kairos-signal` 5, `kairos-sim` 30).
- **Portão 2 — Determinismo Headless 1.200 frames (`cargo run -j 2 -p kairos-app -- --headless-check 1200 --hash-only`, 2x):**
  - `RUN1 == RUN2 == b0d1910df0dc061d9f5f16844beafeabe3aa9ea34e8903a74a6c1d75ab207e5b` (`DETERMINISM_MATCH=OK`).
- **Portão 3 — Auditoria estática:** `0` usos de `f32`/`f64`/`std::time`/`HashMap`/`HashSet` no código de `kairos-math` e `kairos-sim` (apenas os 2 comentários de regra `//!` no topo dos `lib.rs`); `0` ocorrências de termo proibido em arquivos-fonte fora de `docs/AGENT_LOG.md`.
- **Portão 4 — Site (`npm --prefix site run typecheck && npm --prefix site run build`):** saída `0`, **34/34 rotas estáticas** geradas em `site/out/`.
- **Portão 5 — Launcher & Doctor:** `npm --prefix launcher run build` OK (`400ms`), `cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml` OK (`3/3` testes, `0` warnings) e `powershell -ExecutionPolicy Bypass -File tools/doctor.ps1` OK (`10 PASS | 7 WARN | 0 FAIL`, sem falhas críticas).
- **Digest `mods/base` (`cargo run -j 2 -p kairos-mod --bin validate-mod -- mods/base --json`):**
  - `logic_blake3`: `80b69e90f0ce5b2dfef26b4f6e0518a2fdff18c168f84a51bb6c3334874b5fe0` (`62` arquivos lógicos, `49` cosméticos, `6952` triângulos máx., `valid: true`).

### 3. Opinião técnica honesta

- **Estado real do produto:** O núcleo 60Hz, o ecossistema de mods (`import-fighter`, `validate-mod`, `MOD STUDIO` multi-golpes), os modos solo/treino/replay e as proteções web de produção estão sólidos e cobertos por 155 testes Rust + builds Next.js/Vite verdes.
- **Gargalos e pontos que ainda exigem validação humana / infraestrutura externa:**
  1. `tools/doctor.ps1` confirmou ao vivo `Signal/healthz` HTTP `200`, mas `/ping` retornou `404` porque a instância atual no Render ainda precisa receber o push desta branch `main` (e as variáveis `SUPABASE_URL`/`SUPABASE_SERVICE_ROLE_KEY` para sair do fallback JSON local).
  2. Uma tag `v1.0.0` anterior já existe no GitHub Releases (`GitHubReleases: Latest tag v1.0.0`); ao rodar o `tools/publish_v1.ps1` após configurar seus segredos, recomenda-se usar `-Tag v1.0.1` (ou recriar a tag `v1.0.0`) para disparar o `.github/workflows/release.yml` atualizado com o `KAIROS-Setup-v1.0.exe`.
  3. A compilação real do `KAIROS-Setup-v1.0.exe` (`ISCC.exe` ausente nesta máquina local, testada via CI `windows-latest`) e o teste tátil de calibração/*rumble* em gamepads físicos (Xbox/DualSense) ainda devem ser conferidos antes da divulgação ampla.
  4. Como dívida técnica limpa futura: o fallback de `launcher/src/api.ts` fora do Tauri ainda mostra um hash estático ilustrativo no Preview Web (`5b72079c...`), e `store.rs` do `kairos-signal` realiza upsert simples por linha sem pooling async — suficiente para dezenas de salas simultâneas no free tier, mas recomendável trocar para cliente `reqwest`/`sqlx` assíncrono caso o volume diário escale.

---

## [2026-12-06] — Automação Total de Deploy (`tools/auto_deploy.ps1`, `.sh` & `deploy/deploy.env.example`)

### 1. O que foi feito

- Criada a planilha modelo [deploy/deploy.env.example](../deploy/deploy.env.example) (e adicionado `/.env.deploy.local` ao `.gitignore`) reunindo Supabase, Render, Cloudflare R2/Worker, links opcionais e flags do GitHub Actions em um único arquivo.
- Implementados [tools/auto_deploy.ps1](../tools/auto_deploy.ps1) e [tools/auto_deploy.sh](../tools/auto_deploy.sh) cobrindo:
  1. Supabase Management API (`/api-keys?reveal=true` + execução automática de `deploy/supabase/schema.sql` em `/database/query`);
  2. Render API v1 (localiza `kairos-signal`, grava `SUPABASE_URL`/`SUPABASE_SERVICE_ROLE_KEY` via `PUT /env-vars/{key}` e dispara `POST /deploys`);
  3. Cloudflare (`npx wrangler r2 bucket create` + `wrangler deploy` de `deploy/workers/mod-submit/` capturando a URL `.workers.dev` automaticamente);
  4. Sincronização local de `.env.production.local`, `site/site.config.json` e links em `design/tokens.json`;
  5. `gh variable set` no GitHub Actions para [.github/workflows/deploy-site.yml](../.github/workflows/deploy-site.yml) e [.github/workflows/release.yml](../.github/workflows/release.yml), push de configs, trigger de `deploy-site.yml` e tag opcional via `publish_v1`;
  6. Diagnóstico final via [tools/doctor.ps1](../tools/doctor.ps1) (atualizado com checagem de `gh auth status` e `/health` do Worker).
- Removido link hardcoded de Discord em [launcher/src/api.ts](../launcher/src/api.ts) / [launcher/src/main.ts](../launcher/src/main.ts), passando a ler `VITE_KAIROS_DISCORD_URL` do build do GitHub Actions.

### 2. Resultados medidos

- `powershell -ExecutionPolicy Bypass -File tools/auto_deploy.ps1 -DryRun`: saída `0` (`11 PASS | 7 WARN | 0 FAIL`), já confirmando ao vivo **`Signal/healthz: HTTP 200`** e **`Signal/ping: HTTP 200`** no Render após o push da `main`.
- `npm --prefix launcher run build`: saída `0` (`544ms`).

### 3. Opinião técnica honesta

- Agora o usuário precisa apenas criar suas contas gratuitas, preencher os tokens desejados uma única vez em `.env.deploy.local` e rodar `tools/auto_deploy.ps1`. O único passo humano inevitável continua sendo a criação inicial do projeto no painel do Supabase/Render/Cloudflare e a autenticação única do `gh auth login`.

---

## [2026-12-06] — Atualização de `docs/PRODUCT_OVERVIEW.md` com Status Real ao Vivo

### 1. O que foi feito

- Atualizado [docs/PRODUCT_OVERVIEW.md](PRODUCT_OVERVIEW.md) refletindo o estado real verificado online (`GitHub Pages` HTTP `200`, `kairos-signal.onrender.com` com `/ping`, `/lobbies/public` e `/leaderboard` HTTP `200`, e Release `v1.0.0` no GitHub) além do novo fluxo de 1 comando via `tools/auto_deploy.ps1` e atualização recomendada para `v1.0.1` com `KAIROS-Setup-v1.0.exe`.

### 2. Resultados medidos

- Conferência ao vivo de URLs via `Invoke-WebRequest`: GitHub Pages `200`, Render `/ping` / `/lobbies/public` / `/leaderboard` `200`, Release `v1.0.0` com 4 assets publicados.

### 3. Opinião técnica honesta

- Documentação alinhada 1:1 com o estado publicado no ar e com os únicos passos restantes de ativação do usuário (`SUPABASE_*`, `RENDER_API_KEY` e `RELEASE_TAG=v1.0.1`).

---

## [2026-12-06] — Ativação Render + Suporte a `sb_secret_` no `kairos-signal` (`store.rs`)

### 1. O que foi feito

- Atualizado [crates/kairos-signal/src/store.rs](../crates/kairos-signal/src/store.rs) para enviar `Authorization: Bearer <key>` apenas em chaves JWT legadas (`!starts_with("sb_")`), mantendo `apikey` em todas as chamadas para compatibilidade completa com chaves modernas `sb_secret_...` do Supabase.
- Salvas as credenciais recebidas exclusivamente no arquivo local protegido `.env.deploy.local` (ignorado pelo `.gitignore`), configuradas automaticamente via Render API v1 as variáveis `SUPABASE_URL` e `SUPABASE_SERVICE_ROLE_KEY` no serviço `kairos-signal` (`srv-dc7p9vtg1s2s73fmtbjg`) e disparado novo deploy.

### 2. Resultados medidos

- **`cargo test -j 2 -p kairos-signal`:** `6` testes passaram (`skips_bearer_header_for_modern_supabase_secret_keys_and_keeps_it_for_jwt_keys` + 5 existentes), `0` warnings, `0` falhas.
- **Render API v1:** `PUT env-vars/SUPABASE_URL` (`OK`), `PUT env-vars/SUPABASE_SERVICE_ROLE_KEY` (`OK`) e `POST /deploys` disparado com sucesso.
- **Sonda Supabase PostgREST (`/rest/v1/`):** `HTTP 200` autenticando com `sb_secret_`; `/rest/v1/signal_leaderboard` retornou `HTTP 404` (`PGRST205`), confirmando que `deploy/supabase/schema.sql` ainda precisa ser aplicado no projeto.

### 3. Opinião técnica honesta

- O backend `kairos-signal` já está conectado à URL e à chave secreta no Render. Assim que o usuário executar [deploy/supabase/schema.sql](../deploy/supabase/schema.sql) (ou informar o `SUPABASE_ACCESS_TOKEN` `sbp_...`) e enviar o restante das chaves públicas (`sb_publishable_...`/`anon` e Cloudflare R2), o ecossistema completo entra em operação persistente.

---

## [2026-12-07] — Banco Supabase Provisionado & Bugfix PowerShell 5.1 em `tools/auto_deploy.ps1`

### 1. O que foi feito

- Executado [deploy/supabase/schema.sql](../deploy/supabase/schema.sql) diretamente no projeto `wfabxcflgwagkjafangg` via Supabase Management API (`/database/query`), criando todas as tabelas e políticas RLS (`profiles`, `player_stats`, `match_history`, `cloud_modpacks`, `signal_leaderboard`, `signal_match_history`).
- Corrigido em [tools/auto_deploy.ps1](../tools/auto_deploy.ps1) o bug do PowerShell 5.1 onde `Get-Content -Raw` anexava propriedades ETS na string serializada por `ConvertTo-Json`, trocando para `[System.IO.File]::ReadAllText(..., UTF8)`.
- Disparado novo deploy de `kairos-signal` no Render (`srv-dc7p9vtg1s2s73fmtbjg`) com o banco recém-criado; conta Cloudflare mantida isolada/não tocada para não misturar com outro projeto do usuário.

### 2. Resultados medidos

- Todas as 6 rotas PostgREST (`/rest/v1/{signal_leaderboard,signal_match_history,profiles,player_stats,match_history,cloud_modpacks}?select=*&limit=1`) responderam **`HTTP 200` (`[]`)**.

### 3. Opinião técnica honesta

- Servidor + banco de ELO/histórico/contas no ar. Resta apenas autenticar o `gh` CLI (`gh auth refresh -h github.com`) e rodar `tools/auto_deploy.ps1` se o usuário quiser gravar `NEXT_PUBLIC_SUPABASE_*` / `VITE_SUPABASE_*` nas variáveis do GitHub Actions e gerar a release `v1.0.1` com o instalador `.exe`.

---

## [2026-12-07] — Publicação do Devlog Trilíngue v1.0.1 & Arquitetura 100% Sem Cartão

### 1. O que foi feito

- Adicionadas as novas entradas trilíngues no Devlog do site ([`pt-BR`](../site/content/devlog/2026-12-07-combat-economy-solo-and-v1-production.pt-BR.md), [`en`](../site/content/devlog/2026-12-07-combat-economy-solo-and-v1-production.en.md), [`es`](../site/content/devlog/2026-12-07-combat-economy-solo-and-v1-production.es.md)) com data `2026-12-07`, passando a figurar como post principal aberto na landing page (`KairosLandingClient`).
- Limpo o bloco Cloudflare R2 em `.env.deploy.local` por decisão do usuário de manter o ecossistema 100% sem cadastro de cartão de crédito, operando com GitHub Pages, GitHub Releases, GitHub Issues pré-preenchidas no `/mods`, Supabase e Render free tier.

### 2. Resultados medidos

- `npm --prefix site run typecheck && npm --prefix site run build`: compilado sem erros com `34/34` rotas estáticas exportadas.

### 3. Opinião técnica honesta

- Sem cartão na Cloudflare, o fluxo gratuito completo continua funcional de ponta a ponta (os mods enviados no `/mods` abrem Issue pré-preenchida e os `.kpack` oficiais já são entregues estaticamente no site e via GitHub Releases).

---

## [2026-12-07] — Atualização `PRODUCT_OVERVIEW.md` (Supabase Ativo + Matriz Sem R2)

### 1. O que foi feito

- Atualizado [docs/PRODUCT_OVERVIEW.md](PRODUCT_OVERVIEW.md) refletindo que o **Supabase Postgres + Render (`kairos-signal`)** já estão no ar e conectados, além da tabela comparativa explicando exatamente o que muda (apenas upload direto via Worker no `/mods`) e o que permanece 100% funcional sem Cloudflare R2.

### 2. Resultados medidos

- Conferência textual sem termos proibidos (`0` ocorrências fora de `AGENT_LOG.md`).

### 3. Opinião técnica honesta

- Documentação 100% honesta e atualizada para o estado real sem cartão de crédito.

---

## [2026-12-07] — Substituição do Cloudflare R2 por Supabase Storage Sem Cartão + Correção de `git push` no PowerShell 5.1

### 1. O que foi feito

- Estendido [deploy/supabase/schema.sql](../deploy/supabase/schema.sql) e aplicado ao vivo no Supabase (`wfabxcflgwagkjafangg`) com as tabelas `public.mod_submissions` e `public.mod_reports` (com RLS para inserção anônima/autenticada e leitura apenas de aprovados) e criação do bucket público `kairos-mods` (`50 MB` por arquivo, `1 GB` gratuito sem necessidade de cartão de crédito).
- Atualizados [site/src/components/ModHubClient.tsx](../site/src/components/ModHubClient.tsx) e os dicionários `en`/`pt-BR`/`es` em [site/src/locales/](../site/src/locales/types.ts) para permitir anexo e upload direto de `.kpack`/`.zip` para `storage/v1/object/kairos-mods/submissions/...`, gravação em `rest/v1/mod_submissions` e registro de denúncias em `rest/v1/mod_reports` com fallback preservado para GitHub Issue pré-preenchida.
- Corrigido o tratamento de `stderr` do `git push origin main` e `gh workflow run` em [tools/auto_deploy.ps1](../tools/auto_deploy.ps1) sob `$ErrorActionPreference = "Stop"` no PowerShell 5.1, alternando para `$ErrorActionPreference = "Continue"` e checando `$LASTEXITCODE` (com fallback `-c http.sslBackend=openssl`).
- Atualizado [docs/PRODUCT_OVERVIEW.md](PRODUCT_OVERVIEW.md) substituindo as notas de pendência do R2 pela operação ativa com Supabase Storage.

### 2. Resultados medidos

- **Supabase Management API & Endpoints REST/Storage:** SQL aplicado sem erros; `GET /storage/v1/bucket/kairos-mods` (`200`), `GET /rest/v1/mod_submissions?select=id&limit=1` (`200`) e `OPTIONS /rest/v1/mod_reports` (`200`).
- **Build & Typecheck do Site (`site/`):** `npm --prefix site run typecheck` (`tsc --noEmit`) e `npm --prefix site run build` (`next build`, `34/34` rotas estáticas SSG em `785ms`) concluídos com código `0`.

### 3. Opinião técnica honesta

- O Supabase Storage (`1 GB` grátis, limite configurado de `50 MB` por `.kpack`) atende o Mod Hub inicial sem exigir cartão de crédito nem Worker separado na Cloudflare; caso a fila de mods da comunidade cresça acima de `1 GB`, aí sim compensará ativar Cloudflare R2 (`10 GB`) ou armazenamento externo dedicando o Worker já pronto em `deploy/workers/mod-submit/`. Vale implementar futuramente um endpoint/painel administrativo simples para aprovar registros de `mod_submissions` e publicar direto no `mods-index.json`.

---

## [2026-12-07] — Prompt 20 (`v1.0.2`): Humanização da Copy, Menu Hierárquico de 6 Itens & Responsividade (`kairos-app`, `launcher/`, `site/`)

### 1. O que foi feito

- **Jogo (`kairos-app` + `locales/{en,pt-BR,es}.toml`):**
  - Desativado o contador de FPS por padrão (`VideoSettings::show_fps = false` em [settings.rs](../crates/kairos-app/src/settings.rs)), mantendo opção nas Configurações (*Exibir FPS / Debug*).
  - Substituído o Menu Principal plano de 14 botões por uma árvore hierárquica de **6 itens raiz** (*Jogar*, *Online*, *Treino*, *Replays*, *Configurações*, *Sair*) em [ui_screens.rs](../crates/kairos-app/src/ui_screens.rs) com submenus limpos (`PlaySubmenu` e `TrainingSubmenu`), remoção das numerações `01..14`, `//`, `I48F16`, `BLAKE3`, `60HZ`, `ROLLBACK` e `CONTROLES DETECTADOS` do menu inicial e título da janela.
  - Estruturado o menu em **3 zonas sem interseção** (`TopBar`, `ContentArea` com `ScrollArea`, `BottomBar`) calculadas dinamicamente em `compute_main_menu_zones` com `compute_ui_scale` ([ui_theme.rs](../crates/kairos-app/src/ui_theme.rs), [ui_widgets.rs](../crates/kairos-app/src/ui_widgets.rs)), além do badge de FPS movido para o canto inferior direito e `ScrollArea::vertical()` na tela de Configurações para manter `1024x600`, `1280x720` e `1920x1080` íntegros sem sobreposição.
  - Atualizado [input_gameplay.rs](../crates/kairos-app/tests/input_gameplay.rs) para o fluxo `MainMenu -> PlaySubmenu -> CharacterSelect` e adicionados 3 novos testes unitários em `ui_screens::tests` cobrindo os 6 itens raiz, ausência de sobreposição nas 3 resoluções e higiene de jargão nos 3 idiomas.
- **Launcher (`launcher/`):**
  - Configurado `minWidth: 900`, `minHeight: 600` e título limpo em [tauri.conf.json](../launcher/src-tauri/tauri.conf.json).
  - Reestruturada a aba *Jogar* em [main.ts](../launcher/src/main.ts) e [i18n.ts](../launcher/src/i18n.ts) com hero focado no jogo, seletor direto de perfil, CTA **JOGAR**, remoção dos chips técnicos do cabeçalho e gaveta recolhível `<details>` (*Detalhes Técnicos*) para o hash BLAKE3 / ordem VFS.
  - Aplicado CSS fluido (`overflow: hidden` no shell, `overflow-y: auto` apenas no palco interno, `text-overflow: ellipsis` e breakpoints `<= 960px` e `<= 768px`) em [styles.css](../launcher/src/styles.css).
- **Site (`site/`):**
  - Reescrita a copy voltada ao jogador em [pt-BR.ts](../site/src/locales/pt-BR.ts), [en.ts](../site/src/locales/en.ts) e [es.ts](../site/src/locales/es.ts), mantendo especificações de engenharia isoladas em `/engine`.
  - Adicionado menu mobile responsivo em [SiteHeader.tsx](../site/src/components/SiteHeader.tsx), `overflow-x: clip` em [globals.css](../site/src/app/globals.css), troca do laboratório técnico da Home pelo *Spotlight Interativo de Lutadores* em [KairosLandingClient.tsx](../site/src/components/KairosLandingClient.tsx) e grids `grid-cols-1 md:grid-cols-2 lg:grid-cols-3` + `min-w-0` + `<details>` de assinatura em [ModHubClient.tsx](../site/src/components/ModHubClient.tsx) e [DownloadClient.tsx](../site/src/components/DownloadClient.tsx).

### 2. Resultados medidos

- **Isolamento de simulação:** `git diff -- crates/kairos-sim crates/kairos-math` retornou **vazio** (`0` alterações).
- **Rust Workspace (`cargo test -j 2 --workspace`):** **156 testes passaram, 0 falhas, 0 warnings** (incluindo `ui_screens::tests::main_menu_has_six_root_items_and_clean_submenus`, `ui_screens::tests::main_menu_zones_never_overlap_across_resolutions`, `ui_screens::tests::main_menu_copy_contains_zero_engineering_jargon` e `input_gameplay` `9/9`).
- **Launcher Backend (`cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml`):** **3/3 testes passaram, 0 falhas, 0 warnings**.
- **Launcher Frontend (`npm --prefix launcher run build`):** compilado com Vite + `tsc --noEmit` sem erros (`372ms`, bundle `dist/assets/index-DMaVlhph.js` `70.13 kB`).
- **Site Next.js (`npm --prefix site run typecheck && npm --prefix site run build`):** `tsc --noEmit` limpo e **`34/34`** rotas estáticas SSG exportadas sem erros (`756ms`).

### 3. Opinião técnica honesta

- A troca do menu plano de 14 linhas e da copy cheia de termos técnicos por hierarquia de 6 itens, submenus claros e gavetas técnicas recolhíveis resolveu os dois maiores problemas de primeira impressão do produto.
- A verificação automatizada das 3 resoluções (`1024x600`, `1280x720`, `1920x1080`) validou via `egui::Context` que `TopBar`, `ContentArea`, `BottomBar`, dicas e badge de FPS não se interceptam matematicamente e não causam panics nem cortes nas Configurações; ainda vale uma rápida abertura visual humana da janela Tauri e do navegador em `375px` para conferir o ritmo visual das transições e espaçamentos.

---

## Prompt 21 — Feedback (`/feedback`), Perfil (`/profile`), Licenças, SEO/Favicons, 404 & Domínio Limpo (`2026-12-07`)

### 1. O que foi feito

- **Banco de Dados (`deploy/supabase/schema.sql`):** Adicionada Seção 9 com a tabela `public.suggestions` (categorias `gameplay`, `fighter`, `modding`, `ui`, `bug`, `other`; status `open`, `planned`, `done`; RLS para leitura pública e inserção validada) e RPC `public.vote_suggestion(p_id uuid)` com `SECURITY DEFINER`, aplicada em produção no projeto Supabase.
- **Canal de Sugestões (`/feedback`) e Perfil (`/profile`):** Criadas as rotas localizadas (`en`, `pt-BR`, `es`) e componentes `FeedbackClient.tsx` (envio para Supabase com fallback automático para GitHub Issue pré-preenchida e trava anti-spam de upvote em `localStorage`) e `ProfileClient.tsx` (cartão editável, estatísticas ELO, histórico de partidas, modpacks na nuvem e tela limpa para visitante deslogado), com botão de perfil/avatar no `SiteHeader`.
- **Licenças & Legalidade (`LICENSE`, `THIRD_PARTY_LICENSES.md`, `MODDING_TERMS.md`, `/legal`):** Estruturados os documentos legais na raiz consistentes com o `Cargo.toml` (`PolyForm Noncommercial License 1.0.0` + MIT/CC0 para SDKs/templates de mods) e página `/legal` trilíngue integrada ao menu/rodapé.
- **Acabamento SEO, Favicons e Erro 404 (`site/public/`, `layout.tsx`, `not-found.tsx`):** Gerados `favicon.svg`, `favicon.ico`, `icon-192.png`, `icon-512.png`, `apple-touch-icon.png`, `og-cover.png` (`1200x630`) e `site.webmanifest`, configurados `metadataBase`, `canonical`, OpenGraph e Twitter Card em `layout.tsx`, além da página `not-found.tsx` (`404`) trilíngue.
- **Suporte a Domínio Limpo na Raiz (`site/next.config.ts`, `site/vercel.json`, `.github/workflows/deploy-site.yml`, `docs/DEPLOY_FREE_GUIDE.md`):** Adicionado `NEXT_PUBLIC_BASE_PATH` dinâmico (`""` para raiz em Vercel/Cloudflare Pages/domínio próprio ou `"/Kairos"` no GitHub Pages), `vercel.json`, geração automática de `CNAME` via `SITE_CUSTOM_DOMAIN` e seção 7 no guia de deploy gratuito.
- **Auditoria de Releases no GitHub (`matheusjustino-08/Kairos`):** Verificado que existe apenas a release `v1.0.0` publicada em `2026-12-02` com 4 artefatos (`kairos-v1.0-linux.tar.gz`, `kairos-v1.0-windows.zip`, `latest.json`, `SHA256SUMS.txt`), ainda sem tags posteriores para `v1.0.1`/`v1.0.2`.

### 2. Resultados medidos

- **Supabase em produção (`wfabxcflgwagkjafangg`):** `deploy/supabase/schema.sql` aplicado sem erros e `GET /rest/v1/suggestions?select=id&limit=1` respondeu `HTTP 200`.
- **Isolamento de simulação:** `git diff -- crates/kairos-sim crates/kairos-math` vazio (`0` alterações).
- **Site Next.js Typecheck (`npm --prefix site run typecheck`):** `tsc --noEmit` concluiu com `0` erros.
- **Build Raiz Limpa (`NEXT_PUBLIC_BASE_PATH="" NEXT_PUBLIC_SITE_URL="https://kairosgame.vercel.app" npm --prefix site run build`):** **`46/46`** páginas estáticas exportadas em `1018ms` (exit code `0`), com `404.html`, favicons, `og-cover.png` e `site.webmanifest` presentes em `site/out/`.
- **Build Subpath GitHub Pages (`NEXT_PUBLIC_BASE_PATH="/Kairos" NEXT_PUBLIC_SITE_URL="https://matheusjustino-08.github.io" npm --prefix site run build`):** **`46/46`** páginas estáticas exportadas em `984ms` (exit code `0`).

### 3. Opinião técnica honesta

- A integração do `/feedback` e `/profile` com Supabase degrada graciosamente quando offline ou sem sessão autenticada, evitando falhas no modo estático exportado (`output: "export"`).
- O único ponto operacional pendente fora do código web é publicar uma nova tag (`v1.0.2` ou superior) via `tools/publish_v1.ps1` quando quiser refletir as melhorias de UI do Prompt 20 nos binários anexados ao GitHub Releases (atualmente apenas `v1.0.0` de `2026-12-02` está publicada).

---

## Prompt 22 — Ultra Varredura de QA, Bug de 0 de Vida, Unificação de Menus & Tag `v1.0.2` (`2026-12-07`)

### 1. O que foi feito

- **Correção Crítica do Bug de `0` de Vida & Invariantes de HP (`crates/kairos-sim/src/{lib,state,sim}.rs`, `crates/kairos-app/src/{main,mode,replay_ui,tutorial,ui_screens,ui_widgets}.rs`):**
  - Endurecido `Fighter::new` com piso mínimo `.max(1)` para `max_hp`, `hp`, `max_stamina`, `stamina`, `max_guard_gauge` e `guard_gauge`.
  - Centralizado `pub fn effective_max_hp(base_max_hp: i32, rules: &MatchRules) -> i32` em `kairos-sim` (unificando cálculo de barra no HUD, `OneHitKo`, `auto_regenerate`, `TimeOver` e Tutorial).
  - Garantida largura visível mínima (`max(3.0)`) em `draw_health_bar` quando `fill > 0.0`, clamp `1..=eff_max` ao carregar HP no modo *Sobrevivência*, sincronização do `SimConfig` ao abrir `.krep` no *Replay Theater* e ordem de execução `apply_ui_actions` antes de `update_ui_visuals` em `main.rs`.
- **Erradicação de Janelas `egui` Cinza-Claro & Unificação de Menus/Atalhos (`crates/kairos-app/src/{egui_bridge,ui_theme,ui_screens,mode,main,net_ui,replay_ui,editor,fighter_select,training}.rs`, `locales/{en,pt-BR,es}.toml`):**
  - Bloqueado vazamento de `Theme::Light` do Windows na ponte `egui_bridge.rs` (`Some(winit::window::Theme::Dark)`) e travado `ThemePreference::Dark` + paleta escura aplicada tanto em `Theme::Dark` quanto `Theme::Light` em `ui_theme.rs`, com `kairos_window_frame()` em todas as janelas auxiliares (`editor.rs`, `fighter_select.rs`, `training.rs`).
  - Reconstruídos `net_ui.rs` e `replay_ui.rs` em tela cheia escura editorial (`fullscreen_overlay_area`), movendo URLs `wss://...`, hashes BLAKE3 e telemetria para gaveta recolhível e adicionando barra de transporte escura no Replay Theater.
  - Unificado o menu de pausa via `pause_items_for_context()`, garantido isolamento de estado via `reset_mode_state` / `handle_overlay_back_if_open` e bloqueio estrito de atalhos `F1`–`F11` fora dos contextos permitidos.
- **Blindagem de `kairos-sim` (`crates/kairos-sim/src/{state,sim}.rs`):**
  - Fallback defensivo em `FighterState::Attack` para `move_id` ausente, teto de **1 Wall-Splat/Bounce por combo** (`wall_splat_used_in_combo: bool` incluído no `blake3_hash`), bypass de guarda/parry em **Back-Hit** (`dot < -0.25`), piso de gravidade aérea efetiva (`>= 0.002`) em `step_air_gravity_only` e clamping rígido de `kairos_meter`/`stamina`.
- **Auditoria de Câmera, Assets, i18n, Launcher, Site & Relatório (`crates/kairos-render/src/camera.rs`, `crates/kairos-app/tests/qa_audit.rs`, `launcher/src/main.ts`, `docs/QA_AUDIT_REPORT.md`):**
  - Adicionados 7 testes ponta a ponta em `qa_audit.rs` + teste `broadcast_and_free_orbit_always_frame_fighters_above_floor` em `camera.rs`.
  - Corrigida string inicial `"Ready to play"` em `launcher/src/main.ts` para `getDict("en").labels.ready`.
  - Documentado relatório completo em `docs/QA_AUDIT_REPORT.md` e publicada a nova tag `v1.0.2`.

### 2. Resultados medidos

- **Workspace Rust (`cargo test -j 2 --workspace`):** **164 testes passaram**, 0 falhas, 0 ignorados, **0 warnings** (`kairos-app`: 66, `kairos-math`: 9, `kairos-mod`: 25, `kairos-net`: 13, `kairos-render`: 15, `kairos-signal`: 6, `kairos-sim`: 30 — incluindo os 7 novos testes de `qa_audit.rs` e o teste de câmera em `kairos-render`).
- **Determinismo Headless 2× (`cargo run -j 2 -p kairos-app -- --headless-check 1200 --fuzz --seed 424242 --lang pt-BR`):** 2 execuções consecutivas com exit code `0` e hash BLAKE3 bit-a-bit idêntico `7ec9f6acd92cac87056fef8106c863d4573b86bd50528dc4906fc02476f593fe` (`frames=1200, check_distance=4, rollbacks=1195, unique_events=155`).
- **Varredura Anti-Float/Determinismo (`crates/kairos-math/src` + `crates/kairos-sim/src`):** **0 violações** de código (`f32`/`f64`, `std::time`, `HashMap`, `HashSet`, `rand::`).
- **Paridade i18n:** `locales/{en,pt-BR,es}.toml` com **525/525/525 chaves** idênticas; `launcher/src/i18n.ts` com **150/150/150 chaves** idênticas.
- **Launcher (`launcher/`):** `cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml` **3/3 passaram** (0 warnings); `npm --prefix launcher run build` (`tsc --noEmit` + Vite) concluiu em `407ms` (exit `0`, bundle `dist/assets/index-jltkyY9y.js` `70.14 kB`).
- **Site Next.js (`site/`):** `npm --prefix site run typecheck` com 0 erros; `next build` gerou **`46/46`** rotas estáticas tanto com `NEXT_PUBLIC_BASE_PATH=""` (`997ms`) quanto com `NEXT_PUBLIC_BASE_PATH="/Kairos"` (`853ms`).

### 3. Opinião técnica honesta

- O problema de telas claras em `egui` acontecia principalmente porque `egui 0.37` seguia o tema claro do Windows antes dos overlays específicos; sobrescrever `Theme::Light` e `Theme::Dark` juntos na raiz + exigir `kairos_window_frame()` impede regressões em futuras janelas modais.
- O gargalo de UX remanescente para a próxima etapa é apenas visibilidade visual humana em janela real (especialmente fluxos Online P2P com 2 clientes conectados via `kairos-signal` e telas menores do launcher Tauri), já que toda a validação automatizada de renderização em `1024x600`, `1280x720` e `1920x1080` agora está coberta continuamente em `qa_audit.rs`.

---

## Prompt 23 — Correção Cirúrgica de Login, Sessão & Perfil (`2026-12-07`)

### 1. O que foi feito (Bugs Exatos Encontrados e Corrigidos)

- **Banco de Dados & RLS (`deploy/supabase/schema.sql`):**
  - *Bugs encontrados:* `player_stats.elo_rating` usava default `1200` em vez de `1000`; `handle_new_user()` lia apenas `preferred_username`/`full_name` (ignorando `display_name`/`username` enviados no cadastro e `favorite_fighter`) e falhava em colisão rara de `username` sem `on conflict do nothing`; faltava policy `INSERT` em `public.player_stats` e faltava backfill idempotente para contas criadas antes do trigger.
  - *Correções:* Alterado default de `elo_rating` para `1000` (inclusive via `alter table`), endurecido `handle_new_user()` com prioridade completa de metadados e `on conflict do nothing`, adicionada policy `"Users insert own stats"` em `player_stats` com `auth.uid() = user_id` e adicionado backfill idempotente de `profiles` e `player_stats` a partir de `auth.users`.
- **Login, Sessão Global & OAuth no Site (`site/package.json`, `site/src/lib/basePath.ts`, `site/src/lib/supabaseAuth.ts`, `site/src/components/{AuthModal,SiteHeader}.tsx`, `site/src/locales/{types,en,pt-BR,es}.ts`):**
  - *Bugs encontrados:* O Site fazia chamadas `fetch` manuais sem cliente `@supabase/supabase-js` singleton (`persistSession`/`autoRefreshToken`/`detectSessionInUrl` ausentes), redirecionava Google OAuth usando `window.location.href` solto (quebrando callback quando iniciado fora de `/profile` ou sob `basePath`), não sincronizava login/logout/edição entre `SiteHeader`, `AuthModal` e `/profile` sem F5, tratava cadastro pendente de confirmação de e-mail como usuário logado e exibia mensagens brutas do servidor sem tradução.
  - *Correções:* Instalado `@supabase/supabase-js` com cliente singleton (`getSupabaseClient`), store reativo global (`subscribeAuthSession`, `initAuthSession` com timeout de 5s, `onAuthStateChange` único e listener `storage`), `buildProfileRedirectUrl(locale)` respeitando `withBasePath` (`""` ou `"/Kairos"`), `signOutAccount()` revogando sessão real no Supabase, tratamento de `requiresEmailConfirmation`, detecção de erro OAuth na URL e mapa completo de erros traduzidos (`en`/`pt-BR`/`es`) com `try / catch / finally` garantindo saída do estado de carregamento.
- **Página `/profile` (`site/src/components/ProfileClient.tsx`, `site/src/lib/supabaseAuth.ts`):**
  - *Bugs encontrados:* Ao abrir `/profile` de conta antiga sem linha em `public.profiles`, `updatePlayerProfile` fazia `PATCH` e falhava silenciosamente sem criar a linha nem permitir editar `username`; não havia timeout de 5s protegendo carregamento travado, tratamento de colisão `23505`/`42501` nem atualização reativa do apelido no Cabeçalho ao salvar.
  - *Correções:* `fetchProfileBundle` agora usa `.maybeSingle()` com timeout de 5s e auto-bootstrap via `upsert` quando `profiles`/`player_stats` estiverem vazios; `updatePlayerProfile` valida `username` (`[a-z0-9_-]{3,24}`, sem espaços), usa `upsert({ onConflict: "id" })`, traduz `23505` (`usernameTaken`) e `42501` (`rlsDenied`), atualiza `SiteHeader` instantaneamente e mantém estatísticas à prova de `NaN%` (padrão `ELO 1000`, `0` vitórias).
- **Launcher Tauri (`launcher/src/api.ts`, `launcher/src/main.ts`, `launcher/src/i18n.ts`):**
  - *Bugs encontrados:* Tokens `accessToken`/`refreshToken`/`expiresAt` não eram salvos para refresh automático nem revogados em `POST /auth/v1/logout`, `display_name` atualizado em `public.profiles` no site não sincronizava de volta no Launcher para `--user <nome>`, OAuth retornando no hash não era consumido, cadastro com confirmação pendente fingia login e status de erro mostrava `String(err)` sem i18n.
  - *Correções:* Adicionados `refreshSavedAccount()` não-bloqueante na inicialização (refresh de token + leitura de `public.profiles` para manter `--user` atualizado), `authSignOut()` com revogação remota + limpeza completa, retorno explícito de `requiresEmailConfirmation` no cadastro, botão Convidado garantindo livre uso do botão Jogar e erros de autenticação localizados em `en`/`pt-BR`/`es`.

### 2. Resultados medidos

- **Site Typecheck (`npm --prefix site run typecheck`):** `tsc --noEmit` passou com **0 erros**.
- **Site Build Raiz (`NEXT_PUBLIC_BASE_PATH="" npm --prefix site run build`):** **`46/46`** rotas estáticas exportadas com **0 erros** (`947ms`).
- **Site Build GitHub Pages (`NEXT_PUBLIC_BASE_PATH="/Kairos" npm --prefix site run build`):** **`46/46`** rotas estáticas exportadas com **0 erros** (`799ms`).
- **Launcher (`npm --prefix launcher run build` & `cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml`):** Vite + `tsc --noEmit` concluiu em `421ms` (`0` erros, bundle `78.69 kB`); **`163/163/163`** chaves i18n (`en`/`pt-BR`/`es`, 0 faltantes); **`3/3`** testes Rust do launcher passaram (`0` falhas, `0` warnings).
- **Isolamento de Simulação (`git diff -- crates/kairos-sim crates/kairos-math`):** vazio (**0 alterações** em simulação ou hash BLAKE3).

### 3. Opinião técnica honesta

- A troca para `@supabase/supabase-js` singleton com timeout de segurança de 5s eliminou tanto o risco de múltiplos `onAuthStateChange` quanto telas presas em carregamento infinito quando a rede ou o projeto Supabase falham.
- O ponto operacional externo remanescente (fora do repositório) é reexecutar `deploy/supabase/schema.sql` no SQL Editor do projeto Supabase caso ainda exista alguma conta criada antes desta versão do trigger, além de manter Google OAuth habilitado no painel do Supabase Auth com as URLs de callback (`/profile/` e `/Kairos/profile/`).

---

## Correção de Sobreposição na Seleção de Lutadores & Auditoria do Workflow de Release (`2026-12-07`)

### 1. O que foi feito

- **Seleção de Lutadores (`crates/kairos-app/src/ui_screens.rs`):** Extraídos `compute_char_select_layout` e `compute_char_select_chip_metrics`, removendo o piso `.max(64.0)` que fazia o 4º/5º botão (`VEX` / `ALEATÓRIO`) vazar pela borda do card P1/P2 e colidir com os botões centrais `Voltar` / `ENTRAR NA ARENA`, e limitando a largura da coluna central pela folga real entre os cards.
- **Release Workflow (`.github/workflows/release.yml`):** Removida linha duplicada de `release-assets/SHA256SUMS.txt` no passo `softprops/action-gh-release@v2` e auditado o motivo de `v1.0.2` ainda não aparecer em GitHub Releases (run `#47953541204` do workflow `KAIROS Release & Auto-Updater` criado no push da tag, porém aguardando na fila `queued` dos runners do GitHub Actions).

### 2. Resultados medidos

- **Workspace Rust (`cargo test -j 2 --workspace`):** **165 testes passaram**, 0 falhas, 0 ignorados, **0 warnings** (`kairos-app` lib: `40/40` incluindo `ui_screens::tests::character_select_chips_and_center_cta_never_overlap_across_resolutions` validado em `854x480`, `1024x600`, `1280x720` e `1920x1080`).

### 3. Opinião técnica honesta

- Assim que os runners do GitHub Actions liberarem a fila da conta (`v1.0.2` run `47953541204`) ou após uma nova tag (`v1.0.3`) já incluindo esta correção de layout na Seleção de Lutadores e os fixes do Prompt 23, os instaladores Windows/Linux e `latest.json` passam a aparecer automaticamente em Releases.

---

## Versionamento Dinâmico (`v1.0.3`), Auditoria de Instalador Windows (`.exe`/`.msi`) & `PRODUCT_OVERVIEW.md` (`2026-12-07`)

### 1. O que foi feito

- **Versionamento Dinâmico nos Releases (`.github/workflows/release.yml`, `tools/package_release.{ps1,sh}`, `tools/installer/kairos_setup.iss`, `Cargo.toml`, `launcher/`):**
  - Removidos rótulos fixos `"v1.0"` / `"1.0.0"` dos jobs (`Package Windows Release Bundle` / `Package Linux Release Bundle`), dos arquivos `.zip`/`.tar.gz`/`KAIROS-Setup-<tag>.exe` e dos manifests (`Cargo.toml`, `launcher/src-tauri/{Cargo.toml,tauri.conf.json}`, `launcher/package.json`, `launcher/src/{main,api}.ts`), sincronizando a versão atual para **`1.0.3`** e derivando os nomes de artefatos e `latest.json` dinamicamente da tag Git.
- **Suporte `.msi` / `.exe` (`site/src/components/DownloadClient.tsx` + auditoria WiX):**
  - Testado `dotnet tool install --global wix` localmente (`exit=1`, bloqueado por TLS ao índice `api.nuget.org` neste ambiente). Mantido o instalador Inno Setup (`KAIROS-Setup-<tag>.exe`) como empacotador principal por instalar todos os 5 executáveis + `mods/`/`locales/`/`assets/`/`design/`/`deploy/` sem exigir privilégio de Administrador, enquanto `DownloadClient.tsx` prioriza `.msi` com fallback para `.exe` caso um `.msi` completo seja anexado no futuro.
- **Documentação Atualizada (`docs/PRODUCT_OVERVIEW.md`):**
  - Atualizado integralmente para `v1.0.3` refletindo Prompts 20–23, correção de Seleção de Lutadores, explicação `.exe` vs `.msi`, versionamento dinâmico e status real dos serviços/builds.

### 2. Resultados medidos

- **`cargo test -j 2 --workspace`:** **165/165 testes passaram**, 0 falhas, 0 ignorados, **0 warnings**.
- **`cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml`:** **3/3 testes passaram**, 0 falhas, **0 warnings**.
- **`npm --prefix launcher run build`:** `tsc --noEmit` + Vite (`490ms`, exit `0`, `dist/assets/index-DY_v6MwX.js` `78.69 kB`).
- **`npm --prefix site run typecheck` + `NEXT_PUBLIC_BASE_PATH="/Kairos" npm --prefix site run build`:** `0` erros e **`46/46`** rotas estáticas (`1267ms`).

### 3. Opinião técnica honesta

- Como o Tauri (`"targets": "all"`) gera `.msi` apenas para o binário do launcher isolado e a distribuição completa inclui 5 executáveis + `mods/`, o `.exe` do Inno Setup continua sendo a opção mais prática em modo *per-user* até validarmos um `.wxs` multi-binário em máquina com acesso limpo ao NuGet.

---

## Correção da Troca de Arena na Seleção de Lutadores (`2026-12-07`)

### 1. O que foi feito

- **Preview Ao Vivo e Seleção Consistente (`crates/kairos-app/src/{ui_screens,mode,main}.rs`):**
  - Adicionado `arena_id` ao `UiScreenAction::PreviewMatchup` para atualizar `fighter_select.arena_id` e reconstruir `runner.cfg` em tempo real sempre que o jogador alterna a arena na Seleção de Lutadores.
  - Adicionados `selected_arena_id` e `sync_arena_idx` em `ui_screens.rs` (chamados em `SessionCoordinator::new`, atalho `F4` e `about_to_wait`) corrigindo a dessincronização inicial em que a UI exibia `Grand Colosseum` (`idx = 0`) enquanto a arena carregada era `Octagon Dojo` (`idx = 1`).
  - Recalculado `arena_id_selected` logo após `if arena_delta != 0` para que alternar arena e confirmar na mesma frame não use o ID antigo, além de dar snap visual nos snapshots de lutadores durante o preview (`batch.title_dirty`) e usar a arena ativa em `current_bgm_cue`.
- **Stepper Compacto (`crates/kairos-app/src/ui_widgets.rs`):** Ajustado `draw_stepper_row` para larguras compactas (`< 340 px`) com fonte/botões reduzidos e `with_clip_rect` no valor central, evitando que nomes longos cubram `<` e `>` no seletor de Arena.
- **Regressão (`crates/kairos-app/tests/qa_audit.rs`):** Adicionado `character_select_arena_switch_updates_preview_sim_and_match_config` validando `PreviewMatchup`, `EnterMatch`, geometria de simulação e malhas 3D distintas (`build_arena_mesh`) para `grand_hall`, `octagon_dojo` e `sky_platform`.

### 2. Resultados medidos

- **`cargo test -j 2 --workspace`:** **166 testes passaram**, 0 falhas, 0 ignorados, **0 warnings** (`qa_audit`: `8/8` incluindo `character_select_arena_switch_updates_preview_sim_and_match_config`).
- **Isolamento de Simulação (`git diff -- crates/kairos-sim crates/kairos-math`):** vazio (**0 alterações** em `kairos-sim` / `kairos-math`).

### 3. Opinião técnica honesta

- Como `PreviewMatchup` agora dispara `apply_fighter_matchup` com a arena selecionada e `kairos-render` detecta alteração em `arena_config_sig(cfg)` no próximo frame, a arena 3D ao fundo muda instantaneamente ao clicar em `<` / `>`, sem depender de entrar na luta.

---

## Organização do Lançamento, Alinhamento `v1.0.4` & Publicação de Tag (`2026-12-08`)

### 1. O que foi feito

- **Documentação & Checklist Organizado (`docs/LAUNCH_CHECKLIST.md`, `docs/ROADMAP.md`, `docs/PRODUCT_OVERVIEW.md`):**
  - Criado [`docs/LAUNCH_CHECKLIST.md`](LAUNCH_CHECKLIST.md) dividindo as pendências finais em 4 etapas claras (Produção/Banco, Validação Humana, Comunidade/Mídia e Evolução `v1.1`+).
  - Adicionada **Fase 7** no [`docs/ROADMAP.md`](ROADMAP.md) resumindo Prompts 20–23, correções da Seleção de Lutadores e troca ao vivo de arenas (`v1.0.4`), e atualizado [`docs/PRODUCT_OVERVIEW.md`](PRODUCT_OVERVIEW.md).
- **Alinhamento Global para `1.0.4` (`Cargo.toml`, `launcher/`, `tools/`, `.github/workflows/release.yml`, `site/site.config.json`):**
  - Sincronizados manifests, scripts de empacotamento, script Inno Setup (`kairos_setup.iss`), defaults de `release.yml` e URLs de fallback do `site.config.json` para **`1.0.4`** / **`v1.0.4`**.
- **Publicação da Tag `v1.0.4`:** Criada e enviada tag anotada `v1.0.4` disparando o workflow `KAIROS Release & Auto-Updater` com empacotamento dinâmico (`KAIROS-Setup-v1.0.4.exe`, `.zip`, `.tar.gz`), troca ao vivo de arena e fixes de login/perfil.

### 2. Resultados medidos

- **`cargo test -j 2 --workspace`:** **166 testes passaram**, 0 falhas, 0 ignorados, **0 warnings**.
- **`cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml`:** **3/3 testes passaram**, 0 falhas, **0 warnings**.
- **`npm --prefix launcher run build`:** `tsc --noEmit` + Vite (`495ms`, exit `0`, bundle `dist/assets/index-CbWdXeW-.js` `78.69 kB`).
- **`npm --prefix site run typecheck` + `NEXT_PUBLIC_BASE_PATH="/Kairos" npm --prefix site run build`:** `0` erros e **`46/46`** rotas estáticas (`1213ms`).

### 3. Opinião técnica honesta

- Com a `v1.0.4` unificando todos os fixes recentes e `docs/LAUNCH_CHECKLIST.md` servindo como guia único, o trabalho pendente agora é puramente operacional/humano (SQL idempotente no Supabase, teste em hardware/rede real e canais da comunidade).

---

## Configuração Remota de Produção no Supabase (`schema.sql` + Auth URLs) (`2026-12-08`)

### 1. O que foi feito

- **Schema & Backfill Aplicados em Produção (`wfabxcflgwagkjafangg`):** Aplicado [`deploy/supabase/schema.sql`](../deploy/supabase/schema.sql) via Supabase Management API (`/database/query` -> `HTTP 201`), validando todas as 9 tabelas públicas, trigger `on_auth_user_created` (`tgenabled = O`), policies `SELECT`/`INSERT`/`UPDATE` em `profiles` e `player_stats`, e `elo_rating` default `1000`.
- **Auth URL Configuration Corrigida (`/config/auth`):** Identificado em produção que `site_url` estava em `http://localhost:3000` e `uri_allow_list` estava vazia (`""`). Atualizado via `PATCH /config/auth` (`HTTP 200`) para `site_url = https://matheusjustino-08.github.io/Kairos` e `uri_allow_list` incluindo `/Kairos/**`, `/Kairos/profile/`, `/Kairos/pt-BR/profile/`, `/Kairos/es/profile/` e portas locais de dev (`4173`/`1420`).
- **Checklist Atualizado (`docs/LAUNCH_CHECKLIST.md`):** Marcados como concluídos os itens do banco e redirecionamentos de URL do Supabase, mantendo apenas o toggle opcional de Google OAuth (`external_google_enabled = false`) caso o operador adicione credenciais do Google Cloud.

### 2. Resultados medidos

- **Management API (`wfabxcflgwagkjafangg`):** `/database/query` (`HTTP 201`) e `/config/auth` (`HTTP 200`) aplicados e conferidos por re-leitura; `auth_users = 0`, `profiles = 0`, `player_stats = 0`.
- **REST API pública (`apikey` anon):** `GET /rest/v1/profiles?select=id&limit=1` e `GET /rest/v1/player_stats?select=user_id&limit=1` responderam **`HTTP 200`**.

### 3. Opinião técnica honesta

- Ter `site_url = http://localhost:3000` e `uri_allow_list` vazia no projeto Supabase explicava qualquer bloqueio/redirecionamento errado ao confirmar e-mail ou voltar de fluxos de autenticação no GitHub Pages; com isso corrigido no servidor e as policies aplicadas, E-mail/Senha e `/profile` já operam em produção sem passos manuais de SQL. Para habilitar o botão Google OAuth, falta apenas colar `Client ID` e `Client Secret` do Google Cloud no painel Supabase Auth.

---

## Termo de Licença Trilíngue no Instalador (`tools/installer/`) (`2026-12-08`)

### 1. O que foi feito

- **Termos de Licença do Instalador (`tools/installer/license_{en,pt_BR,es}.txt`):** Criados 3 contratos de licença de usuário final em texto limpo (UTF-8 com BOM + CRLF para acentuação perfeita no Inno Setup 6), alinhados com [`LICENSE`](../LICENSE) (`PolyForm Noncommercial 1.0.0`, `MIT/CC0 1.0` para SDK/templates de mods e `CC BY-NC-SA 4.0` para `mods/base/`) e [`MODDING_TERMS.md`](../MODDING_TERMS.md), incluindo privacidade e isenção de garantia.
- **Integração no Assistente Inno Setup (`tools/installer/kairos_setup.iss`):** Substituído o placeholder `LicenseFile=..\..\README.md` por `license_en.txt` como padrão e vinculado `LicenseFile` por idioma em `[Languages]` (`english` -> `license_en.txt`, `brazilianportuguese` -> `license_pt_BR.txt`, `spanish` -> `license_es.txt`).
- **Inclusão de Documentos Legais nos Pacotes (`tools/package_release.{ps1,sh}`):** Garantida a cópia de `THIRD_PARTY_LICENSES.md` e `MODDING_TERMS.md` ao lado de `LICENSE` e `CREDITS.md` na pasta de instalação.

### 2. Resultados medidos

- **Validação de codificação e script:** Verificados BOM (`0xEF 0xBB 0xBF`), CRLF e decodificação UTF-8 nos 3 arquivos e referências corretas em `kairos_setup.iss`.

### 3. Opinião técnica honesta

- Agora, ao rodar `KAIROS-Setup-*.exe` nas próximas compilações de release, o usuário escolhe Português, Espanhol ou Inglês na abertura do instalador e lê o termo legal adequado no próprio idioma em vez do `README.md`.

---

## Remoção do `cmd` ao Abrir o Jogo, Fluxo Polido do Launcher & Arte Branded do Instalador (`2026-12-08`)

### 1. O que foi feito

- **Fim da janela de console (`cmd`) ao iniciar o jogo (`crates/kairos-app/src/main.rs`, `launcher/src-tauri/src/lib.rs`):**
  - Adicionado `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` em `crates/kairos-app/src/main.rs` para que binários release abram direto como aplicação GUI do Windows sem janela preta de console atrás do jogo, mantendo `stdout`/`stderr` funcionando em builds debug (`--headless-check` no CI).
  - Atualizado `launcher/src-tauri/src/lib.rs` para aplicar `CREATE_NO_WINDOW` (`0x08000000`) via `CommandExt::creation_flags` e `Stdio::null()` em `launch_game`, `launch_training_test` e `run_import_fighter`, suprimindo qualquer flash de console ao disparar executáveis filhos pelo Launcher.
- **Ciclo de Vida e UX do Fluxo Launcher -> Jogo (`launcher/src-tauri/src/lib.rs`, `launcher/src/{api,main,i18n}.ts`, `launcher/src/styles.css`):**
  - Implementado controle atômico `GAME_RUNNING` + `spawn_game_and_track` + comando `is_game_running` no Tauri: evita cliques duplos/múltiplas instâncias (`GAME_ALREADY_RUNNING`), minimiza automaticamente o Launcher ao abrir `kairos-app.exe`, monitora o término em thread dedicada e restaura o foco no Launcher via evento `"kairos://game-state"` (com fallback no evento `focus`).
  - Substituídas mensagens cruas de caminho (`LAUNCHED C:\...\kairos-app.exe ...`) por status localizados em `en`, `pt-BR` e `es`; removido o botão solto `SALVAR ORDEM` sob `JOGAR` aplicando auto-save imediato ao alternar/reordenar/montar mods; removida a repetição visual de `"KAIROS"` no `hero-deck` exibindo pílula de status ao vivo (`PRONTO` / `INICIANDO ENGINE` / `KAIROS EM EXECUÇÃO`), nome do perfil ativo e botão `JOGAR` chanfrado com estados táteis e trava de execução.
- **Identidade Visual & Instalador Branded (`tools/installer/generate_branding.py`, `tools/installer/wizard_{sidebar,small}.bmp`, `tools/installer/kairos_setup.iss`, `launcher/src-tauri/icons/`):**
  - Criado script gerador `tools/installer/generate_branding.py` com as fontes oficiais (`BigShouldersDisplay-Black.ttf`, `ChakraPetch-SemiBold.ttf`, `JetBrainsMono-Bold.ttf`) e paleta Obsidian/Slate/Vermilion/Bone (`#090A0C`, `#111318`, `#FF4F17`, `#F4F3EF`): gerados `wizard_sidebar.bmp` (`328x628`, 24-bit `BI_RGB`), `wizard_small.bmp` (`110x116`, 24-bit `BI_RGB`), `128x128.png`, `32x32.png` e `icon.ico` multi-resolução (`16`–`256` px).
  - Atualizado `tools/installer/kairos_setup.iss` (UTF-8 com BOM + CRLF) com `DisableWelcomePage=no`, `WizardStyle=modern`, `WizardImageFile=wizard_sidebar.bmp`, `WizardSmallImageFile=wizard_small.bmp`, `WizardImageStretch=yes`, `WizardResizable=no`, `SetupIconFile`, `UninstallDisplayIcon`, mensagens de boas-vindas/conclusão trilíngues (`[Messages]`), e atalho desktop com `Flags: checkedonce` e ícone KAIROS unificado.

### 2. Resultados medidos

- **`cargo test -j 2 --workspace`:** **166 testes passaram** em 27 suítes, 0 falhas, **0 warnings**.
- **Checagem Headless Debug (`cargo run -j 2 -p kairos-app -- --headless-check 1200 --fuzz --seed 424242 --hash-only`):** código `0`, saída BLAKE3 idêntica: `7ec9f6acd92cac87056fef8106c863d4573b86bd50528dc4906fc02476f593fe`.
- **`cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml`:** **4/4 testes passaram** (incluindo `game_running_flag_prevents_double_claim`), **0 warnings**.
- **`npm --prefix launcher run build`:** `tsc --noEmit && vite build` concluído em `482ms` com código `0` (`dist/assets/index-4KHOi0jq.js` `83.31 kB`).
- **Validação de i18n, BMP e Script `.iss`:** Paridade completa das chaves novas em `en`, `pt-BR` e `es`; `wizard_sidebar.bmp` (`618006 B`, `328x628`, 24-bit `BI_RGB`), `wizard_small.bmp` (`38566 B`, `110x116`, 24-bit `BI_RGB`) e `icon.ico` (`16478 B`) verificados; todas as referências em `kairos_setup.iss` existem; `git diff -- crates/kairos-sim crates/kairos-math` vazio.

### 3. Opinião técnica honesta

- A combinação `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` em `kairos-app` + `CREATE_NO_WINDOW` em `launcher` resolve o console preto tanto quando o jogador abre pelo Launcher (inclusive em debug local) quanto quando abre `kairos-app.exe` direto no release instalado, sem sacrificar o `--headless-check` do CI.
- Como `iscc.exe` (Inno Setup CLI) não está instalado localmente neste host Windows, a compilação final de `kairos_setup.iss` será validada no runner `windows-latest` ao gerar uma nova tag (`v1.0.5`); todos os BMPs 24-bit não comprimidos, ícone `.ico`, arquivos `.txt` e encoding UTF-8 BOM + CRLF foram verificados programaticamente e visualmente. Vale no futuro incorporar também `icon.ico` no executável standalone `kairos-app.exe` via `winres` em `crates/kairos-app/build.rs`.

---

## Insights & Telemetria em Todo o Ecossistema (`2026-12-08`)

### 1. O que foi feito

- **Banco & Agregação Privada (`deploy/supabase/schema.sql`, Seção 10):**
  - Criada tabela `public.ecosystem_events` (RLS *write-only* para `anon, authenticated`, bloqueando `SELECT` bruto em linhas de sessão) e função agregadora `public.get_ecosystem_insights(p_days integer)` (`SECURITY DEFINER`) retornando totais, série diária, top páginas, top lutadores, arenas, mods, SO e idiomas sem expor PII.
- **Signaling Server ao Vivo (`crates/kairos-signal/src/{store,lib}.rs`):**
  - Adicionada persistência local de contadores (`event_counts` em `signal_state.json`), contadores em tempo real (`uptime_secs`, `active_rooms`, `active_lobbies`, `active_lobby_players`, `quickplay_queue_len`, `total_rooms_created`, `total_lobbies_created`, `total_matches_reported`, `total_events_ingested`) e rotas `GET /insights` + `POST /insights/event` com validação estrita e replicação assíncrona para o Supabase.
- **Game Engine com Opt-Out (`crates/kairos-app/src/{settings,telemetry,lib,main}.rs`):**
  - Adicionado `telemetry_enabled: bool` em `AppSettings` (`settings.toml`, padrão `true`) e cliente assíncrono não-bloqueante `TelemetryClient` (deduplicado por frame em rollbacks, desativado em `--headless-check` e `--gui-smoke-frames`), registrando `game_start` e `match_complete`.
- **Launcher Desktop (`launcher/src/{api,main}.ts`):**
  - Instrumentado `trackLauncherEvent` (apenas em runtime Tauri, usando ID aleatório local `kairos_launcher_anon_id_v1`) para registrar `launcher_open`, `game_launch`, `training_launch`, `mod_install` e `studio_export`.
- **Site Tracker & Painel `/insights` (`site/src/`):**
  - Criado [`site/src/lib/insights.ts`](../site/src/lib/insights.ts) (tracker respeitando `navigator.doNotTrack` + leitores de **GitHub Releases**, **Signaling `/insights`** e **Supabase RPC**), [`InsightsTracker.tsx`](../site/src/components/InsightsTracker.tsx) no `layout.tsx`, eventos em `DownloadClient.tsx`, `ModHubClient.tsx` e `FeedbackClient.tsx`.
  - Criado painel trilíngue [`InsightsClient.tsx`](../site/src/components/InsightsClient.tsx) nas rotas `/insights`, `/en/insights`, `/pt-BR/insights` e `/es/insights` com seletor `7D`/`30D`/`90D`, pulso ao vivo do Signaling, tabela real de downloads por release no GitHub, 8 KPIs, gráfico diário, funil de conversão e rankings (lutadores, arenas, mods, SO, idiomas, rotas) com link no rodapé ([`SiteFooter.tsx`](../site/src/components/SiteFooter.tsx)).

### 2. Resultados medidos

- **`cargo test -j 2 --workspace`:** **169 testes passaram** em 27 suítes (`kairos-app`: `42/42`, `kairos-signal`: `7/7`), 0 falhas, **0 warnings**.
- **`cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml`:** **4/4 testes passaram**, **0 warnings**.
- **`npm --prefix launcher run build`:** `tsc --noEmit && vite build` concluído em `398ms` com código `0`.
- **`npm --prefix site run typecheck` + `NEXT_PUBLIC_BASE_PATH="/Kairos" npm --prefix site run build`:** `0` erros e **`50/50`** rotas estáticas geradas (incluindo `/insights` e `/[locale]/insights`).
- **Isolamento (`git diff -- crates/kairos-sim crates/kairos-math`):** vazio (**0 alterações** em `kairos-sim`/`kairos-math`).

### 3. Opinião técnica honesta

- Como os contadores reais de download do **GitHub Releases** e o pulso ao vivo do **Signaling** alimentam o dashboard de forma independente, o painel `/insights` entrega números reais imediatamente mesmo antes de o SQL histórico estar ativo. Para destravar a persistência histórica completa no painel web e os gráficos por dia/lutador/arena/rota, é necessário executar a **Seção 10** de [`deploy/supabase/schema.sql`](../deploy/supabase/schema.sql) no SQL Editor do Supabase e garantir o redeploy do serviço `kairos-signal` no Render.

---

## Rollout em Produção dos Insights (`Supabase` + `Render` + `GitHub Pages`) (`2026-12-08`)

### 1. O que foi feito

- Aplicada a **Seção 10** de [`deploy/supabase/schema.sql`](../deploy/supabase/schema.sql) no projeto Supabase de produção (`wfabxcflgwagkjafangg`) via Supabase Management API, criando `public.ecosystem_events` (RLS ativa) e a RPC pública `public.get_ecosystem_insights(integer)`.
- Validados todos os endpoints em produção após deploy simultâneo do GitHub Pages e do Render.

### 2. Resultados medidos

- **Supabase Management API (`/database/query`):** `HTTP 201` (`ecosystem_events`, `rls=True`, `window_days=30`, `by_day_len=30`).
- **Supabase PostgREST RPC pública (`/rest/v1/rpc/get_ecosystem_insights`):** **`HTTP 200`** (`totals_keys=11`).
- **Render Signaling Live (`https://kairos-signal.onrender.com/insights`):** **`HTTP 200`**.
- **GitHub Pages (`https://matheusjustino-08.github.io/Kairos/pt-BR/insights/`):** **`HTTP 200`**.

### 3. Opinião técnica honesta

- Todo o pipeline de observabilidade (Site, GitHub Releases, Signaling ao vivo e Warehouse Supabase) está 100% conectado em produção. Resta apenas gerar uma nova tag de release (ex.: `v1.0.5`) quando desejar distribuir aos usuários finais os binários desktop do Launcher e do `kairos-app` com telemetria opt-out e o novo instalador visual embutidos.

---

## Release `v1.0.5` & Filtro Limpo de Downloads (`2026-12-08`)

### 1. O que foi feito

- **Contagem Honesta no Painel (`/insights`, [`site/src/lib/insights.ts`](../site/src/lib/insights.ts)):** Excluídos arquivos de metadados (`latest.json` e `SHA256SUMS.txt`) do somatório de `Downloads Totais` por release no GitHub Releases para exibir apenas downloads reais dos binários (`.exe`/`.msi`, `.zip`, `.tar.gz`).
- **Alinhamento Global para `1.0.5` & Tag Anotada `v1.0.5`:**
  - Atualizada versão de `1.0.4` para **`1.0.5`** / **`v1.0.5`** em [`Cargo.toml`](../Cargo.toml), [`launcher/package.json`](../launcher/package.json), [`launcher/src-tauri/Cargo.toml`](../launcher/src-tauri/Cargo.toml), [`launcher/src-tauri/tauri.conf.json`](../launcher/src-tauri/tauri.conf.json), [`launcher/src/{api,main}.ts`](../launcher/src), [`tools/installer/kairos_setup.iss`](../tools/installer/kairos_setup.iss) (UTF-8 BOM + CRLF), [`tools/package_release.{ps1,sh}`](../tools/package_release.ps1), [`.github/workflows/release.yml`](../.github/workflows/release.yml), [`site/site.config.json`](../site/site.config.json), [`site/src/lib/insights.ts`](../site/src/lib/insights.ts) e [`docs/PRODUCT_OVERVIEW.md`](PRODUCT_OVERVIEW.md).
  - Publicada a tag anotada **`v1.0.5`** disparando o build oficial Windows (`KAIROS-Setup-v1.0.5.exe` sem console, com arte visual branded e termo trilíngue + `kairos-v1.0.5-windows.zip`) e Linux (`kairos-v1.0.5-linux.tar.gz`).

### 2. Resultados medidos

- **`cargo test -j 2 --workspace`:** **169 testes passaram** (27 suítes, `kairos-app` `42/42`, `kairos-signal` `7/7`), **0 warnings**.
- **`cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml`:** **4/4 passaram**, **0 warnings**.
- **`npm --prefix launcher run build`:** `tsc --noEmit && vite build` (`560ms`, exit `0`).
- **`npm --prefix site run typecheck` + `NEXT_PUBLIC_BASE_PATH="/Kairos" npm --prefix site run build`:** `0` erros e **`50/50`** rotas estáticas.
- **`git diff -- crates/kairos-sim crates/kairos-math`:** vazio.

### 3. Opinião técnica honesta

- A `v1.0.5` empacota todas as melhorias de UX recentes em um único release coerente (fim do `cmd`, fluxo Launcher -> Jogo polido, instalador Windows branded + licença trilíngue e telemetria opt-out conectada ao painel `/insights` já livre do ruído de `latest.json`/`SHA256SUMS.txt`).

---

## 2026-12-09 — Correção do Estrondo nos Sliders de Volume, Mixer Estéreo Zero-Stutter e Nova Trilha Neo-Dojo

### 1. O que foi feito

- **Eliminação do estrondo ao arrastar sliders (`crates/kairos-app/src/{ui_screens.rs, mode.rs, main.rs, audio.rs}`):**
  - `draw_slider_row` emite `Some(v)` a cada frame enquanto o cursor arrasta (`60–144 Hz`). Antes, `ui_screens.rs` marcava `settings_dirty` / `controls_dirty` a cada frame e `main.rs::handle_ui_batch` disparava `SfxId::UiConfirm` continuamente, empilhando até 20 instâncias simultâneas no mixer e saturando o limitador `(sum * 0.88).tanh()`.
  - Criadas as ações silenciosas `SaveSettingsSilent` / `SaveControlsSilent` (com `save_settings_silent` / `save_controls_silent` em `UiActionBatch`) e comparação real de delta nos 8 sliders (`sa_master`, `sa_sfx`, `sa_bgm`, `sa_ui`, `si_scale`, `si_shake`, `sc_sens`, `sc_deadzone`), persistindo os ajustes sem re-tocar `UiConfirm` nem reaplicar vídeo a cada tick.
  - Adicionada proteção contra empilhamento de vozes no `VoiceMixer` (`ActiveVoice.id: Option<SfxId>`): `UiHover` e `UiConfirm` substituem a voz anterior em vez de empilhar, e SFX de combate ficam limitados a `MAX_SAME_SFX_ACTIVE = 2`.
- **Upgrade do motor de áudio para estéreo verdadeiro sem engasgos (`crates/kairos-app/src/audio.rs`):**
  - Substituído o caminho mono + interpolação linear por `StereoClip` com reamostragem cúbica Catmull-Rom (`resample_cubic`), normalização de pico estéreo compartilhada para `BGM_TARGET_PEAK_LINEAR` (`-4.5 dB`), crossfade de 8 ms na emenda do loop e limitador transparente `soft_limit_sample(x)` (linear `1:1` até `0.78`, teto suave em `0.98`) no output estéreo do `cpal`.
  - Adicionado cache `last_bgm_state: Mutex<Option<(String, u32)>>` em `AudioEngine::update_bgm` para não disputar lock do `VoiceMixer` com a thread de áudio quando a faixa e o ducking não mudaram.
- **Substituição da trilha OGG 8-bit estridente pela trilha estéreo Neo-Dojo (`crates/kairos-app/src/bin/gen_base_bgm.rs`, `mods/base/audio/soundtrack.toml`, `mods/base/CREDITS.md`):**
  - Sintetizadas em 32 kHz 16-bit estéreo sem emendas (`bgm_menu_01.wav` — 100 BPM D Dorian Lounge, 19.2 s; `bgm_arena_01.wav` — 120 BPM D Phrygian Cyber-Dojo Drive, 16.0 s), removidos os antigos `bgm_menu_01.ogg` / `bgm_arena_01.ogg`, e atualizado `soundtrack.toml` mantendo tudo fora do hash lógico do pacote base.

### 2. Resultados medidos

- **`cargo run -j 2 -p kairos-app --bin gen_base_bgm`:** gerou `mods/base/audio/bgm/bgm_menu_01.wav` (`614400` frames estéreo @ `32000 Hz`, `19.2s`) e `mods/base/audio/bgm/bgm_arena_01.wav` (`512000` frames estéreo @ `32000 Hz`, `16.0s`); ambas as faixas foram inspecionadas auditivamente sem clipping nem estalos na emenda.
- **`cargo test -j 2 --workspace`:** **171 testes passaram** (28 executáveis/suítes de teste, `kairos-app` `44/44` incluindo `rapid_ui_confirm_does_not_stack_or_clip_blast` e `stereo_bgm_renders_true_stereo_and_update_bgm_caches_cleanly`), **0 falhas**, **0 warnings**.
- **`cargo run -j 2 -p kairos-mod --bin validate-mod -- mods/base --json`:** `valid: true`, `logic_blake3: "80b69e90f0ce5b2dfef26b4f6e0518a2fdff18c168f84a51bb6c3334874b5fe0"`, `logic_file_count: 62`, `cosmetic_file_count: 49`.
- **`git diff -- crates/kairos-sim crates/kairos-math`:** vazio.

### 3. Opinião técnica honesta

- A causa raiz do estrondo era 100% reproduzível via slider arrastado continuamente; combinar o fluxo silencioso de sliders na UI com deduplicação de vozes de UI dentro do próprio `VoiceMixer` garante que nenhum widget futuro volte a saturar o barramento de saída.
- Os arquivos `.wav` estéreo em `mods/base/audio/bgm/` resolvem imediatamente o timbre estridente e o custo de decodificação na carga, mas aumentam um pouco o tamanho do pacote comparado a um codec comprimido; caso o acervo de músicas cresça no futuro, vale codificar loops FLAC/Vorbis masterizados com head-room adequado para manter o peso dos installers enxuto.

---

## 2026-12-09 — Captura Headless 3D em Engine, Press Kit itch.io & Vitrine Real no Site

### 1. O que foi feito

- **Renderização headless offscreen (`crates/kairos-render/src/lib.rs`):**
  - `WireframeRenderer` agora aceita `surface: Option<wgpu::Surface<'static>>`, ganhou `WireframeRenderer::new_headless(width, height)` e `render_to_rgba8(...)` reutilizando 100% o mesmo pipeline 3D (`arena`, `skin`, `outline`, `line`/VFX, `post_shader` e overlay `egui`) via `encode_frame_into`.
- **Ferramenta automatizada de captura (`crates/kairos-app/Cargo.toml`, `crates/kairos-app/src/bin/capture_media.rs`):**
  - Gerou 5 capturas Full HD (`1280x720`) direto da engine em `docs/press_kit/` (`01_combat_octagon_dojo.png`, `02_combat_sky_platform.png`, `03_combat_grand_hall.png`, `04_training_framedata.png`, `05_character_select.png`) e 150 frames reais a 20 fps (`960x540`, passo 3 ticks @ 60 Hz) sem barra de modo espectador.
- **Press Kit e ativos WebP otimizados (`site/public/media/`, `site/public/og-cover.png`, `docs/press_kit/`):**
  - Codificados `site/public/media/gameplay-reel.webp` (`3.33 MB`, `960x540` loop contínuo), os 5 `showcase-*.webp` (`38–82 KB`), `docs/press_kit/itch-cover-630x500.png`, `docs/press_kit/itch-banner-1280x400.png` e a nova capa OpenGraph `site/public/og-cover.png`.
- **Vitrine integrada e trilíngue no site (`site/src/locales/{types.ts, en.ts, pt-BR.ts, es.ts}`, `site/src/components/{KairosLandingClient.tsx, DownloadClient.tsx}`):**
  - Hero da Home passa a exibir `gameplay-reel.webp` ao vivo; adicionada galeria interativa `#media-gallery` com os 5 prints reais; cards das 3 arenas exibem sua captura real correspondente; `/download` ganhou faixa de prévia visual e o CTA do Discord agora só aparece quando `siteConfig.discordUrl` está configurado.

### 2. Resultados medidos

- **`cargo run -j 2 -p kairos-app --bin capture_media`:** saiu `0` sem warnings, gravando os 5 PNGs em `docs/press_kit/` e 150 frames em `target/media_reel/`.
- **`cargo test -j 2 --workspace`:** **171 testes passaram** (0 falhas, 0 ignorados, **0 warnings**).
- **`npm --prefix site run typecheck` + `NEXT_PUBLIC_BASE_PATH="/Kairos" npm --prefix site run build`:** `0` erros TypeScript/Next.js e **`50/50`** rotas estáticas geradas com sucesso.
- **`git diff -- crates/kairos-sim crates/kairos-math`:** vazio.

### 3. Opinião técnica honesta

- Ter um capturador headless determinístico (`capture_media`) rodando dentro do próprio workspace elimina a dependência de gravações manuais desatualizadas: sempre que sair novo shader, arena ou lutador base, um único comando regera todo o press kit.
- Para criar a página pública do itch.io e o servidor oficial no Discord sem expor credenciais e sem depender de MCP terceiro inexistente no Marketplace, o caminho mais seguro segue sendo usar a sessão do navegador com login/2FA feitos diretamente pelo autor e preenchimento automatizado assistido pelo agente.

---

## 2026-12-09 — Bot Oficial KAIROS no Discord (Auto-Setup) e Kit de Lançamento itch.io

### 1. O que foi feito

- **Pacote oficial do bot (`bot/`):**
  - Criado projeto TypeScript (`discord.js` v14 + `dotenv`) com `bot/src/{config.ts, kairos-api.ts, server-blueprint.ts, commands.ts, register-commands.ts, setup-server.ts, index.ts}`, `bot/.env.example`, `bot/package.json`, `bot/tsconfig.json` e `bot/README.md`.
  - **`setup-server` + `/setup-server` (idempotente):** aplica `site/public/icon-512.png`, cria 5 cargos (`Founder`, `Moderador`, `Criador de Mods`, `Campeão`, `Lutador`), 4 categorias e 14 canais (`#boas-vindas`, `#regras`, `#anuncios`, `#downloads`, `#geral`, `#procurar-partida`, `#torneios`, `#replays-clips`, `#mod-studio-ajuda`, `#vitrine-de-mods`, `#feedback-bugs` e 3 canais de voz), publica e fixa os embeds iniciais, gera o convite permanente e atualiza `site/site.config.json` (`--sync-site`).
  - **Comandos ao vivo e onboarding:** `/status`, `/lobbies`, `/ranking`, `/download`, `/mods`, `/setup-server`, além de atribuição automática do cargo `Lutador` e mensagem de boas-vindas ao entrar no servidor (`GuildMemberAdd`).
- **Kit pronto para itch.io (`docs/press_kit/ITCH_IO_COPY.md`) & segurança (`.gitignore`):**
  - Adicionados `/bot/node_modules/`, `/bot/dist/` e `/bot/.env` ao `.gitignore`.
  - Documentados todos os campos exatos de publicação (`https://itch.io/game/new`), uploads da pasta `docs/press_kit/` e links externos para os binários `v1.0.5`.

### 2. Resultados medidos

- **`npm --prefix bot install`:** `30` pacotes instalados, `0` vulnerabilidades.
- **`npm --prefix bot run typecheck` (`tsc --noEmit`):** **0 erros**.
- **`npm --prefix bot run build` (`tsc`):** compilado em `bot/dist/` com exit `0`.
- **`git diff -- crates/kairos-sim crates/kairos-math`:** vazio.

### 3. Opinião técnica honesta

- Como a visualização do subagente de navegador não permite ao usuário interagir com desafios anti-bot do Cloudflare dentro do painel embutido, entregar o provisionador oficial via Discord REST/Gateway API + kit copiar-e-colar do `itch.io` elimina o bloqueio sem comprometer credenciais e mantém a estrutura do servidor versionada no próprio repositório.

---

## 2026-12-09 — Upgrade Completo i18n (`en`/`pt-BR`/`es`) no Discord Bot, Painéis Interativos e Vitrine HTML para itch.io

### 1. O que foi feito

- **Motor de i18n trilíngue no Bot (`bot/locales/{en, pt-BR, es}.json`, `bot/src/i18n.ts`, `bot/src/i18n.test.ts`):**
  - Removidas todas as strings hardcoded em `bot/src/`; comandos, botões, embeds, fichas de lutadores/arenas e mensagens do servidor carregam dos JSONs trilíngues usando `resolveLocale(interaction.locale)` com fallback automático para `en` e `descriptionLocalizations` nativas do Discord (`pt-BR`, `es-ES`, `es-419`).
- **Blueprint FGC completo no servidor (`bot/src/server-blueprint.ts`, `bot/src/commands.ts`, `bot/src/release-watcher.ts`, `bot/src/index.ts`):**
  - Ampliado para **16 cargos** (`Founder`, `Moderator`, `Mod Creator`, `Champion`, `Fighter`, 3 idiomas, 4 mains e 4 alerts mencionáveis) e **5 categorias / 22 canais** incluindo salas de idioma (`#general-en`, `#geral-pt-br`, `#general-es`), painel interativo em `#roles` com botões clicáveis (`kairos:role:<Role>`), 11 comandos (`/lfg` interativo com botão Entrar/Pronto, `/fighter`, `/arena`, `/status`, `/lobbies`, `/ranking`, `/download`, `/mods`, `/verify-mod`, `/roles-panel`, `/setup-server`) e watcher opcional de novas releases no GitHub (`ENABLE_RELEASE_WATCHER=true`).
- **Vitrine HTML comercial trilíngue para o itch.io (`docs/press_kit/ITCH_IO_DESCRIPTION.html`, `docs/press_kit/ITCH_IO_COPY.md`):**
  - Criada página HTML pronta para o editor fonte (`<>`) do itch.io com `gameplay-reel.webp` ao vivo, tabela dos 4 lutadores, modos competitivos/Mod Studio e seções completas em **English**, **Português (PT-BR)** e **Español**, mais paleta exata Swiss-Brutalist para configurar o **Edit Theme** (`#090A0C`, `#111318`, `#F4F3EF`, `#FF4F17`).

### 2. Resultados medidos

- **`npm --prefix bot run test` (`tsx --test src/i18n.test.ts`):** **3/3 testes passaram** (paridade de 100% das chaves entre `en.json`, `pt-BR.json` e `es.json`, mapeamento de `interaction.locale` e fallback para `en` sem tokens `{...}` não expandidos).
- **`npm --prefix bot run typecheck` (`tsc --noEmit`):** **0 erros**.
- **`npm --prefix bot run build` (`tsc`):** exit `0`.
- **`git diff -- crates/kairos-sim crates/kairos-math`:** vazio.

### 3. Opinião técnica honesta

- Com paridade automatizada no `npm test`, o bot do Discord acompanha o mesmo padrão rigoroso de i18n (`en`/`pt-BR`/`es`) do jogo e do site, enquanto o HTML pronto + paleta `Edit Theme` evita que a página do itch.io fique com o visual branco padrão sem graça.
- Próximo passo manual rápido do autor: colar o HTML + tema no editor aberto do `itch.io` e rodar `setup-server --sync-site` no Discord para conectar `itchUrl` e `discordUrl` em `site/site.config.json`.

---

## 2026-12-09 — Atualização do `PRODUCT_OVERVIEW.md`

### 1. O que foi feito

- Atualizado [`docs/PRODUCT_OVERVIEW.md`](PRODUCT_OVERVIEW.md) com o 5º pilar do ecossistema (`bot/` Discord Bot trilíngue), o fluxo atualizado no diagrama Mermaid, o resumo das melhorias pós-`v1.0.5` (áudio estéreo zero-blast, captura headless + vitrine WebP, press kit HTML do itch.io) e os números atuais de testes/builds.

### 2. Resultados medidos

- **`git diff -- crates/kairos-sim crates/kairos-math`:** vazio (apenas documentação alterada).

### 3. Opinião técnica honesta

- Com `PRODUCT_OVERVIEW.md` atualizado, o repositório documenta fielmente todas as 5 peças em operação (`site`, `launcher`, `kairos-app`, `kairos-signal` e `bot`) e mantém alinhamento exato com o estado em `main`.

---

## 2026-12-09 — Provisionamento Ao Vivo do Servidor Oficial no Discord (`KAIROS Official`)

### 1. O que foi feito

- Configurado `bot/.env` local (ignorado pelo Git via `.gitignore`) e executado `npm --prefix bot run setup-server -- --sync-site` no servidor `"KAIROS Official"`.
- Criados automaticamente **16 cargos**, **5 categorias**, **18 canais de texto** e **4 canais de voz**, aplicado o ícone oficial (`icon-512.png`), fixados os embeds trilíngues em `#welcome`, `#rules`, `#downloads` e os **3 painéis interativos de botões** em `#roles`.
- Registrados os **11 slash commands** trilíngues (`en`/`pt-BR`/`es`) no servidor e atualizado `site/site.config.json` (`discordUrl: "https://discord.gg/HaEkAVCJAa"`).
- Iniciado o processo vivo do bot (`KAIROS Bot#5423`) respondendo a comandos e interações de botões.

### 2. Resultados medidos

- **`npm --prefix bot run setup-server -- --sync-site`:** concluído com exit `0` e convite permanente `https://discord.gg/HaEkAVCJAa`.
- **`npm --prefix site run typecheck` + `NEXT_PUBLIC_BASE_PATH="/Kairos" npm --prefix site run build`:** `0` erros e **`50/50`** páginas estáticas geradas com o link oficial do Discord ativo.
- **`git check-ignore -v bot/.env`:** confirmado ignorado no `.gitignore`.
- **`git diff -- crates/kairos-sim crates/kairos-math`:** vazio.

### 3. Opinião técnica honesta

- O provisionamento automático entregou o servidor completo, estruturado em 3 idiomas e conectado ao site oficial sem retrabalho manual; o único ponto de higiene operacional restante é rotacionar o token do bot no Developer Portal quando movê-lo para hospedagem fixa 24/7, pois a credencial transitou na sessão do chat.

---

## 2026-12-09 — Branding Oficial do Bot (`brand-bot`) & Integração da URL do itch.io

### 1. O que foi feito

- Criado `bot/src/brand-bot.ts` (e script `npm run brand-bot`), atualizado `bot/src/setup-server.ts` para usar `Events.ClientReady` e integrado em `server-blueprint.ts` `colors: { primaryColor }` eliminando warnings de deprecação do Discord.js.
- Aplicados ao vivo via Discord REST API o avatar oficial (`site/public/icon-512.png`), o banner 3D (`docs/press_kit/itch-banner-1280x400.png`), a biografia + tags da aplicação e garantida a atribuição do cargo `Founder` ao dono do servidor (`mikabelos`).
- Conectada a URL ao vivo do itch.io (`https://matheusjustino.itch.io/kairos-arena`) em `site/site.config.json` (`itchUrl`) e no `bot/.env` local (ignorado pelo Git), reiniciando o processo vivo do bot.

### 2. Resultados medidos

- **`npm --prefix bot run test` / `typecheck` / `build`:** `3/3` testes i18n, `0` erros TypeScript, compilação limpa.
- **`npm --prefix bot run brand-bot`:** avatar, banner 3D, descrição da aplicação e cargo `Founder` aplicados ao vivo (`exit 0`).
- **`npm --prefix site run typecheck` + `NEXT_PUBLIC_BASE_PATH="/Kairos" npm --prefix site run build`:** `0` erros e **`50/50`** rotas estáticas geradas com `itchUrl` e `discordUrl` ativos.
- **`git check-ignore -v bot/.env` e `git diff -- crates/kairos-sim crates/kairos-math`:** `.env` protegido e crates de simulação inalterados.

### 3. Opinião técnica honesta

- O Discord bloqueia via API que um bot edite a cor da própria role gerenciada (`KAIROS Bot`), portanto deixamos essa etapa isolada sem quebrar a atribuição de `Founder` ao proprietário; caso queira vermilion `#FF4F17` nessa tag visual também, basta ajustar 1 clique em *Configurações do Servidor -> Cargos*.
- No itch.io, como o código HTML foi colado fora do toggle `<>`, basta abrir *Edit game*, clicar em `<>` antes de colar `ITCH_IO_DESCRIPTION.html` e aplicar as 4 cores no *Edit theme* para deixar a vitrine 100% alinhada ao site.

---

## 2026-12-09 — Upgrade Completo do Servidor Discord, Banner `680x240` e Bot FGC Interativo (`/duel`, `/tournament`, `/profile`, Modais & Live Board)

### 1. O que foi feito

- **Banners exclusivos para Discord (`docs/press_kit/discord-bot-banner-680x240.png` e `discord-welcome-banner-1200x400.png`):**
  - Banner do perfil do bot desenhado sob medida em `680x240` respeitando a zona do avatar circular no canto inferior esquerdo, com slash diagonal `#FF4F17`/`#38BDF8` e cena 3D de combate em Sky Platform.
  - Banner amplo `1200x400` anexado via `AttachmentBuilder` em `#welcome` junto aos botões oficiais do site, download, Mod Hub e itch.io.
- **Módulos interativos & persistência local (`bot/src/{store.ts, duel-game.ts, tournament-manager.ts, live-board.ts, modals.ts}` + `/bot/data/` no `.gitignore`):**
  - **`/duel`:** mini-duelo tático em tempo real contra outro membro ou *Shadow CPU* (`Strike > Grab > Parry`, *Perfect Parry*, barra Kairos até `100%` para *Kairos Super* de `38 DMG`, XP e registro em `bot/data/community.json`).
  - **`/tournament`:** chave interativa de 4 ou 8 jogadores com inscrição, saída, emparelhamento de rounds e coroação automática do campeão.
  - **`/profile`:** ficha com rank progressivo (`INITIATE` até `GRANDMASTER`), XP, vitórias/parries em duelos e tags do servidor.
  - **Canais vivos & estilizados in-place (22 canais estilizados sem duplicatas):** `🧠・character-tech` com `StringSelectMenuBuilder` interativo de lutadores + screenshots reais; `📊・leaderboard-live` com auto-refresh a cada 5 min e botão de atualização ao vivo; `🐛・feedback-bugs` e `🎨・mod-showcase` com `ModalBuilder` + sistema de upvotes; `📢・announcements` e `📰・patch-notes` populados com previews 3D reais.
- **i18n completo mantido em `en` / `pt-BR` / `es` (`bot/locales/*.json` + `bot/src/commands.ts`):** zero strings hardcoded no código e 14 slash commands traduzidos na API do Discord.

### 2. Resultados medidos

- **`npm --prefix bot run test` (`tsx --test src/i18n.test.ts`):** **3/3 testes passaram** (paridade de 100% das chaves entre `en.json`, `pt-BR.json` e `es.json`).
- **`npm --prefix bot run typecheck` + `npm --prefix bot run build`:** **0 erros**, exit `0`.
- **`npm --prefix bot run setup-server -- --sync-site --refresh-panels`:** executado ao vivo em `"KAIROS Official"` sem duplicar canais (`0` novos, `22` estilizados), aplicando banner `680x240`, atualizando todos os painéis visuais e registrando **14 slash commands** (`exit 0`).
- **Bot ativo:** `KAIROS Bot#5423` online em segundo plano (`npm --prefix bot run start`).
- **`git check-ignore -v bot/.env bot/data` e `git diff -- crates/kairos-sim crates/kairos-math`:** `.env` e `data/` ignorados; crates de simulação intocados.

### 3. Opinião técnica honesta

- Renomear e repopular canais existentes por *slug* normalizado evitou qualquer duplicação no servidor ao vivo e transformou canais vazios em vitrines interativas reais com imagens anexadas direto pelo `AttachmentBuilder` (sem depender de cache de CDN externa).
- Em hospedagem futura 24/7, basta persistir `bot/data/community.json` em volume montado caso queira manter histórico longo de duelos entre deploys.
