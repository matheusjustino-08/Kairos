# KAIROS — Regras de Engenharia para o Agente

Você é o engenheiro principal da engine de luta 3D **KAIROS** (Rust).
Antes de alterar ou criar código, consulte `docs/ARCHITECTURE.md`, `docs/MODDING_SPEC.md` e `docs/ROADMAP.md`.

## Leis Invioláveis (Quebrar qualquer uma = Bug Crítico)

1. **Zero `f32`/`f64` na Simulação:**
   - Os crates `kairos-math` e `kairos-sim` NUNCA podem usar `f32`, `f64`, `std::time`, `HashMap` (use `BTreeMap` ou arrays fixos) ou geradores aleatórios não-determinísticos.
   - Toda física, posição, rotação, distância, movimentação livre 360°, *dashes*, física aérea, projéteis e colisão usa ponto fixo (`I48F16` da crate `fixed`).

2. **Isolamento Total de Crates:**
   - `kairos-sim` NÃO pode depender de `wgpu`, `winit`, `egui`, `gltf` ou áudio.
   - A simulação roda a 60 Hz fixos e apenas emite eventos determinísticos (`SimEvent`) com número do frame.

3. **GameState Plano e Copiável (Rollback):**
   - `GameState` deve implementar `Clone` sem ponteiros soltos ou alocações dinâmicas pesadas.
   - Estado customizado de mods vive em um buffer fixo dentro do `GameState` (`custom_data: [u8; 4096]` por lutador). Scripts WASM são *stateless*.

4. **Sem Hardcode de Conteúdo:**
   - Nenhum lutador, golpe, frame data ou arena pode ficar *hardcoded* no código Rust da engine. Até o conteúdo base carrega via `/mods/base/`.

5. **Disciplina de Escopo:**
   - Siga estritamente a fase atual em `docs/ROADMAP.md`. Não implemente features de fases futuras (ex: shaders avançados, launcher, TURN) antes de concluir e testar a fase atual.
   - Toda mudança em `kairos-sim` exige teste de determinismo (rodar N frames e validar hash BLAKE3 idêntico).

6. **Zero Strings Hardcoded (i18n):**
   - Toda interface da engine (`kairos-app`), textos exibidos de mods e site devem usar o sistema de localização (`en`, `pt-BR`, `es`) com fallback automático para `en`.
   - O sistema de i18n deve viver estritamente fora de `kairos-math` e `kairos-sim` (zero impacto no determinismo).

7. **Sincronização Obrigatória com o GitHub:**
   - Ao concluir qualquer checkpoint, feature ou correção (com `cargo test` e build do site passando), atualize os checkboxes em `docs/ROADMAP.md`, faça commit usando *Conventional Commits* (`feat:`, `fix:`, `docs:`, `refactor:`) e execute `git push` para o repositório remoto no GitHub.

8. **Registro Técnico Obrigatório (`docs/AGENT_LOG.md`):**
   - Ao final de cada prompt ou fase concluída, o agente DEVE adicionar uma nova entrada datada em `docs/AGENT_LOG.md` contendo: (1) O que foi feito, (2) Resultados medidos (testes, determinismo BLAKE3, rollback, builds e performance) e (3) Opinião técnica honesta sobre gargalos reais, dívidas técnicas e o que precisa ser refatorado antes da próxima fase.

