# KAIROS — Arquitetura Técnica

## Cargo Workspace
```text
crates/
├── kairos-math/     # Ponto fixo (Fix = I48F16), Vec2Fix, Vec3Fix, Capsule3D, LUT sin/cos
├── kairos-sim/      # 60Hz determinístico: GameState plano, InputBuffer SOCD, Arena Fighter 360°, tabela MoveTrigger, SimScriptHost
├── kairos-mod/      # ModVfs em camadas (patching granular), runtime wasmi stateless + fuel metering, Asset Baker (.glb -> I48F16), profile.toml, visuals.toml, notify
├── kairos-render/   # wgpu, .glb skinning GPU (Cel-Shading + contornos Toon + post-FX), câmera behind-the-shoulder suavizada + Bayer dithering, VFX 3D, gizmos wireframe
├── kairos-net/      # matchbox_socket (WebRTC P2P), handshake BLAKE3 (Logic Mods), GGRS P2P, ping/jitter, Replays .krep e Desync Report
├── kairos-signal/   # Servidor de sinalização axum + WebSockets (salas de 6 caracteres + limpeza automática)
└── kairos-app/      # Binário principal modular (egui_bridge, settings, input_router KBM/Gamepad, mode, ui_screens, ui_theme, ui_widgets, editor, training, replay_ui, net_ui)
```

## Núcleo de Combate 3D Arena Fighter (`kairos-sim`)
- **Movimentação Livre 360° & Lock-On Dinâmico:**
  - Base direcional determinística calculada por lutador em ponto fixo (`lock_dir = normalize_xz(oponente - eu)`, `lock_right = (-lock_dir.z, 0, lock_dir.x)`).
  - Corrida livre 360° no plano XZ, pulo e combate aéreo com gravidade e *air drift* determinísticos em `I48F16`.
  - No início de golpes e *dashes*, o lutador alinha para o oponente; o *tracking* é limitado a `tracking_frames` configurável para permitir esquiva lateral real com *timing* (sem *tracking* magnético quebrado).
- **Snap-Step, Magnetismo & Lunge por Golpe:**
  - *Dash* direcional (*Snap-Step*) seco e explosivo de **12–16 frames** (configurável por lutador) com curva de velocidade em duas fases em `I48F16` e parada limpa (sem patinar).
  - *Per-Hit Lunge* e magnetismo automático dentro do raio de engajamento em cada ataque (incluindo Hit 1 → Hit 2 → Hit 3) para impedir socos no vazio por diferença milimétrica.
- **Postura (*Stagger*), Perfect Parry & Kairós Cancel Universal:**
  - **Postura & Perfect Parry (5 frames):** Defender nos primeiros **5 frames** do impacto executa `SimEventKind::PerfectParry` (zero dano/chip/postura/pushback, `+35` barra Kairós e vantagem clara de punição); defesas tardias acumulam `posture` até `GuardBreak`.
  - **Kairós Cancel (`RawInput::KAIROS_CANCEL`, `Q`):** Cancela qualquer ataque em curso em modo Ofensivo (custo `50`, *reset* de combo com avanço), Defensivo (*Guard Push* em `Blockstun`/`Hitstun`, custo `50`), ou Neutro (*Snap-Step* rápido, custo `25`), emitindo `SimEventKind::KairosCancel`.
  - **Esquiva / Substituição (`Dodge`):** Janela curta de invulnerabilidade (`dodge_invuln_frames`) com recuperação punível; também permite *Substitution Escape* em *hitstun* mediante alto custo de `stamina`.
- **Projéteis 3D, Triggers Declarativos & Colisões Determinísticas:**
  - Array fixo no `GameState` (`projectiles: [Projectile; 8]`, zero alocações dinâmicas), com detecção contínua *swept capsule* vs. hurtbox, choque entre projéteis e contenção na `Arena2D`.
  - **Tabela Declarativa de Gatilhos (`FighterMoveSet` / `MoveTrigger`):** Mapeia botões (`Light`, `Projectile`, `GuardBreak`) + contexto (`Any`, `Ground`, `Air`, `Dash`, `Combo`) com prioridade por lutador sem índices fixos na simulação.
  - **Hooks WASM Stateless (`SimScriptHost`):** `kairos-sim` permanece isolado de `wasmi` e despacha `SimHook::{OnTick, OnMoveStart, OnHit}` para o host externo, que sincroniza `custom_data: [u8; 4096]` a cada chamada.
  - **Pushbox / Hitbox / Hurtbox:** Cápsulas 3D (`a: Vec3Fix, b: Vec3Fix, radius: Fix`) em ponto fixo.
- **Arena Lógica & Loop de Partida Determinístico:** Polígono 2D convexo em ponto fixo com propriedades por aresta (`wall_splat`, `ring_out`, `wall_break`) e transferência de *pushback* na parede. O estado `GameState` gerencia `RoundPhase::{Intro, Fighting, Ko, MatchOver}`, regras *Best-of-3* (`MatchRules::standard_bo3` / `training` / `sandbox`), relógio regressivo (`5940` frames = 99s), retenção de 25% do medidor Kairós entre rounds, contagem de combos/*parries* (`FighterMatchStats`) e o controlador de CPU determinístico `CpuController` (`ai.rs`, FSM `Approach`/`Footsies`/`Offense`/`Defense` 100% em `I48F16` + SplitMix64).
- **Input Buffer:** Ring-buffer de 60 frames com 6 frames de tolerância e *SOCD Cleaning* (opostos = neutro).

## Arena 3D Swiss Brutalist, Câmera Local & Anti-Cheat Visual (`kairos-render`)
- Cada cliente local renderiza a câmera **atrás do ombro do seu próprio lutador** (P1 atrás do P1; P2 atrás do P2), enquadrando o oponente à frente com suavização temporal e *dithering* ordenado Bayer 4×4 próximo à lente.
- **Arena Procedural & Sombras de Contato (`arena.rs` + `arena_shader.wgsl`):** O piso arquitetônico em concreto escuro com malha métrica (`1m`/`3m`), anéis de alcance (`3m`/`6m`/`9m`), avental de horizonte, meios-fios e pilares de canto tintados por `EdgeProp` (com dither Bayer) e névoa de profundidade é triangulado direto de `cfg.arena`; sombras de contato em `y = 0.012` escalam e atenuam continuamente conforme `fighter.pos.y`.
- **Pipeline de Personagens `.glb` (`skinned.rs` + `skin_shader.wgsl`):** Suporta cores de vértice / texturas PNG em paleta embutida, acoplamento de acessórios rígidos ao osso ancestral (`attachments`) e normalização de altura/orientação (`target_height` / `yaw_offset_deg` em `anim_map.toml`), além de zoom dramático de KO (`ko_dramatic_timer`) e *Impact Frames*.
- O jogador envia comandos relativos ao próprio `lock_dir/lock_right`, garantindo controle intuitivo para ambos os clientes sem afetar o determinismo do `GameState`.
- No modo online (`online_visual_lock = true`), sobreposições de debug (*hitboxes*, *hurtboxes*, *pushbox*, editor e *frame data* ao vivo) são travadas como desligadas no código.

## Rede, Salas Arcade, TURN, Espectador & Replays (`kairos-net` + `kairos-signal`)
- **Logic Mods vs. Cosmetic Mods:** O *handshake* BLAKE3 anterior à sessão `GGRS` inclui exclusivamente **Logic Mods** ordenados por prioridade (ignorando mods `cosmetic` e arquivos de idioma `locales/`). Divergência de hash dispara o modal de download automático em sandbox (`mods/downloaded/`) antes de entrar na sala.
- **ICE / TURN Fallback (`coturn`):** Configurável via `settings.toml` (`[network]`) e variáveis `KAIROS_TURN_URLS`/`KAIROS_TURN_USER`/`KAIROS_TURN_PASS` com fallback automático para `deploy/coturn.conf.example`.
- **Salas de Fliperama (8–16 jogadores):** `ArcadeLobbyState` em `kairos-signal` e `kairos-net` organiza fila *Winner-Stays*, próxima dupla, latência e lista de espectadores com rotação determinística.
- **Modo Espectador Determinístico (`SpectatorSession`):** Recebe entradas confirmadas `[u16; 2]` em fluxo contínuo, reconstrói o `GameState` a 60 Hz com hash BLAKE3 idêntico ao dos jogadores (validado em teste E2E de 300 frames) e oferece câmera `CameraMode::Broadcast` com atalhos `1`/`2`/`3`/`Esc`.
- **Replays `.krep` (`postcard`):** Armazenam `engine_version`, `mod_api_version`, `seed`, lista/hashes BLAKE3 de Logic Mods e inputs por frame `[u16; 2]`.
- **Replay Takeover & Desync Report:** Reproduz o match determinístico com pausa, `-1f`/`+1f`, troca de câmera (`P1`, `P2`, `Free`), tomada de controle instantânea em qualquer frame (com retorno em 1 botão) e exportação em `reports/desync_<timestamp>/`.

## Launcher Tauri v2, Hub de Mods R2 & Protocolo `kairos://` (`launcher/` + `site/`)
- **`validate-mod` & Pacotes `.kpack`:** Valida `manifest.toml`, `mod_api = 1`, orçamento de `<= 30.000` triângulos por `.glb`, proteção anti *zip-slip* e emite o digest `logic_blake3` canônico consumido por `site/public/mods-index.json` e `site/src/lib/r2.ts`.
- **Launcher (`launcher/` + `launcher/src-tauri/`):** Gerencia perfis de modpack (`mods/profiles/*.toml`) com cálculo BLAKE3 ao vivo, dispara `kairos-app --profile <nome> --lang <idioma> [--uri <kairos://...>]`, integra `import-fighter`, consome o Mod Hub e verifica `latest.json`.

## Internacionalização (`i18n`) & Presença Web (`site/`)
- **Engine (`kairos-app`):** Catálogos externos em `/locales/{en,pt-BR,es}.toml` com fallback para `en`. Estritamente fora de `kairos-math` e `kairos-sim`.
- **Mods (`kairos-mod`):** `locales/{en,pt-BR,es}.toml` opcionais por mod em `BTreeMap`.
- **Site v1 (`site/`):** **Next.js (App Router) + TypeScript (`strict: true`) + Tailwind CSS + GSAP + Lenis** com `output: 'export'` (`site/out/`), devlog em Markdown e i18n tipado.
