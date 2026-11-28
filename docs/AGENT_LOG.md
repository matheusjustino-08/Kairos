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
