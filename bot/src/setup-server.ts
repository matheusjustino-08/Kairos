import { Client, Events, GatewayIntentBits } from "discord.js";
import { brandKairosBot } from "./brand-bot.js";
import { loadConfig } from "./config.js";
import { registerGuildCommands } from "./register-commands.js";
import { provisionKairosServer } from "./server-blueprint.js";

async function main(): Promise<void> {
  const cfg = loadConfig();
  const syncSite = process.argv.includes("--sync-site");
  const refreshPanels = process.argv.includes("--refresh-panels");

  const client = new Client({
    intents: [GatewayIntentBits.Guilds, GatewayIntentBits.GuildMembers],
  });

  client.once(Events.ClientReady, async () => {
    try {
      const guild = await client.guilds.fetch(cfg.guildId);
      console.log(`[KAIROS Setup] Provisionando servidor "${guild.name}" (${guild.id})...`);

      const brandSummary = await brandKairosBot(client, guild, cfg);
      for (const line of brandSummary) {
        console.log(`  - ${line}`);
      }

      const result = await provisionKairosServer(guild, cfg, syncSite, undefined, refreshPanels);
      for (const line of result.summary) {
        console.log(`  - ${line}`);
      }

      await registerGuildCommands(cfg);

      if (result.inviteUrl) {
        console.log("\n============================================================");
        console.log(`CONVITE PERMANENTE DO DISCORD: ${result.inviteUrl}`);
        if (result.siteConfigUpdated) {
          console.log("site/site.config.json atualizado com sucesso!");
        }
        console.log("============================================================\n");
      }
    } catch (err) {
      console.error("[KAIROS Setup] Falha durante o setup do servidor:", err);
      process.exitCode = 1;
    } finally {
      client.destroy();
    }
  });

  await client.login(cfg.token);
}

main().catch((err) => {
  console.error("[KAIROS Setup] Erro fatal:", err);
  process.exit(1);
});
