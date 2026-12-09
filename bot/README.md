# KAIROS Discord Bot & Auto-Setup do Servidor

Bot oficial do ecossistema **KAIROS** (`discord.js` v14 + TypeScript).  
Inclui **construção automática completa do servidor em 1 comando** + comandos ao vivo conectados ao servidor de matchmaking `kairos-signal` e ao GitHub Releases.

---

## O que o setup automático cria no seu servidor

- **Ícone oficial:** aplica `site/public/icon-512.png` automaticamente.
- **Cargos:** `Founder`, `Moderador`, `Criador de Mods`, `Campeão`, `Lutador`.
- **Categorias e canais prontos:**
  - `📢 INFORMAÇÕES` (somente leitura para `@everyone`): `#boas-vindas`, `#regras`, `#anuncios`, `#downloads`
  - `⚔️ ARENA & COMBATE`: `#geral`, `#procurar-partida`, `#torneios`, `#replays-clips`
  - `🛠️ MOD STUDIO (.KPACK)`: `#mod-studio-ajuda`, `#vitrine-de-mods`, `#feedback-bugs`
  - `🎙️ ARENAS DE VOZ`: `Lobby 1 (1v1)`, `Lobby 2 (1v1)`, `Torneio / Stream`
- **Mensagens iniciais fixadas** e **convite permanente sem expiração** (opcionalmente salvo direto em `site/site.config.json`).

---

## Passo a passo de ativação (3 minutos)

### 1. Crie o servidor vazio no Discord
- Abra o Discord e clique em **`+` (Adicionar servidor) -> Criar meu próprio -> Para um clube ou comunidade -> `KAIROS Official`**.
- Copie o **ID do Servidor**: ative *Configurações de Usuário -> Avançado -> Modo Desenvolvedor*, clique com botão direito no nome do servidor e clique em **Copiar ID do servidor** (`DISCORD_GUILD_ID`).

### 2. Crie a aplicação do Bot no Discord Developer Portal
1. Acesse <https://discord.com/developers/applications> -> **New Application** (`KAIROS Bot`).
2. Copie o **Application ID** (`DISCORD_CLIENT_ID`).
3. Na aba **Bot**:
   - Ative **SERVER MEMBERS INTENT** (necessário para dar o cargo `Lutador` e dar boas-vindas ao entrar).
   - Clique em **Reset Token** e copie o Token secreto (`DISCORD_TOKEN`).
4. Na aba **OAuth2 -> URL Generator**:
   - Marque `bot` e `applications.commands`.
   - Em **Bot Permissions**, marque **`Administrator`** (necessário para o bot criar canais, categorias, cargos e gerar o convite permanente).
   - Abra a URL gerada e adicione o bot ao servidor `KAIROS Official`.

### 3. Configure e rode o auto-setup
No terminal dentro da pasta `e:\Kairos\bot`:

```powershell
copy .env.example .env
# Preencha DISCORD_TOKEN, DISCORD_CLIENT_ID e DISCORD_GUILD_ID no arquivo .env

npm install
npm run setup-server -- --sync-site
```

Pronto! O script vai criar todos os canais, cargos, mensagens fixadas, registrar os slash commands, atualizar `site/site.config.json` com o link de convite permanente e exibir o link no terminal.

### 4. Deixe o bot rodando
Para testar localmente:
```powershell
npm run dev
```

Para produção contínua (`build` + `start`):
```powershell
npm run build
npm start
```

> **Dica de hospedagem gratuita 24/7:** o diretório `bot/` pode ser hospedado gratuitamente em serviços como **Discloud**, **Railway** ou **Render (Background Worker / Node)** configurando apenas as mesmas variáveis de ambiente do `.env`.

---

## Comandos disponíveis no Discord

- `/status` — Latência ao vivo do servidor `kairos-signal`, total de salas abertas e jogadores no ranking
- `/lobbies` — Lista as salas públicas abertas com código, quantidade de jogadores e hash lógico
- `/ranking` — Top 10 do Leaderboard ELO ao vivo
- `/download` — Links diretos da última release (Windows Installer `.exe`, Windows `.zip`, Linux `.tar.gz`, Site e GitHub)
- `/mods` — Mod Hub + pacotes iniciais `.kpack` para começar no Visual Mod Studio
- `/setup-server` — (Apenas Admin) Reexecuta a verificação de canais, cargos e convite permanente direto pelo chat
