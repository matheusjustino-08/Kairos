# KAIROS — Especificação de Ultra-Modabilidade

## 3 Camadas de Modding
1. **Camada 1 — Dados & Editor In-Game (TOML):** Resolve 85% dos casos para Arena Fighter 3D competitivo: status de movimentação livre 360°, gravidade e *air drift*, *stamina* de *dash* e substituição, *guard gauge*, *frame data*, cancelamentos de *dash*, janelas de *tracking*, cápsulas 3D de hitbox/hurtbox, projéteis 3D padrão e layout de arena.
2. **Camada 2 — Gatilhos Declarativos (`triggers.toml`) & VFS em Camadas:** Mapeamento declarativo de botões (`Light`, `Projectile`, `GuardBreak`) e contextos (`Ground`, `Air`, `Dash`, `Combo`, `Any`) por prioridade, além de patching granular TOML sem duplicar lutadores.
3. **Camada 3 — WebAssembly (`wasmi`):** *Total conversions*, mecânicas complexas e IA customizada.
   - **Stateless:** Lê/escreve apenas no slice `custom_data: [u8; 4096]` do `GameState` via memória linear (offset `0`), com host functions em ponto fixo `I48F16` (`i64` bits).
   - **Fuel Metering:** Teto rígido de instruções por hook (`DEFAULT_FUEL_PER_HOOK = 50_000`) para impedir travamentos (DoS), abortando loops infinitos sem *panic* na engine.

## Logic Mods vs. Cosmetic Mods (Online Handshake BLAKE3)
- **`type = "logic"`:** Altera simulação (`stats.toml`, `arena.toml`, `moves/*.toml`, `baked_motion.bin`, `scripts/*.wasm`). Entra obrigatoriamente no hash BLAKE3 verificado entre P1 e P2 antes da partida P2P.
- **`type = "cosmetic"`:** Altera apenas áudio, texturas ou visuais compatíveis de cliente. É ignorado no hash do handshake BLAKE3 para permitir customização visual online sem causar dessincronização ou incompatibilidade falsa.
- **Traduções, Apresentação e Configurações Visuais/Locais (`locales/*.toml`, `profile.toml`, `visuals.toml`, `anim_map.toml`, `settings.toml`, `controls.toml`):** Ignorados no handshake BLAKE3 para que jogadores em idiomas diferentes joguem juntos normalmente e personalizações visuais/controles/shaders/aliases (`archetype`, `accent_color`, `cel_bands`, `filter_preset`, `model.glb`, sensibilidade de mouse) não afetem o determinismo nem o rollback (o Root Motion lógico validado entra via `baked_motion.bin`).

## Anatomia de um Mod
```text
mods/<id_do_mod>/
├── manifest.toml                 # id, version, mod_api = 1, dependencies, priority, type (logic|cosmetic)
├── arena.toml                    # Polígono 2D convexo, spawns e propriedades de aresta (wall_splat|ring_out|wall_break)
├── visuals.toml                  # Opcional: contorno Toon, Cel-Shading (bandas/rim/sombra) e filter_preset — cliente
├── locales/*.toml                # Opcional: en.toml, pt-BR.toml, es.toml (nomes, títulos, bios e descrições)
├── CREDITS.md                    # Créditos de assets terceiros (ex: KayKit CC0 no /mods/base/)
├── fighters/<fighter_id>/        # Layout multi-lutador (ou raiz para mods single-fighter como /mods/template/)
│   ├── stats.toml                # Vida, stamina, guard gauge, corrida 360°, pulo, gravidade, dash, esquiva, cápsulas
│   ├── profile.toml              # Opcional: archetype, accent_color, portrait, ratings (1..=5) — somente UI
│   ├── anim_map.toml             # Opcional: aliases, target_height, yaw_offset_deg, attachments — cosmético/rotação
│   ├── locales/*.toml            # Opcional por lutador: [fighter] (name, title, bio) + [moves.<id>] (name, description)
│   ├── triggers.toml             # Tabela declarativa de gatilhos (button, context, move_id, from_move, priority)
│   ├── model.glb                 # Malha 3D, esqueleto, texturas PBR, animações
│   ├── baked_motion.bin          # Gerado pelo Asset Baker: Root Motion em ponto fixo I48F16 (60Hz)
│   └── moves/*.toml              # Frame data, kind (Melee|Projectile), air_ok, tracking_frames, cápsulas 3D, projétil
└── scripts/*.wasm | *.wat        # Opcional: hooks stateless (on_tick, on_move_start, on_hit)
```

## Asset Baker, Pipeline 1-Comando (`import-fighter`) & Orçamento de GPU
- **Pipeline 1-Comando & Assistente Interativo:** Execute sem argumentos (`cargo run -p kairos-mod --bin import-fighter`) para abrir o assistente interativo no terminal (en/pt-BR/es, aceita arrastar-e-soltar com aspas/`& `, auto-detecta Blender 4.x no Windows, copia `mods/template` quando o lutador é novo e pausa no ENTER) ou via flags CLI: `cargo run -p kairos-mod --bin import-fighter -- --fighter <id> --input <arquivo.fbx|.glb> [--anims <pasta_fbx>]`. Arquivos `.fbx` (ou pastas Mixamo `--anims`) disparam automaticamente `tools/mixamo_to_glb.py` via Blender *headless* (normalizando ~1,75m, pés em `Y=0`, frente em `+X`, empacotando animações em *NLA Tracks* e decimando acima de 30.000 triângulos mantendo o *skinning*).
- **Mapeamento Inteligente & Fallback:** O Baker e `kairos-render` resolvem aliases Mixamo/Quaternius/KayKit (`Standing Idle` → `idle`, `Running` → `run`, `Punch`/`Jab` → `jab`, `Block` → `guard`, `Hit Reaction` → `hitstun`, etc.) e `anim_map.toml`, fazendo fallback limpo para a família mais próxima / `idle` nas 24 faixas sem *panic*.
- Ao importar `.glb`, o Baker extrai *Root Motion* a 60 Hz para ponto fixo `I48F16` (`baked_motion.bin`), garantindo determinismo absoluto entre máquinas e sistemas operacionais.
- **Resource Budgets:** Aviso explícito no Baker e no Editor para malhas acima de 30.000 triângulos e limite configurável de ossos para sustentar 60 FPS estáveis no online.

## VFS, Patching Granular, Validação (`validate-mod`), Sandbox & Documentação (`mdBook`)
- Mods carregam em ordem de prioridade `(priority, id)` via `ModVfs` após validar `mod_api = 1` e dependências (com detecção de ciclos e erros estruturados mapeados para chaves i18n).
- Tabelas TOML são mescladas recursivamente entre camadas: um mod de balanceamento pode sobrescrever apenas 1 golpe (`fighters/kuro/moves/jab.toml`) ou 1 propriedade (`damage = 70`) sem duplicar o lutador inteiro.
- **Validação & Segurança (`validate-mod` + `downloader.rs`):** Execute `cargo run -j 2 -p kairos-mod --bin validate-mod -- <pasta_ou_kpack> --json` para auditar `mod_api = 1`, `<= 30.000` triângulos, proteção anti *zip-slip* (travessia `..`, caminhos absolutos) e gerar os hashes BLAKE3 lógico e do pacote. Downloads no Lobby ou Launcher verificam BLAKE3 antes de extrair para `mods/downloaded/<mod_id>/`.
- **Perfis & Protocolo `kairos://`:** Perfis salvos em `mods/profiles/*.toml` são selecionados via `--profile <nome>` ou pelo **Launcher Tauri v2**; links `kairos://join/<SALA>` e `kairos://mod/<MOD_ID>` permitem entrada direta em salas e instalação verificada de mods.
- Guia completo de modding disponível em `docs/book/` e lutador de referência comentado em `mods/template/`.
