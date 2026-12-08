# KAIROS — Checklist Organizado de Lançamento (`v1.0.4`+)

No código, o **KAIROS** já está funcional ponta a ponta (`166` testes Rust sem warnings, `46/46` rotas no site, `3/3` testes no Launcher).  
Este checklist organiza **apenas as pendências operacionais, validações humanas e acabamentos comerciais** restantes até o lançamento público.

---

## Etapa 1 — Produção & Banco de Dados (15–30 min · Alto Impacto)

- [ ] **Confirmar conclusão da release `v1.0.4` no GitHub Releases:** validar que os artefatos `KAIROS-Setup-v1.0.4.exe`, `kairos-v1.0.4-windows.zip`, `kairos-v1.0.4-linux.tar.gz`, `latest.json` e `SHA256SUMS.txt` foram publicados como *Latest*.
- [x] **Aplicar [`deploy/supabase/schema.sql`](../deploy/supabase/schema.sql) no Supabase em produção (`wfabxcflgwagkjafangg`):** executado via API (`HTTP 201`), com 9 tabelas públicas, trigger `on_auth_user_created` ativo, policies `SELECT`/`INSERT`/`UPDATE` em `profiles` e `player_stats` e default `elo_rating = 1000`.
- [x] **Configurar URLs de Redirecionamento no Supabase (`Authentication -> URL Configuration`):** atualizado `site_url` para `https://matheusjustino-08.github.io/Kairos` (estava `http://localhost:3000`) e `uri_allow_list` com `/Kairos/**`, `/Kairos/{,pt-BR/,es/}profile/` e `localhost` (`4173`/`1420`).
  - [ ] *(Opcional)* **Ativar Login Google OAuth no Supabase (`Authentication -> Providers -> Google`):** atualmente `external_google_enabled = false`; caso queira login via Google além de E-mail/Senha e Convidado, basta inserir `Client ID` e `Client Secret` do Google Cloud no painel.
- [ ] **Publicação opcional em domínio raiz limpo:** publicar `site/` em Vercel (`NEXT_PUBLIC_BASE_PATH=""` usando [`site/vercel.json`](../site/vercel.json)) ou domínio próprio caso queira URL sem `/Kairos`.

---

## Etapa 2 — Validação Humana em Hardware & Rede Real

- [ ] **Instalação limpa do zero (`KAIROS-Setup-v1.0.4.exe`):** baixar do GitHub Releases, instalar em outra pasta/máquina, abrir o Launcher, testar login Cloud, testar Modo Convidado e validar `--user` + SmartScreen.
- [ ] **Partida Online P2P entre 2 redes distintas (ex.: Wi-Fi vs 4G):**
  - Testar sala por código, Partida Rápida e troca de rounds via `kairos-signal.onrender.com`.
  - *Nota operacional:* no plano gratuito do Render, a primeira requisição após ~15 min parado leva ~30–50s (*cold start*); o site/jogo já enviam `/healthz` antecipado para aquecer o servidor.
- [ ] **Teste em controle físico real (Xbox / DualSense / Arcade Stick):** validar *game feel* em combate, câmera, calibração de deadzone ao vivo e *rumble*.

---

## Etapa 3 — Comunidade & Mídia de Apresentação

- [ ] **Preencher canais da comunidade em [`site/site.config.json`](../site/site.config.json):** configurar ao menos `discordUrl` (convite permanente) e `itchUrl` (além de `kofiUrl` / `githubSponsorsUrl` quando quiser aceitar apoio).
- [ ] **Capturar trailer curto / GIFs de gameplay real:** registrar combos, Parry, Super Flash e troca ao vivo entre as 3 arenas para exibir na Home e nas notas do Release.
- [ ] **Revisar aviso SmartScreen em `/download`:** garantir que instruções de primeira execução estejam claras para novos jogadores sem certificado pago.

---

## Etapa 4 — Evolução Pós-Lançamento (`v1.1` / `v2.0`)

- [ ] **Matchmaking sem hibernação:** migrar `kairos-signal` para plano sempre ativo ou VPS se houver tráfego contínuo.
- [ ] **Servidor TURN para CGNAT/NAT estrito:** configurar `coturn` usando [`deploy/coturn.conf.example`](../deploy/coturn.conf.example) para reduzir falhas de conexão P2P atrás de operadoras restritivas.
- [ ] **Arte 3D, arenas e áudio autoral:** substituir gradualmente modelos CC0 (*KayKit*) e arenas procedurais por modelos exclusivos e vozes de anunciador.
- [ ] **Assinatura Authenticode Windows & `.msi` completo (quando houver orçamento):** eliminar o alerta do Windows SmartScreen e validar pacote `.msi` multi-binário via WiX em host com acesso ao NuGet.

---

*Veja também: [`PRODUCT_OVERVIEW.md`](PRODUCT_OVERVIEW.md), [`ROADMAP.md`](ROADMAP.md) e [`QA_AUDIT_REPORT.md`](QA_AUDIT_REPORT.md).*
