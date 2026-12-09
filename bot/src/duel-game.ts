import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  EmbedBuilder,
  MessageFlags,
  type ButtonInteraction,
  type ChatInputCommandInteraction,
} from "discord.js";
import { BRAND_AMBER, BRAND_CYAN, BRAND_GREEN, BRAND_VERMILION } from "./config.js";
import { resolveLocale, t, type BotLocale } from "./i18n.js";
import { recordDuelResult } from "./store.js";

type MoveKind = "strike" | "grab" | "parry" | "super";

interface FighterSlot {
  userId: string;
  name: string;
  isCpu: boolean;
  hp: number;
  meter: number;
  parries: number;
  pendingMove: MoveKind | null;
}

interface DuelSession {
  id: string;
  locale: BotLocale;
  round: number;
  accepted: boolean;
  lastLog: string;
  p1: FighterSlot;
  p2: FighterSlot;
}

const DUELS = new Map<string, DuelSession>();

function hpBar(hp: number): string {
  const filled = Math.max(0, Math.min(10, Math.round(hp / 10)));
  return "█".repeat(filled) + "░".repeat(10 - filled);
}

function buildActiveComponents(duelId: string, locale: BotLocale) {
  return [
    new ActionRowBuilder<ButtonBuilder>().addComponents(
      new ButtonBuilder()
        .setCustomId(`kairos:duel:move:${duelId}:strike`)
        .setLabel(t(locale, "commands.duel.btn_strike"))
        .setEmoji("⚔️")
        .setStyle(ButtonStyle.Danger),
      new ButtonBuilder()
        .setCustomId(`kairos:duel:move:${duelId}:grab`)
        .setLabel(t(locale, "commands.duel.btn_grab"))
        .setEmoji("🤼")
        .setStyle(ButtonStyle.Primary),
      new ButtonBuilder()
        .setCustomId(`kairos:duel:move:${duelId}:parry`)
        .setLabel(t(locale, "commands.duel.btn_parry"))
        .setEmoji("🛡️")
        .setStyle(ButtonStyle.Secondary),
      new ButtonBuilder()
        .setCustomId(`kairos:duel:move:${duelId}:super`)
        .setLabel(t(locale, "commands.duel.btn_super"))
        .setEmoji("🔥")
        .setStyle(ButtonStyle.Success)
    ),
  ];
}

function buildActiveEmbed(duel: DuelSession, locale: BotLocale): EmbedBuilder {
  const lines = [
    t(locale, "commands.duel.hp_line", {
      name: duel.p1.name,
      hp: duel.p1.hp,
      bar: hpBar(duel.p1.hp),
      meter: duel.p1.meter,
    }),
    t(locale, "commands.duel.hp_line", {
      name: duel.p2.name,
      hp: duel.p2.hp,
      bar: hpBar(duel.p2.hp),
      meter: duel.p2.meter,
    }),
    "",
    duel.lastLog || t(locale, "commands.duel.pick_prompt"),
  ];
  return new EmbedBuilder()
    .setColor(BRAND_VERMILION)
    .setTitle(t(locale, "commands.duel.active_title", { round: duel.round }))
    .setDescription(lines.join("\n"));
}

function pickCpuMove(cpu: FighterSlot): MoveKind {
  if (cpu.meter >= 100 && Math.random() < 0.72) {
    return "super";
  }
  const r = Math.random();
  if (r < 0.42) return "strike";
  if (r < 0.74) return "grab";
  return "parry";
}

function resolveRound(duel: DuelSession, m1: MoveKind, m2: MoveKind, locale: BotLocale): string {
  const applyGain = (f: FighterSlot, amount: number) => {
    f.meter = Math.min(100, f.meter + amount);
  };
  const applyDamage = (target: FighterSlot, dmg: number) => {
    target.hp = Math.max(0, target.hp - dmg);
    applyGain(target, 15);
  };

  if (m1 === "super" && m2 !== "super") {
    duel.p1.meter = 0;
    applyDamage(duel.p2, 38);
    return t(locale, "commands.duel.res_super_hit", { winner: duel.p1.name });
  }
  if (m2 === "super" && m1 !== "super") {
    duel.p2.meter = 0;
    applyDamage(duel.p1, 38);
    return t(locale, "commands.duel.res_super_hit", { winner: duel.p2.name });
  }
  if (m1 === "super" && m2 === "super") {
    duel.p1.meter = 0;
    duel.p2.meter = 0;
    applyDamage(duel.p1, 20);
    applyDamage(duel.p2, 20);
    return t(locale, "commands.duel.res_trade");
  }

  if (m1 === m2) {
    if (m1 === "parry") {
      applyGain(duel.p1, 15);
      applyGain(duel.p2, 15);
      return t(locale, "commands.duel.res_neutral");
    }
    applyDamage(duel.p1, 14);
    applyDamage(duel.p2, 14);
    return t(locale, "commands.duel.res_trade");
  }

  // RPS Triangle: Strike > Grab > Parry > Strike
  if (m1 === "strike" && m2 === "grab") {
    applyGain(duel.p1, 25);
    applyDamage(duel.p2, 26);
    return t(locale, "commands.duel.res_strike_beats_grab", {
      winner: duel.p1.name,
      loser: duel.p2.name,
    });
  }
  if (m2 === "strike" && m1 === "grab") {
    applyGain(duel.p2, 25);
    applyDamage(duel.p1, 26);
    return t(locale, "commands.duel.res_strike_beats_grab", {
      winner: duel.p2.name,
      loser: duel.p1.name,
    });
  }

  if (m1 === "grab" && m2 === "parry") {
    applyGain(duel.p1, 25);
    applyDamage(duel.p2, 24);
    return t(locale, "commands.duel.res_grab_beats_parry", { winner: duel.p1.name });
  }
  if (m2 === "grab" && m1 === "parry") {
    applyGain(duel.p2, 25);
    applyDamage(duel.p1, 24);
    return t(locale, "commands.duel.res_grab_beats_parry", { winner: duel.p2.name });
  }

  if (m1 === "parry" && m2 === "strike") {
    duel.p1.parries += 1;
    applyGain(duel.p1, 35);
    applyDamage(duel.p2, 22);
    return t(locale, "commands.duel.res_parry_counter", {
      winner: duel.p1.name,
      loser: duel.p2.name,
    });
  }

  duel.p2.parries += 1;
  applyGain(duel.p2, 35);
  applyDamage(duel.p1, 22);
  return t(locale, "commands.duel.res_parry_counter", {
    winner: duel.p2.name,
    loser: duel.p1.name,
  });
}

export async function handleDuelSlash(interaction: ChatInputCommandInteraction): Promise<void> {
  const locale = resolveLocale(interaction.locale);
  const opponent = interaction.options.getUser("opponent");
  const duelId = `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;

  const fightCpu = !opponent || opponent.id === interaction.user.id || opponent.bot;
  const duel: DuelSession = {
    id: duelId,
    locale,
    round: 1,
    accepted: fightCpu,
    lastLog: "",
    p1: {
      userId: interaction.user.id,
      name: interaction.user.username,
      isCpu: false,
      hp: 100,
      meter: 25,
      parries: 0,
      pendingMove: null,
    },
    p2: fightCpu
      ? {
          userId: "CPU_KAIROS",
          name: "Shadow CPU",
          isCpu: true,
          hp: 100,
          meter: 25,
          parries: 0,
          pendingMove: null,
        }
      : {
          userId: opponent.id,
          name: opponent.username,
          isCpu: false,
          hp: 100,
          meter: 25,
          parries: 0,
          pendingMove: null,
        },
  };
  DUELS.set(duelId, duel);

  if (fightCpu) {
    await interaction.reply({
      embeds: [buildActiveEmbed(duel, locale)],
      components: buildActiveComponents(duelId, locale),
    });
    return;
  }

  const embed = new EmbedBuilder()
    .setColor(BRAND_CYAN)
    .setTitle(t(locale, "commands.duel.challenge_title"))
    .setDescription(
      t(locale, "commands.duel.challenge_body", {
        p1Id: duel.p1.userId,
        p2Id: duel.p2.userId,
      })
    );
  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId(`kairos:duel:accept:${duelId}`)
      .setLabel(t(locale, "commands.duel.btn_accept"))
      .setStyle(ButtonStyle.Success),
    new ButtonBuilder()
      .setCustomId(`kairos:duel:decline:${duelId}`)
      .setLabel(t(locale, "commands.duel.btn_decline"))
      .setStyle(ButtonStyle.Secondary)
  );
  await interaction.reply({ embeds: [embed], components: [row] });
}

export async function handleDuelButton(interaction: ButtonInteraction): Promise<void> {
  const locale = resolveLocale(interaction.locale);
  const parts = interaction.customId.split(":");
  const action = parts[2];
  const duelId = parts[3] ?? "";
  const duel = DUELS.get(duelId);

  if (!duel) {
    await interaction.reply({
      content: t(locale, "commands.duel.expired"),
      flags: MessageFlags.Ephemeral,
    });
    return;
  }

  if (action === "decline") {
    if (interaction.user.id !== duel.p2.userId) {
      await interaction.reply({
        content: t(locale, "commands.duel.only_challenged"),
        flags: MessageFlags.Ephemeral,
      });
      return;
    }
    DUELS.delete(duelId);
    const embed = new EmbedBuilder()
      .setColor(BRAND_AMBER)
      .setDescription(t(duel.locale, "commands.duel.declined", { p2Id: duel.p2.userId }));
    await interaction.update({ embeds: [embed], components: [] });
    return;
  }

  if (action === "accept") {
    if (interaction.user.id !== duel.p2.userId) {
      await interaction.reply({
        content: t(locale, "commands.duel.only_challenged"),
        flags: MessageFlags.Ephemeral,
      });
      return;
    }
    duel.accepted = true;
    await interaction.update({
      embeds: [buildActiveEmbed(duel, duel.locale)],
      components: buildActiveComponents(duelId, duel.locale),
    });
    return;
  }

  if (action === "move") {
    const move = (parts[4] as MoveKind | undefined) ?? "strike";
    const isP1 = interaction.user.id === duel.p1.userId;
    const isP2 = !duel.p2.isCpu && interaction.user.id === duel.p2.userId;
    if (!isP1 && !isP2) {
      await interaction.reply({
        content: t(locale, "commands.duel.not_participant"),
        flags: MessageFlags.Ephemeral,
      });
      return;
    }

    const slot = isP1 ? duel.p1 : duel.p2;
    if (slot.pendingMove) {
      await interaction.reply({
        content: t(locale, "commands.duel.already_picked", { round: duel.round }),
        flags: MessageFlags.Ephemeral,
      });
      return;
    }

    if (move === "super" && slot.meter < 100) {
      await interaction.reply({
        content: t(locale, "commands.duel.super_locked", { meter: slot.meter }),
        flags: MessageFlags.Ephemeral,
      });
      return;
    }

    slot.pendingMove = move;
    if (duel.p2.isCpu && duel.p1.pendingMove) {
      duel.p2.pendingMove = pickCpuMove(duel.p2);
    }

    if (!duel.p1.pendingMove || !duel.p2.pendingMove) {
      await interaction.reply({
        content: t(locale, "commands.duel.locked_secret", {
          move: t(locale, `commands.duel.move_${move}`),
          round: duel.round,
        }),
        flags: MessageFlags.Ephemeral,
      });
      return;
    }

    const m1 = duel.p1.pendingMove;
    const m2 = duel.p2.pendingMove;
    duel.p1.pendingMove = null;
    duel.p2.pendingMove = null;
    duel.lastLog = resolveRound(duel, m1, m2, duel.locale);

    if (duel.p1.hp <= 0 || duel.p2.hp <= 0) {
      DUELS.delete(duelId);
      const p1Won = duel.p2.hp <= 0 && duel.p1.hp >= duel.p2.hp;
      const winner = p1Won ? duel.p1 : duel.p2;
      const loser = p1Won ? duel.p2 : duel.p1;
      recordDuelResult(winner.userId, loser.userId, winner.parries, loser.parries);

      const winnerMention = winner.isCpu ? winner.name : `<@${winner.userId}>`;
      const loserMention = loser.isCpu ? loser.name : `<@${loser.userId}>`;
      const koEmbed = new EmbedBuilder()
        .setColor(BRAND_GREEN)
        .setTitle(t(duel.locale, "commands.duel.ko_title", { winner: winner.name }))
        .setDescription(
          t(duel.locale, "commands.duel.ko_body", {
            summary: duel.lastLog,
            winnerMention,
            loserMention,
          })
        );
      await interaction.update({ embeds: [koEmbed], components: [] });
      return;
    }

    duel.round += 1;
    await interaction.update({
      embeds: [buildActiveEmbed(duel, duel.locale)],
      components: buildActiveComponents(duelId, duel.locale),
    });
  }
}
