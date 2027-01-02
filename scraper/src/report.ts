// Posts to the Discord webhook when the set of problems changes.
import type { ChestDiff } from "./decorative-chests";

const webhookUrl = process.env.DISCORD_WEBHOOK_URL;

const ownerId = "255361968037167105";
// Only a mention in the message body notifies; one in an embed is just a link.
const ping = { content: `<@${ownerId}>`, allowed_mentions: { users: [ownerId] } };

const green = 0x57f287;
const yellow = 0xfee75c;
const red = 0xed4245;

export type BoardReport = { game: string } & (
  | { status: "saved"; changed: number }
  | { status: "unchanged" }
  | { status: "partial"; rows: number }
  // Saved without the players in notFound, who go to scrape_runs only: the Discord post does not name players.
  | { status: "unresolved"; resolved: number; total: number; notFound: string[] }
  | { status: "failed"; error: string }
  // The board was read but saving it threw.
  | { status: "crashed"; error: string }
);

type Problem = Exclude<BoardReport, { status: "saved" | "unchanged" }>;

export type RunReport =
  | { kind: "run"; boards: BoardReport[]; unmappedGames: string[]; cubepanionErrors: Record<string, string> }
  | { kind: "failed"; error: unknown };

// What the last post said was wrong; in memory, so a restart with a problem ongoing posts it again.
let lastProblems = "";

export async function sendReport(report: RunReport) {
  const problems = problemKey(report);
  if (problems === lastProblems) return;

  lastProblems = problems;

  if (problems === "") return await post(recoveredEmbed);

  await post(report.kind === "failed" ? failedEmbed(report.error) : problemsEmbed(report), ping);
}

/** Null means the chests match the list again. */
export async function sendChestReport(diff: ChestDiff | null) {
  if (!diff) return await post({ title: "Decorative chests match again", color: green });

  await post(chestsEmbed(diff), ping);
}

async function post(embed: object, mention: object = {}) {
  if (!webhookUrl) return;

  try {
    const res = await fetch(webhookUrl, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ ...mention, embeds: [{ ...embed, timestamp: new Date().toISOString() }] }),
      signal: AbortSignal.timeout(10_000),
    });

    if (!res.ok) console.error(`Webhook returned ${res.status}: ${await res.text()}`);
  } catch (err) {
    // A scrape that worked is not a failed run just because Discord was down.
    console.error("Failed to post report:", err);
  }
}

// The problems without their details, so a board failing with a changing message does not post every run.
function problemKey(report: RunReport): string {
  if (report.kind === "failed") return "run failed";

  return [
    ...problemsOf(report.boards).map((b) => `${b.game}:${b.status}`),
    ...report.unmappedGames.map((name) => `unmapped:${name}`),
    ...Object.keys(report.cubepanionErrors).map((what) => `cubepanion:${what}`),
  ]
    .sort()
    .join(",");
}

function problemsOf(boards: BoardReport[]): Problem[] {
  return boards.filter((b): b is Problem => b.status !== "saved" && b.status !== "unchanged");
}

const recoveredEmbed = { title: "Back to normal", color: green };

function failedEmbed(error: unknown) {
  return { title: "Scrape failed", description: codeBlock(formatError(error)), color: red };
}

function problemsEmbed(report: Extract<RunReport, { kind: "run" }>) {
  const problems = problemsOf(report.boards);
  const fine = report.boards.length - problems.length;
  const color = fine > 0 ? yellow : red;
  const unmapped = report.unmappedGames.join(", ");
  const cubepanion = Object.entries(report.cubepanionErrors).map(([what, error]) => `${what}: ${error}`).join("\n");

  const others = [];
  if (unmapped) others.push({ name: "Unmapped menu entries", value: unmapped, inline: false });
  if (cubepanion) others.push({ name: "Cubepanion submissions failed", value: truncate(cubepanion, 1000), inline: false });

  const fields = [...problems.map((p) => ({ name: p.game, value: reason(p), inline: false })), ...others];

  return {
    title: problems.length > 0
      ? `${problems.length} leaderboard${problems.length === 1 ? "" : "s"} with problems`
      : others.map((f) => f.name).join(", "),
    color,
    fields,
    ...(problems.length > 0 && fine > 0 && { footer: { text: `${fine} other${fine === 1 ? "" : "s"} fine` } }),
  };
}

function chestsEmbed({ missing, unlisted }: ChestDiff) {
  const list = (chests: ChestDiff["missing"]) =>
    codeBlock(truncate(chests.map((c) => `{ "x": ${c.x}, "y": ${c.y}, "z": ${c.z} }`).join("\n"), 1000));

  const fields = [];
  if (missing.length > 0) fields.push({ name: "Listed but gone", value: list(missing), inline: false });
  if (unlisted.length > 0) {
    fields.push({ name: "In the lobby but not listed (one may be the hidden chest)", value: list(unlisted), inline: false });
  }

  return {
    title: "Decorative chests changed",
    description: "Update `api/data/decorative_chests.json`.",
    color: yellow,
    fields,
  };
}

function reason(p: Problem): string {
  switch (p.status) {
    case "partial":
      return `Stopped loading after ${count(p.rows)} players`;
    case "unresolved":
      return `${count(p.total - p.resolved)} of ${count(p.total)} names unmatched, the rest was saved`;
    case "failed":
      return p.error;
    case "crashed":
      return `Save failed: ${p.error}`;
  }
}

const count = (n: number) => n.toLocaleString("en-US");

// The stack is in the logs; the post only needs to say what went wrong.
function formatError(error: unknown): string {
  return truncate(error instanceof Error ? error.message : String(error), 1000);
}

const truncate = (text: string, max: number) => (text.length > max ? `${text.slice(0, max)}…` : text);

const codeBlock = (text: string) => `\`\`\`\n${text}\n\`\`\``;
