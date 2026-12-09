import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  ChannelType,
  EmbedBuilder,
  type Client,
  type TextChannel,
} from "discord.js";
import { BRAND_CYAN, BRAND_GREEN, BRAND_VERMILION, type BotConfig } from "./config.js";
import { t, type BotLocale } from "./i18n.js";
import { fetchLeaderboard, fetchPublicLobbies, fetchSignalHealth } from "./kairos-api.js";
import { getLeaderboardPointer, getTopDuelists, setLeaderboardPointer } from "./store.js";

const BOARD_REFRESH_MS = 5 * 60 * 1000;

export async function buildLiveBoardPayload(cfg: BotConfig, locale: BotLocale) {
  const [health, lobbies, onlineRank] = await Promise.all([
    fetchSignalHealth(cfg.signalUrl),
    fetchPublicLobbies(cfg.signalUrl),
    fetchLeaderboard(cfg.signalUrl),
  ]);
  const topDuels = getTopDuelists(5);

  const signalVal = [
    health.ok
      ? `🟢 ${t(locale, "commands.status.signal_online", { ms: health.latencyMs })}`
      : `🟡 ${t(locale, "commands.status.signal_offline")}`,
    `• ${t(locale, "commands.status.field_lobbies")}: \`${lobbies.length}\``,
  ].join("\n");

  const eloVal =
    onlineRank.length > 0
      ? onlineRank
          .slice(0, 5)
          .map((r, idx) => `**#${idx + 1}** \`${r.elo} ELO\` — **${r.player_name}** (${r.wins}W/${r.losses}L)`)
          .join("\n")
      : t(locale, "panels.board_no_elo");

  const duelsVal =
    topDuels.length > 0
      ? topDuels
          .map((d, idx) => `**#${idx + 1}** <@${d.userId}> — \`${d.xp} XP\` (${d.wins}W/${d.losses}L)`)
          .join("\n")
      : t(locale, "panels.board_no_duels");

  const embed = new EmbedBuilder()
    .setColor(health.ok ? BRAND_CYAN : BRAND_VERMILION)
    .setTitle(t(locale, "panels.board_title"))
    .addFields(
      { name: t(locale, "panels.board_signal_field"), value: signalVal },
      { name: t(locale, "panels.board_elo_field"), value: eloVal, inline: true },
      { name: t(locale, "panels.board_duels_field"), value: duelsVal, inline: true }
    )
    .setTimestamp(new Date())
    .setFooter({ text: cfg.signalUrl });

  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId("kairos:board:refresh")
      .setLabel(t(locale, "panels.board_btn_refresh"))
      .setEmoji("🔄")
      .setStyle(ButtonStyle.Primary),
    new ButtonBuilder()
      .setStyle(ButtonStyle.Link)
      .setLabel(t(locale, "commands.status.btn_insights"))
      .setURL(`${cfg.siteUrl}/insights/`)
  );

  return { embeds: [embed], components: [row] };
}

export async function ensureLiveBoardMessage(
  channel: TextChannel,
  cfg: BotConfig,
  locale: BotLocale,
  forceRefresh = false
): Promise<boolean> {
  const ptr = getLeaderboardPointer();
  const payload = await buildLiveBoardPayload(cfg, locale);

  if (ptr && ptr.channelId === channel.id) {
    const existing = await channel.messages.fetch(ptr.messageId).catch(() => null);
    if (existing) {
      if (forceRefresh) {
        await existing.edit(payload).catch(() => {});
        return true;
      }
      return false;
    }
  }

  const sent = await channel.send(payload);
  setLeaderboardPointer({ channelId: channel.id, messageId: sent.id });
  return true;
}

export function startLiveBoardLoop(client: Client, cfg: BotConfig): void {
  const tick = async () => {
    const ptr = getLeaderboardPointer();
    if (!ptr) return;
    try {
      const ch = await client.channels.fetch(ptr.channelId).catch(() => null);
      if (!ch || ch.type !== ChannelType.GuildText) return;
      const msg = await ch.messages.fetch(ptr.messageId).catch(() => null);
      if (!msg) return;
      const payload = await buildLiveBoardPayload(cfg, cfg.defaultLocale);
      await msg.edit(payload).catch(() => {});
    } catch {
      // ignore transient network errors on background refresh
    }
  };

  setInterval(() => {
    void tick();
  }, BOARD_REFRESH_MS).unref();
}
