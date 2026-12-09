import {
  ActivityType,
  ChannelType,
  Client,
  EmbedBuilder,
  Events,
  GatewayIntentBits,
  MessageFlags,
  type TextChannel,
} from "discord.js";
import { BRAND_VERMILION, loadConfig } from "./config.js";
import {
  handleButtonInteraction,
  handleSlashCommand,
  handleStringSelectMenu,
} from "./commands.js";
import { t } from "./i18n.js";
import { startLiveBoardLoop } from "./live-board.js";
import { handleModalSubmit } from "./modals.js";
import { startReleaseWatcher } from "./release-watcher.js";

const cfg = loadConfig();

const client = new Client({
  intents: [GatewayIntentBits.Guilds, GatewayIntentBits.GuildMembers],
});

client.once(Events.ClientReady, (readyClient) => {
  console.log(
    `[KAIROS Bot] Online as ${readyClient.user.tag} (${readyClient.guilds.cache.size} guild(s)).`
  );
  readyClient.user.setActivity(t(cfg.defaultLocale, "presence.activity"), {
    type: ActivityType.Watching,
  });
  startReleaseWatcher(readyClient, cfg);
  startLiveBoardLoop(readyClient, cfg);
});

client.on(Events.GuildMemberAdd, async (member) => {
  try {
    const fighterRole = member.guild.roles.cache.find(
      (r) => r.name.toLowerCase() === "fighter"
    );
    if (fighterRole) {
      await member.roles.add(fighterRole).catch(() => {});
    }

    const findText = (slug: string) =>
      member.guild.channels.cache.find(
        (c): c is TextChannel =>
          c.type === ChannelType.GuildText && c.name.toLowerCase().endsWith(slug)
      );

    const welcomeChannel = findText("welcome") ?? findText("boas-vindas");
    const rolesChannel = findText("roles") ?? welcomeChannel;
    const downloadsChannel = findText("downloads") ?? welcomeChannel;
    const target = welcomeChannel ?? member.guild.systemChannel;

    if (target && target.isTextBased()) {
      const embed = new EmbedBuilder()
        .setColor(BRAND_VERMILION)
        .setTitle(t(cfg.defaultLocale, "welcome.dm_title"))
        .setDescription(
          t(cfg.defaultLocale, "welcome.dm_body", {
            userId: member.id,
            rolesId: rolesChannel?.id ?? target.id,
            downloadsId: downloadsChannel?.id ?? target.id,
          })
        );
      await target.send({ embeds: [embed] });
    }
  } catch (err) {
    console.warn("[KAIROS Bot] GuildMemberAdd warning:", err);
  }
});

client.on(Events.InteractionCreate, async (interaction) => {
  try {
    if (interaction.isChatInputCommand()) {
      await handleSlashCommand(interaction, cfg);
      return;
    }
    if (interaction.isButton()) {
      await handleButtonInteraction(interaction, cfg);
      return;
    }
    if (interaction.isStringSelectMenu()) {
      await handleStringSelectMenu(interaction);
      return;
    }
    if (interaction.isModalSubmit()) {
      await handleModalSubmit(interaction);
      return;
    }
  } catch (err) {
    console.error("[KAIROS Bot] Interaction error:", err);
    if (interaction.isRepliable()) {
      const msg = t(cfg.defaultLocale, "errors.command_failed");
      if (interaction.deferred || interaction.replied) {
        await interaction.editReply({ content: msg }).catch(() => {});
      } else {
        await interaction
          .reply({ content: msg, flags: MessageFlags.Ephemeral })
          .catch(() => {});
      }
    }
  }
});

client.login(cfg.token).catch((err) => {
  console.error("[KAIROS Bot] Login failed:", err);
  process.exit(1);
});
