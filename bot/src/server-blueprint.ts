import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  ActionRowBuilder,
  AttachmentBuilder,
  ButtonBuilder,
  ButtonStyle,
  ChannelType,
  EmbedBuilder,
  PermissionFlagsBits,
  StringSelectMenuBuilder,
  StringSelectMenuOptionBuilder,
  type CategoryChannel,
  type Guild,
  type MessageCreateOptions,
  type Role,
  type TextChannel,
} from "discord.js";
import {
  BRAND_AMBER,
  BRAND_CYAN,
  BRAND_GREEN,
  BRAND_VERMILION,
  type BotConfig,
} from "./config.js";
import { t, type BotLocale } from "./i18n.js";
import { fetchLatestRelease } from "./kairos-api.js";
import { ensureLiveBoardMessage } from "./live-board.js";
import { buildFeedbackPanel, buildModSubmitPanel } from "./modals.js";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "..", "..");

interface RoleSpec {
  name: string;
  color: number;
  hoist: boolean;
  mentionable: boolean;
}

interface TextChannelSpec {
  key: string;
  name: string;
  aliases?: string[];
  topic: string;
  readOnly: boolean;
}

interface CategorySpec {
  name: string;
  textChannels: TextChannelSpec[];
  voiceChannels: string[];
}

const ROLE_SPECS: RoleSpec[] = [
  { name: "Founder", color: BRAND_VERMILION, hoist: true, mentionable: false },
  { name: "Moderator", color: BRAND_AMBER, hoist: true, mentionable: true },
  { name: "Mod Creator", color: BRAND_GREEN, hoist: true, mentionable: false },
  { name: "Champion", color: BRAND_CYAN, hoist: true, mentionable: false },
  { name: "Fighter", color: 0xa8afbc, hoist: false, mentionable: false },
  { name: "English", color: 0x60a5fa, hoist: false, mentionable: false },
  { name: "Português", color: 0x34d399, hoist: false, mentionable: false },
  { name: "Español", color: 0xfbbf24, hoist: false, mentionable: false },
  { name: "Kuro Main", color: BRAND_GREEN, hoist: false, mentionable: false },
  { name: "Kaze Main", color: BRAND_VERMILION, hoist: false, mentionable: false },
  { name: "Tetsuo Main", color: BRAND_AMBER, hoist: false, mentionable: false },
  { name: "Vex Main", color: BRAND_CYAN, hoist: false, mentionable: false },
  { name: "Matchmaking Ping", color: 0xf97316, hoist: false, mentionable: true },
  { name: "Tournament Alerts", color: 0xeab308, hoist: false, mentionable: true },
  { name: "Mod Releases", color: 0x10b981, hoist: false, mentionable: true },
  { name: "Devlog & Patches", color: 0x38bdf8, hoist: false, mentionable: true },
];

const SERVER_BLUEPRINT: CategorySpec[] = [
  {
    name: "🏛️ START HERE",
    textChannels: [
      {
        key: "welcome",
        name: "⚡・welcome",
        aliases: ["welcome", "boas-vindas"],
        topic: "KAIROS Official Hub (EN · PT-BR · ES) — start here, downloads & slash commands.",
        readOnly: true,
      },
      {
        key: "rules",
        name: "📜・rules",
        aliases: ["rules", "regras"],
        topic: "Community guidelines, fair play & tournament integrity (EN · PT-BR · ES).",
        readOnly: true,
      },
      {
        key: "roles",
        name: "🎭・roles",
        aliases: ["roles"],
        topic: "Pick your Language (EN / PT-BR / ES), Main Fighter, and opt-in Pings.",
        readOnly: true,
      },
      {
        key: "announcements",
        name: "📢・announcements",
        aliases: ["announcements", "anuncios"],
        topic: "Official KAIROS releases, events & tournament announcements.",
        readOnly: true,
      },
      {
        key: "downloads",
        name: "⬇️・downloads",
        aliases: ["downloads"],
        topic: "Direct Windows Installer (.exe), Portable (.zip), Linux (.tar.gz) & itch.io links.",
        readOnly: true,
      },
      {
        key: "patch-notes",
        name: "📰・patch-notes",
        aliases: ["patch-notes"],
        topic: "Engine changelog, determinism milestones & devlog updates.",
        readOnly: true,
      },
    ],
    voiceChannels: [],
  },
  {
    name: "🌍 COMMUNITY CHAT",
    textChannels: [
      {
        key: "general-en",
        name: "🇺🇸・general-en",
        aliases: ["general-en"],
        topic: "Main English community lounge — fighters, mechanics & casual chat.",
        readOnly: false,
      },
      {
        key: "geral-pt-br",
        name: "🇧🇷・geral-pt-br",
        aliases: ["geral-pt-br", "geral"],
        topic: "Bate-papo principal em Português — lutadores, mecânicas e resenha.",
        readOnly: false,
      },
      {
        key: "general-es",
        name: "🇪🇸・general-es",
        aliases: ["general-es"],
        topic: "Chat general en Español — luchadores, mecánicas y comunidad.",
        readOnly: false,
      },
      {
        key: "clips-replays",
        name: "🎬・clips-replays",
        aliases: ["clips-replays", "media-clips-replays", "replays-clips"],
        topic: "Share combos, comebacks, screenshots & .krep replays.",
        readOnly: false,
      },
    ],
    voiceChannels: [],
  },
  {
    name: "⚔️ COMPETITIVE ARENA",
    textChannels: [
      {
        key: "matchmaking-lfg",
        name: "⚔️・matchmaking-lfg",
        aliases: ["matchmaking-lfg", "procurar-partida"],
        topic: "Run `/lfg` or `/duel` or share 6-char room codes for 60Hz Rollback sets.",
        readOnly: false,
      },
      {
        key: "tournaments",
        name: "🏆・tournaments",
        aliases: ["tournaments", "torneios"],
        topic: "Run `/tournament` for 4/8-player brackets, tournament announcements & results.",
        readOnly: false,
      },
      {
        key: "leaderboard-live",
        name: "📊・leaderboard-live",
        aliases: ["leaderboard-live"],
        topic: "Live Signaling, Online ELO & Discord Arena Duelists dashboard.",
        readOnly: false,
      },
      {
        key: "character-tech",
        name: "🧠・character-tech",
        aliases: ["character-tech"],
        topic: "Interactive Fighter Compendium + frame traps, Perfect Parry & Kairos Cancel tech.",
        readOnly: false,
      },
    ],
    voiceChannels: [],
  },
  {
    name: "🛠️ MOD STUDIO (.KPACK)",
    textChannels: [
      {
        key: "mod-showcase",
        name: "🎨・mod-showcase",
        aliases: ["mod-showcase", "vitrine-de-mods"],
        topic: "Submit & vote on custom .kpack fighters, arenas, soundtracks & VFX packs.",
        readOnly: false,
      },
      {
        key: "mod-help-sdk",
        name: "🛠️・mod-help-sdk",
        aliases: ["mod-help-sdk", "mod-studio-ajuda"],
        topic: "Help with .glb models, TOML frame data, WASM hooks & validate-mod checks.",
        readOnly: false,
      },
      {
        key: "assets-audio",
        name: "🎵・assets-audio",
        aliases: ["assets-audio", "assets-audio-shaders"],
        topic: "Share CC0 animations, soundtrack loops, cel-shaded visuals & SFX ideas.",
        readOnly: false,
      },
      {
        key: "feedback-bugs",
        name: "🐛・feedback-bugs",
        aliases: ["feedback-bugs"],
        topic: "Click Report a Bug / Suggest Feature to file tracked cards with community votes.",
        readOnly: false,
      },
    ],
    voiceChannels: [],
  },
  {
    name: "🎙️ VOICE ARENAS",
    textChannels: [],
    voiceChannels: [
      "🔊・Open Lobby 1",
      "🔊・Open Lobby 2",
      "🎙️・Tournament Stage",
      "🛠️・Mod Studio Lounge",
    ],
  },
];

export interface ProvisionResult {
  inviteUrl: string | null;
  summary: string[];
  siteConfigUpdated: boolean;
}

export function pressKitAttachment(fileName: string): AttachmentBuilder | null {
  const full = path.join(REPO_ROOT, "docs", "press_kit", fileName);
  if (!fs.existsSync(full)) return null;
  return new AttachmentBuilder(full, { name: fileName });
}

export function buildSelfRolePanels(locale: BotLocale): MessageCreateOptions[] {
  const langEmbed = new EmbedBuilder()
    .setColor(BRAND_CYAN)
    .setTitle(t(locale, "roles.panel_lang_title"))
    .setDescription(t(locale, "roles.panel_lang_desc"));
  const langRow = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId("kairos:role:English")
      .setLabel(t(locale, "roles.btn_lang_en"))
      .setEmoji("🇺🇸")
      .setStyle(ButtonStyle.Secondary),
    new ButtonBuilder()
      .setCustomId("kairos:role:Português")
      .setLabel(t(locale, "roles.btn_lang_pt"))
      .setEmoji("🇧🇷")
      .setStyle(ButtonStyle.Secondary),
    new ButtonBuilder()
      .setCustomId("kairos:role:Español")
      .setLabel(t(locale, "roles.btn_lang_es"))
      .setEmoji("🇪🇸")
      .setStyle(ButtonStyle.Secondary)
  );

  const mainEmbed = new EmbedBuilder()
    .setColor(BRAND_VERMILION)
    .setTitle(t(locale, "roles.panel_main_title"))
    .setDescription(t(locale, "roles.panel_main_desc"));
  const mainRow = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId("kairos:role:Kuro Main")
      .setLabel(t(locale, "roles.btn_main_kuro"))
      .setStyle(ButtonStyle.Success),
    new ButtonBuilder()
      .setCustomId("kairos:role:Kaze Main")
      .setLabel(t(locale, "roles.btn_main_kaze"))
      .setStyle(ButtonStyle.Danger),
    new ButtonBuilder()
      .setCustomId("kairos:role:Tetsuo Main")
      .setLabel(t(locale, "roles.btn_main_tetsuo"))
      .setStyle(ButtonStyle.Primary),
    new ButtonBuilder()
      .setCustomId("kairos:role:Vex Main")
      .setLabel(t(locale, "roles.btn_main_vex"))
      .setStyle(ButtonStyle.Secondary)
  );

  const alertsEmbed = new EmbedBuilder()
    .setColor(BRAND_GREEN)
    .setTitle(t(locale, "roles.panel_alerts_title"))
    .setDescription(t(locale, "roles.panel_alerts_desc"));
  const alertsRow = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId("kairos:role:Matchmaking Ping")
      .setLabel(t(locale, "roles.btn_alert_lfg"))
      .setStyle(ButtonStyle.Primary),
    new ButtonBuilder()
      .setCustomId("kairos:role:Tournament Alerts")
      .setLabel(t(locale, "roles.btn_alert_tourney"))
      .setStyle(ButtonStyle.Secondary),
    new ButtonBuilder()
      .setCustomId("kairos:role:Mod Releases")
      .setLabel(t(locale, "roles.btn_alert_mods"))
      .setStyle(ButtonStyle.Secondary),
    new ButtonBuilder()
      .setCustomId("kairos:role:Devlog & Patches")
      .setLabel(t(locale, "roles.btn_alert_patches"))
      .setStyle(ButtonStyle.Secondary)
  );

  return [
    { embeds: [langEmbed], components: [langRow] },
    { embeds: [mainEmbed], components: [mainRow] },
    { embeds: [alertsEmbed], components: [alertsRow] },
  ];
}

export function buildCompendiumPanel(locale: BotLocale): MessageCreateOptions {
  const embed = new EmbedBuilder()
    .setColor(BRAND_CYAN)
    .setTitle(t(locale, "panels.compendium_title"))
    .setDescription(t(locale, "panels.compendium_desc"));

  const att = pressKitAttachment("05_character_select.png");
  if (att) {
    embed.setImage("attachment://05_character_select.png");
  }

  const select = new StringSelectMenuBuilder()
    .setCustomId("kairos:select:fighter")
    .setPlaceholder(t(locale, "panels.compendium_placeholder"))
    .addOptions(
      new StringSelectMenuOptionBuilder()
        .setLabel(`${t(locale, "fighters.kuro.name")} — ${t(locale, "fighters.kuro.archetype")}`)
        .setValue("kuro")
        .setEmoji("⚔️"),
      new StringSelectMenuOptionBuilder()
        .setLabel(`${t(locale, "fighters.kaze.name")} — ${t(locale, "fighters.kaze.archetype")}`)
        .setValue("kaze")
        .setEmoji("💨"),
      new StringSelectMenuOptionBuilder()
        .setLabel(`${t(locale, "fighters.tetsuo.name")} — ${t(locale, "fighters.tetsuo.archetype")}`)
        .setValue("tetsuo")
        .setEmoji("🛡️"),
      new StringSelectMenuOptionBuilder()
        .setLabel(`${t(locale, "fighters.vex.name")} — ${t(locale, "fighters.vex.archetype")}`)
        .setValue("vex")
        .setEmoji("✨")
    );

  const row = new ActionRowBuilder<StringSelectMenuBuilder>().addComponents(select);
  return {
    embeds: [embed],
    components: [row],
    files: att ? [att] : [],
  };
}

function normalizeChannelSlug(name: string): string {
  return name
    .toLowerCase()
    .replace(/^[^a-z0-9]+/, "")
    .replace(/[^a-z0-9-]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

async function ensureRole(guild: Guild, spec: RoleSpec): Promise<{ role: Role; created: boolean }> {
  const existing = guild.roles.cache.find((r) => r.name.toLowerCase() === spec.name.toLowerCase());
  if (existing) {
    return { role: existing, created: false };
  }
  const role = await guild.roles.create({
    name: spec.name,
    colors: { primaryColor: spec.color },
    hoist: spec.hoist,
    mentionable: spec.mentionable,
    reason: "KAIROS official server blueprint setup",
  });
  return { role, created: true };
}

async function ensureCategory(guild: Guild, name: string): Promise<{ category: CategoryChannel; created: boolean }> {
  const existing = guild.channels.cache.find(
    (c): c is CategoryChannel => c.type === ChannelType.GuildCategory && c.name === name
  );
  if (existing) {
    return { category: existing, created: false };
  }
  const category = await guild.channels.create({
    name,
    type: ChannelType.GuildCategory,
    reason: "KAIROS official server blueprint setup",
  });
  return { category, created: true };
}

async function ensureTextChannel(
  guild: Guild,
  category: CategoryChannel,
  spec: TextChannelSpec
): Promise<{ channel: TextChannel; created: boolean; renamed: boolean }> {
  const candidates = new Set([spec.key, normalizeChannelSlug(spec.name), ...(spec.aliases ?? [])]);
  const existing = guild.channels.cache.find((c): c is TextChannel => {
    if (c.type !== ChannelType.GuildText) return false;
    const raw = c.name.toLowerCase();
    return raw === spec.name.toLowerCase() || candidates.has(normalizeChannelSlug(raw));
  });

  const botId = guild.client.user?.id;
  const overwrites = spec.readOnly
    ? [
        {
          id: guild.roles.everyone.id,
          allow: [PermissionFlagsBits.ViewChannel, PermissionFlagsBits.ReadMessageHistory],
          deny: [PermissionFlagsBits.SendMessages],
        },
        ...(botId
          ? [
              {
                id: botId,
                allow: [
                  PermissionFlagsBits.ViewChannel,
                  PermissionFlagsBits.SendMessages,
                  PermissionFlagsBits.EmbedLinks,
                  PermissionFlagsBits.AttachFiles,
                  PermissionFlagsBits.ReadMessageHistory,
                ],
              },
            ]
          : []),
      ]
    : undefined;

  if (existing) {
    let renamed = false;
    if (existing.name !== spec.name || existing.topic !== spec.topic) {
      await existing
        .edit({
          name: spec.name,
          topic: spec.topic,
          parent: category.id,
          ...(overwrites ? { permissionOverwrites: overwrites } : {}),
        })
        .then(() => {
          renamed = true;
        })
        .catch(() => {});
    } else if (existing.parentId !== category.id) {
      await existing.setParent(category.id).catch(() => {});
    }
    return { channel: existing, created: false, renamed };
  }

  const channel = await guild.channels.create({
    name: spec.name,
    type: ChannelType.GuildText,
    parent: category.id,
    topic: spec.topic,
    permissionOverwrites: overwrites,
    reason: "KAIROS official server blueprint setup",
  });
  return { channel, created: true, renamed: false };
}

async function ensureVoiceChannel(
  guild: Guild,
  category: CategoryChannel,
  name: string
): Promise<{ created: boolean; renamed: boolean }> {
  const targetSlug = normalizeChannelSlug(name);
  const existing = guild.channels.cache.find(
    (c) =>
      c.type === ChannelType.GuildVoice &&
      (c.name.toLowerCase() === name.toLowerCase() ||
        normalizeChannelSlug(c.name) === targetSlug)
  );
  if (existing) {
    let renamed = false;
    if (existing.name !== name) {
      await existing
        .setName(name)
        .then(() => {
          renamed = true;
        })
        .catch(() => {});
    }
    return { created: false, renamed };
  }
  await guild.channels.create({
    name,
    type: ChannelType.GuildVoice,
    parent: category.id,
    reason: "KAIROS official server blueprint setup",
  });
  return { created: true, renamed: false };
}

async function clearBotMessages(channel: TextChannel): Promise<void> {
  const botId = channel.client.user?.id;
  if (!botId) return;
  const msgs = await channel.messages.fetch({ limit: 25 }).catch(() => null);
  if (!msgs) return;
  for (const m of msgs.values()) {
    if (m.author.id === botId) {
      await m.delete().catch(() => {});
    }
  }
}

async function postShowcaseMessage(
  channel: TextChannel,
  payload: MessageCreateOptions,
  pin: boolean,
  refresh: boolean
): Promise<boolean> {
  const botId = channel.client.user?.id;
  try {
    if (refresh) {
      await clearBotMessages(channel);
    } else {
      const msgs = await channel.messages.fetch({ limit: 15 });
      if (botId && msgs.some((m) => m.author.id === botId)) {
        return false;
      }
    }
    const sent = await channel.send(payload);
    if (pin) {
      await sent.pin().catch(() => {});
    }
    return true;
  } catch {
    return false;
  }
}

function updateSiteConfigDiscordUrl(inviteUrl: string): boolean {
  const configPath = path.join(REPO_ROOT, "site", "site.config.json");
  if (!fs.existsSync(configPath)) return false;
  try {
    const raw = fs.readFileSync(configPath, "utf8");
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    if (parsed.discordUrl === inviteUrl) return false;
    parsed.discordUrl = inviteUrl;
    fs.writeFileSync(configPath, `${JSON.stringify(parsed, null, 4)}\n`, "utf8");
    return true;
  } catch {
    return false;
  }
}

export async function provisionKairosServer(
  guild: Guild,
  cfg: BotConfig,
  syncSiteConfig: boolean,
  locale?: BotLocale,
  refreshPanels = false
): Promise<ProvisionResult> {
  const loc = locale ?? cfg.defaultLocale;
  const summary: string[] = [];
  await guild.roles.fetch();
  await guild.channels.fetch();

  const iconPath = path.join(REPO_ROOT, "site", "public", "icon-512.png");
  if (!guild.icon && fs.existsSync(iconPath)) {
    try {
      await guild.setIcon(iconPath, "KAIROS official server branding");
      summary.push(t(loc, "blueprint.icon_applied"));
    } catch {
      summary.push(t(loc, "blueprint.icon_warn"));
    }
  }

  let rolesCreated = 0;
  for (const roleSpec of ROLE_SPECS) {
    const { created } = await ensureRole(guild, roleSpec);
    if (created) rolesCreated += 1;
  }
  summary.push(
    t(loc, "blueprint.roles_summary", {
      total: ROLE_SPECS.length,
      created: rolesCreated,
    })
  );

  let catsCreated = 0;
  let textsCreated = 0;
  let voicesCreated = 0;
  let renamedCount = 0;
  const textByKey = new Map<string, TextChannel>();

  for (const catSpec of SERVER_BLUEPRINT) {
    const { category, created: catNew } = await ensureCategory(guild, catSpec.name);
    if (catNew) catsCreated += 1;

    for (const txtSpec of catSpec.textChannels) {
      const { channel, created, renamed } = await ensureTextChannel(guild, category, txtSpec);
      if (created) textsCreated += 1;
      if (renamed) renamedCount += 1;
      textByKey.set(txtSpec.key, channel);
    }

    for (const vName of catSpec.voiceChannels) {
      const { created, renamed } = await ensureVoiceChannel(guild, category, vName);
      if (created) voicesCreated += 1;
      if (renamed) renamedCount += 1;
    }
  }
  summary.push(
    t(loc, "blueprint.channels_summary", {
      cats: catsCreated,
      texts: textsCreated,
      voices: voicesCreated,
      renamed: renamedCount,
    })
  );

  const release = await fetchLatestRelease(cfg.githubRepo);
  const welcomeChannel = textByKey.get("welcome");
  const rulesChannel = textByKey.get("rules");
  const rolesChannel = textByKey.get("roles");
  const downloadsChannel = textByKey.get("downloads");
  const announcementsChannel = textByKey.get("announcements");
  const patchChannel = textByKey.get("patch-notes");
  const techChannel = textByKey.get("character-tech");
  const boardChannel = textByKey.get("leaderboard-live");
  const tourneyChannel = textByKey.get("tournaments");
  const showcaseChannel = textByKey.get("mod-showcase");
  const feedbackChannel = textByKey.get("feedback-bugs");

  if (welcomeChannel) {
    const welcomeBanner = pressKitAttachment("discord-welcome-banner-1200x400.png");
    const welcomeEmbed = new EmbedBuilder()
      .setColor(BRAND_VERMILION)
      .setTitle(t(loc, "blueprint.welcome_title"))
      .setDescription(
        t(loc, "blueprint.welcome_body", {
          rolesId: rolesChannel?.id ?? welcomeChannel.id,
          downloadsId: downloadsChannel?.id ?? welcomeChannel.id,
          siteUrl: cfg.siteUrl,
          repo: cfg.githubRepo,
        })
      )
      .setFooter({ text: t(loc, "blueprint.welcome_footer") });
    if (welcomeBanner) {
      welcomeEmbed.setImage("attachment://discord-welcome-banner-1200x400.png");
    }

    const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
      new ButtonBuilder()
        .setStyle(ButtonStyle.Link)
        .setLabel(t(loc, "commands.status.btn_website"))
        .setURL(cfg.siteUrl),
      new ButtonBuilder()
        .setStyle(ButtonStyle.Link)
        .setLabel(t(loc, "commands.download.btn_site"))
        .setURL(`${cfg.siteUrl}/download/`),
      new ButtonBuilder()
        .setStyle(ButtonStyle.Link)
        .setLabel(t(loc, "commands.mods.btn_hub"))
        .setURL(`${cfg.siteUrl}/mods/`)
    );
    if (cfg.itchUrl) {
      row.addComponents(
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(loc, "commands.download.btn_itch"))
          .setURL(cfg.itchUrl)
      );
    }

    if (
      await postShowcaseMessage(
        welcomeChannel,
        {
          embeds: [welcomeEmbed],
          components: [row],
          files: welcomeBanner ? [welcomeBanner] : [],
        },
        true,
        refreshPanels
      )
    ) {
      summary.push(t(loc, "blueprint.welcome_pinned"));
    }
  }

  if (rulesChannel) {
    const rulesEmbed = new EmbedBuilder()
      .setColor(BRAND_AMBER)
      .setTitle(t(loc, "blueprint.rules_title"))
      .setDescription(t(loc, "blueprint.rules_body"));
    if (await postShowcaseMessage(rulesChannel, { embeds: [rulesEmbed] }, true, refreshPanels)) {
      summary.push(t(loc, "blueprint.rules_pinned"));
    }
  }

  if (rolesChannel) {
    const botId = rolesChannel.client.user?.id;
    const existing = await rolesChannel.messages.fetch({ limit: 15 }).catch(() => null);
    const alreadyPosted = Boolean(botId && existing?.some((m) => m.author.id === botId));
    if (!alreadyPosted || refreshPanels) {
      if (refreshPanels) await clearBotMessages(rolesChannel);
      for (const panel of buildSelfRolePanels(loc)) {
        await rolesChannel.send(panel).catch(() => {});
      }
      summary.push(t(loc, "blueprint.roles_pinned"));
    }
  }

  if (downloadsChannel) {
    const bodyLines = [
      t(loc, "blueprint.downloads_body", {
        tag: release.tag,
        winExe: release.winInstallerUrl,
        winZip: release.winZipUrl,
        linuxTar: release.linuxTarUrl,
        siteUrl: cfg.siteUrl,
        htmlUrl: release.htmlUrl,
      }),
    ];
    if (cfg.itchUrl) {
      bodyLines.push(t(loc, "blueprint.downloads_itch_line", { itchUrl: cfg.itchUrl }));
    }
    const dlEmbed = new EmbedBuilder()
      .setColor(BRAND_GREEN)
      .setTitle(t(loc, "blueprint.downloads_title", { tag: release.tag }))
      .setDescription(bodyLines.join("\n"));

    const dlRow = new ActionRowBuilder<ButtonBuilder>().addComponents(
      new ButtonBuilder()
        .setStyle(ButtonStyle.Link)
        .setLabel(t(loc, "commands.download.btn_win_exe"))
        .setURL(release.winInstallerUrl),
      new ButtonBuilder()
        .setStyle(ButtonStyle.Link)
        .setLabel(t(loc, "commands.download.btn_win_zip"))
        .setURL(release.winZipUrl),
      new ButtonBuilder()
        .setStyle(ButtonStyle.Link)
        .setLabel(t(loc, "commands.download.btn_linux"))
        .setURL(release.linuxTarUrl)
    );
    if (cfg.itchUrl) {
      dlRow.addComponents(
        new ButtonBuilder()
          .setStyle(ButtonStyle.Link)
          .setLabel(t(loc, "commands.download.btn_itch"))
          .setURL(cfg.itchUrl)
      );
    }

    if (
      await postShowcaseMessage(
        downloadsChannel,
        { embeds: [dlEmbed], components: [dlRow] },
        true,
        refreshPanels
      )
    ) {
      summary.push(t(loc, "blueprint.downloads_pinned"));
    }
  }

  if (announcementsChannel) {
    const dojoShot = pressKitAttachment("01_combat_octagon_dojo.png");
    const annEmbed = new EmbedBuilder()
      .setColor(BRAND_VERMILION)
      .setTitle(t(loc, "blueprint.announce_title"))
      .setDescription(t(loc, "blueprint.announce_body"));
    if (dojoShot) annEmbed.setImage("attachment://01_combat_octagon_dojo.png");
    await postShowcaseMessage(
      announcementsChannel,
      { embeds: [annEmbed], files: dojoShot ? [dojoShot] : [] },
      true,
      refreshPanels
    );
  }

  if (patchChannel) {
    const trainShot = pressKitAttachment("04_training_framedata.png");
    const patchEmbed = new EmbedBuilder()
      .setColor(BRAND_CYAN)
      .setTitle(t(loc, "blueprint.patch_title"))
      .setDescription(t(loc, "blueprint.patch_body"));
    if (trainShot) patchEmbed.setImage("attachment://04_training_framedata.png");
    await postShowcaseMessage(
      patchChannel,
      { embeds: [patchEmbed], files: trainShot ? [trainShot] : [] },
      true,
      refreshPanels
    );
  }

  if (techChannel) {
    await postShowcaseMessage(techChannel, buildCompendiumPanel(loc), true, refreshPanels);
  }

  if (boardChannel) {
    if (refreshPanels) await clearBotMessages(boardChannel);
    await ensureLiveBoardMessage(boardChannel, cfg, loc, refreshPanels);
  }

  if (tourneyChannel) {
    const tourneyEmbed = new EmbedBuilder()
      .setColor(BRAND_AMBER)
      .setTitle(t(loc, "panels.tourney_hub_title"))
      .setDescription(t(loc, "panels.tourney_hub_desc"));
    await postShowcaseMessage(tourneyChannel, { embeds: [tourneyEmbed] }, true, refreshPanels);
  }

  if (showcaseChannel) {
    await postShowcaseMessage(showcaseChannel, buildModSubmitPanel(loc), true, refreshPanels);
  }

  if (feedbackChannel) {
    await postShowcaseMessage(feedbackChannel, buildFeedbackPanel(loc), true, refreshPanels);
  }

  summary.push(t(loc, "blueprint.panels_refreshed"));

  let inviteUrl: string | null = null;
  const inviteTarget = welcomeChannel ?? [...textByKey.values()][0];
  if (inviteTarget) {
    try {
      const existingInvites = await guild.invites.fetch();
      const permanent = existingInvites.find((inv) => inv.maxAge === 0 && inv.maxUses === 0);
      if (permanent) {
        inviteUrl = permanent.url;
      } else {
        const createdInv = await inviteTarget.createInvite({
          maxAge: 0,
          maxUses: 0,
          unique: false,
          reason: "KAIROS official permanent community invite",
        });
        inviteUrl = createdInv.url;
      }
      summary.push(t(loc, "blueprint.invite_ok", { url: inviteUrl }));
    } catch {
      summary.push(t(loc, "blueprint.invite_warn"));
    }
  }

  let siteConfigUpdated = false;
  if (syncSiteConfig && inviteUrl) {
    siteConfigUpdated = updateSiteConfigDiscordUrl(inviteUrl);
    if (siteConfigUpdated) {
      summary.push(t(loc, "blueprint.site_synced"));
    }
  }

  return { inviteUrl, summary, siteConfigUpdated };
}
