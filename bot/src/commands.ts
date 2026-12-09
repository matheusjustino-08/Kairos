import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  ChannelType,
  EmbedBuilder,
  Locale as DiscordLocale,
  MessageFlags,
  PermissionFlagsBits,
  SlashCommandBuilder,
  type ButtonInteraction,
  type ChatInputCommandInteraction,
  type LocalizationMap,
} from "discord.js";
import {
  BRAND_AMBER,
  BRAND_CYAN,
  BRAND_GREEN,
  BRAND_VERMILION,
  type BotConfig,
} from "./config.js";
import { resolveLocale, t } from "./i18n.js";
import {
  fetchLatestRelease,
  fetchLeaderboard,
  fetchPublicLobbies,
  fetchSignalHealth,
} from "./kairos-api.js";
import { buildSelfRolePanels, provisionKairosServer } from "./server-blueprint.js";

function locs(key: string): LocalizationMap {
  return {
    [DiscordLocale.PortugueseBR]: t("pt-BR", key),
    [DiscordLocale.SpanishES]: t("es", key),
    [DiscordLocale.SpanishLATAM]: t("es", key),
  };
}

const FIGHTER_STATS: Record<
  string,
  { color: number; speed: number; range: number; damage: number; defense: number }
> = {
  kuro: { color: BRAND_GREEN, speed: 3, range: 5, damage: 3, defense: 4 },
  kaze: { color: BRAND_VERMILION, speed: 5, range: 2, damage: 4, defense: 2 },
  tetsuo: { color: BRAND_AMBER, speed: 2, range: 3, damage: 5, defense: 5 },
  vex: { color: BRAND_CYAN, speed: 3, range: 5, damage: 4, defense: 2 },
};

const ARENA_COLORS: Record<string, number> = {
  octagon_dojo: BRAND_CYAN,
  sky_platform: BRAND_VERMILION,
  grand_hall: BRAND_AMBER,
};

function pips(n: number): string {
  return "■".repeat(Math.max(0, Math.min(5, n))) + "□".repeat(Math.max(0, 5 - n));
}

export function slashCommandBuilders() {
  return [
    new SlashCommandBuilder()
      .setName("status")
      .setDescription(t("en", "commands.status.description"))
      .setDescriptionLocalizations(locs("commands.status.description")),

    new SlashCommandBuilder()
      .setName("lobbies")
      .setDescription(t("en", "commands.lobbies.description"))
      .setDescriptionLocalizations(locs("commands.lobbies.description")),

    new SlashCommandBuilder()
      .setName("lfg")
      .setDescription(t("en", "commands.lfg.description"))
      .setDescriptionLocalizations(locs("commands.lfg.description"))
      .addStringOption((opt) =>
        opt
          .setName("region")
          .setDescription(t("en", "commands.lfg.opt_region"))
          .setDescriptionLocalizations(locs("commands.lfg.opt_region"))
          .setRequired(true)
          .addChoices(
            { name: "South America (SA)", value: "SA" },
            { name: "North America (NA)", value: "NA" },
            { name: "Europe (EU)", value: "EU" },
            { name: "Global / Any", value: "ANY" }
          )
      )
      .addStringOption((opt) =>
        opt
          .setName("mode")
          .setDescription(t("en", "commands.lfg.opt_mode"))
          .setDescriptionLocalizations(locs("commands.lfg.opt_mode"))
          .setRequired(true)
          .addChoices(
            { name: "1v1 Rollback (Casual / FT5)", value: "1v1 Casual" },
            { name: "Ranked ELO", value: "Ranked ELO" },
            { name: "8-Player Arcade Lobby", value: "8P Arcade Lobby" },
            { name: "Training Sparring", value: "Training" }
          )
      )
      .addStringOption((opt) =>
        opt
          .setName("code")
          .setDescription(t("en", "commands.lfg.opt_code"))
          .setDescriptionLocalizations(locs("commands.lfg.opt_code"))
          .setRequired(false)
          .setMaxLength(12)
      )
      .addStringOption((opt) =>
        opt
          .setName("note")
          .setDescription(t("en", "commands.lfg.opt_note"))
          .setDescriptionLocalizations(locs("commands.lfg.opt_note"))
          .setRequired(false)
          .setMaxLength(120)
      ),

    new SlashCommandBuilder()
      .setName("ranking")
      .setDescription(t("en", "commands.ranking.description"))
      .setDescriptionLocalizations(locs("commands.ranking.description")),

    new SlashCommandBuilder()
      .setName("fighter")
      .setDescription(t("en", "commands.fighter.description"))
      .setDescriptionLocalizations(locs("commands.fighter.description"))
      .addStringOption((opt) =>
        opt
          .setName("name")
          .setDescription(t("en", "commands.fighter.opt_name"))
          .setDescriptionLocalizations(locs("commands.fighter.opt_name"))
          .setRequired(true)
          .addChoices(
            { name: "KURO — Kinetic Sentinel", value: "kuro" },
            { name: "KAZE — Crimson Gale", value: "kaze" },
            { name: "TETSUO — Iron Bastion", value: "tetsuo" },
            { name: "VEX — Arcane Artificer", value: "vex" }
          )
      ),

    new SlashCommandBuilder()
      .setName("arena")
      .setDescription(t("en", "commands.arena.description"))
      .setDescriptionLocalizations(locs("commands.arena.description"))
      .addStringOption((opt) =>
        opt
          .setName("name")
          .setDescription(t("en", "commands.arena.opt_name"))
          .setDescriptionLocalizations(locs("commands.arena.opt_name"))
          .setRequired(true)
          .addChoices(
            { name: "Octagon Dojo (Standard)", value: "octagon_dojo" },
            { name: "Sky Platform (Compact)", value: "sky_platform" },
            { name: "Grand Hall (Wide)", value: "grand_hall" }
          )
      ),

    new SlashCommandBuilder()
      .setName("download")
      .setDescription(t("en", "commands.download.description"))
      .setDescriptionLocalizations(locs("commands.download.description")),

    new SlashCommandBuilder()
      .setName("mods")
      .setDescription(t("en", "commands.mods.description"))
      .setDescriptionLocalizations(locs("commands.mods.description")),

    new SlashCommandBuilder()
      .setName("verify-mod")
      .setDescription(t("en", "commands.verify_mod.description"))
      .setDescriptionLocalizations(locs("commands.verify_mod.description")),

    new SlashCommandBuilder()
      .setName("roles-panel")
      .setDescription(t("en", "commands.roles_panel.description"))
      .setDescriptionLocalizations(locs("commands.roles_panel.description"))
      .setDefaultMemberPermissions(PermissionFlagsBits.Administrator),

    new SlashCommandBuilder()
      .setName("setup-server")
      .setDescription(t("en", "commands.setup_server.description"))
      .setDescriptionLocalizations(locs("commands.setup_server.description"))
      .setDefaultMemberPermissions(PermissionFlagsBits.Administrator),
  ];
}

export function slashCommandPayloads() {
  return slashCommandBuilders().map((b) => b.toJSON());
}

export async function handleSlashCommand(
  interaction: ChatInputCommandInteraction,
  cfg: BotConfig
): Promise<void> {
  const locale = resolveLocale(interaction.locale);

  switch (interaction.commandName) {
    case "status": {
      await interaction.deferReply();
      const [health, lobbies, leaderboard] = await Promise.all([
        fetchSignalHealth(cfg.signalUrl),
        fetchPublicLobbies(cfg.signalUrl),
        fetchLeaderboard(cfg.signalUrl),
      ]);
      const embed = new EmbedBuilder()
        .setColor(health.ok ? BRAND_GREEN : BRAND_VERMILION)
        .setTitle(t(locale, "commands.status.title"))
        .addFields(
          {
            name: t(locale, "commands.status.field_signal"),
            value: health.ok
              ? t(locale, "commands.status.signal_online", { ms: health.latencyMs })
              : t(locale, "commands.status.signal_offline"),
            inline: true,
          },
          {
            name: t(locale, "commands.status.field_lobbies"),
            value: `${lobbies.length}`,
            inline: true,
          },
          {
            name: t(locale, "commands.status.field_ranked"),
            value: `${leaderboard.length}`,
            inline: true,
          }
        )
        .setFooter({ text: cfg.signalUrl });

      const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(locale, "commands.status.btn_website"))
          .setURL(cfg.siteUrl),
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(locale, "commands.status.btn_insights"))
          .setURL(`${cfg.siteUrl}/insights/`)
      );
      await interaction.editReply({ embeds: [embed], components: [row] });
      break;
    }

    case "lobbies": {
      await interaction.deferReply();
      const lobbies = await fetchPublicLobbies(cfg.signalUrl);
      const embed = new EmbedBuilder()
        .setColor(BRAND_CYAN)
        .setTitle(t(locale, "commands.lobbies.title"));

      if (lobbies.length === 0) {
        embed.setDescription(t(locale, "commands.lobbies.empty"));
      } else {
        const lines = lobbies.slice(0, 10).map((room) =>
          t(locale, "commands.lobbies.room_line", {
            code: room.code,
            name: room.name,
            players: room.player_count,
            max: room.max_players,
            region: room.region,
            hash: room.logic_hash_short,
          })
        );
        embed.setDescription(lines.join("\n"));
      }
      await interaction.editReply({ embeds: [embed] });
      break;
    }

    case "lfg": {
      const region = interaction.options.getString("region", true);
      const mode = interaction.options.getString("mode", true);
      const rawCode = (interaction.options.getString("code") ?? "").trim().toUpperCase();
      const rawNote = (interaction.options.getString("note") ?? "").trim();

      const codeDisplay = rawCode || t(locale, "commands.lfg.code_open");
      const noteDisplay = rawNote || t(locale, "commands.lfg.note_default");
      const pingRole = interaction.guild?.roles.cache.find(
        (r) => r.name.toLowerCase() === "matchmaking ping"
      );

      const embed = new EmbedBuilder()
        .setColor(BRAND_VERMILION)
        .setTitle(t(locale, "commands.lfg.title", { mode }))
        .setDescription(
          t(locale, "commands.lfg.body", {
            userId: interaction.user.id,
            region,
            mode,
            code: codeDisplay,
            note: noteDisplay,
          })
        )
        .addFields({
          name: t(locale, "commands.lfg.challengers_field", { count: 0 }),
          value: t(locale, "commands.lfg.challengers_none"),
        });

      const joinCode = rawCode.replace(/[^A-Z0-9_-]/g, "").slice(0, 12) || "OPEN";
      const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
        new ButtonBuilder()
          .setCustomId(`kairos:lfg:join:${interaction.user.id}:${joinCode}`)
          .setLabel(t(locale, "commands.lfg.btn_join"))
          .setStyle(ButtonStyle.Success)
      );

      await interaction.reply({
        content: pingRole ? `<@&${pingRole.id}>` : undefined,
        embeds: [embed],
        components: [row],
      });
      break;
    }

    case "ranking": {
      await interaction.deferReply();
      const leaderboard = await fetchLeaderboard(cfg.signalUrl);
      const embed = new EmbedBuilder()
        .setColor(BRAND_VERMILION)
        .setTitle(t(locale, "commands.ranking.title"));

      if (leaderboard.length === 0) {
        embed.setDescription(t(locale, "commands.ranking.empty"));
      } else {
        const rows = leaderboard.slice(0, 10).map((r, i) => {
          const total = r.wins + r.losses;
          const winrate = total > 0 ? Math.round((r.wins / total) * 100) : 0;
          return t(locale, "commands.ranking.row", {
            rank: i + 1,
            elo: r.elo,
            name: r.player_name,
            wins: r.wins,
            losses: r.losses,
            winrate,
          });
        });
        embed.setDescription(rows.join("\n"));
      }
      await interaction.editReply({ embeds: [embed] });
      break;
    }

    case "fighter": {
      const id = interaction.options.getString("name", true);
      const stats = FIGHTER_STATS[id] ?? FIGHTER_STATS.kuro;
      const embed = new EmbedBuilder()
        .setColor(stats.color)
        .setTitle(`${t(locale, `fighters.${id}.name`)} — ${t(locale, `fighters.${id}.title`)}`)
        .setDescription(`**${t(locale, `fighters.${id}.archetype`)}**\n\n${t(locale, `fighters.${id}.bio`)}`)
        .addFields(
          {
            name: t(locale, "commands.fighter.stats_field"),
            value: t(locale, "commands.fighter.stats_format", {
              speed: pips(stats.speed),
              range: pips(stats.range),
              damage: pips(stats.damage),
              defense: pips(stats.defense),
            }),
            inline: true,
          },
          {
            name: t(locale, "commands.fighter.moves_field"),
            value: t(locale, `fighters.${id}.moves`),
            inline: true,
          },
          {
            name: t(locale, "commands.fighter.gameplan_field"),
            value: t(locale, `fighters.${id}.gameplan`),
          }
        );
      await interaction.reply({ embeds: [embed] });
      break;
    }

    case "arena": {
      const id = interaction.options.getString("name", true);
      const color = ARENA_COLORS[id] ?? BRAND_CYAN;
      const embed = new EmbedBuilder()
        .setColor(color)
        .setTitle(t(locale, `arenas.${id}.name`))
        .setDescription(t(locale, `arenas.${id}.desc`))
        .addFields(
          {
            name: t(locale, "commands.arena.tag_field"),
            value: t(locale, `arenas.${id}.tag`),
            inline: true,
          },
          {
            name: t(locale, "commands.arena.tactics_field"),
            value: t(locale, `arenas.${id}.tactics`),
          }
        );
      await interaction.reply({ embeds: [embed] });
      break;
    }

    case "download": {
      await interaction.deferReply();
      const release = await fetchLatestRelease(cfg.githubRepo);
      const embed = new EmbedBuilder()
        .setColor(BRAND_GREEN)
        .setTitle(t(locale, "commands.download.title", { tag: release.tag }))
        .setDescription(t(locale, "commands.download.body", { tag: release.tag }));

      const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(locale, "commands.download.btn_win_exe"))
          .setURL(release.winInstallerUrl),
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(locale, "commands.download.btn_win_zip"))
          .setURL(release.winZipUrl),
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(locale, "commands.download.btn_linux"))
          .setURL(release.linuxTarUrl),
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(locale, "commands.download.btn_site"))
          .setURL(`${cfg.siteUrl}/download/`)
      );
      if (cfg.itchUrl) {
        row.addComponents(
          new ButtonBuilder()
            .setStyle(ButtonStyle.Link)
            .setLabel(t(locale, "commands.download.btn_itch"))
            .setURL(cfg.itchUrl)
        );
      }

      await interaction.editReply({ embeds: [embed], components: [row] });
      break;
    }

    case "mods": {
      const embed = new EmbedBuilder()
        .setColor(BRAND_VERMILION)
        .setTitle(t(locale, "commands.mods.title"))
        .setDescription(t(locale, "commands.mods.body", { siteUrl: cfg.siteUrl }));

      const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(locale, "commands.mods.btn_hub"))
          .setURL(`${cfg.siteUrl}/mods/`),
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(locale, "commands.mods.btn_template_fighter"))
          .setURL(`${cfg.siteUrl}/downloads/examples/template_fighter.kpack`),
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(locale, "commands.mods.btn_soundtrack"))
          .setURL(`${cfg.siteUrl}/downloads/examples/soundtrack_example.kpack`),
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(locale, "commands.mods.btn_vfx"))
          .setURL(`${cfg.siteUrl}/downloads/examples/vfx_sfx_example.kpack`)
      );
      await interaction.reply({ embeds: [embed], components: [row] });
      break;
    }

    case "verify-mod": {
      const embed = new EmbedBuilder()
        .setColor(BRAND_CYAN)
        .setTitle(t(locale, "commands.verify_mod.title"))
        .setDescription(t(locale, "commands.verify_mod.body"));
      await interaction.reply({ embeds: [embed] });
      break;
    }

    case "roles-panel": {
      if (!interaction.channel || interaction.channel.type !== ChannelType.GuildText) {
        await interaction.reply({
          content: t(locale, "errors.guild_only"),
          flags: MessageFlags.Ephemeral,
        });
        return;
      }
      await interaction.deferReply({ flags: MessageFlags.Ephemeral });
      for (const panel of buildSelfRolePanels(locale)) {
        await interaction.channel.send(panel);
      }
      await interaction.editReply({
        content: t(locale, "commands.roles_panel.posted"),
      });
      break;
    }

    case "setup-server": {
      if (!interaction.guild) {
        await interaction.reply({
          content: t(locale, "errors.guild_only"),
          flags: MessageFlags.Ephemeral,
        });
        return;
      }
      await interaction.deferReply({ flags: MessageFlags.Ephemeral });
      const result = await provisionKairosServer(interaction.guild, cfg, false, locale);
      const embed = new EmbedBuilder()
        .setColor(BRAND_GREEN)
        .setTitle(t(locale, "commands.setup_server.title"))
        .setDescription(result.summary.map((s) => `• ${s}`).join("\n"));
      await interaction.editReply({ embeds: [embed] });
      break;
    }

    default:
      await interaction.reply({
        content: t(locale, "errors.unknown_command"),
        flags: MessageFlags.Ephemeral,
      });
  }
}

export async function handleButtonInteraction(
  interaction: ButtonInteraction
): Promise<void> {
  const locale = resolveLocale(interaction.locale);
  const id = interaction.customId;

  if (id.startsWith("kairos:role:")) {
    if (!interaction.guild) {
      await interaction.reply({
        content: t(locale, "errors.guild_only"),
        flags: MessageFlags.Ephemeral,
      });
      return;
    }
    const roleName = id.slice("kairos:role:".length);
    const member = await interaction.guild.members
      .fetch(interaction.user.id)
      .catch(() => null);
    if (!member) {
      await interaction.reply({
        content: t(locale, "errors.member_missing"),
        flags: MessageFlags.Ephemeral,
      });
      return;
    }

    const role = interaction.guild.roles.cache.find(
      (r) => r.name.toLowerCase() === roleName.toLowerCase()
    );
    if (!role) {
      await interaction.reply({
        content: t(locale, "errors.role_not_found", { role: roleName }),
        flags: MessageFlags.Ephemeral,
      });
      return;
    }

    try {
      if (member.roles.cache.has(role.id)) {
        await member.roles.remove(role);
        await interaction.reply({
          content: t(locale, "roles.toggled_removed", { role: role.name }),
          flags: MessageFlags.Ephemeral,
        });
      } else {
        await member.roles.add(role);
        await interaction.reply({
          content: t(locale, "roles.toggled_added", { role: role.name }),
          flags: MessageFlags.Ephemeral,
        });
      }
    } catch {
      await interaction.reply({
        content: t(locale, "errors.role_hierarchy", { role: role.name }),
        flags: MessageFlags.Ephemeral,
      });
    }
    return;
  }

  if (id.startsWith("kairos:lfg:join:")) {
    const rest = id.slice("kairos:lfg:join:".length);
    const [hostId, code] = rest.split(":");
    const rawEmbed = interaction.message.embeds[0];
    if (!rawEmbed) return;

    const updated = EmbedBuilder.from(rawEmbed);
    const currentField = updated.data.fields?.[0];
    const currentVal = currentField?.value ?? "";
    const mentionMatches: string[] = currentVal.match(/<@\d+>/g) ?? [];
    const userMention = `<@${interaction.user.id}>`;

    let added = false;
    let nextMentions: string[];
    if (mentionMatches.includes(userMention)) {
      nextMentions = mentionMatches.filter((m) => m !== userMention);
    } else {
      nextMentions = [...mentionMatches, userMention];
      added = true;
    }

    updated.setFields({
      name: t(locale, "commands.lfg.challengers_field", { count: nextMentions.length }),
      value:
        nextMentions.length > 0
          ? nextMentions.join(" · ")
          : t(locale, "commands.lfg.challengers_none"),
    });

    await interaction.update({ embeds: [updated] });
    await interaction.followUp({
      content: added
        ? t(locale, "commands.lfg.join_added", {
            hostId: hostId ?? interaction.user.id,
            code: code || "OPEN",
          })
        : t(locale, "commands.lfg.join_removed", {
            hostId: hostId ?? interaction.user.id,
          }),
      flags: MessageFlags.Ephemeral,
    });
  }
}
