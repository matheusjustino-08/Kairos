# KAIROS — Especificação de Ultra-Modabilidade

## 3 Camadas de Modding
1. **Camada 1 — Dados & Editor In-Game (TOML):** Resolve 85% dos casos para Arena Fighter 3D competitivo: status de movimentação livre 360°, gravidade e *air drift*, *stamina* de *dash* e substituição, *guard gauge*, *frame data*, cancelamentos de *dash*, janelas de *tracking*, cápsulas 3D de hitbox/hurtbox, projéteis 3D padrão e layout de arena.
2. **Camada 2 — Scripting Leve / DSL de Eventos:** Comportamentos dinâmicos sem compilação externa, com *hot-reload* instantâneo via `notify`.
3. **Camada 3 — WebAssembly (`wasmi`):** *Total conversions*, mecânicas complexas e IA customizada.
   - **Stateless:** Lê/escreve apenas no slice `custom_data` do `GameState`.
   - **Fuel Metering:** Teto rígido de instruções por frame para impedir travamentos (DoS).

## Logic Mods vs. Cosmetic Mods (Online Handshake BLAKE3)
- **`type = "logic"`:** Altera simulação (`stats.toml`, `arena.toml`, `moves/*.toml`, `baked_motion.bin`, `scripts/*.wasm`). Entra obrigatoriamente no hash BLAKE3 verificado entre P1 e P2 antes da partida P2P.
- **`type = "cosmetic"`:** Altera apenas áudio, texturas ou visuais compatíveis de cliente. É ignorado no hash do handshake BLAKE3 para permitir customização visual online sem causar dessincronização ou incompatibilidade falsa.
- **Traduções (`locales/*.toml`):** Ignoradas no handshake BLAKE3 para que jogadores em idiomas diferentes joguem juntos normalmente.

## Anatomia de um Mod
```text
mods/<id_do_mod>/
├── manifest.toml        # id, version, mod_api = 1, dependencies, priority, type (logic|cosmetic)
├── model.glb            # Malha 3D, esqueleto, texturas PBR, animações (idle, run, jump, dash, guard, dodge, ataques...)
├── baked_motion.bin     # Gerado pelo Asset Baker: Root Motion em ponto fixo I48F16 (60Hz)
├── stats.toml           # Vida, stamina, guard gauge, corrida 360°, pulo, gravidade, dash, esquiva, pushbox/hurtbox
├── arena.toml           # Polígono 2D convexo, spawns e propriedades de aresta
├── locales/*.toml       # Opcional: en.toml, pt-BR.toml, es.toml (nomes e descrições)
├── moves/*.toml         # Frame data, kind (Melee|Projectile), air_ok, tracking_frames, cápsulas 3D, cancelamentos, projétil
└── scripts/*.wasm       # Opcional (Fase 3)
```

## Asset Baker & Orçamento de GPU
- Ao importar `.glb`, o Baker extrai *Root Motion* a 60 Hz para ponto fixo `I48F16` (`baked_motion.bin`), garantindo determinismo absoluto entre máquinas e sistemas operacionais.
- **Resource Budgets:** Aviso explícito no Baker e no Editor para malhas acima de 30.000 triângulos e limite configurável de ossos para sustentar 60 FPS estáveis no online.

## VFS & Patching
- Mods carregam em ordem de prioridade (`(priority, id)`). Na Fase 3, um mod pode sobrescrever apenas 1 golpe ou 1 arquivo de outro mod sem duplicar o lutador inteiro.
