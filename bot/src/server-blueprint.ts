import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  ChannelType,
  EmbedBuilder,
  PermissionFlagsBits,
  type CategoryChannel,
  type Guild,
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
import { fetchLatestRelease } from "./kairos-api.js";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "..", "..");

interface RoleSpec {
  name: string;
  color: number;
  hoist: boolean;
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
  { name: "Founder", color: BRAND_VERMILION, hoist: true },
  { name: "Moderador", color: BRAND_AMBER, hoist: true },
  { name: "Criador de Mods", color: BRAND_GREEN, hoist: true },
  { name: "Campeão", color: BRAND_CYAN, hoist: true },
  { name: "Lutador", color: 0xa8afbc, hoist: false },
];

const SERVER_BLUEPRINT: CategorySpec[] = [
  {
    name: "📢 INFORMAÇÕES",
    textChannels: [
      {
        name: "boas-vindas",
        topic: "Boas-vindas oficiais ao KAIROS — links iniciais e comandos do bot.",
        readOnly: true,
      },
      {
        name: "regras",
        topic: "Regras da comunidade, fair play e diretrizes de torneios.",
        readOnly: true,
      },
      {
        name: "anuncios",
        topic: "Releases, patch notes, campeonatos e novidades oficiais do KAIROS.",
        readOnly: true,
      },
      {
        name: "downloads",
        topic: "Links diretos para Windows Installer (.exe), Portable (.zip) e Linux (.tar.gz).",
        readOnly: true,
      },
    ],
    voiceChannels: [],
  },
  {
    name: "⚔️ ARENA & COMBATE",
    textChannels: [
      {
        name: "geral",
        topic: "Bate-papo geral da comunidade KAIROS (PT-BR / EN / ES).",
        readOnly: false,
      },
      {
        name: "procurar-partida",
        topic: "Envie o código da sala ou combine partidas 1v1 / Lobby 8 jogadores com rollback 60Hz.",
        readOnly: false,
      },
      {
        name: "torneios",
        topic: "Chaves de torneio 4/8 jogadores, avisos de sets e resultados de ranking.",
        readOnly: false,
      },
      {
        name: "replays-clips",
        topic: "Compartilhe clips, replays .krep, comebacks e combos da arena.",
        readOnly: false,
      },
    ],
    voiceChannels: [],
  },
  {
    name: "🛠️ MOD STUDIO (.KPACK)",
    textChannels: [
      {
        name: "mod-studio-ajuda",
        topic: "Dúvidas sobre lutadores .glb, movesets TOML, trilhas sonoras e pacotes .kpack.",
        readOnly: false,
      },
      {
        name: "vitrine-de-mods",
        topic: "Publique seus personagens, arenas, VFX, SFX e packs da comunidade.",
        readOnly: false,
      },
      {
        name: "feedback-bugs",
        topic: "Sugestões de balanceamento, ideias e relatos de bugs com os detalhes da partida.",
        readOnly: false,
      },
    ],
    voiceChannels: [],
  },
  {
    name: "🎙️ ARENAS DE VOZ",
    textChannels: [],
    voiceChannels: ["Lobby 1 (1v1)", "Lobby 2 (1v1)", "Torneio / Stream"],
  },
];

export interface ProvisionResult {
  inviteUrl: string | null;
  summary: string[];
  siteConfigUpdated: boolean;
}

async function ensureRole(guild: Guild, spec: RoleSpec): Promise<{ role: Role; created: boolean }> {
  const existing = guild.roles.cache.find((r) => r.name.toLowerCase() === spec.name.toLowerCase());
  if (existing) {
    return { role: existing, created: false };
  }
  const role = await guild.roles.create({
    name: spec.name,
    color: spec.color,
    hoist: spec.hoist,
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

async function postEmbedOnce(channel: TextChannel, embed: EmbedBuilder): Promise<boolean> {
  const botId = channel.client.user?.id;
  try {
    const msgs = await channel.messages.fetch({ limit: 15 });
    if (botId && msgs.some((m) => m.author.id === botId)) {
      return false;
    }
    const sent = await channel.send({ embeds: [embed] });
    await sent.pin().catch(() => {});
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
  syncSiteConfig: boolean
): Promise<ProvisionResult> {
  const summary: string[] = [];
  await guild.roles.fetch();
  await guild.channels.fetch();

  // Apply official KAIROS icon if present locally
  const iconPath = path.join(REPO_ROOT, "site", "public", "icon-512.png");
  if (!guild.icon && fs.existsSync(iconPath)) {
    try {
      await guild.setIcon(iconPath, "KAIROS official server branding");
      summary.push("Ícone oficial do servidor aplicado (icon-512.png).");
    } catch {
      summary.push("Aviso: sem permissão/rate limit ao definir ícone do servidor.");
    }
  }

  let rolesCreated = 0;
  for (const roleSpec of ROLE_SPECS) {
    const { created } = await ensureRole(guild, roleSpec);
    if (created) rolesCreated += 1;
  }
  summary.push(`Cargos verificados (${ROLE_SPECS.length} totais, ${rolesCreated} criados).`);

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
    `Estrutura pronta: ${catsCreated} categorias novas, ${textsCreated} canais de texto novos, ${voicesCreated} canais de voz novos.`
  );

  // Publish initial embeds in Info channels (only if empty of bot posts)
  const release = await fetchLatestRelease(cfg.githubRepo);

  const welcomeChannel = textByName.get("boas-vindas");
  if (welcomeChannel) {
    const welcomeEmbed = new EmbedBuilder()
      .setColor(BRAND_VERMILION)
      .setTitle("KAIROS — Comunidade Oficial")
      .setDescription(
        [
          "Bem-vindo à arena 3D aberta **KAIROS** (Windows & Linux · Rollback 60Hz · Mod Studio `.kpack`).",
          "",
          "**Como começar em 2 minutos:**",
          "1. Baixe o instalador em <#downloads> ou use `/download`",
          "2. Rode o **Tutorial de 2 Min** dentro do jogo",
          "3. Chame alguém em `#procurar-partida` ou consulte `/lobbies`",
          "4. Crie lutadores, arenas e trilhas no **Mod Studio** e mostre em `#vitrine-de-mods`",
          "",
          `**Site oficial:** ${cfg.siteUrl}`,
          `**Código-fonte:** https://github.com/${cfg.githubRepo}`,
        ].join("\n")
      )
      .setFooter({ text: "Comandos: /status · /lobbies · /ranking · /download · /mods" });
    if (await postEmbedOnce(welcomeChannel, welcomeEmbed)) {
      summary.push("Mensagem inicial publicada e fixada em #boas-vindas.");
    }
  }

  const rulesChannel = textByName.get("regras");
  if (rulesChannel) {
    const rulesEmbed = new EmbedBuilder()
      .setColor(BRAND_AMBER)
      .setTitle("Regras da Arena & Fair Play")
      .setDescription(
        [
          "1. **Respeito acima de tudo:** sem assédio, preconceito ou ataques pessoais.",
          "2. **Fair Play competitivo:** proibido explorar desync proposital, spam de desconexão ou manipulação de cliente em partidas ranqueadas.",
          "3. **Créditos em Mods:** dê créditos ao autor original ao publicar remixes de `.glb`, músicas ou pacotes `.kpack`.",
          "4. **Organização:** use `#procurar-partida` para matchmaking, `#mod-studio-ajuda` para dúvidas de criação e `#feedback-bugs` para relatos técnicos.",
          "5. **Zero spam ou links maliciosos:** envie arquivos `.kpack` apenas pelos canais apropriados.",
        ].join("\n\n")
      );
    if (await postEmbedOnce(rulesChannel, rulesEmbed)) {
      summary.push("Regras publicadas e fixadas em #regras.");
    }
  }

  const downloadsChannel = textByName.get("downloads");
  if (downloadsChannel) {
    const lines = [
      `**Versão atual:** \`${release.tag}\``,
      "",
      `• **Windows Installer (.exe):** ${release.winInstallerUrl}`,
      `• **Windows Portátil (.zip):** ${release.winZipUrl}`,
      `• **Linux Portátil (.tar.gz):** ${release.linuxTarUrl}`,
      "",
      `• **Site & Guia:** ${cfg.siteUrl}/download/`,
      `• **GitHub Releases:** ${release.htmlUrl}`,
    ];
    if (cfg.itchUrl) {
      lines.push(`• **itch.io:** ${cfg.itchUrl}`);
    }
    const dlEmbed = new EmbedBuilder()
      .setColor(BRAND_GREEN)
      .setTitle(`KAIROS ${release.tag} — Downloads Oficiais`)
      .setDescription(lines.join("\n"));
    if (await postEmbedOnce(downloadsChannel, dlEmbed)) {
      summary.push("Links de download publicados e fixados em #downloads.");
    }
  }

  // Create permanent invite on #boas-vindas (or first writable text channel)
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
      summary.push(`Convite permanente: ${inviteUrl}`);
    } catch {
      summary.push("Aviso: não foi possível criar convite permanente (verifique Create Instant Invite).");
    }
  }

  let siteConfigUpdated = false;
  if (syncSiteConfig && inviteUrl) {
    siteConfigUpdated = updateSiteConfigDiscordUrl(inviteUrl);
    if (siteConfigUpdated) {
      summary.push("site/site.config.json atualizado com discordUrl permanente.");
    }
  }

  return { inviteUrl, summary, siteConfigUpdated };
}
