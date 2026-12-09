import "dotenv/config";

export const BRAND_VERMILION = 0xff4f17;
export const BRAND_GREEN = 0x18d26e;
export const BRAND_CYAN = 0x38bdf8;
export const BRAND_AMBER = 0xf59e0b;
export const BRAND_DARK = 0x111318;

export interface BotConfig {
  token: string;
  clientId: string;
  guildId: string;
  signalUrl: string;
  siteUrl: string;
  githubRepo: string;
  itchUrl: string;
}

export function loadConfig(): BotConfig {
  const token = (process.env.DISCORD_TOKEN ?? "").trim();
  const clientId = (process.env.DISCORD_CLIENT_ID ?? "").trim();
  const guildId = (process.env.DISCORD_GUILD_ID ?? "").trim();

  const missing: string[] = [];
  if (!token) missing.push("DISCORD_TOKEN");
  if (!clientId) missing.push("DISCORD_CLIENT_ID");
  if (!guildId) missing.push("DISCORD_GUILD_ID");

  if (missing.length > 0) {
    throw new Error(
      `Variaveis obrigatorias ausentes em bot/.env: ${missing.join(", ")}. Copie bot/.env.example para bot/.env e preencha os IDs do Discord Developer Portal.`
    );
  }

  return {
    token,
    clientId,
    guildId,
    signalUrl: (process.env.KAIROS_SIGNAL_URL ?? "https://kairos-signal.onrender.com").replace(/\/+$/, ""),
    siteUrl: (process.env.KAIROS_SITE_URL ?? "https://matheusjustino-08.github.io/Kairos").replace(/\/+$/, ""),
    githubRepo: (process.env.KAIROS_GITHUB_REPO ?? "matheusjustino-08/Kairos").trim(),
    itchUrl: (process.env.KAIROS_ITCH_URL ?? "").trim(),
  };
}
