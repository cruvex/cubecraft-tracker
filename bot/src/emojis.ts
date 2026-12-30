import type { Client } from "discord.js";

// Application emojis, so they work wherever the bot is used, including user installs.
// They're looked up by name because the test and production apps give them different ids.
//
// Discord fits every emoji into a square, so a wide rank tag shrinks to a sliver. Each tag is
// therefore uploaded as square tiles, `rank_<rank>_<n>`, numbered from 1 and shown side by
// side; docs/rank-glyphs/make_tiles.py makes them and scripts/upload-emojis.ts uploads them.
let tiles = new Map<string, string[]>();

export async function loadRankEmojis(client: Client<true>) {
  const emojis = await client.application.emojis.fetch();
  const numbered = new Map<string, { n: number; emoji: string }[]>();

  for (const emoji of emojis.values()) {
    const tile = /^rank_(.+)_(\d+)$/.exec(emoji.name ?? "");
    if (!tile) continue;
    const list = numbered.get(tile[1]!) ?? [];
    list.push({ n: Number(tile[2]), emoji: emoji.toString() });
    numbered.set(tile[1]!, list);
  }

  // A tag with a missing tile would read wrong, so only complete 1..n sets count.
  const next = new Map<string, string[]>();
  for (const [rank, list] of numbered) {
    list.sort((a, b) => a.n - b.n);
    if (list.every((tile, i) => tile.n === i + 1)) next.set(rank, list.map((tile) => tile.emoji));
  }

  tiles = next;
  return tiles.size;
}

/** The tiled glyph for a rank as the mod reports it (e.g. "SR_MOD"); undefined if it has none. */
export function rankEmoji(rank: string) {
  // No spaces between tiles, so they join into one tag.
  return tiles.get(rank.toLowerCase())?.join("");
}
