import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  ChannelType,
  EmbedBuilder,
  type Client,
  type TextChannel,
} from "discord.js";
import { BRAND_GREEN, type BotConfig } from "./config.js";
import { t } from "./i18n.js";
import { fetchLatestRelease } from "./kairos-api.js";

const POLL_INTERVAL_MS = 15 * 60 * 1000;

export function startReleaseWatcher(client: Client, cfg: BotConfig): void {
  if (!cfg.enableReleaseWatcher) return;

  let lastSeenTag: string | null = null;

  const checkOnce = async () => {
    try {
      const release = await fetchLatestRelease(cfg.githubRepo);
      if (!lastSeenTag) {
        lastSeenTag = release.tag;
        return;
      }
      if (release.tag === lastSeenTag) {
        return;
      }
      lastSeenTag = release.tag;

      const guild = client.guilds.cache.get(cfg.guildId) ?? (await client.guilds.fetch(cfg.guildId).catch(() => null));
      if (!guild) return;
      await guild.channels.fetch();

      const announcements = guild.channels.cache.find(
        (c): c is TextChannel =>
          c.type === ChannelType.GuildText && c.name.toLowerCase().endsWith("announcements")
      );
      if (!announcements) return;

      const pingRole = guild.roles.cache.find(
        (r) => r.name.toLowerCase() === "devlog & patches"
      );

      const embed = new EmbedBuilder()
        .setColor(BRAND_GREEN)
        .setTitle(t(cfg.defaultLocale, "watcher.title", { tag: release.tag }))
        .setDescription(t(cfg.defaultLocale, "watcher.body", { tag: release.tag }));

      const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(cfg.defaultLocale, "commands.download.btn_win_exe"))
          .setURL(release.winInstallerUrl),
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(cfg.defaultLocale, "commands.download.btn_win_zip"))
          .setURL(release.winZipUrl),
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(cfg.defaultLocale, "commands.download.btn_linux"))
          .setURL(release.linuxTarUrl),
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(cfg.defaultLocale, "commands.download.btn_site"))
          .setURL(`${cfg.siteUrl}/download/`)
      );

      await announcements.send({
        content: pingRole ? `<@&${pingRole.id}>` : undefined,
        embeds: [embed],
        components: [row],
      });
    } catch (err) {
      console.warn("[KAIROS ReleaseWatcher] Check skipped:", err);
    }
  };

  void checkOnce();
  setInterval(() => {
    void checkOnce();
  }, POLL_INTERVAL_MS).unref();
}
