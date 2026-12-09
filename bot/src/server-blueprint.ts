import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  ChannelType,
  EmbedBuilder,
  PermissionFlagsBits,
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

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "..", "..");

interface RoleSpec {
  name: string;
  color: number;
  hoist: boolean;
  mentionable: boolean;
}

interface TextChannelSpec {
  name: string;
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
        name: "welcome",
        topic: "KAIROS Official Hub (EN · PT-BR · ES) — start here & slash commands.",
        readOnly: true,
      },
      {
        name: "rules",
        topic: "Community guidelines, fair play & tournament integrity (EN · PT-BR · ES).",
        readOnly: true,
      },
      {
        name: "roles",
        topic: "Pick your Language (EN / PT-BR / ES), Main Fighter, and opt-in Pings.",
        readOnly: true,
      },
      {
        name: "announcements",
        topic: "Official KAIROS releases, events & tournament announcements.",
        readOnly: true,
      },
      {
        name: "downloads",
        topic: "Direct Windows Installer (.exe), Portable (.zip), Linux (.tar.gz) & itch.io links.",
        readOnly: true,
      },
      {
        name: "patch-notes",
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
        name: "general-en",
        topic: "Main English community lounge — fighters, mechanics & casual chat.",
        readOnly: false,
      },
      {
        name: "geral-pt-br",
        topic: "Bate-papo principal em Português — lutadores, mecânicas e resenha.",
        readOnly: false,
      },
      {
        name: "general-es",
        topic: "Chat general en Español — luchadores, mecánicas y comunidad.",
        readOnly: false,
      },
      {
        name: "media-clips-replays",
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
        name: "matchmaking-lfg",
        topic: "Run `/lfg` or share 6-char lobby codes for 60Hz Rollback sets (SA/NA/EU).",
        readOnly: false,
      },
      {
        name: "tournaments",
        topic: "4/8-player brackets, tournament announcements & championship sets.",
        readOnly: false,
      },
      {
        name: "leaderboard-live",
        topic: "Run `/ranking`, `/status`, and `/lobbies` to track seasonal ELO.",
        readOnly: false,
      },
      {
        name: "character-tech",
        topic: "Frame traps, Kuro/Kaze/Tetsuo/Vex tech, Perfect Parry & Kairos Cancel routes.",
        readOnly: false,
      },
    ],
    voiceChannels: [],
  },
  {
    name: "🛠️ MOD STUDIO (.KPACK)",
    textChannels: [
      {
        name: "mod-showcase",
        topic: "Publish your custom .kpack fighters, arenas, soundtracks & VFX packs.",
        readOnly: false,
      },
      {
        name: "mod-help-sdk",
        topic: "Help with .glb models, TOML frame data, WASM hooks & validate-mod checks.",
        readOnly: false,
      },
      {
        name: "assets-audio-shaders",
        topic: "Share CC0 animations, soundtrack loops, cel-shaded visuals & SFX ideas.",
        readOnly: false,
      },
      {
        name: "feedback-bugs",
        topic: "Balance feedback, feature suggestions & bug reports with screenshots.",
        readOnly: false,
      },
    ],
    voiceChannels: [],
  },
  {
    name: "🎙️ VOICE ARENAS",
    textChannels: [],
    voiceChannels: [
      "Open Lobby 1",
      "Open Lobby 2",
      "Tournament Stage",
      "Mod Studio Lounge",
    ],
  },
];

export interface ProvisionResult {
  inviteUrl: string | null;
  summary: string[];
  siteConfigUpdated: boolean;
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
): Promise<{ channel: TextChannel; created: boolean }> {
  const existing = guild.channels.cache.find(
    (c): c is TextChannel =>
      c.type === ChannelType.GuildText && c.name.toLowerCase() === spec.name.toLowerCase()
  );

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
                  PermissionFlagsBits.ReadMessageHistory,
                ],
              },
            ]
          : []),
      ]
    : undefined;

  if (existing) {
    if (existing.parentId !== category.id) {
      await existing.setParent(category.id).catch(() => {});
    }
    return { channel: existing, created: false };
  }

  const channel = await guild.channels.create({
    name: spec.name,
    type: ChannelType.GuildText,
    parent: category.id,
    topic: spec.topic,
    permissionOverwrites: overwrites,
    reason: "KAIROS official server blueprint setup",
  });
  return { channel, created: true };
}

async function ensureVoiceChannel(
  guild: Guild,
  category: CategoryChannel,
  name: string
): Promise<boolean> {
  const existing = guild.channels.cache.find(
    (c) => c.type === ChannelType.GuildVoice && c.name.toLowerCase() === name.toLowerCase()
  );
  if (existing) {
    return false;
  }
  await guild.channels.create({
    name,
    type: ChannelType.GuildVoice,
    parent: category.id,
    reason: "KAIROS official server blueprint setup",
  });
  return true;
}

async function postOnce(channel: TextChannel, payload: MessageCreateOptions, pin = true): Promise<boolean> {
  const botId = channel.client.user?.id;
  try {
    const msgs = await channel.messages.fetch({ limit: 15 });
    if (botId && msgs.some((m) => m.author.id === botId)) {
      return false;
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
  locale?: BotLocale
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
  const textByName = new Map<string, TextChannel>();

  for (const catSpec of SERVER_BLUEPRINT) {
    const { category, created: catNew } = await ensureCategory(guild, catSpec.name);
    if (catNew) catsCreated += 1;

    for (const txtSpec of catSpec.textChannels) {
      const { channel, created: txtNew } = await ensureTextChannel(guild, category, txtSpec);
      if (txtNew) textsCreated += 1;
      textByName.set(txtSpec.name, channel);
    }

    for (const vName of catSpec.voiceChannels) {
      const vNew = await ensureVoiceChannel(guild, category, vName);
      if (vNew) voicesCreated += 1;
    }
  }
  summary.push(
    t(loc, "blueprint.channels_summary", {
      cats: catsCreated,
      texts: textsCreated,
      voices: voicesCreated,
    })
  );

  const release = await fetchLatestRelease(cfg.githubRepo);
  const welcomeChannel = textByName.get("welcome");
  const rulesChannel = textByName.get("rules");
  const rolesChannel = textByName.get("roles");
  const downloadsChannel = textByName.get("downloads");

  if (welcomeChannel) {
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
    if (await postOnce(welcomeChannel, { embeds: [welcomeEmbed] })) {
      summary.push(t(loc, "blueprint.welcome_pinned"));
    }
  }

  if (rulesChannel) {
    const rulesEmbed = new EmbedBuilder()
      .setColor(BRAND_AMBER)
      .setTitle(t(loc, "blueprint.rules_title"))
      .setDescription(t(loc, "blueprint.rules_body"));
    if (await postOnce(rulesChannel, { embeds: [rulesEmbed] })) {
      summary.push(t(loc, "blueprint.rules_pinned"));
    }
  }

  if (rolesChannel) {
    const botId = rolesChannel.client.user?.id;
    const existing = await rolesChannel.messages.fetch({ limit: 15 }).catch(() => null);
    const alreadyPosted = Boolean(botId && existing?.some((m) => m.author.id === botId));
    if (!alreadyPosted) {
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
    if (await postOnce(downloadsChannel, { embeds: [dlEmbed] })) {
      summary.push(t(loc, "blueprint.downloads_pinned"));
    }
  }

  let inviteUrl: string | null = null;
  const inviteTarget = welcomeChannel ?? [...textByName.values()][0];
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
