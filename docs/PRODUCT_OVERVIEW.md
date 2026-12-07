# KAIROS — Visão Geral do Ecossistema, Como Funciona e Estado Atual do Produto

Este documento explica em alto nível **como o KAIROS funciona de ponta a ponta**, o que **já opera hoje como produto completo** e o que **ainda não funciona ou depende de configuração/publicação externa**.

---

## 1. O que é o KAIROS (em 1 minuto)

O KAIROS não é apenas um executável de luta 3D: ele foi estruturado como um **ecossistema integrado em 4 peças** que compartilham o mesmo Design System ([`design/tokens.json`](../design/tokens.json)) e a mesma regra de **determinismo absoluto em ponto fixo (`I48F16`)**:

1. **Site Oficial & Hub de Mods ([`site/`](../site)):** vitrine comercial estática (Next.js) com apresentação dos lutadores, página `/download` (detecção Windows/Linux + guia + aviso SmartScreen), catálogo `/mods` (com versionamento, dependências e formulários de envio/DMCA), página técnica `/engine` e suporte trilingue (`pt-BR`, `en`, `es`).
2. **Launcher Desktop & Mod Studio ([`launcher/`](../launcher)):** aplicativo em **Tauri v2** (TypeScript + backend Rust) que gerencia perfis de mods, calcula hashes **BLAKE3** ao vivo, oferece login unificado (ou Modo Convidado em 1 clique), abre o **Mod Studio visual** para criar/empacotar `.kpack` sem usar terminal e inicia o jogo com `--profile`, `--lang` e `--user`.
3. **Jogo / Engine Desktop ([`crates/kairos-app`](../crates/kairos-app) + crates centrais):** o cliente 3D em Rust + `wgpu` + `egui` + `cpal` + `gilrs`. Roda a simulação física e de combate a **60 Hz exatos** sem números de ponto flutuante (`f32`/`f64`) na lógica de luta, carregando personagens, golpes, arenas e regras diretamente de `/mods/base/` e mods externos.
4. **Servidor de Sinalização & Matchmaking ([`crates/kairos-signal`](../crates/kairos-signal)):** serviço leve (`axum` + WebSockets/HTTP) já publicado em produção (`kairos-signal.onrender.com`) que aproxima jogadores P2P (salas por código de 6 letras), coordena **Salas Arcade (até 16 jogadores)**, pareia lutas no **Quick Play** por hash BLAKE3, mede RTT real via `/ping` e persiste o placar **ELO** e histórico via Supabase REST (ou JSON local em `data/signal_state.json`).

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
- **Sistema de combate 60 Hz (`I48F16`):** movimentação livre 360°, combos encadeados com magnetismo/*lunge*, **Agarrão** direcional (`G` / `LMB+RMB`, com *Wall-Splat* na borda), **Throw Tech** (janela determinística de 7 frames), **Command Grab** não-techável (`titan_suplex` do Tetsuo), **Launchers**, **Antiaéreos** e **Ground Bounce** (máx. 1/combo), **Prioridade + Trade simultâneo**, Defesa com janela de 5f para **Perfect Parry**, esquiva **Snap-Step**, economia completa da **Barra Kairós** (`25%` Especial EX, `50%` *Kairós Cancel* e `100%` Super Ataque com *Super Flash* de 14f e zoom dinâmico) e sistema anti-combo infinito.
- **4 lutadores jogáveis e visualmente diferenciados:** **Kuro** (`Knight.glb`, 1.78m, escudo + espada), **Kaze** (`Rogue_Hooded.glb`, 1.66m/0.90x, adagas duplas e capuz carmesim), **Tetsuo** (`Barbarian.glb`, 1.96m/1.24x largura, machado 2M + tint ferro/vermelho) e **Vex** (`Mage.glb`, 1.72m/0.88x largura, cajado 2M + grimório + tint ciano místico).
- **3 arenas e 4 presets de regras:** **Octagon Dojo**, **Sky Platform** e **Grand Hall**, além de presets (`Padrão`, `1-Hit KO`, `Baixa Gravidade`, `Kairós Infinito`) e `rules.toml`.

### Modos de Jogo & Experiência do Jogador
- **Solo, Treino & Sofá:** **Versus CPU** com **7 perfis de IA adaptativa** (lê repetição nos últimos 6 golpes para punir spam), **Arcade** (escada de 4 lutas por lutador), **Combo Trials** (4 desafios por lutador com checklist ao vivo), **Sobrevivência** (+25% HP e recorde salvo), **Treino (`F2`)** com gravação/loop do Dummy (`F10`/`F11`, até 300f/5s), **CPU vs CPU**, **Torneio 4/8** e **Local Versus**.
- **Tutorial Interativo de 2 Minutos & Replay Theater (`F11`):** 5 lições práticas auto-avançáveis e replays `.krep` (`KRP2`) com pausa/step `-1f`/`+1f`, velocidade, salto por round, overlays de debug e **Takeover** ao vivo.
- **Controles, Gamepad ao Vivo & Qualidade de Vida:** Mouse/Teclado + Gamepad com tela de **Calibração ao Vivo** (deadzone configurável 5–35%, radar/eixos em tempo real, botões ativos e botão *Testar Vibração*), áudio híbrido `.ogg`/`.wav`, tradução completa (`pt-BR`, `en`, `es` com `F12`) e `logs/crash.log`.

### Ferramentas de Criação, Distribuição & Rede
- **Launcher Tauri v2 + `MOD STUDIO` Multi-Golpes:** indicador claro de modo Desktop Nativo vs Preview Web, editor visual de **múltiplos golpes**, flags (`launcher`, `ground_bounce`, `anti_air`, `guard_break`), **cadeias de cancelamento** (`triggers.toml`), áudio/VFX e botão **"Testar no Modo Treino"** (`--mod --mode training --fighter`).
- **Instalador, Scripts `tools/` & Auto-Deploy:** script Inno Setup [`tools/installer/kairos_setup.iss`](../tools/installer/kairos_setup.iss) integrado ao CI para gerar `KAIROS-Setup-v1.0.exe`, além do automatizador completo [`tools/auto_deploy.ps1`](../tools/auto_deploy.ps1) (+ [`deploy/deploy.env.example`](../deploy/deploy.env.example)), [`tools/setup_prod.ps1`](../tools/setup_prod.ps1), [`tools/doctor.ps1`](../tools/doctor.ps1) e [`tools/publish_v1.ps1`](../tools/publish_v1.ps1).
- **Online P2P, Site no Ar & Persistência Real:** Site já publicado em `https://matheusjustino-08.github.io/Kairos/`, servidor `kairos-signal` no ar em `https://kairos-signal.onrender.com` (`/ping`, `/lobbies/public`, `/leaderboard` respondendo HTTP 200 com `autoDeploy: true`), persistência de ELO/histórico (Supabase REST ou JSON local fallback), `/download` dinâmico sem 404, Worker Cloudflare R2 (`deploy/workers/mod-submit/`) e GitHub Issue pré-preenchida no `/mods`.

---

## 4. O Que Já Está no Ar vs. O Que Falta Ativar

Esta lista separa com transparência o que **já está publicado e funcionando online hoje** do que **ainda depende dos seus tokens/decisões** (quase 100% automatizável via `tools/auto_deploy.ps1`).

### 4.1. Infraestrutura Já Publicada Hoje (Verificada Online)

- **Site Oficial (`GitHub Pages`):** no ar em <https://matheusjustino-08.github.io/Kairos/> (`HTTP 200`), atualizado automaticamente em cada push na `main` via [`.github/workflows/deploy-site.yml`](../.github/workflows/deploy-site.yml).
- **Servidor Online (`Render`):** `kairos-signal` no ar em <https://kairos-signal.onrender.com> com as rotas novas (`/ping`, `/lobbies/public`, `/leaderboard` respondendo `HTTP 200`) e `autoDeploy: true`. *(Observação: no plano gratuito hiberna após ~15 min sem tráfego; o site e a tela Online fazem warm-up automático em `/healthz`.)*
- **Releases no GitHub (`v1.0.0`):** já existem 4 arquivos publicados na release `v1.0.0` (`kairos-v1.0-windows.zip` `25.27 MB`, `kairos-v1.0-linux.tar.gz` `27.59 MB`, `latest.json`, `SHA256SUMS.txt`), então `/download` já entrega download direto sem 404.

### 4.2. Pendências de Configuração Externa (1 Comando em `tools/auto_deploy.ps1`)

1. **Contas em Nuvem (Supabase Auth + Postgres ELO):**
   - Ainda não está conectado ao projeto externo — hoje o jogo opera em **Modo Convidado Offline** e o Render grava ELO em JSON local efêmero.
   - Para ativar automaticamente (o script puxa `anon`/`service_role`, roda `deploy/supabase/schema.sql`, injeta no Render e configura o GitHub Actions): preencha `SUPABASE_URL`, `SUPABASE_ACCESS_TOKEN` e `RENDER_API_KEY` em `.env.deploy.local` e execute `tools/auto_deploy.ps1`.
2. **Atualização dos Binários (`v1.0.1` + Instalador `.exe`):**
   - Os arquivos atualmente anexados à tag `v1.0.0` pertencem ao build anterior (sem Agarrão/EX/Super/Modos Solo e sem `KAIROS-Setup-v1.0.exe`). Basta definir `RELEASE_TAG=v1.0.1` em `.env.deploy.local` (ou rodar `tools/publish_v1.ps1 -Tag v1.0.1`) para publicar os novos binários e o instalador `.exe`.
   - Binários sem certificado pago (*EV Authenticode*) continuam exibindo o aviso padrão do Windows SmartScreen (*Mais informações -> Executar assim mesmo*).
3. **Cloudflare R2/Worker & Links Opcionais:**
   - **Mod Hub Web (`/mods`):** já funciona hoje abrindo **GitHub Issue pré-preenchida**; preencher `CLOUDFLARE_API_TOKEN` + `CLOUDFLARE_ACCOUNT_ID` no `.env.deploy.local` cria o bucket R2 e publica o Worker `kairos-mod-submit` automaticamente.
   - **Discord, itch.io, Ko-fi e GitHub Sponsors:** permanecem ocultos/redirecionados ao GitHub quando vazios; basta preencher no `.env.deploy.local` quando existirem.
   - **NAT Estrito (opcional):** jogadores atrás de CGNAT/NAT simétrico estrito podem exigir servidor **TURN (`coturn`)** externo ([`deploy/coturn.conf.example`](../deploy/coturn.conf.example)).

### 4.3. Pontos Restantes de Escopo / Hardware Real

1. **Arte 3D Base & Áudio de Dublagem:** os 4 lutadores utilizam modelos CC0 da família *KayKit* (diferenciados por escala, proporção `width_scale`, acessórios rígidos e tint cosmético), sem história cinemática ou dublagem de voz, e as 3 arenas são procedurais.
2. **Teste em Controle Físico & Instalador Local:** a calibração ao vivo, deadzone configurável e *rumble* estão implementados e testados em software, mas o *feeling* em controles físicos reais (Xbox, DualSense, Arcade Stick) e o instalador `KAIROS-Setup-v1.0.exe` (gerado no CI `windows-latest`) devem ser validados por um operador humano antes do anúncio público.

---

## 5. Resumo Executivo (Status Atual)

| Área | Status | O que precisa para liberar ao público |
|---|---|---|
| **Engine 60Hz, Combate, 4 Lutadores & 3 Arenas** | Pronto (local) | — |
| **Tutorial 2min, Treino, Arcade/Trials/Sobrevivência, Replays** | Pronto (local) | — |
| **Launcher Tauri & `MOD STUDIO` Multi-Golpes** | Pronto (local) | Testar em hardware real de gamepad/vibração |
| **Site Comercial (`GitHub Pages`)** | **No ar (`HTTP 200`)** | Links opcionais de Discord/itch/apoio em `.env.deploy.local` |
| **Servidor Online (`kairos-signal` no Render)** | **No ar (`HTTP 200`)** | Ligar Supabase (`tools/auto_deploy.ps1`) + TURN opcional |
| **Releases (`/download`)** | **No ar (`v1.0.0`)** | Publicar `v1.0.1` (`RELEASE_TAG=v1.0.1`) para incluir Prompt 19 + `.exe` |
| **Login Email/Google & Postgres ELO** | Pendente | Preencher `SUPABASE_URL` + `SUPABASE_ACCESS_TOKEN` + `RENDER_API_KEY` no `auto_deploy.ps1` |
| **Upload R2 / Fallback GitHub Issue (`/mods`)** | Pronto (Issue ativo) | Opcional: preencher `CLOUDFLARE_*` no `auto_deploy.ps1` para R2 |

---

*Guias operacionais relacionados: [`DEPLOY_FREE_GUIDE.md`](DEPLOY_FREE_GUIDE.md) (infraestrutura R$ 0), [`MODDING_SPEC.md`](MODDING_SPEC.md) (especificação de mods) e [`AGENT_LOG.md`](AGENT_LOG.md) (histórico técnico medido).*
