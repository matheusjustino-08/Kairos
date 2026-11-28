# KAIROS — Especificação de Ultra-Modabilidade

## 3 Camadas de Modding
1. **Camada 1 — Dados & Editor In-Game (TOML):** Resolve 85% dos casos (status, golpes, frame data, cancelamentos, cápsulas de hitbox, *homing*, *armor*, projéteis padrão, regras da partida, layout declarativo de HUD).
2. **Camada 2 — Scripting Leve / DSL de Eventos:** Comportamentos dinâmicos sem compilação externa, com *hot-reload* instantâneo via `notify`.
3. **Camada 3 — WebAssembly (`wasmi`):** *Total conversions*, mecânicas complexas e IA customizada.
   - **Stateless:** Lê/escreve apenas no slice `custom_data` do `GameState`.
   - **Fuel Metering:** Teto rígido de instruções por frame para impedir travamentos (DoS).

## Anatomia de um Mod
```text
mods/<id_do_mod>/
├── manifest.toml        # id, version, mod_api = 1, dependencies, priority, type (logic|cosmetic)
├── model.glb            # Malha 3D, esqueleto, texturas PBR, animações
├── baked_motion.bin     # Gerado pelo Asset Baker: Root Motion e ossos em ponto fixo (60Hz)
├── stats.toml           # Vida, velocidades, pushbox
├── arena.toml           # Polígono 2D convexo, spawns e propriedades de aresta
├── locales/*.toml       # Opcional: en.toml, pt-BR.toml, es.toml (nomes e descrições)
├── moves/*.toml         # Frame data, alturas, cápsulas 3D, cancel windows
└── scripts/*.wasm       # Opcional
```

## Asset Baker & Orçamento de GPU
- Ao importar `.glb`, o Baker extrai *Root Motion* a 60 Hz para ponto fixo (garantindo determinismo).
- **Resource Budgets:** Aviso/limite para malhas acima de 30k triângulos, limite de ossos e compressão automática de texturas para nunca derrubar o jogo abaixo de 60 FPS no online.

## VFS & Patching
- Mods carregam em ordem de prioridade. Um mod pode sobrescrever apenas 1 golpe ou 1 arquivo de outro mod sem duplicar o lutador inteiro.
