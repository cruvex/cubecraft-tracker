import { ContainerBuilder, escapeMarkdown, SectionBuilder, ThumbnailBuilder } from "discord.js";
import { getGame, getPlayer, searchPlayers, type Player } from "../api";
import { rankEmoji } from "../emojis";
import { accentColor, headerContainer, separator, slashCommand, text, v2Message } from "./shared";
import type { Command } from "./types";

export const player: Command = {
  name: "player",

  build() {
    return slashCommand(this.name, "Show a player's rank, global level and every leaderboard they're on")
      .addStringOption((option) =>
        option
          .setName("name")
          .setDescription("Their Minecraft name, current or past")
          .setRequired(true)
          .setAutocomplete(true)
          .setMaxLength(16),
      )
      .toJSON();
  },

  async autocomplete(interaction) {
    const query = interaction.options.getFocused().trim();
    // The API only searches from two characters.
    const players = query.length < 2 ? [] : await searchPlayers(query);

    // A recycled name shows up once per owner, but it only ever resolves to the latest one.
    const names = [...new Map(players.map((p) => [p.ign.toLowerCase(), p.ign])).values()];
    await interaction.respond(names.map((name) => ({ name, value: name })));
  },

  async execute(interaction) {
    const name = interaction.options.getString("name", true).trim();
    const found = await getPlayer(name);
    if (!found) {
      const container = headerContainer(escapeMarkdown(name), "Never seen on a tracked leaderboard or in game");
      await interaction.reply(v2Message(container, { ephemeral: true }));
      return;
    }

    await interaction.reply(renderPlayer(found));
  },
};

type Profile = NonNullable<Player["profile"]>;

/**
 * With the player's face on the right:
 * ## <rank glyphs> Name
 * Global level 229 · Legacy Diamond
 * -# Seen in game 30 minutes ago
 * ───
 * **Parkour** · #60 · 2,004 medals
 */
function renderPlayer({ player: uuid, ign, matchedIgn, games, profile }: Player) {
  // Rank tags go in front of the name, the way the server shows them.
  const glyphs = shownRanks(profile?.ranks ?? []).flatMap((rank) => rankEmoji(rank) ?? []);
  const lines = [`## ${[...glyphs, escapeMarkdown(ign)].join(" ")}`];

  if (profile) lines.push(describeProfile(profile));
  // Looked up by a name they've since changed.
  if (matchedIgn.toLowerCase() !== ign.toLowerCase()) lines.push(`-# Previously ${escapeMarkdown(matchedIgn)}`);
  if (profile) {
    // Discord renders it as a relative time in each reader's locale.
    const seconds = Math.floor(Date.parse(profile.lastSeen) / 1000);
    if (Number.isFinite(seconds)) lines.push(`-# Seen in game <t:${seconds}:R>`);
  }

  // Discord loads the image itself, so a slow or failing crafthead never holds up the reply.
  const face = new ThumbnailBuilder()
    .setURL(`https://crafthead.net/helm/${uuid}/128`)
    .setDescription(`${ign}'s face`);

  const container = new ContainerBuilder()
    .setAccentColor(accentColor)
    .addSectionComponents(new SectionBuilder().addTextDisplayComponents(text(lines.join("\n"))).setThumbnailAccessory(face))
    .addSeparatorComponents(separator())
    .addTextDisplayComponents(text(leaderboardLines(games)));

  return v2Message(container);
}

function leaderboardLines(games: Player["games"]) {
  const entries = games
    .flatMap((entry) => {
      const game = getGame(entry.gameId);
      return game ? [{ ...entry, game }] : [];
    })
    .sort((a, b) => Number(b.game.active) - Number(a.game.active) || a.position - b.position);

  if (!entries.length) return "Not on any leaderboard right now";

  return entries
    .map(({ game, position, score }) => {
      const label = game.active ? `**${game.displayName}**` : `**${game.displayName}** (inactive)`;
      return `${label} · #${position} · ${score.toLocaleString("en-US")} ${game.scoreType}`;
    })
    .join("\n");
}

// The ranks that can be bought for good instead of as a subscription.
const legacyRanks = new Set(["IRON", "DIAMOND", "OBSIDIAN"]);

const staffRanks = new Set(["ADMIN", "SR_MOD", "MOD", "HELPER", "DEVELOPER", "DESIGNER", "QA"]);
const purchasedRanks = new Set([
  "STONE",
  "IRON",
  "GOLD",
  "LAPIS",
  "DIAMOND",
  "EMERALD",
  "OBSIDIAN",
  "BREEZE",
  "TERRA",
  "INFERNO",
  "VOID",
]);

/** The ranks to show: a staff member is shown by their staff rank only, not one they bought. */
function shownRanks(ranks: string[]) {
  return ranks.some((rank) => staffRanks.has(rank)) ? ranks.filter((rank) => !purchasedRanks.has(rank)) : ranks;
}

/** e.g. "Global level 229 · Legacy Diamond", with any rank that has no glyph named in plain text. */
function describeProfile({ ranks, legacy, globalLevel }: Profile) {
  const parts = [`Global level ${globalLevel}`];
  // for (const rank of ranks) {
  //   if (legacy && legacyRanks.has(rank)) parts.push(`Legacy ${rankName(rank)}`);
  //   else if (!rankEmoji(rank)) parts.push(rankName(rank));
  // }
  return parts.join(" · ");
}

/** OBSIDIAN → Obsidian, SR_MOD → SR Mod, QA → QA. */
function rankName(rank: string) {
  return rank
    .split("_")
    .map((word) => (word.length <= 2 ? word : word.charAt(0) + word.slice(1).toLowerCase()))
    .join(" ");
}
