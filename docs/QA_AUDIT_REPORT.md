# KAIROS — Relatório de Auditoria Cirúrgica de QA (`Prompt 22` / `v1.0.2`)

**Data:** `2026-12-07`  
**Escopo:** Varredura completa ponta a ponta (`kairos-sim`, `kairos-app`, `kairos-render`, `kairos-net`, `kairos-signal`, `launcher/`, `site/`), sem adição de features novas.

---

## Resumo Executivo

A auditoria de QA identificou e corrigiu a causa raiz do bug crítico de combatentes iniciando com **0 de vida** (ou barra visualmente vazia em regras especiais/transições), eliminou **janelas `egui` padrão em cinza-claro** herdadas do tema claro do Windows, unificou **menus de pausa, atalhos contextualizados e isolamento de estado entre modos**, blindou a **máquina de estados (`FSM`) e mecânicas de combate em `I48F16`** e validou **câmera, assets 3D/áudio, i18n trilingue (`en`/`pt-BR`/`es`), rede/signaling, Launcher e Site**.

Todos os portões finais compilaram e executaram com **0 warnings e 0 falhas**.

---

## Checkpoint 1 — Bug Crítico de `0` de Vida & Invariantes de HP

### Causas Raiz Encontradas
1. **Construção de `Fighter` sem piso rígido (`crates/kairos-sim/src/state.rs`):** `Fighter::new` aceitava valores baixos/inválidos sem garantir `hp >= 1`, `max_hp >= 1`, `stamina >= 1` e `guard_gauge >= 1`.
2. **`effective_max_hp` fragmentado (`sim.rs`, `tutorial.rs`, `ui_screens.rs`):** Regra `OneHitKo` reduzia `hp` para `1` sem centralizar o cálculo de `effective_max_hp(base_max_hp, &MatchRules)` — gerando divergência na leitura da HUD (`1 / 1000 ≈ 0.001`) e em regeneração/comparação de `TimeOver`.
3. **Barra de HP vazia com `fill > 0.0` (`crates/kairos-app/src/ui_widgets.rs`):** Em `draw_health_bar`, proporções muito pequenas (`OneHitKo` ou HP mínimo) podiam arredondar/desenhar largura quase nula na tela.
4. **Sobrevivência, Replay e ordem de atualização HUD (`mode.rs`, `replay_ui.rs`, `main.rs`):**
   - `mode.rs`: transporte de HP entre lutas no modo *Sobrevivência* precisava de clamp explícito em `1..=effective_max_hp`.
   - `replay_ui.rs`: carregamento de arquivo `.krep` não sincronizava `SimConfig` com `p1_fighter_id`, `p2_fighter_id` e `arena_id` gravados no replay.
   - `main.rs`: `update_ui_visuals` rodava antes de `apply_ui_actions`, fazendo o rastro de dano da HUD atrasar 1 frame ao iniciar/reiniciar partida.

### Correções Aplicadas
- **`crates/kairos-sim/src/state.rs` & `lib.rs`:** `Fighter::new` garante piso `.max(1)` em `max_hp`, `hp`, `max_stamina`, `stamina`, `max_guard_gauge` e `guard_gauge`; adicionada `pub fn effective_max_hp(base_max_hp: i32, rules: &MatchRules) -> i32`.
- **`crates/kairos-sim/src/sim.rs`:** `GameState::effective_max_hp`, `init_fighter_for_rules` e `step_round_rules` (`auto_regenerate` e desempate de `TimeOver`) unificados via `effective_max_hp`.
- **`crates/kairos-app/src/ui_widgets.rs`:** `draw_health_bar` garante largura visível mínima (`fw = (rect.width() * fill).max(3.0).min(rect.width())`) sempre que `fill > 0.0`.
- **`crates/kairos-app/src/tutorial.rs`, `mode.rs`, `replay_ui.rs`, `main.rs`, `ui_screens.rs`:** uso consistente de `kairos_sim::effective_max_hp`, clamp `1..=eff_max` no *Sobrevivência*, `SimConfig` alinhado no replay e `apply_ui_actions` executado antes de `update_ui_visuals`.

### Regressão Automatizada
- **`qa_audit::all_fighters_arenas_and_modes_start_with_full_positive_hp`** (`crates/kairos-app/tests/qa_audit.rs`): percorre os **4 lutadores** (`kuro`, `kaze`, `tetsuo`, `vex`), **3 arenas** (`octagon_dojo`, `sky_platform`, `grand_hall`) e modos (*Local*, *CPU*, *Training*, *Arcade*, *Survival*, *Tournament*, *ComboTrials*, *Tutorial*, *Spectator*, além de `OneHitKo`), validando `max_hp > 0 && hp == max_hp` no frame 0, transição *Round 1 → Round 2* e *Rematch*.

---

## Checkpoint 2 — Unificação de Menus, Atalhos & Fim de Janelas `egui` Cinza-Claro

### Causas Raiz Encontradas
1. **Vazamento do Tema Claro do Windows (`crates/kairos-app/src/egui_bridge.rs` & `ui_theme.rs`):** `egui-winit` herdava `window.theme()` do SO (`Light` no Windows) e `egui 0.37` usava `ThemePreference::System` padrão, renderizando janelas flutuantes em cinza-claro quando a área não aplicava cor explícita.
2. **Telas Online e Replay com visual técnico antigo (`net_ui.rs`, `replay_ui.rs`):** Telas ainda usavam janelas menores com URL `wss://...` e hash BLAKE3 expostos diretamente no lobby principal.
3. **Menus de pausa e atalhos sem isolamento por modo (`ui_screens.rs`, `mode.rs`, `main.rs`):** Necessidade de garantir lista unificada e contextual via `pause_items_for_context()`, reset completo em `ReturnToMainMenu`/`LeaveOnlineRoom`/`reset_mode_state` e bloqueio de atalhos de debug/treino (`F1`–`F11`) fora de contexto.

### Correções Aplicadas
- **`crates/kairos-app/src/egui_bridge.rs` & `ui_theme.rs`:** força `Some(winit::window::Theme::Dark)` na ponte `winit`/`egui`, trava `Theme::Dark` + `ThemePreference::Dark`, aplica paleta KAIROS escura em ambos `Theme::Dark` e `Theme::Light` (`window_fill = BG_PANEL`, zero sombras) e exporta `kairos_window_frame()`.
- **`crates/kairos-app/src/editor.rs`, `fighter_select.rs`, `training.rs`:** todas as janelas auxiliares usam `.frame(crate::ui_theme::kairos_window_frame())`.
- **`crates/kairos-app/src/net_ui.rs` & `replay_ui.rs`:** reconstruídos com `fullscreen_overlay_area` escuro editorial, botão `Voltar (ESC)`, gaveta recolhível para detalhes avançados (`wss://...`, hash BLAKE3, telemetria) e barra escura de transporte no Replay Theater; ambos retornam `bool` para prioridade de foco/ESC.
- **`crates/kairos-app/src/ui_screens.rs`, `mode.rs`, `main.rs` & `locales/{en,pt-BR,es}.toml`:** `PauseAction` unificado via `pause_items_for_context()`, `reset_mode_state`, `handle_overlay_back_if_open`, gate estrito de atalhos `F1`–`F11` e chaves sincronizadas em `[net]`, `[replay]` e `[pause]`.

### Regressão Automatizada
- **`qa_audit::global_dark_theme_unified_pause_mode_isolation_and_shortcut_gating`** (`crates/kairos-app/tests/qa_audit.rs`).

---

## Checkpoint 3 — Blindagem de `kairos-sim` (`FSM`, Arena, Mecânicas & Fuzz 3600f)

### Correções Aplicadas (100% em Ponto Fixo `I48F16` e `BTreeMap`)
- **`crates/kairos-sim/src/state.rs`:** adicionado `wall_splat_used_in_combo: bool` em `Fighter` (inicializado em `false` e incluído em `blake3_hash`).
- **`crates/kairos-sim/src/sim.rs`:**
  - Fallback seguro quando `FighterState::Attack` aponta para `move_id` ausente em `moves.get(...)` (retorna para `Idle`/`Airborne` sem travar estado).
  - Limite máximo de **1 Wall-Splat / Bounce por combo** via `wall_splat_used_in_combo` (resetado ao encerrar `Hitstun`/`Knockdown` ou iniciar novo round/rematch).
  - **Back-Hit (`dot < -0.25`)** ignora `can_block` e `perfect_parry` frontais, impedindo defesa por trás.
  - Piso de gravidade aérea efetiva (`eff_grav >= 0.002`) em `step_air_gravity_only` para evitar flutuação infinita em baixa gravidade/scaling.
  - Clamping rígido nas atualizações de `kairos_meter` e `stamina`.

### Regressões & Fuzz Automatizados
- `qa_audit::fsm_recovery_all_states_never_softlock`
- `qa_audit::arena_containment_and_pushbox_separation_across_all_three_arenas`
- `qa_audit::combat_mechanics_back_hit_wall_splat_max_one_and_kairos_resource_bounds`
- `qa_audit::extended_fuzz_3600_frames_all_four_fighters_deterministic`

---

## Checkpoint 4 — Câmera, Áudio/Assets, Responsividade, i18n, Rede, Launcher & Site

- **Câmera (`crates/kairos-render/src/camera.rs`):** adicionado `camera::tests::broadcast_and_free_orbit_always_frame_fighters_above_floor`, confirmando `eye.y >= 0.60` e matrizes `view_proj` finitas mesmo em extremos de posição.
- **Assets 3D, Áudio & Layouts Responsivos (`qa_audit::assets_audio_i18n_and_responsive_screens_audit`):**
  - Valida carregamento via `SkinnedModelAsset::load_from_glb` dos 4 `.glb` base (`kuro`, `kaze`, `tetsuo`, `vex`).
  - Valida resolução via `ModVfs::resolve_audio_bytes` de todos os 17 slugs de `sfx.toml` e das faixas `menu`, `fighter_select`, `battle`, `victory`, `battle_playlist` e `arena_overrides` em `soundtrack.toml`.
  - Renderiza `MainMenu`, `CharacterSelect`, `InMatch` (Pause + Vitória) e `Settings` em **`1024x600`**, **`1280x720`** e **`1920x1080`** sem panics ou vazamento de layout.
- **i18n & Launcher (`locales/{en,pt-BR,es}.toml`, `launcher/src/i18n.ts`, `launcher/src/main.ts`):**
  - `locales/{en,pt-BR,es}.toml`: **525 chaves idênticas** em cada idioma (`0` ausentes, `0` extras).
  - `launcher/src/i18n.ts`: **150 chaves idênticas** em cada idioma (`0` ausentes, `0` extras); corrigida string inicial `"Ready to play"` em `launcher/src/main.ts` para usar `getDict("en").labels.ready`.
- **Rede/Signaling (`kairos-net`, `kairos-signal`) & Site (`site/`):**
  - Testes de loopback WebRTC, Espectador 300f, handshake lógica vs cosmética, persistência local JSON fallback e compatibilidade Supabase validados.
  - Site validado com `tsc --noEmit` e builds SSG duplos (`NEXT_PUBLIC_BASE_PATH=""` e `"/Kairos"`) gerando **`46/46`** rotas estáticas.

---

## Checkpoint 5 — Evidências Finais Medidas

| Portão / Verificação | Resultado Medido |
| :--- | :--- |
| `cargo test -j 2 --workspace` | **164 passaram**, 0 falhas, 0 ignorados, **0 warnings** (`kairos-app`: 66, `kairos-math`: 9, `kairos-mod`: 25, `kairos-net`: 13, `kairos-render`: 15, `kairos-signal`: 6, `kairos-sim`: 30) |
| `cargo test -j 2 --manifest-path launcher/src-tauri/Cargo.toml` | **3/3 passaram**, 0 falhas, **0 warnings** (`kairos-launcher`) |
| Determinismo Headless 2× (`--headless-check 1200 --fuzz --seed 424242 --lang pt-BR`) | Hash BLAKE3 idêntico nos 2 runs: `7ec9f6acd92cac87056fef8106c863d4573b86bd50528dc4906fc02476f593fe` (`rollbacks=1195`, `unique_events=155`) |
| Varredura Anti-Float/Determinismo (`kairos-math` + `kairos-sim`) | **0 violações** (`f32`/`f64`, `std::time`, `HashMap`, `HashSet`, `rand::`) |
| Paridade i18n Engine + Launcher | `locales/*.toml`: **525/525/525**; `launcher/src/i18n.ts`: **150/150/150** |
| Launcher Frontend (`npm --prefix launcher run build`) | `tsc --noEmit` + Vite build sem erros (`407ms`, bundle `70.14 kB`) |
| Site Next.js (`typecheck` + dual `next build`) | `0` erros TypeScript; **`46/46`** rotas estáticas tanto em `/` quanto em `/Kairos` |
