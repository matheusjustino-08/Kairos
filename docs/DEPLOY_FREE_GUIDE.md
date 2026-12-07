# Guia de Deploy 100% Gratuito (`R$ 0`) — Ecossistema KAIROS v1.0

Este guia mostra como colocar **Site**, **Hub de Mods**, **Servidor de Sinalização (`kairos-signal`)**, **Supabase Postgres**, **Cloudflare R2** e **Auto-Updater de Releases** no ar pagando **R$ 0/mês**, usando apenas tiers gratuitos oficiais e o automatizador incluído neste repositório.

---

## 0. Modo Expresso (Quase 100% Automático em 2 Comandos)

Você só precisa preencher suas chaves/links **uma vez** e o script [`tools/auto_deploy.ps1`](../tools/auto_deploy.ps1) (ou `.sh`) faz o resto via API/CLI (busca `anon`/`service_role` no Supabase, executa `deploy/supabase/schema.sql`, injeta segredos e dispara deploy no Render, cria o bucket R2 e publica o Worker `kairos-mod-submit`, configura `gh variable set` no GitHub Actions, dispara o GitHub Pages e verifica com `doctor`):

```powershell
# 1. Copie a planilha de credenciais e preencha o que desejar usar (protegida pelo .gitignore)
Copy-Item deploy\deploy.env.example .env.deploy.local
notepad .env.deploy.local

# 2. Rode o auto-deploy completo (use -Interactive se preferir preencher no terminal)
powershell -ExecutionPolicy Bypass -File tools/auto_deploy.ps1
```

*(No Linux/macOS: `cp deploy/deploy.env.example .env.deploy.local && ./tools/auto_deploy.sh`.)*

---

## 1. Site Oficial + Catálogo Estático (`site/` -> GitHub Pages ou Cloudflare Pages)

O frontend Next.js (`site/`) gera **HTML/JS 100% estático** em `site/out/`.

### Opção A — GitHub Pages (Automático via GitHub Actions)
1. No GitHub, acesse **Settings -> Pages** do repositório.
2. Em **Source**, selecione **GitHub Actions**.
3. O workflow [.github/workflows/deploy-site.yml](../.github/workflows/deploy-site.yml) faz `npm ci && npm run typecheck && npm run build` em todo push na branch `main` que alterar `site/**`.
4. Sua URL pública ficará ativa imediatamente em `https://<usuario>.github.io/<repo>/`.

### Opção B — Cloudflare Pages (CDN Global sem limites práticos)
1. Crie uma conta gratuita na Cloudflare e conecte o repositório em **Workers & Pages -> Create -> Pages**.
2. Configure:
   - **Build command:** `cd site && npm ci && npm run build`
   - **Build output directory:** `site/out`
3. Domínio `.pages.dev` gratuito com HTTPS automático.

---

## 2. Hub de Mods `.kpack` (Cloudflare R2 Free Tier — 10 GB + Zero Egress)

O Cloudflare R2 oferece **10 GB de armazenamento gratuito/mês** e **zero taxa de tráfego (egress gratuito)** para os downloads de `.kpack` do Launcher e do Site.

1. No painel da Cloudflare, abra **R2 Object Storage -> Create Bucket** e crie o bucket `kairos-mods`.
2. Ative o acesso público (`Public Development URL` ou domínio próprio) e anote a URL (ex: `https://pub-xxxx.r2.dev`).
3. Em **Settings -> CORS Policy** do bucket `kairos-mods`, aplique esta política para permitir leitura direta pelo Launcher e Site:
   ```json
   [
     {
       "AllowedOrigins": ["*"],
       "AllowedMethods": ["GET", "HEAD"],
       "AllowedHeaders": ["*"],
       "MaxAgeSeconds": 3600
     }
   ]
   ```
4. Autentique o CLI uma vez: `npx wrangler login`.
5. Para validar, empacotar com hash **BLAKE3**, enviar ao R2 e atualizar `site/public/mods-index.json` em **um único comando**:
   ```powershell
   $env:R2_BUCKET = "kairos-mods"
   $env:R2_PUBLIC_URL = "https://pub-xxxx.r2.dev"
   .\deploy\r2\publish_mod.ps1 -ModDir mods\examples\soundtrack_example -Category bgm
   ```
   *(No Linux/macOS: `R2_BUCKET=kairos-mods R2_PUBLIC_URL=https://pub-xxxx.r2.dev ./deploy/r2/publish_mod.sh mods/examples/soundtrack_example bgm`.)*
6. Faça `git add site/public/mods-index.json && git commit && git push` para publicar o novo índice no Site.

---

## 3. Servidor de Sinalização & Salas Arcade (`kairos-signal` em `R$ 0`)

O binário `kairos-signal` coordena matchcodes WebRTC P2P (`ws://<host>/ws/<SALA>`) e Salas Arcade de 8–16 jogadores (`ws://<host>/ws/lobby/<SALA>`). Ele **não** processa tráfego de combate após o handshake WebRTC — consome pouquíssima RAM (< 30 MB).

### Opção A — Render.com (Free Web Service via Blueprint)
1. Crie uma conta gratuita em `render.com`.
2. Abra o link direto de 1 clique [`https://dashboard.render.com/blueprint/new?repo=https://github.com/matheusjustino-08/Kairos`](https://dashboard.render.com/blueprint/new?repo=https://github.com/matheusjustino-08/Kairos) (ou clique em **New -> Blueprint** e conecte este repositório); o Render lerá automaticamente [render.yaml](../render.yaml) (`autoDeploy: true`) + [deploy/signal/Dockerfile](../deploy/signal/Dockerfile).
3. **Persistência real de ELO & Histórico (`kairos-signal`):**
   - No painel de **Environment Variables** do serviço no Render, defina `SUPABASE_URL` e `SUPABASE_SERVICE_ROLE_KEY`.
   - Com essas chaves, `crates/kairos-signal/src/store.rs` grava e lê automaticamente `signal_leaderboard` e `signal_match_history` no Supabase Postgres; sem elas, faz fallback atômico local para `data/signal_state.json`.
4. Use a URL `wss://<seu-servico>.onrender.com` no menu Online (F4) e no `KairosClient` (padrão em produção: `wss://kairos-signal.onrender.com`, healthcheck em `/healthz` e medição real de RTT via `/ping`).
> Nota: O plano gratuito do Render hiberna após ~15 min sem tráfego e leva ~20–40s para acordar. Tanto o **Site** quanto a tela Online (`F4`) do jogo agora disparam um *warm-up ping* silencioso em `/healthz` e exibem aviso de aquecimento se passar de 3s.

### Opção B — Fly.io (Scale-to-Zero com wake-up em segundos)
1. Instale `flyctl` e execute `fly auth login`.
2. Na raiz do repositório, lance com o manifest já configurado em [deploy/signal/fly.toml](../deploy/signal/fly.toml):
   ```bash
   fly launch --config deploy/signal/fly.toml --copy-config --no-deploy
   fly deploy --config deploy/signal/fly.toml
   ```
3. `min_machines_running = 0` e `auto_stop_machines = "stop"` garantem hibernação quando ocioso e wake-up automático via HTTP/WS.

### Opção C — Oracle Cloud Always Free (24/7 sem hibernação + `coturn` opcional)
- Crie uma VM **Ubuntu ARM64/AMD Always Free** (`R$ 0` permanentes).
- Compile/execute `kairos-signal` via `systemd` na porta `3536`/`8787` atrás de **Caddy** (TLS `wss://` automático).
- Se precisar de **TURN relay** para jogadores atrás de NAT simétrico estrito, utilize [deploy/coturn.conf.example](../deploy/coturn.conf.example) na mesma VM e defina `KAIROS_TURN_URLS`, `KAIROS_TURN_USER`, `KAIROS_TURN_PASS` nos clientes.
- Caso contrário, mantenha o padrão STUN público (`stun:stun.l.google.com:19302` / `stun.cloudflare.com:3478`) já embutido para custo zero.

---

## 4. Releases Portáteis, Instalador `.exe` & Auto-Updater (`GitHub Releases` via Tag `v*`)

O workflow [.github/workflows/release.yml](../.github/workflows/release.yml) gera os pacotes portáteis de **Windows** (`.zip`), o **Instalador tradicional Windows** (`KAIROS-Setup-v1.0.exe` via [tools/installer/kairos_setup.iss](../tools/installer/kairos_setup.iss)), o pacote **Linux** (`.tar.gz`), checksums `SHA256SUMS.txt` e o manifesto `latest.json` lido pelo Launcher Tauri. Enquanto nenhuma release existir no GitHub, a página `/download` redireciona com segurança para `/releases` sem erro 404.

1. Execute o assistente interativo para preencher Supabase/R2/Render/links sem vazar segredos:
   ```powershell
   powershell -ExecutionPolicy Bypass -File tools/setup_prod.ps1
   powershell -ExecutionPolicy Bypass -File tools/doctor.ps1
   ```
2. Para publicar a tag `v1.0.0` (apenas quando desejar disparar os builds públicos):
   ```powershell
   powershell -ExecutionPolicy Bypass -File tools/publish_v1.ps1
   ```
   *(No Linux/macOS use `./tools/setup_prod.sh`, `./tools/doctor.sh` e `./tools/publish_v1.sh`.)*
3. Em poucos minutos, o GitHub Actions publicará os artefatos oficiais na aba **Releases** sem custo algum.

---

## 5. Contas (Supabase Auth + Postgres — Free Tier)

O Site e o Launcher trazem telas de **Criar Conta (Email + Senha)**, **Entrar**, **Recuperar Senha** e **"Continuar com Google"**. Sem as variáveis abaixo, ambos funcionam normalmente em **Modo Convidado (Offline)**: o jogo nunca fica bloqueado.

1. Crie um projeto gratuito em `supabase.com`.
2. Abra **SQL Editor** e execute o conteúdo de [deploy/supabase/schema.sql](../deploy/supabase/schema.sql) (tabelas `profiles`, `player_stats`, `match_history` e `cloud_modpacks`).
3. Em **Project Settings -> API**, copie a `Project URL` e a chave `anon public`.
4. Configure as variáveis de ambiente:
   - **Site (`site/`)**: `NEXT_PUBLIC_SUPABASE_URL` e `NEXT_PUBLIC_SUPABASE_ANON_KEY` (nos *secrets*/variáveis do GitHub Pages ou Cloudflare Pages usados no build).
   - **Launcher (`launcher/`)**: `VITE_SUPABASE_URL` e `VITE_SUPABASE_ANON_KEY` no ambiente do `npm --prefix launcher run build`.
5. **Google OAuth (opcional):**
   - No **Google Cloud Console**, crie um *OAuth Client ID* do tipo **Web application**.
   - Em *Authorized redirect URIs*, adicione `https://<seu-projeto>.supabase.co/auth/v1/callback`.
   - No Supabase, abra **Authentication -> Providers -> Google**, ative e cole o *Client ID* e o *Client Secret*.
   - Em **Authentication -> URL Configuration**, adicione a URL pública do site (ex: `https://matheusjustino-08.github.io/Kairos/`) em *Redirect URLs*.
6. Ao clicar em **JOGAR** no Launcher, o nome do jogador é repassado ao jogo via `--user <display_name>` (contas ou convidado).

---

## 6. Discord, itch.io & Apoio

Os links da comunidade são configuráveis sem tocar no código:

- **Site:** `NEXT_PUBLIC_KAIROS_DISCORD_URL`, `NEXT_PUBLIC_KAIROS_ITCH_URL`, `NEXT_PUBLIC_KAIROS_KOFI_URL`, `NEXT_PUBLIC_KAIROS_SPONSORS_URL` (ou os campos equivalentes em [site/site.config.json](../site/site.config.json)).
- **Launcher:** constante `DISCORD_URL` em [launcher/src/api.ts](../launcher/src/api.ts).
- **Jogo:** link do Discord exibido no Menu Principal e no lobby Online. A variável de ambiente `KAIROS_DISCORD_URL` tem prioridade; sem ela, vale `links.discord_url` de `design/tokens.json` (lido por `crates/kairos-app/src/ui_theme.rs`).
- **Envio de mods pelo Hub (`/mods`):** o site envia `.kpack`/`.zip` diretamente para o bucket `kairos-mods` no **Supabase Storage (`1 GB` grátis, sem cartão)** e grava na fila `mod_submissions` / `mod_reports`, mantendo fallback via **GitHub Issue pré-preenchida** (e suporte opcional ao Worker Cloudflare em `deploy/workers/mod-submit/`).
- **Ocultação automática de links não configurados:** campos vazios (`""`) em `site/site.config.json` (como Discord/itch.io/Ko-fi/Sponsors) são ocultados ou redirecionados com segurança para o GitHub até serem preenchidos pelo `tools/setup_prod.ps1`.

---

## 7. Domínio / URL Limpa Gratuita (Sem `/Kairos` no Caminho)

O site (`site/`) usa `NEXT_PUBLIC_BASE_PATH` dinâmico (`""` por padrão na raiz e `"/Kairos"` apenas no subdiretório padrão do GitHub Pages). Para ter uma URL limpa em 3 passos sem quebrar o repositório:

### Opção A — Vercel (`kairosgame.vercel.app`) ou Cloudflare Pages (`kairosgame.pages.dev`)
1. Conecte o repositório `matheusjustino-08/Kairos` no dashboard da **Vercel** (Root Directory: `site`, `vercel.json` já incluso) ou **Cloudflare Pages** (Build command: `npm --prefix site ci && npm --prefix site run build`, Output: `site/out`).
2. Defina as mesmas variáveis públicas (`NEXT_PUBLIC_SUPABASE_URL`, `NEXT_PUBLIC_SUPABASE_ANON_KEY`, `NEXT_PUBLIC_SIGNALING_HTTP_URL`) com `NEXT_PUBLIC_BASE_PATH=""` e `NEXT_PUBLIC_SITE_URL="https://kairosgame.vercel.app"`.
3. Publique — todas as rotas (`/`, `/mods`, `/feedback`, `/profile`, `/legal`, `/download`, `/engine`) passam a responder na raiz limpa, mantendo o espelho do GitHub Pages intacto.

### Opção B — Domínio Próprio ou `kairos.is-a.dev` no GitHub Pages (`CNAME`)
1. Registre o subdomínio gratuito no projeto `is-a.dev` apontando `CNAME` para `matheusjustino-08.github.io`.
2. Crie a variável **`SITE_CUSTOM_DOMAIN`** (ex.: `kairos.is-a.dev`) em **GitHub → Settings → Secrets and variables → Actions → Variables**.
3. O workflow [`.github/workflows/deploy-site.yml`](../.github/workflows/deploy-site.yml) detectará `SITE_CUSTOM_DOMAIN` automaticamente, compilará com `NEXT_PUBLIC_BASE_PATH=""` e gravará `site/out/CNAME` antes de publicar no GitHub Pages.
