import { REST, Routes } from "discord.js";
import { loadConfig, type BotConfig } from "./config.js";
import { slashCommandPayloads } from "./commands.js";

export async function registerGuildCommands(cfg: BotConfig): Promise<void> {
  const rest = new REST().setToken(cfg.token);
  const body = slashCommandPayloads();
  await rest.put(Routes.applicationGuildCommands(cfg.clientId, cfg.guildId), { body });
  console.log(`[KAIROS Bot] ${body.length} slash commands registrados no servidor ${cfg.guildId}.`);
}

if (import.meta.url === `file://${process.argv[1]}` || process.argv[1]?.endsWith("register-commands.ts")) {
  const cfg = loadConfig();
  registerGuildCommands(cfg).catch((err) => {
    console.error("[KAIROS Bot] Erro ao registrar comandos:", err);
    process.exit(1);
  });
}
