import type { Bot } from "mineflayer";

export type Position = { x: number; y: number; z: number };

export type LobbyChests = {
  chests: Position[];
  /** Whether the chunk holding this position was received. */
  covers(position: Position): boolean;
};

// minecraft:chest in the block entity type registry.
const chestType = 1;

const chunksPerTick = 20;

const chunkKey = (x: number, z: number) => `${x},${z}`;

/** Collects the chests off the chunk packets; call it before the login, as the chunks come right behind it. */
export function watchChests(bot: Bot): () => LobbyChests {
  const chunks = new Map<string, Position[]>();
  const client = bot._client;

  client.on("login", () => chunks.clear());
  client.on("respawn", () => chunks.clear());

  client.on("map_chunk", ({ x, z, blockEntities }: ChunkPacket) => {
    chunks.set(
      chunkKey(x, z),
      blockEntities
        .filter((e) => e.type === chestType)
        .map((e) => ({ x: x * 16 + e.x, y: e.y, z: z * 16 + e.z })),
    );
  });

  // The server stops sending chunks until a batch is acknowledged.
  client.on("chunk_batch_finished", () => client.write("chunk_batch_received", { chunksPerTick }));

  return () => ({
    chests: [...chunks.values()].flat(),
    covers: ({ x, z }) => chunks.has(chunkKey(x >> 4, z >> 4)),
  });
}

type ChunkPacket = {
  x: number;
  z: number;
  // x and z are relative to the chunk.
  blockEntities: { x: number; y: number; z: number; type: number }[];
};
