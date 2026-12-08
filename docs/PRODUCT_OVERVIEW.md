# KAIROS — Visão Geral do Ecossistema, Como Funciona e Estado Atual (`v1.0.5`)

Este documento explica em alto nível **como o KAIROS funciona de ponta a ponta**, o que **já opera hoje como produto completo** e o estado real das **publicações, instaladores e serviços externos**.

---

## 1. O que é o KAIROS (em 1 minuto)

O KAIROS não é apenas um executável de luta 3D: ele foi estruturado como um **ecossistema integrado em 4 peças** que compartilham o mesmo Design System ([`design/tokens.json`](../design/tokens.json)), tradução completa (**`pt-BR`**, **`en`**, **`es`**) e a mesma regra de **determinismo absoluto em ponto fixo (`I48F16`)**:

1. **Site Oficial, Hub de Mods & Conta ([`site/`](../site)):** vitrine comercial estática (Next.js exportando **50/50 rotas**) com apresentação dos lutadores, `/download` (detecção Windows/Linux + instalador + aviso SmartScreen), catálogo `/mods`, mural de sugestões `/feedback`, perfil do jogador `/profile`, painel de telemetria `/insights`, documentação técnica isolada em `/engine` e termos/licenças em `/legal`. Suporta tanto subpath (`/Kairos`) no GitHub Pages quanto domínio raiz limpo (`NEXT_PUBLIC_BASE_PATH=""` / Vercel).
2. **Launcher Desktop & Mod Studio ([`launcher/`](../launcher)):** aplicativo em **Tauri v2** (TypeScript + backend Rust) com login unificado (e-mail/senha, Google OAuth e Modo Convidado livre), sincronização do `display_name` (`--user <nome>`), verificação de atualizações, cálculo de hashes **BLAKE3** (em gaveta recolhível), instalador via protocolo `kairos://` e **Mod Studio visual** para criar/empacotar `.kpack` sem usar terminal.
3. **Jogo / Engine Desktop ([`crates/kairos-app`](../crates/kairos-app) + crates centrais):** cliente 3D em Rust + `wgpu` + `egui` (tema escuro global sem janelas cinza-claro) + `cpal` + `gilrs`. Roda a simulação física e de combate a **60 Hz exatos** sem ponto flutuante (`f32`/`f64`) na lógica de luta, com menu principal limpo de 6 itens, submenus hierárquicos e conteúdo carregado via `ModVfs` (`/mods/base/`).
4. **Servidor de Sinalização & Matchmaking ([`crates/kairos-signal`](../crates/kairos-signal)):** serviço leve (`axum` + WebSockets/HTTP) em produção (`kairos-signal.onrender.com`) que conecta jogadores P2P por código de sala, coordena **Salas Arcade (até 16 jogadores)**, pareia lutas no **Quick Play** por hash BLAKE3, mede RTT via `/ping` e persiste o placar **ELO** e histórico em Postgres no Supabase (com fallback JSON local).

---

## 2. Como Tudo Funciona por Cima (Fluxo de Ponta a Ponta)

```mermaid
flowchart LR
    Site["Site Oficial, Perfil & Mod Hub (Next.js)"] -->|Baixa pacote / abre kairos://| Launcher["KAIROS Launcher v1.0.5 (Tauri v2)"]
    Creator["Criador de Mods (.glb / .wav / .ogg)"] -->|Mod Studio visual ou import-fighter CLI| Kpack[".kpack + Hash BLAKE3"]
    Kpack -->|Instala em mods/ e perfil| Launcher
    Launcher -->|"Inicia (--profile --lang --user)"| Game["KAIROS Jogo Desktop (60Hz I48F16 + wgpu)"]
    Game <-->|"Matchmaking / Salas / Quick Play / ELO"| Signal["kairos-signal (WebSocket + HTTP)"]
    Game <-->|"Rollback P2P 60Hz (GGRS + WebRTC)"| Peer["Oponente P2P / Espectadores"]
```

### A regra de ouro: Lógica vs. Cosmético (Hash BLAKE3)

- **Mods de Lógica (`type = "logic"`):** stats, hitboxes, *frame data*, polígonos de arena, regras (`rules.toml`) e scripts `wasmi` *stateless*. Qualquer byte alterado muda o **hash BLAKE3 de lógica**. Jogadores online só lutam com o mesmo hash (ou baixando os mods da sala automaticamente em sandbox).
- **Mods Cosméticos:** modelos 3D (`.glb`), animações (`anim_map.toml`), shaders/cores (`visuals.toml`), trilha sonora (`soundtrack.toml`), efeitos sonoros (`sfx.toml`), VFX (`vfx.toml`), idiomas (`locales/*.toml`), overlays de Debug Pro e replays. Esses arquivos **nunca alteram a simulação nem o hash BLAKE3 de lógica**.

---

## 3. O Que Já Funciona Hoje (Atualizado até `v1.0.5`)

### Combate 3D, Elenco & Estabilidade (`kairos-sim` + `mods/base/`)
- **Combate 60 Hz (`I48F16`):** movimentação livre 360°, combos encadeados com magnetismo/*lunge*, **Agarrão** direcional (`G` / `LMB+RMB`, com *Wall-Splat* máx. 1 por combo), **Throw Tech** (7 frames), **Command Grab** (`titan_suplex`), **Launchers**, **Antiaéreos** e **Ground Bounce** (máx. 1/combo), **Prioridade + Trade**, **Perfect Parry** (5f), esquiva **Snap-Step**, **Barra Kairós** (`25%` EX, `50%` Cancel, `100%` Super com *Super Flash* de 14f), bypass de guarda em **Back-Hit** (`dot < -0.25`) e sistema anti-combo infinito.
- **Invariantes & Blindagem (Prompt 22):** corrigido o bug de combatentes iniciando com `0` de vida (`Fighter::new` com piso `.max(1)`, `effective_max_hp` unificado entre `sim.rs`, HUD e `OneHitKo`), fallback seguro de `FSM` em golpes ausentes, piso de gravidade aérea e fuzz determinístico de `3600` frames validado.
- **4 lutadores e 3 arenas:** **Kuro**, **Kaze**, **Tetsuo** e **Vex** em **Octagon Dojo**, **Sky Platform** e **Grand Hall**, além de presets (`Padrão`, `1-Hit KO`, `Baixa Gravidade`, `Kairós Infinito`).

### Interface, Modos & Qualidade de Vida (`kairos-app`)
- **UI Limpa e Responsiva (Prompts 20 & 22):** menu principal hierárquico de 6 itens, submenus claros, tema escuro global travado em `egui` (imune ao tema claro do Windows, zero janelas cinza-claro), telas editoriais em tela cheia para **Online** e **Replay Theater** (com detalhes técnicos em gaveta recolhível), Seleção de Lutadores com alinhamento responsivo sem sobreposição em `ENTER ARENA`, troca ao vivo de arenas (`grand_hall`, `octagon_dojo`, `sky_platform`) com música por arena e **FPS/Debug desligados por padrão**.
- **Modos & Atalhos Unificados:** **Versus CPU** (7 perfis de IA adaptativa), **Arcade**, **Combo Trials**, **Sobrevivência** (+25% HP com clamp seguro e recorde), **Treino (`F2`)** com gravação/loop do Dummy (`F10`/`F11`), **CPU vs CPU**, **Torneio 4/8**, **Local Versus**, **Tutorial de 5 lições** e **Replay Theater (`F11`)**, com menu de pausa unificado por contexto e atalhos `F1`–`F11` isolados por modo.
- **i18n Completo:** **525 chaves idênticas** em [`locales/{en,pt-BR,es}.toml`](../locales) na engine e **163 chaves idênticas** em [`launcher/src/i18n.ts`](../launcher/src/i18n.ts).

### Conta Unificada, Perfil, Feedback & Legal (Prompts 21 & 23)
- **Sessão & Perfil (`/profile` + `deploy/supabase/schema.sql`):** cliente `@supabase/supabase-js` singleton com timeout de segurança de 5s, sincronização em tempo real entre Cabeçalho/Modal/`/profile` sem F5, redirecionamento OAuth respeitando `basePath` (`/profile/` ou `/Kairos/profile/`), trigger `handle_new_user()` com backfill idempotente e policies completas de RLS (`profiles` + `player_stats` `INSERT`/`UPDATE`), auto-bootstrap via `upsert`, validação de `username` e estatísticas blindadas contra `NaN%` (padrão `ELO 1000`).
- **Mural de Feedback (`/feedback`) & Legal (`/legal`):** sugestões da comunidade salvas na tabela `public.suggestions` (com fallback automático para GitHub Issue), upvote único por navegador, documentação legal na raiz (`LICENSE` PolyForm Noncommercial, `THIRD_PARTY_LICENSES.md`, `MODDING_TERMS.md`), favicons completos, OpenGraph (`1200x630`) e página `404` customizada.

---

## 4. Distribuição, Instalador Windows & Versionamento Dinâmico

### Por que o instalador padrão usa Inno Setup (`.exe`) e como fica `.msi` vs `.exe`
- O ecossistema KAIROS instala **5 executáveis interdependentes** (`kairos-launcher.exe`, `kairos-app.exe`, `kairos-signal.exe`, `import-fighter.exe`, `validate-mod.exe`) além das pastas `mods/`, `locales/`, `assets/`, `design/` e `deploy/`.
- Embora `launcher/src-tauri/tauri.conf.json` tenha `"targets": "all"` (que gera um `.msi` apenas para o binário isolado do `kairos-launcher`), o instalador completo da suíte é empacotado no CI via **Inno Setup 6** ([`tools/installer/kairos_setup.iss`](../tools/installer/kairos_setup.iss)), gerando **`KAIROS-Setup-v<versão>.exe`** com instalação *per-user* sem exigir privilégio de Administrador, além dos arquivos portáteis `kairos-v<versão>-windows.zip` e `kairos-v<versão>-linux.tar.gz`. *(Nota: [`site/src/components/DownloadClient.tsx`](../site/src/components/DownloadClient.tsx) detecta automaticamente `.msi` ou `.exe` caso um `.msi` completo venha a ser anexado no futuro.)*

### Versionamento Dinâmico nos Releases (Sem `v1.0` Fixo)
- Os jobs e scripts [`tools/package_release.ps1`](../tools/package_release.ps1), [`tools/package_release.sh`](../tools/package_release.sh), [`tools/installer/kairos_setup.iss`](../tools/installer/kairos_setup.iss) e [`.github/workflows/release.yml`](../.github/workflows/release.yml) agora leem a tag disparada dinamicamente (`v1.0.4`, `v1.0.5`, etc.), renomeiam os jobs para `Package Windows Release Bundle` / `Package Linux Release Bundle` e geram os artefatos, `SHA256SUMS.txt` e `latest.json` com a versão exata da tag.

---

## 5. Status Atual de Serviços, Builds e Releases

| Área | Status Medido | Observação Operacional |
|---|---|---|
| **Engine 60Hz, QA & Suíte Rust (`cargo test -j 2 --workspace`)** | **169/169 passaram (`0` warnings)** | Inclui suíte `qa_audit.rs`, `telemetry`, `/insights`, troca ao vivo de arenas e zero `cmd` em release |
| **Launcher Tauri (`launcher/`)** | **`4/4` Rust (`0` warnings) + Vite (`0` erros)** | Versão `1.0.5`; trava anti-duplo clique, auto-minimize/restore, `CREATE_NO_WINDOW` e eventos anônimos |
| **Site Next.js (`site/`)** | **`tsc --noEmit` `0` erros + `50/50` rotas SSG** | Inclui `/insights` (GitHub Releases + Signaling + Supabase) em `en`, `pt-BR` e `es` |
| **Site no Ar (`GitHub Pages`) & Banco (`Supabase`)** | **Publicado (`HTTP 200`)** | Schema + Seção 10 (`ecosystem_events`) e Auth URLs já aplicados em produção |
| **Servidor Online (`kairos-signal` Render)** | **No ar (`HTTP 200`, `/insights` ativo)** | Hiberna após 15 min no tier Free; `/healthz` faz warm-up automático |
| **GitHub Releases (`v1.0.0`, `v1.0.2`, `v1.0.3`, `v1.0.4` -> `v1.0.5`)** | **Tag `v1.0.5` disparada com empacotamento dinâmico** | Gera `KAIROS-Setup-v1.0.5.exe` (arte branded + licença trilíngue), `.zip` e `.tar.gz` |

---

*Guias relacionados: [`LAUNCH_CHECKLIST.md`](LAUNCH_CHECKLIST.md), [`QA_AUDIT_REPORT.md`](QA_AUDIT_REPORT.md), [`DEPLOY_FREE_GUIDE.md`](DEPLOY_FREE_GUIDE.md), [`MODDING_SPEC.md`](MODDING_SPEC.md) e [`AGENT_LOG.md`](AGENT_LOG.md).*
