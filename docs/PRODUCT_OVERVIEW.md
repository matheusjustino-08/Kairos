# KAIROS — Visão Geral do Ecossistema, Como Funciona e Estado Atual do Produto

Este documento explica em alto nível **como o KAIROS funciona de ponta a ponta**, o que **já opera hoje como produto completo** e o que **ainda não funciona ou depende de configuração/publicação externa**.

---

## 1. O que é o KAIROS (em 1 minuto)

O KAIROS não é apenas um executável de luta 3D: ele foi estruturado como um **ecossistema integrado em 4 peças** que compartilham o mesmo Design System ([`design/tokens.json`](../design/tokens.json)) e a mesma regra de **determinismo absoluto em ponto fixo (`I48F16`)**:

1. **Site Oficial & Hub de Mods ([`site/`](../site)):** vitrine comercial estática (Next.js) com apresentação dos lutadores, página `/download` (detecção Windows/Linux + guia + aviso SmartScreen), catálogo `/mods` (com versionamento, dependências e formulários de envio/DMCA), página técnica `/engine` e suporte trilingue (`pt-BR`, `en`, `es`).
2. **Launcher Desktop & Mod Studio ([`launcher/`](../launcher)):** aplicativo em **Tauri v2** (TypeScript + backend Rust) que gerencia perfis de mods, calcula hashes **BLAKE3** ao vivo, oferece login unificado (ou Modo Convidado em 1 clique), abre o **Mod Studio visual** para criar/empacotar `.kpack` sem usar terminal e inicia o jogo com `--profile`, `--lang` e `--user`.
3. **Jogo / Engine Desktop ([`crates/kairos-app`](../crates/kairos-app) + crates centrais):** o cliente 3D em Rust + `wgpu` + `egui` + `cpal` + `gilrs`. Roda a simulação física e de combate a **60 Hz exatos** sem números de ponto flutuante (`f32`/`f64`) na lógica de luta, carregando personagens, golpes, arenas e regras diretamente de `/mods/base/` e mods externos.
4. **Servidor de Sinalização & Matchmaking ([`crates/kairos-signal`](../crates/kairos-signal)):** serviço leve (`axum` + WebSockets/HTTP) que aproxima jogadores P2P (salas por código de 6 letras), coordena **Salas Arcade (até 16 jogadores)**, pareia lutas no **Quick Play** por compatibilidade de hash BLAKE3 e mantém placar **ELO** e histórico recente em memória.

---

## 2. Como Tudo Funciona por Cima (Fluxo de Ponta a Ponta)

```mermaid
flowchart LR
    Site["Site Oficial & Mod Hub (Next.js)"] -->|Baixa pacote / abre kairos://| Launcher["KAIROS Launcher (Tauri v2)"]
    Creator["Criador de Mods (.glb / .wav / .ogg)"] -->|Mod Studio visual ou import-fighter CLI| Kpack[".kpack + Hash BLAKE3"]
    Kpack -->|Instala em mods/ e perfil| Launcher
    Launcher -->|"Inicia (--profile --lang --user)"| Game["KAIROS Jogo Desktop (60Hz I48F16 + wgpu)"]
    Game <-->|"Matchmaking / Salas / Quick Play / ELO"| Signal["kairos-signal (WebSocket + HTTP)"]
    Game <-->|"Rollback P2P 60Hz (GGRS + WebRTC)"| Peer["Oponente P2P / Espectadores"]
```

### A regra de ouro: Lógica vs. Cosmético (Hash BLAKE3)

Para permitir mods livres sem quebrar partidas online, a engine divide tudo em duas caixas separadas:

- **Mods de Lógica (`type = "logic"`):** stats, hitboxes, *frame data*, polígonos de arena, regras (`rules.toml`) e scripts `wasmi` *stateless*. Qualquer byte alterado muda o **hash BLAKE3 de lógica**. Dois jogadores só lutam online se tiverem exatamente o mesmo hash (ou se o cliente baixar os mods obrigatórios da sala automaticamente em sandbox).
- **Mods Cosméticos:** modelos 3D (`.glb`), animações (`anim_map.toml`), shaders/cores (`visuals.toml`), trilha sonora (`soundtrack.toml`), efeitos sonoros (`sfx.toml`), VFX (`vfx.toml`), idiomas (`locales/*.toml`), overlays de Debug Pro e replays. Esses arquivos **nunca alteram a simulação nem o hash BLAKE3 de lógica**, garantindo zero *desync*.

---

## 3. O Que JÁ Funciona Hoje Como Produto (100% Operacional Localmente)

Tudo abaixo está implementado no código, compilando sem warnings e coberto por testes automatizados:

### Combate 3D, Elenco & Conteúdo Base (`mods/base/`)
- **Sistema de combate 60 Hz (`I48F16`):** movimentação livre 360°, combos de 3 hits com magnetismo/*lunge*, Defesa com janela de 5 frames para **Perfect Parry**, esquiva **Snap-Step** (máximo 1 *air-dash* por pulo), quebra de guarda + postura (*stagger*), especial assinatura, **Kairós Cancel** universal e sistema anti-combo infinito (*hitstun decay*, *gravity scaling*, *proration* e *knockdown* forçado).
- **4 lutadores jogáveis:** **Kuro** (Versátil/Projétil), **Kaze** (Rushdown ágil), **Tetsuo** (Grappler pesado de curto alcance e alta postura) e **Vex** (Zoner/Aéreo de controle de espaço).
- **3 arenas e 4 presets de regras:** **Octagon Dojo** (padrão), **Sky Platform** (compacta) e **Grand Hall** (ampla), selecionáveis na tela de personagens junto dos presets **Padrão (MD3)**, **1-Hit KO**, **Baixa Gravidade**, **Kairós Infinito** e `rules.toml` de mods.

### Modos de Jogo & Experiência do Jogador
- **Single-player & Sofá:** **Versus CPU** (`Fácil`, `Normal`, `Difícil`), **CPU vs CPU (Modo Assistir)** com câmeras `1/2/3`, **Torneio Eliminatório** de 4 ou 8 lutadores (misturando humanos e CPUs) e **Local Versus** para 2 jogadores.
- **Tutorial Interativo de 2 Minutos:** 5 lições práticas no Menu Principal que avançam automaticamente conforme o jogador executa combo `LMB`, defesa/*Perfect Parry* `RMB`, *Snap-Step* `Shift`, Quebra de Guarda `F` + Especial `E` e *Kairós Cancel* `Q`.
- **Replay Theater (`.krep` v2 / `KRP2`):** grava partidas automaticamente em `replays/`, lista lutas com vencedor e arena, permite pausar, avançar/voltar `-1f`/`+1f`, trocar velocidade (`0.25x`–`2.00x`), pular entre rounds, alternar câmeras, ativar overlays de debug por cima do replay e assumir o controle (**Takeover**) de P1 ou P2 a qualquer instante.
- **Controles & Qualidade de Vida:** Teclado + Mouse totalmente remapeáveis, suporte a **Gamepad** (menus pelo D-Pad/analógico, combate, remapeamento nas Configurações e toggle de vibração/*rumble*), áudio híbrido `.ogg`/`.wav` com fallback procedural, tradução completa (`pt-BR`, `en`, `es`) alternável por `F12` e captura automática de falhas em `logs/crash.log` (como já validado na prática).

### Ferramentas de Criação, Debug Pro & Rede Local
- **Suíte Debug Pro (`F3`) & Modo Treino (`F2`):** toggles individuais de **Hurtboxes** (ciano), **Hitboxes** (vermelho), **Pushboxes** (amarelo), **Projéteis** e **Vetor de Velocidade/Direção**; barra de *frame data* em tempo real de 60 frames; fita lateral com os últimos 15 inputs; métricas de Dano/Proração/Decay; **Frame-Step** (`F5` congela, `F6` avança 1 frame, `F7` câmera lenta) e **Save/Load State** instantâneo (`F8`/`F9`).
- **Editor In-Game (`F1`):** edição ao vivo de golpes, stats e shaders/pós-processamento com *hot-reload*.
- **Launcher + `MOD STUDIO` Visual (Tauri nativo):** perfis de modpack, hash BLAKE3 ao vivo, Modo Convidado com repasse `--user`, criação guiada de mods de **Lutador**, **Arena** ou **Regras (`rules.toml`)** com pré-escuta de áudio e botão que valida e exporta `.kpack` pronto.
- **CLI SDK:** `import-fighter` (pipeline com Blender headless para `.fbx`/`.glb`) e `validate-mod` (verificação estrutural, limite de 30k triângulos e BLAKE3).
- **Online P2P & Matchmaking em Rede:** WebRTC P2P com Rollback (`GGRS`), trava anti-cheat visual online (bloqueia `F1`/`F2`/`F3` durante partidas), salas de 6 caracteres, Arcade Lobbies até 16 jogadores com modo Espectador, **Partida Rápida (Quick Play)** por hash BLAKE3, lista pública de salas, tratamento de W.O. em desconexões, cálculo de ELO e confirmação de ping alto (`> 140 ms`).

---

## 4. O Que NÃO Funciona Hoje (Bloqueios Externos e Limitações Reais)

Esta lista separa com transparência o que depende de configuração/publicação externa do que é limitação atual do produto.

### 4.1. Depende de Publicação ou Configuração Externa

1. **Download do `.zip`/`.tar.gz` no Site retorna `Not Found`:**
   - Os scripts de empacotamento ([`tools/package_release.ps1`](../tools/package_release.ps1) / `.sh`) e o GitHub Actions ([`release.yml`](../.github/workflows/release.yml)) estão implementados, **mas o download público só passa a existir depois que uma tag `v*` concluir com sucesso no GitHub Actions** anexando `kairos-v1.0-windows.zip` e `kairos-v1.0-linux.tar.gz` à aba Releases.
   - Não há assinatura digital (*Code Signing* pago) para Windows: ao baixar no navegador/PC de terceiros, o **Windows SmartScreen** exibirá aviso de editor desconhecido.
   - Os links padrão de **Discord**, **itch.io**, **Ko-fi** e **GitHub Sponsors** em [`site/site.config.json`](../site/site.config.json) são endereços-modelo até que as contas/páginas oficiais reais sejam criadas e configuradas.
2. **Contas em Nuvem (Email/Senha e Google OAuth) & Persistência de ELO:**
   - As telas e o SQL ([`deploy/supabase/schema.sql`](../deploy/supabase/schema.sql)) estão prontos, **mas o login real na nuvem e o botão Google não autenticam** enquanto você não criar o projeto no Supabase, executar o script SQL, configurar o OAuth no Google Cloud Console e definir `NEXT_PUBLIC_SUPABASE_*` / `VITE_SUPABASE_*` no build. Sem isso, Site e Launcher operam em **Modo Convidado Offline**.
   - O **ranking ELO e o histórico de partidas** do `kairos-signal` vivem hoje apenas na **memória RAM** do servidor — se o container reiniciar, o placar zera; ainda não há ponte automática gravando no Postgres do Supabase.
3. **Servidor Online em Produção (`kairos-signal.onrender.com`) & NAT Estrito:**
   - O serviço no Render precisa de **Manual sync** para receber as novas rotas do Prompt 17 (`/lobbies/public`, `/quickplay/*`, `/leaderboard`, `/history`).
   - No plano gratuito do Render, o servidor hiberna após ~15 minutos sem tráfego e leva ~20–40s para responder na primeira conexão.
   - Jogadores atrás de NAT simétrico estrito (ex.: certos roteadores corporativos ou CGNAT 4G) podem falhar no P2P direto enquanto você não subir um servidor **TURN (`coturn`)** externo (template em [`deploy/coturn.conf.example`](../deploy/coturn.conf.example)).
4. **Envio de Mods e Reportar/DMCA pelo Site (`/mods`):**
   - O site é 100% estático (HTML/JS no GitHub Pages). Sem configurar `NEXT_PUBLIC_MOD_SUBMIT_API` e um bucket **Cloudflare R2**, os formulários do `/mods` apenas validam o preenchimento localmente no navegador — **eles não fazem upload real de arquivos `.kpack`** sozinhos (a publicação real hoje usa `deploy/r2/publish_mod.ps1` ou GitHub).

### 4.2. Limitações Atuais de Produto / Código

1. **Arte 3D e Cenários:** **Tetsuo** e **Vex** reutilizam malhas CC0 da família *KayKit* (a diferenciação está em stats, alcance, velocidade e golpes, não em modelos 3D inéditos). Não há sistema de história, dublagem ou expressões faciais, e as 3 arenas são geradas proceduralmente por geometria/shader.
2. **Alcance do `MOD STUDIO` no Launcher:**
   - Quando aberto apenas no navegador via `npm run dev`, o Launcher exibe uma simulação/preview — para ler discos, validar e gravar `exports/<id>.kpack` reais é obrigatório rodar o **binário nativo Tauri**.
   - O criador visual gera o pacote base completo (lutador com golpe inicial `jab`, arena ou `rules.toml`), mas kits com vários golpes encadeados, combos em árvore e lógica customizada `.wat`/`.wasm` ainda exigem edição nos arquivos `.toml` ou no Editor In-Game `F1`.
3. **Gamepad & Vibração em Hardware Real:** os eventos, remapeamento e *rumble* passam nos testes automatizados em software, mas **ainda não foram calibrados em controles físicos reais** (Xbox, DualSense, Arcade Stick).
4. **Instalador & Medição de Ping:** não existe instalador tradicional (`setup.exe` / `.msi`), apenas distribuição em pasta portátil (`.zip` / `.tar.gz`); na lista pública de salas online, o ping mostrado inicialmente é uma estimativa reportada pelo host, não um teste de latência medido antes de conectar.

---

## 5. Resumo Executivo (Status Atual)

| Área | Status | O que precisa para liberar ao público |
|---|---|---|
| **Engine 60Hz, Combate, 4 Lutadores & 3 Arenas** | Pronto (local) | — |
| **Tutorial 2min, Treino, Debug Pro (`F3`), Replays `.krep`** | Pronto (local) | — |
| **Launcher Desktop Tauri & `MOD STUDIO` (`.kpack`)** | Pronto (local) | Testar em hardware real de gamepad/vibração |
| **Site Comercial (`/`, `/download`, `/mods`, `/engine`)** | Pronto (estático) | Ajustar URLs reais de Discord/itch.io/Apoio em `site.config.json` |
| **Online P2P, Quick Play, Salas Públicas & ELO** | Pronto no código | Clicar **Manual sync** no Render (`kairos-signal`) + TURN opcional |
| **Download `.zip` / Auto-Updater no Site** | Pendente | Publicar tag `v*` com workflow `.github/workflows/release.yml` verde |
| **Login Email/Google & Ranking Persistente** | Pendente | Criar Supabase + rodar `deploy/supabase/schema.sql` + integrar ELO ao DB |
| **Upload de Mods pela Web (`/mods`)** | Pendente | Configurar Cloudflare R2 + endpoint `NEXT_PUBLIC_MOD_SUBMIT_API` |

---

*Guias operacionais relacionados: [`DEPLOY_FREE_GUIDE.md`](DEPLOY_FREE_GUIDE.md) (infraestrutura R$ 0), [`MODDING_SPEC.md`](MODDING_SPEC.md) (especificação de mods) e [`AGENT_LOG.md`](AGENT_LOG.md) (histórico técnico medido).*
