import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { Client, Events, GatewayIntentBits, REST, Routes, type Guild } from "discord.js";
import { BRAND_VERMILION, loadConfig, type BotConfig } from "./config.js";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "..", "..");

function fileToDataUri(filePath: string): string | null {
  if (!fs.existsSync(filePath)) return null;
  const buf = fs.readFileSync(filePath);
  return `data:image/png;base64,${buf.toString("base64")}`;
}

export async function brandKairosBot(
  client: Client,
  guild: Guild,
  cfg: BotConfig
): Promise<string[]> {
  const results: string[] = [];
  const rest = new REST().setToken(cfg.token);

  const iconDataUri = fileToDataUri(path.join(REPO_ROOT, "site", "public", "icon-512.png"));
  const bannerDataUri = fileToDataUri(
    path.join(REPO_ROOT, "docs", "press_kit", "discord-bot-banner-680x240.png")
  );

  // 1. Update Bot User Avatar + Profile Banner
  if (iconDataUri || bannerDataUri) {
    try {
      const body: Record<string, string> = {};
      if (iconDataUri) body.avatar = iconDataUri;
      if (bannerDataUri) body.banner = bannerDataUri;
      await rest.patch(Routes.user("@me"), { body });
      results.push("Avatar oficial (icon-512.png) e Banner Discord 680x240 aplicados ao KAIROS Bot.");
    } catch (err) {
      results.push(`Aviso ao atualizar avatar/banner do bot: ${String(err)}`);
    }
  }

  // 2. Update Application Icon, Bio Description & Tags
  try {
    const appBody: Record<string, unknown> = {
      description:
        "Official KAIROS 3D Open Arena Fighter Bot (EN · PT-BR · ES) — Live matchmaking /lfg, /status, /lobbies, /ranking, /fighter, /arena, /download & Visual Mod Studio (.kpack).",
      tags: ["fighting", "3d", "modding", "rollback", "tournaments"],
    };
    if (iconDataUri) {
      appBody.icon = iconDataUri;
    }
    await rest.patch("/applications/@me", { body: appBody });
    results.push("Biografia oficial, ícone da aplicação e tags atualizados no Discord Developer Portal.");
  } catch (err) {
    results.push(`Aviso ao atualizar aplicação do bot: ${String(err)}`);
  }

  // 3. Ensure Server Owner gets the Founder role (separate try/catch from managed role)
  try {
    await guild.roles.fetch();
    const founderRole = guild.roles.cache.find((r) => r.name.toLowerCase() === "founder");
    if (founderRole) {
      const owner = await guild.fetchOwner();
      if (!owner.roles.cache.has(founderRole.id)) {
        await owner.roles.add(founderRole, "Server owner Founder assignment");
        results.push(`Cargo Founder atribuído a ${owner.user.tag}.`);
      } else {
        results.push(`Cargo Founder já atribuído a ${owner.user.tag}.`);
      }
    }
  } catch (err) {
    results.push(`Aviso ao atribuir cargo Founder: ${String(err)}`);
  }

  // Note: Discord prevents bots from editing their own managed role directly via API;
  // server admins can optionally recolor "KAIROS Bot" to #FF4F17 in Server Settings -> Roles.
  try {
    const botId = client.user?.id;
    if (botId) {
      const botManagedRole = guild.roles.cache.find((r) => r.tags?.botId === botId);
      if (botManagedRole && botManagedRole.editable) {
        await botManagedRole.setColors({ primaryColor: BRAND_VERMILION }, "KAIROS brand color");
        results.push(`Cargo do bot colorido com #FF4F17 (${botManagedRole.name}).`);
      }
    }
  } catch {
    // Non-fatal: Discord blocks self-editing a managed role at the bot's own position.
  }

  return results;
}

if (
  import.meta.url === `file://${process.argv[1]}` ||
  process.argv[1]?.endsWith("brand-bot.ts")
) {
  const cfg = loadConfig();
  const client = new Client({
    intents: [GatewayIntentBits.Guilds, GatewayIntentBits.GuildMembers],
  });

  client.once(Events.ClientReady, async () => {
    try {
      const guild = await client.guilds.fetch(cfg.guildId);
      const summary = await brandKairosBot(client, guild, cfg);
      for (const line of summary) {
        console.log(`  - ${line}`);
      }
    } catch (err) {
      console.error("[KAIROS Brand] Erro:", err);
      process.exitCode = 1;
    } finally {
      client.destroy();
    }
  });

  void client.login(cfg.token);
}
