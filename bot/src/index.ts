import {
  ActivityType,
  ChannelType,
  Client,
  EmbedBuilder,
  Events,
  GatewayIntentBits,
  type TextChannel,
} from "discord.js";
import { BRAND_VERMILION, loadConfig } from "./config.js";
import { handleSlashCommand } from "./commands.js";

const cfg = loadConfig();

const client = new Client({
  intents: [GatewayIntentBits.Guilds, GatewayIntentBits.GuildMembers],
});

client.once(Events.ClientReady, (readyClient) => {
  console.log(`[KAIROS Bot] Conectado como ${readyClient.user.tag} (${readyClient.guilds.cache.size} servidor(es)).`);
  readyClient.user.setActivity("KAIROS 3D Arena | /download", {
    type: ActivityType.Watching,
  });
});

client.on(Events.GuildMemberAdd, async (member) => {
  try {
    const fighterRole = member.guild.roles.cache.find(
      (r) => r.name.toLowerCase() === "lutador"
    );
    if (fighterRole) {
      await member.roles.add(fighterRole, "Cargo automático ao entrar no servidor KAIROS").catch(() => {});
    }

    const welcomeChannel = member.guild.channels.cache.find(
      (c): c is TextChannel =>
        c.type === ChannelType.GuildText && c.name.toLowerCase() === "boas-vindas"
    );
    const target = welcomeChannel ?? member.guild.systemChannel;
    if (target && target.isTextBased()) {
      const embed = new EmbedBuilder()
        .setColor(BRAND_VERMILION)
        .setTitle("Novo Lutador na Arena!")
        .setDescription(
          [
            `Bem-vindo(a), <@${member.id}>!`,
            "",
            "• Baixe o jogo com `/download` ou confira `#downloads`",
            "• Procure oponentes em `#procurar-partida` ou veja salas ao vivo com `/lobbies`",
            "• Crie personagens e pacotes `.kpack` em `#mod-studio-ajuda`",
          ].join("\n")
        );
      await target.send({ embeds: [embed] });
    }
  } catch (err) {
    console.warn("[KAIROS Bot] Falha ao processar GuildMemberAdd:", err);
  }
});

client.on(Events.InteractionCreate, async (interaction) => {
  if (!interaction.isChatInputCommand()) return;
  try {
    await handleSlashCommand(interaction, cfg);
  } catch (err) {
    console.error(`[KAIROS Bot] Erro no comando /${interaction.commandName}:`, err);
    const msg = "Ocorreu um erro ao executar este comando.";
    if (interaction.deferred || interaction.replied) {
      await interaction.editReply({ content: msg }).catch(() => {});
    } else {
      await interaction.reply({ content: msg, ephemeral: true }).catch(() => {});
    }
  }
});

client.login(cfg.token).catch((err) => {
  console.error("[KAIROS Bot] Falha no login:", err);
  process.exit(1);
});
