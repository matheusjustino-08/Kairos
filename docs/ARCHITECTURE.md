# KAIROS — Arquitetura Técnica

## Cargo Workspace
```text
crates/
├── kairos-math/     # Ponto fixo (Fix = I48F16), Vec3Fix, Capsule3D, LUT sin/cos
├── kairos-sim/      # 60Hz: GameState, InputBuffer (SOCD), Máquina de Estados, Colisão, Arena 2D
├── kairos-mod/      # VFS em camadas, parser TOML, Asset Baker (.glb -> ponto fixo), wasmi + fuel
├── kairos-render/   # wgpu, carregamento .glb, skinning, câmera orbital, dithering de parede, DRS
├── kairos-net/      # GGRS, matchbox_socket, handshake BLAKE3, gravação de Replays
└── kairos-app/      # Binário principal, winit, gilrs, egui (Editor In-Game + Modo Treino)
```

## Núcleo de Combate 3D (`kairos-sim`)
- **Eixo Orbital Dinâmico:** Vetor `forward` normalizado de P1 para P2 no plano XZ.
  - Frente/Trás move em `forward`.
  - *Sidestep* move no vetor perpendicular `right = (-forward.z, 0, forward.x)`.
  - **Tracking:** No neutro, o lutador encara o oponente. No *Startup* de um golpe, a rotação trava (permitindo *sidestep*), exceto golpes com `homing = true`.
- **Colisões Determinísticas:**
  - **Pushbox:** Cilindro/cápsula vertical por lutador.
  - **Hitbox / Hurtbox:** Cápsulas 3D (`a: Vec3Fix, b: Vec3Fix, radius: Fix`).
  - **Alturas & Crush:** Propriedades explícitas (`High`, `Mid`, `Low`, `SpecialMid`) + flags `high_crush` e `low_crush`.
- **Arena Lógica:** Polígono 2D convexo em ponto fixo com propriedades por aresta (`wall_splat`, `ring_out`, `wall_break`). Transferência de *pushback* na parede.
- **Input Buffer:** Ring-buffer de 60 frames com 5–8 frames de tolerância e *SOCD Cleaning* (opostos = neutro).

## Anti-Duplicação de Áudio/VFX (Rollback)
- `kairos-sim` grava `SimEvent { frame, kind, pos }` no `GameState`.
- `kairos-app` mantém histórico curto de eventos já reproduzidos e cancela/ignora eventos repetidos durante re-simulações de *rollback*.

## Rede & Replays (`kairos-net`)
- **Logic Mods vs. Cosmetic Mods:** Apenas *Logic Mods* entram no hash BLAKE3 do *handshake* online. Overlays de debug/hitboxes são travados como desligados no online.
- **Replays:** Gravados automaticamente (seed + hashes dos mods + inputs por frame). Suporta *Replay Takeover* (assumir o controle em qualquer frame) e exportação de *Desync Report*.

## Internacionalização (`i18n`) & Presença Web (`site/`)
- **Engine (`kairos-app`):** Catálogos externos em `/locales/{en,pt-BR,es}.toml` com fallback automático para `en`. Toda localização fica estritamente fora de `kairos-math` e `kairos-sim` (zero impacto no `GameState` e no hash BLAKE3).
- **Mods (`kairos-mod`):** Cada mod pode fornecer `locales/{en,pt-BR,es}.toml` opcionais para traduzir nomes e descrições de mod, lutadores, arenas e golpes em `BTreeMap`, sem afetar a simulação.
- **Site v1 (`site/`):** Gerador estático zero-dependência baseado em Markdown (`site/content/devlog/*.md`) e JSONs (`site/locales/{en,pt-BR,es}.json`), emitindo `site/dist/` (rotas `/`, `/en/`, `/pt-BR/`, `/es/`) pronto para Cloudflare Pages / Vercel.
