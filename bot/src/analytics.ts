// Usage events for Umami. Users and servers are only sent as keyed hashes, and searched names never are.
import { createHmac } from "node:crypto";
import { InteractionContextType, type Interaction } from "discord.js";

const umamiUrl = process.env.UMAMI_URL;
// Unset outside production, which turns tracking off.
const websiteId = process.env.UMAMI_WEBSITE_ID;

const places = {
  [InteractionContextType.Guild]: "server",
  [InteractionContextType.BotDM]: "bot-dm",
  [InteractionContextType.PrivateChannel]: "private-chat",
};

// Keyed with the bot token, because plain hashes of Discord ids are easy to reverse.
function anonymize(id: string) {
  return createHmac("sha256", process.env.DISCORD_TOKEN!).update(id).digest("hex").slice(0, 32);
}

/** Runs in the background and never throws, so it can't slow down or break a reply. */
export function trackEvent(interaction: Interaction, name: string, data: Record<string, string | undefined>) {
  if (!umamiUrl || !websiteId) return;

  const { user, guildId, context } = interaction;
  const payload = {
    website: websiteId,
    hostname: "discord",
    url: "/",
    // One Umami visitor per Discord user.
    id: anonymize(user.id),
    name,
    data: {
      ...data,
      place: context === null ? undefined : places[context],
      // Short enough to fit on an Umami board.
      server: guildId ? anonymize(guildId).slice(0, 8) : undefined,
    },
  };

  fetch(`${umamiUrl}/api/pulse`, {
    method: "POST",
    // Umami drops user agents that look like a bot's, answering with a "beep".
    headers: { "content-type": "application/json", "user-agent": "Mozilla/5.0 (Discord) CubeCraftPlus/1.0" },
    body: JSON.stringify({ type: "event", payload }),
    signal: AbortSignal.timeout(5_000),
  })
    .then(async (res) => {
      const body = await res.text();
      if (!res.ok || body.includes('"beep"')) throw new Error(`Umami returned ${res.status}: ${body}`);
    })
    .catch((err) => console.warn(`Tracking ${name} failed:`, err));
}
