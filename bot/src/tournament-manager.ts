import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  EmbedBuilder,
  MessageFlags,
  PermissionFlagsBits,
  type ButtonInteraction,
  type ChatInputCommandInteraction,
} from "discord.js";
import { BRAND_AMBER, BRAND_CYAN, BRAND_GREEN } from "./config.js";
import { resolveLocale, t, type BotLocale } from "./i18n.js";

interface TournamentState {
  id: string;
  name: string;
  size: number;
  hostId: string;
  locale: BotLocale;
  players: string[];
  started: boolean;
  round: number;
  activeQueue: string[];
  nextRoundWinners: string[];
}

const TOURNAMENTS = new Map<string, TournamentState>();

function buildLobbyPayload(tr: TournamentState, locale: BotLocale) {
  const listText =
    tr.players.length > 0
      ? tr.players.map((id, idx) => `${idx + 1}. <@${id}>`).join("\n")
      : t(locale, "commands.tournament.roster_empty");

  const embed = new EmbedBuilder()
    .setColor(BRAND_AMBER)
    .setTitle(t(locale, "commands.tournament.title", { name: tr.name, size: tr.size }))
    .setDescription(t(locale, "commands.tournament.open_body", { hostId: tr.hostId }))
    .addFields({
      name: t(locale, "commands.tournament.roster_field", {
        count: tr.players.length,
        max: tr.size,
      }),
      value: listText,
    });

  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId(`kairos:tourney:join:${tr.id}`)
      .setLabel(t(locale, "commands.tournament.btn_join"))
      .setStyle(ButtonStyle.Success),
    new ButtonBuilder()
      .setCustomId(`kairos:tourney:leave:${tr.id}`)
      .setLabel(t(locale, "commands.tournament.btn_leave"))
      .setStyle(ButtonStyle.Secondary),
    new ButtonBuilder()
      .setCustomId(`kairos:tourney:start:${tr.id}`)
      .setLabel(t(locale, "commands.tournament.btn_start"))
      .setStyle(ButtonStyle.Primary)
  );

  return { embeds: [embed], components: [row] };
}

function buildActiveMatchPayload(tr: TournamentState, locale: BotLocale) {
  const p1Id = tr.activeQueue[0];
  const p2Id = tr.activeQueue[1];
  const remaining = tr.activeQueue
    .slice(2)
    .map((id) => `<@${id}>`)
    .join(" · ");

  const embed = new EmbedBuilder()
    .setColor(BRAND_CYAN)
    .setTitle(t(locale, "commands.tournament.title", { name: tr.name, size: tr.size }))
    .setDescription(
      t(locale, "commands.tournament.round_body", {
        round: tr.round,
        p1Id,
        p2Id,
        queue: remaining || "—",
      })
    );

  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId(`kairos:tourney:win:${tr.id}:0`)
      .setLabel(t(locale, "commands.tournament.btn_p1_win"))
      .setStyle(ButtonStyle.Danger),
    new ButtonBuilder()
      .setCustomId(`kairos:tourney:win:${tr.id}:1`)
      .setLabel(t(locale, "commands.tournament.btn_p2_win"))
      .setStyle(ButtonStyle.Primary)
  );

  return { embeds: [embed], components: [row] };
}

export async function handleTournamentSlash(
  interaction: ChatInputCommandInteraction
): Promise<void> {
  const locale = resolveLocale(interaction.locale);
  const name = (interaction.options.getString("name", true) ?? "KAIROS Cup").trim();
  const size = interaction.options.getInteger("size", true) === 8 ? 8 : 4;
  const id = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 5)}`;

  const tr: TournamentState = {
    id,
    name,
    size,
    hostId: interaction.user.id,
    locale,
    players: [interaction.user.id],
    started: false,
    round: 1,
    activeQueue: [],
    nextRoundWinners: [],
  };
  TOURNAMENTS.set(id, tr);

  await interaction.reply(buildLobbyPayload(tr, locale));
}

export async function handleTournamentButton(interaction: ButtonInteraction): Promise<void> {
  const locale = resolveLocale(interaction.locale);
  const parts = interaction.customId.split(":");
  const action = parts[2];
  const id = parts[3] ?? "";
  const tr = TOURNAMENTS.get(id);

  if (!tr) {
    await interaction.reply({
      content: t(locale, "commands.duel.expired"),
      flags: MessageFlags.Ephemeral,
    });
    return;
  }

  if (action === "join" && !tr.started) {
    if (!tr.players.includes(interaction.user.id)) {
      if (tr.players.length >= tr.size) {
        await interaction.reply({
          content: t(locale, "commands.tournament.full"),
          flags: MessageFlags.Ephemeral,
        });
        return;
      }
      tr.players.push(interaction.user.id);
    }
    await interaction.update(buildLobbyPayload(tr, tr.locale));
    return;
  }

  if (action === "leave" && !tr.started) {
    tr.players = tr.players.filter((p) => p !== interaction.user.id);
    await interaction.update(buildLobbyPayload(tr, tr.locale));
    return;
  }

  const isAdmin = interaction.memberPermissions?.has(PermissionFlagsBits.Administrator) ?? false;
  if (interaction.user.id !== tr.hostId && !isAdmin) {
    await interaction.reply({
      content: t(locale, "commands.tournament.only_host"),
      flags: MessageFlags.Ephemeral,
    });
    return;
  }

  if (action === "start" && !tr.started) {
    if (tr.players.length < 2) {
      await interaction.reply({
        content: t(locale, "commands.tournament.need_two"),
        flags: MessageFlags.Ephemeral,
      });
      return;
    }
    tr.started = true;
    tr.round = 1;
    tr.activeQueue = [...tr.players];
    tr.nextRoundWinners = [];

    if (tr.activeQueue.length % 2 === 1) {
      const byePlayer = tr.activeQueue.pop();
      if (byePlayer) tr.nextRoundWinners.push(byePlayer);
    }
    await interaction.update(buildActiveMatchPayload(tr, tr.locale));
    return;
  }

  if (action === "win" && tr.started) {
    const winIdx = parts[4] === "1" ? 1 : 0;
    const winnerId = tr.activeQueue[winIdx];
    tr.activeQueue = tr.activeQueue.slice(2);
    if (winnerId) tr.nextRoundWinners.push(winnerId);

    while (tr.activeQueue.length < 2) {
      if (tr.activeQueue.length === 1) {
        const bye = tr.activeQueue.shift();
        if (bye) tr.nextRoundWinners.push(bye);
      }
      if (tr.nextRoundWinners.length <= 1) {
        const champId = tr.nextRoundWinners[0] ?? winnerId ?? tr.hostId;
        TOURNAMENTS.delete(id);
        const champEmbed = new EmbedBuilder()
          .setColor(BRAND_GREEN)
          .setTitle(t(tr.locale, "commands.tournament.champ_title", { name: tr.name }))
          .setDescription(
            t(tr.locale, "commands.tournament.champ_body", {
              champId,
              count: tr.players.length,
            })
          );
        await interaction.update({ embeds: [champEmbed], components: [] });
        return;
      }

      tr.round += 1;
      tr.activeQueue = [...tr.nextRoundWinners];
      tr.nextRoundWinners = [];
      if (tr.activeQueue.length % 2 === 1) {
        const bye = tr.activeQueue.pop();
        if (bye) tr.nextRoundWinners.push(bye);
      }
    }

    await interaction.update(buildActiveMatchPayload(tr, tr.locale));
  }
}
