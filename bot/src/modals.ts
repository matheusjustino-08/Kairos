import {
  ActionRowBuilder,
  ButtonBuilder,
  ButtonStyle,
  EmbedBuilder,
  MessageFlags,
  ModalBuilder,
  TextInputBuilder,
  TextInputStyle,
  type ButtonInteraction,
  type MessageCreateOptions,
  type ModalSubmitInteraction,
} from "discord.js";
import { BRAND_AMBER, BRAND_CYAN, BRAND_GREEN, BRAND_VERMILION } from "./config.js";
import { resolveLocale, t, type BotLocale } from "./i18n.js";
import { toggleUpvote } from "./store.js";

export function buildFeedbackPanel(locale: BotLocale): MessageCreateOptions {
  const embed = new EmbedBuilder()
    .setColor(BRAND_AMBER)
    .setTitle(t(locale, "panels.feedback_title"))
    .setDescription(t(locale, "panels.feedback_desc"));

  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId("kairos:panel:bug")
      .setLabel(t(locale, "panels.btn_report_bug"))
      .setEmoji("🐛")
      .setStyle(ButtonStyle.Danger),
    new ButtonBuilder()
      .setCustomId("kairos:panel:idea")
      .setLabel(t(locale, "panels.btn_suggest_idea"))
      .setEmoji("💡")
      .setStyle(ButtonStyle.Primary)
  );
  return { embeds: [embed], components: [row] };
}

export function buildModSubmitPanel(locale: BotLocale): MessageCreateOptions {
  const embed = new EmbedBuilder()
    .setColor(BRAND_GREEN)
    .setTitle(t(locale, "panels.mod_submit_title"))
    .setDescription(t(locale, "panels.mod_submit_desc"));

  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId("kairos:panel:mod")
      .setLabel(t(locale, "panels.btn_submit_mod"))
      .setEmoji("🛠️")
      .setStyle(ButtonStyle.Success)
  );
  return { embeds: [embed], components: [row] };
}

export async function openPanelModal(interaction: ButtonInteraction): Promise<void> {
  const locale = resolveLocale(interaction.locale);
  const kind = interaction.customId.slice("kairos:panel:".length);

  if (kind === "bug" || kind === "idea") {
    const modal = new ModalBuilder()
      .setCustomId(`kairos:modal:${kind}`)
      .setTitle(t(locale, kind === "bug" ? "panels.modal_bug_title" : "panels.modal_idea_title"));

    const titleInput = new TextInputBuilder()
      .setCustomId("summary")
      .setLabel(t(locale, "panels.modal_summary_label"))
      .setStyle(TextInputStyle.Short)
      .setMaxLength(100)
      .setRequired(true);

    const bodyInput = new TextInputBuilder()
      .setCustomId("details")
      .setLabel(t(locale, "panels.modal_details_label"))
      .setStyle(TextInputStyle.Paragraph)
      .setMaxLength(1000)
      .setRequired(true);

    modal.addComponents(
      new ActionRowBuilder<TextInputBuilder>().addComponents(titleInput),
      new ActionRowBuilder<TextInputBuilder>().addComponents(bodyInput)
    );
    await interaction.showModal(modal);
    return;
  }

  if (kind === "mod") {
    const modal = new ModalBuilder()
      .setCustomId("kairos:modal:mod")
      .setTitle(t(locale, "panels.modal_mod_title"));

    const nameInput = new TextInputBuilder()
      .setCustomId("mod_name")
      .setLabel(t(locale, "panels.modal_mod_name"))
      .setStyle(TextInputStyle.Short)
      .setMaxLength(100)
      .setRequired(true);

    const urlInput = new TextInputBuilder()
      .setCustomId("mod_url")
      .setLabel(t(locale, "panels.modal_mod_url"))
      .setStyle(TextInputStyle.Short)
      .setMaxLength(200)
      .setRequired(true);

    const descInput = new TextInputBuilder()
      .setCustomId("mod_desc")
      .setLabel(t(locale, "panels.modal_mod_desc"))
      .setStyle(TextInputStyle.Paragraph)
      .setMaxLength(1000)
      .setRequired(true);

    modal.addComponents(
      new ActionRowBuilder<TextInputBuilder>().addComponents(nameInput),
      new ActionRowBuilder<TextInputBuilder>().addComponents(urlInput),
      new ActionRowBuilder<TextInputBuilder>().addComponents(descInput)
    );
    await interaction.showModal(modal);
  }
}

export async function handleModalSubmit(interaction: ModalSubmitInteraction): Promise<void> {
  const locale = resolveLocale(interaction.locale);
  const kind = interaction.customId.slice("kairos:modal:".length);
  const channel = interaction.channel;
  if (!channel || !channel.isTextBased() || !("send" in channel)) return;

  let embed: EmbedBuilder;
  if (kind === "mod") {
    const name = interaction.fields.getTextInputValue("mod_name");
    const url = interaction.fields.getTextInputValue("mod_url");
    const desc = interaction.fields.getTextInputValue("mod_desc");
    embed = new EmbedBuilder()
      .setColor(BRAND_GREEN)
      .setTitle(`MOD // ${name}`)
      .setDescription(`${desc}\n\n**Link:** ${url}`)
      .setFooter({ text: `Author: ${interaction.user.username}` });
  } else {
    const summary = interaction.fields.getTextInputValue("summary");
    const details = interaction.fields.getTextInputValue("details");
    const isBug = kind === "bug";
    embed = new EmbedBuilder()
      .setColor(isBug ? BRAND_VERMILION : BRAND_CYAN)
      .setTitle(`${isBug ? "BUG" : "IDEA"} // ${summary}`)
      .setDescription(details)
      .setFooter({ text: `By ${interaction.user.username}` });
  }

  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId("kairos:upvote")
      .setLabel("0")
      .setEmoji("👍")
      .setStyle(ButtonStyle.Secondary)
  );

  await channel.send({ embeds: [embed], components: [row] });
  await interaction.reply({
    content: t(locale, "panels.modal_posted"),
    flags: MessageFlags.Ephemeral,
  });
}

export async function handleUpvoteButton(interaction: ButtonInteraction): Promise<void> {
  const locale = resolveLocale(interaction.locale);
  const { count, added } = toggleUpvote(interaction.message.id, interaction.user.id);

  const row = new ActionRowBuilder<ButtonBuilder>().addComponents(
    new ButtonBuilder()
      .setCustomId("kairos:upvote")
      .setLabel(String(count))
      .setEmoji("👍")
      .setStyle(added ? ButtonStyle.Primary : ButtonStyle.Secondary)
  );

  await interaction.update({ components: [row] });
  await interaction.followUp({
    content: t(locale, added ? "panels.upvote_added" : "panels.upvote_removed", { count }),
    flags: MessageFlags.Ephemeral,
  });
}
