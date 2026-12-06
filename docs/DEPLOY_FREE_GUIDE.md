# Guia de Deploy 100% Gratuito (`R$ 0`) — Ecossistema KAIROS v1.0

Este guia mostra como colocar **Site**, **Hub de Mods**, **Servidor de Sinalização (`kairos-signal`)** e **Auto-Updater de Releases** no ar pagando **R$ 0/mês**, usando apenas tiers gratuitos oficiais e as automações já incluídas neste repositório.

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
2. Abra o link direto de 1 clique [`https://dashboard.render.com/blueprint/new?repo=https://github.com/matheusjustino-08/Kairos`](https://dashboard.render.com/blueprint/new?repo=https://github.com/matheusjustino-08/Kairos) (ou clique em **New -> Blueprint** e conecte este repositório); o Render lerá automaticamente [render.yaml](../render.yaml) na raiz + [deploy/signal/Dockerfile](../deploy/signal/Dockerfile).
3. Use a URL `wss://<seu-servico>.onrender.com` no menu Online (F4) e no `KairosClient` (instância pública padrão já embutida em produção: `wss://kairos-signal.onrender.com`, healthcheck em `https://kairos-signal.onrender.com/healthz`).
> Nota: O plano gratuito do Render hiberna após ~15 min sem tráfego e leva ~20–40s para acordar na primeira conexão (`/healthz`).
>
> **Prompt 17:** o mesmo serviço `kairos-signal` agora também expõe **Partida Rápida (Quick Play)**, **lista de salas públicas** e **ranking ELO / histórico**. Depois de cada push com mudanças em `crates/kairos-signal/`, clique em **Manual sync** no Blueprint do Render para publicar as novas rotas. No site, `NEXT_PUBLIC_SIGNALING_HTTP_URL` (ou `signalingHttpUrl` em `site/site.config.json`) aponta para a URL HTTP do serviço.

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

## 4. Releases Portáteis & Auto-Updater (`GitHub Releases` via Tag `v*`)

O workflow [.github/workflows/release.yml](../.github/workflows/release.yml) gera os pacotes portáteis de **Windows** (`.zip`), **Linux** (`.tar.gz`), checksums `SHA256SUMS.txt` e o manifesto `latest.json` lido pelo Launcher Tauri.

1. Garanta que tudo está testado e commitado na branch `main`.
2. Crie e envie a tag de lançamento:
   ```bash
   git tag v1.0.0
   git push origin v1.0.0
   ```
3. Em poucos minutos, o GitHub Actions publicará os artefatos oficiais na aba **Releases** sem custo algum.
4. No Launcher (`launcher/`), configure o endpoint de atualização apontando para `https://github.com/<usuario>/<repo>/releases/latest/download/latest.json`.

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
- **Envio de mods pelo Hub (`/mods`):** defina `NEXT_PUBLIC_MOD_SUBMIT_API` com o endpoint que recebe o formulário. Sem ele, o formulário valida e orienta o envio via Issue no GitHub.
- **itch.io (canal secundário):** crie a página do jogo, envie os mesmos `kairos-v1.0-windows.zip` / `kairos-v1.0-linux.tar.gz` gerados pelo workflow de Release (seção 4) e configure `NEXT_PUBLIC_KAIROS_ITCH_URL` para o botão aparecer em `/download`.
