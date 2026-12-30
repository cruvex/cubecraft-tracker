// Uploads every PNG in a folder as an application emoji named after the file, e.g.
// rank_obsidian_1.png → rank_obsidian_1. Emojis that already exist by name are skipped, so a
// rerun only adds what's missing. Uses DISCORD_TOKEN, so it uploads to that token's app:
//   bun --env-file=../.env scripts/upload-emojis.ts ../docs/rank-glyphs/tiles --replace --prune
//
//   --replace  re-upload emojis that already exist, for when the images changed
//   --prune    delete numbered tiles the folder no longer has: with rank_obsidian_1..5 in the
//              folder, an old rank_obsidian_6 would otherwise be shown on the end of the tag
import { REST, Routes, type APIApplication, type APIEmoji } from "discord.js";
import { readdir } from "node:fs/promises";
import { basename, join } from "node:path";

const token = process.env.DISCORD_TOKEN;
if (!token) throw new Error("DISCORD_TOKEN is not set");

const args = process.argv.slice(2);
const replace = args.includes("--replace");
const prune = args.includes("--prune");
const dir = args.find((arg) => !arg.startsWith("--"));
if (!dir) throw new Error("Usage: bun scripts/upload-emojis.ts <folder of PNGs> [--replace] [--prune]");

// Handles Discord's rate limits, which a hundred uploads will hit.
const rest = new REST().setToken(token);
const app = (await rest.get(Routes.currentApplication())) as APIApplication;
const { items } = (await rest.get(Routes.applicationEmojis(app.id))) as { items: APIEmoji[] };
const existing = new Map(items.map((emoji) => [emoji.name!, emoji.id!]));

const names = (await readdir(dir))
  .filter((file) => file.endsWith(".png"))
  .map((file) => basename(file, ".png"))
  .sort();
console.log(`Uploading ${names.length} emoji(s) from ${dir} to ${app.name}`);

for (const name of names) {
  // Discord's rule for emoji names.
  if (!/^\w{2,32}$/.test(name)) {
    console.warn(`skip  ${name}: not a valid emoji name`);
    continue;
  }

  const id = existing.get(name);
  if (id && !replace) {
    console.log(`have  ${name}`);
    continue;
  }
  if (id) await rest.delete(Routes.applicationEmoji(app.id, id));

  const image = `data:image/png;base64,${Buffer.from(await Bun.file(join(dir, `${name}.png`)).arrayBuffer()).toString("base64")}`;
  await rest.post(Routes.applicationEmojis(app.id), { body: { name, image } });
  console.log(`${id ? "redo " : "add  "} ${name}`);
}

if (prune) {
  // Only tiles of a set this folder has: rank_obsidian_6 goes when rank_obsidian_1 is here,
  // while unrelated emojis, and rank_obsidian itself, are left alone.
  const wanted = new Set(names);
  const sets = new Set(names.map((name) => /^(.+)_\d+$/.exec(name)?.[1]).filter(Boolean));
  for (const [name, id] of existing) {
    const set = /^(.+)_\d+$/.exec(name)?.[1];
    if (!set || !sets.has(set) || wanted.has(name)) continue;
    await rest.delete(Routes.applicationEmoji(app.id, id));
    console.log(`prune ${name}`);
  }
}
