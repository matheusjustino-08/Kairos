import {
  EmbedBuilder,
  PermissionFlagsBits,
  SlashCommandBuilder,
  type ChatInputCommandInteraction,
} from "discord.js";
import {
  BRAND_CYAN,
  BRAND_GREEN,
  BRAND_VERMILION,
  type BotConfig,
} from "./config.js";
import {
  fetchLatestRelease,
  fetchLeaderboard,
  fetchPublicLobbies,
  fetchSignalHealth,
} from "./kairos-api.js";
import { provisionKairosServer } from "./server-blueprint.js";

export function slashCommandBuilders() {
  return [
    new SlashCommandBuilder()
      .setName("status")
      .setDescription("Mostra o status ao vivo do matchmaking, salas públicas e ranking do KAIROS"),
    new SlashCommandBuilder()
      .setName("lobbies")
      .setDescription("Lista as salas públicas abertas agora no servidor KAIROS"),
    new SlashCommandBuilder()
      .setName("ranking")
      .setDescription("Exibe o Top 10 competitivo (ELO) do KAIROS"),
    new SlashCommandBuilder()
      .setName("download")
      .setDescription("Links diretos da versão mais recente do KAIROS (Windows e Linux)"),
    new SlashCommandBuilder()
      .setName("mods")
      .setDescription("Como criar e baixar mods .kpack no Visual Mod Studio"),
    new SlashCommandBuilder()
      .setName("setup-server")
      .setDescription("Admin: cria categorias, canais, cargos, regras e convite permanente do KAIROS")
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
        .setTitle("KAIROS Matchmaking — Status Ao Vivo")
        .addFields(
          {
            name: "Signaling Server",
            value: health.ok ? `ONLINE (${health.latencyMs}ms)` : "ACORDANDO / OFFLINE",
            inline: true,
          },
          { name: "Salas Públicas", value: `${lobbies.length}`, inline: true },
          { name: "Jogadores no Ranking", value: `${leaderboard.length}`, inline: true }
        )
        .setFooter({ text: cfg.signalUrl });
      await interaction.editReply({ embeds: [embed] });
      break;
    }

    case "lobbies": {
      await interaction.deferReply();
      const lobbies = await fetchPublicLobbies(cfg.signalUrl);
      const embed = new EmbedBuilder()
        .setColor(BRAND_CYAN)
        .setTitle("KAIROS — Salas Públicas Abertas");

      if (lobbies.length === 0) {
        embed.setDescription(
          "Nenhuma sala pública listada no momento. Crie uma no jogo em **Online -> Criar Sala** e chame a galera em `#procurar-partida`!"
        );
      } else {
        const lines = lobbies.slice(0, 10).map(
          (room) =>
            `• \`[${room.code}]\` **${room.name}** — ${room.player_count}/${room.max_players} jogadores · \`${room.region}\` · hash \`${room.logic_hash_short}\``
        );
        embed.setDescription(lines.join("\n"));
      }
      await interaction.editReply({ embeds: [embed] });
      break;
    }

    case "ranking": {
      await interaction.deferReply();
      const leaderboard = await fetchLeaderboard(cfg.signalUrl);
      const embed = new EmbedBuilder()
        .setColor(BRAND_VERMILION)
        .setTitle("KAIROS — Top 10 Ranking ELO");

      if (leaderboard.length === 0) {
        embed.setDescription(
          "O ranking ainda está sem partidas ranqueadas registradas nesta temporada."
        );
      } else {
        const rows = leaderboard
          .slice(0, 10)
          .map(
            (r, i) =>
              `**#${i + 1}** \`${r.elo} ELO\` — **${r.player_name}** (${r.wins}W / ${r.losses}L)`
          );
        embed.setDescription(rows.join("\n"));
      }
      await interaction.editReply({ embeds: [embed] });
      break;
    }

    case "download": {
      await interaction.deferReply();
      const release = await fetchLatestRelease(cfg.githubRepo);
      const lines = [
        `**Release atual:** \`${release.tag}\``,
        "",
        `• **Instalador Windows (.exe):** ${release.winInstallerUrl}`,
        `• **Windows Portátil (.zip):** ${release.winZipUrl}`,
        `• **Linux Portátil (.tar.gz):** ${release.linuxTarUrl}`,
        `• **Site Oficial:** ${cfg.siteUrl}/download/`,
        `• **GitHub Releases:** ${release.htmlUrl}`,
      ];
      if (cfg.itchUrl) {
        lines.push(`• **itch.io:** ${cfg.itchUrl}`);
      }
      const embed = new EmbedBuilder()
        .setColor(BRAND_GREEN)
        .setTitle(`Baixar KAIROS ${release.tag}`)
        .setDescription(lines.join("\n"));
      await interaction.editReply({ embeds: [embed] });
      break;
    }

    case "mods": {
      const embed = new EmbedBuilder()
        .setColor(BRAND_VERMILION)
        .setTitle("KAIROS Mod Studio (.kpack)")
        .setDescription(
          [
            "Crie seus próprios lutadores 3D, arenas, trilhas sonoras e efeitos visuais direto pelo **Visual Mod Studio** do Launcher:",
            "",
            `• **Mod Hub Oficial:** ${cfg.siteUrl}/mods/`,
            `• **Template Lutador:** ${cfg.siteUrl}/downloads/examples/template_fighter.kpack`,
            `• **Trilha Sonora Exemplo:** ${cfg.siteUrl}/downloads/examples/soundtrack_example.kpack`,
            `• **VFX & SFX Preset:** ${cfg.siteUrl}/downloads/examples/vfx_sfx_example.kpack`,
            "",
            "Compartilhe suas criações com a comunidade em `#vitrine-de-mods`!",
          ].join("\n")
        );
      await interaction.reply({ embeds: [embed] });
      break;
    }

    case "setup-server": {
      if (!interaction.guild) {
        await interaction.reply({
          content: "Este comando só pode ser usado dentro de um servidor.",
          ephemeral: true,
        });
        return;
      }
      await interaction.deferReply({ ephemeral: true });
      const result = await provisionKairosServer(interaction.guild, cfg, false);
      const embed = new EmbedBuilder()
        .setColor(BRAND_GREEN)
        .setTitle("KAIROS — Setup do Servidor Concluído")
        .setDescription(result.summary.map((s) => `• ${s}`).join("\n"));
      await interaction.editReply({ embeds: [embed] });
      break;
    }

    default:
      await interaction.reply({
        content: "Comando desconhecido.",
        ephemeral: true,
      });
  }
}
