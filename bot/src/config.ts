import "dotenv/config";
import { resolveLocale, t, type BotLocale } from "./i18n.js";

export const BRAND_VERMILION = 0xff4f17;
export const BRAND_GREEN = 0x18d26e;
export const BRAND_CYAN = 0x38bdf8;
export const BRAND_AMBER = 0xf59e0b;
export const BRAND_DARK = 0x111318;

export interface BotConfig {
  token: string;
  clientId: string;
  guildId: string;
  defaultLocale: BotLocale;
  enableReleaseWatcher: boolean;
  signalUrl: string;
  siteUrl: string;
  githubRepo: string;
  itchUrl: string;
}

export function loadConfig(): BotConfig {
  const defaultLocale = resolveLocale(process.env.KAIROS_DEFAULT_LOCALE);
  const token = (process.env.DISCORD_TOKEN ?? "").trim();
  const clientId = (process.env.DISCORD_CLIENT_ID ?? "").trim();
  const guildId = (process.env.DISCORD_GUILD_ID ?? "").trim();

  const missing: string[] = [];
  if (!token) missing.push("DISCORD_TOKEN");
  if (!clientId) missing.push("DISCORD_CLIENT_ID");
  if (!guildId) missing.push("DISCORD_GUILD_ID");

  if (missing.length > 0) {
    throw new Error(
      t(defaultLocale, "errors.missing_env", { vars: missing.join(", ") })
    );
  }

  return {
    token,
    clientId,
    guildId,
    defaultLocale,
    enableReleaseWatcher: (process.env.ENABLE_RELEASE_WATCHER ?? "true").toLowerCase() !== "false",
    signalUrl: (process.env.KAIROS_SIGNAL_URL ?? "https://kairos-signal.onrender.com").replace(/\/+$/, ""),
    siteUrl: (process.env.KAIROS_SITE_URL ?? "https://matheusjustino-08.github.io/Kairos").replace(/\/+$/, ""),
    githubRepo: (process.env.KAIROS_GITHUB_REPO ?? "matheusjustino-08/Kairos").trim(),
    itchUrl: (process.env.KAIROS_ITCH_URL ?? "").trim(),
  };
}
