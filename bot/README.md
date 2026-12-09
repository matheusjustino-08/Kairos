# KAIROS Official Discord Bot & Trilingual Community Blueprint (`EN` · `PT-BR` · `ES`)

Bot oficial completo do ecossistema **KAIROS** (`discord.js` v14 + TypeScript) com **i18n automático nativo do Discord (`en`, `pt-BR`, `es` + fallback `en`)**, painéis interativos de auto-cargo por botão e provisionamento completo do servidor em 1 comando.

---

## O que o setup automático constrói (`npm run setup-server`)

- **Identidade visual:** aplica [icon-512.png](file:///e:/Kairos/site/public/icon-512.png) automaticamente como ícone do servidor.
- **16 Cargos estruturados:**
  - **Equipe & Comunidade:** `Founder`, `Moderator`, `Mod Creator`, `Champion`, `Fighter`
  - **Idiomas (auto-seleção em `#roles`):** `English`, `Português`, `Español`
  - **Main Fighters (auto-seleção em `#roles`):** `Kuro Main`, `Kaze Main`, `Tetsuo Main`, `Vex Main`
  - **Alertas Opcionais (ping sob demanda em `#roles`):** `Matchmaking Ping`, `Tournament Alerts`, `Mod Releases`, `Devlog & Patches`
- **5 Categorias & 22 Canais profissionais:**
  - `🏛️ START HERE` *(somente leitura para `@everyone`)*: `#welcome`, `#rules`, `#roles` *(3 painéis com botões interativos!)*, `#announcements`, `#downloads`, `#patch-notes`
  - `🌍 COMMUNITY CHAT`: `#general-en`, `#geral-pt-br`, `#general-es`, `#media-clips-replays`
  - `⚔️ COMPETITIVE ARENA`: `#matchmaking-lfg`, `#tournaments`, `#leaderboard-live`, `#character-tech`
  - `🛠️ MOD STUDIO (.KPACK)`: `#mod-showcase`, `#mod-help-sdk`, `#assets-audio-shaders`, `#feedback-bugs`
  - `🎙️ VOICE ARENAS`: `Open Lobby 1`, `Open Lobby 2`, `Tournament Stage`, `Mod Studio Lounge`
- **Convite permanente sem expiração** + sincronização automática de `discordUrl` em [site.config.json](file:///e:/Kairos/site/site.config.json) (com `--sync-site`).
- **Release Watcher opcional (`ENABLE_RELEASE_WATCHER=true`):** verifica novas tags no GitHub Releases a cada 15 minutos e anuncia em `#announcements` marcando `@Devlog & Patches`.

---

## Comandos Trilíngues (`interaction.locale` + Discord Native Localizations)

Todos os 11 slash commands aparecem traduzidos na UI do Discord em **English**, **Português (BR)** e **Español** e respondem no idioma de cada usuário:

- `/lfg` — Publica card interativo de **Procurando Partida** (Região SA/NA/EU, Modo, Código da Sala) marcando `@Matchmaking Ping` com botão **Entrar / Pronto**
- `/fighter` — Ficha completa com barras de atributos, arquétipo, golpes assinatura e plano de jogo (`Kuro`, `Kaze`, `Tetsuo`, `Vex`)
- `/arena` — Perfil tático de cada arena (`Octagon Dojo`, `Sky Platform`, `Grand Hall`)
- `/status` — Latência ao vivo de `kairos-signal`, salas públicas, jogadores ranqueados e links do site
- `/lobbies` — Lista salas abertas agora (`[CODE]`, jogadores, região e `logic_hash_short`)
- `/ranking` — Top 10 competitivo do Leaderboard ELO com taxa de vitórias (`%`)
- `/download` — Links diretos em botões clicáveis (Windows `.exe`, Windows `.zip`, Linux `.tar.gz`, Site e `itch.io`)
- `/mods` — Guia do Visual Mod Studio e botões de download direto dos 3 starter `.kpack`
- `/verify-mod` — Explica a separação Logic vs Cosmetic e validação determinística `BLAKE3`
- `/roles-panel` *(Admin)* — Publica ou recria os 3 painéis de botões de auto-cargo no canal atual
- `/setup-server` *(Admin)* — Revalida categorias, canais, cargos, embeds fixados e convite permanente

---

## Passo a passo de ativação (3 minutos)

1. Crie um servidor vazio no Discord (ex: `KAIROS Official`) e copie o **ID do Servidor** (*Modo Desenvolvedor -> botão direito no servidor -> Copiar ID*).
2. Em <https://discord.com/developers/applications> -> **New Application** (`KAIROS Bot`):
   - Copie **Application ID** (`DISCORD_CLIENT_ID`).
   - Em **Bot**: ative **Server Members Intent** e clique em **Reset Token** (`DISCORD_TOKEN`).
   - Em **OAuth2 -> URL Generator**: marque `bot` + `applications.commands` + **`Administrator`** e abra o link para adicionar ao servidor.
3. Configure e provisione tudo em 1 comando:

```powershell
cd e:\Kairos\bot
copy .env.example .env
# Preencha DISCORD_TOKEN, DISCORD_CLIENT_ID e DISCORD_GUILD_ID em .env

npm install
npm test
npm run setup-server -- --sync-site
npm run build
npm start
```
