// Checks the lobby's chests against api/data/decorative_chests.json, which is kept by hand.
import { z } from "zod";
import type { LobbyChests, Position } from "./cubecraft/chests";
import { sendChestReport } from "./report";

// The public endpoint, as that is what the mod loads.
const listUrl = "https://cubecraftplus.net/api/lobby/decorative-chests";

const listSchema = z.array(z.object({ x: z.number(), y: z.number(), z: z.number() }));

// Runs in a row that have to agree before it is reported.
const confirmRuns = 3;

export type ChestDiff = {
  missing: Position[];
  // One of these is normally the hidden chest.
  unlisted: Position[];
};

// In memory, so a restart with a difference ongoing reports it again.
let reported = "";
let candidate = "";
let agreeing = 0;
let lastSeen = "";

/** Never throws: a failure here must not fail the scrape. */
export async function checkDecorativeChests(lobby: LobbyChests, signal: AbortSignal): Promise<void> {
  try {
    const seen = `Lobby chests: ${lobby.chests.map(formatPosition).sort().join(" | ") || "none"}`;
    if (seen !== lastSeen) console.log(`[chests] ${seen}`);
    lastSeen = seen;

    const listed = await loadList(signal);

    const unseen = listed.filter((p) => !lobby.covers(p));
    if (unseen.length > 0) {
      console.warn(`[chests] Not checked, no chunk received for ${unseen.map(formatPosition).join(" | ")}`);
      return;
    }

    const diff = diffChests(listed, lobby.chests);
    const key = diffKey(diff);

    agreeing = key === candidate ? agreeing + 1 : 1;
    candidate = key;
    if (agreeing < confirmRuns || key === reported) return;

    reported = key;
    await sendChestReport(key === "" ? null : diff);
  } catch (err) {
    console.error(`[chests] Check failed: ${err instanceof Error ? err.message : String(err)}`);
  }
}

async function loadList(signal: AbortSignal): Promise<Position[]> {
  const res = await fetch(listUrl, {
    headers: { "User-Agent": "CubeCraftPlus-scraper" },
    signal: AbortSignal.any([signal, AbortSignal.timeout(10_000)]),
  });
  if (!res.ok) throw new Error(`The decorative chest list returned ${res.status}`);

  return listSchema.parse(await res.json());
}

export function diffChests(listed: Position[], seen: Position[]): ChestDiff {
  const without = (from: Position[], other: Position[]) => {
    const keys = new Set(other.map(formatPosition));
    return from.filter((p) => !keys.has(formatPosition(p)));
  };

  return { missing: without(listed, seen), unlisted: without(seen, listed) };
}

// Empty when all is well; unlisted chests go by number, as the hidden one moves.
export function diffKey({ missing, unlisted }: ChestDiff): string {
  const parts = missing.map(formatPosition).sort();
  if (unlisted.length > 1) parts.push(`${unlisted.length} unlisted`);
  return parts.join("|");
}

const formatPosition = ({ x, y, z }: Position) => `${x} ${y} ${z}`;
