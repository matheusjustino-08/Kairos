import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DATA_DIR = path.resolve(__dirname, "..", "data");
const STORE_PATH = path.join(DATA_DIR, "community.json");

export interface DuelPlayerStats {
  wins: number;
  losses: number;
  parries: number;
  xp: number;
}

export interface BoardPointer {
  channelId: string;
  messageId: string;
}

export interface CommunityStoreData {
  duelStats: Record<string, DuelPlayerStats>;
  upvotes: Record<string, string[]>;
  leaderboardMessage: BoardPointer | null;
}

function readStore(): CommunityStoreData {
  try {
    if (!fs.existsSync(STORE_PATH)) {
      return { duelStats: {}, upvotes: {}, leaderboardMessage: null };
    }
    const raw = fs.readFileSync(STORE_PATH, "utf8");
    const parsed = JSON.parse(raw) as Partial<CommunityStoreData>;
    return {
      duelStats: parsed.duelStats ?? {},
      upvotes: parsed.upvotes ?? {},
      leaderboardMessage: parsed.leaderboardMessage ?? null,
    };
  } catch {
    return { duelStats: {}, upvotes: {}, leaderboardMessage: null };
  }
}

function writeStore(data: CommunityStoreData): void {
  fs.mkdirSync(DATA_DIR, { recursive: true });
  fs.writeFileSync(STORE_PATH, `${JSON.stringify(data, null, 2)}\n`, "utf8");
}

export function getUserStats(userId: string): DuelPlayerStats {
  const data = readStore();
  return data.duelStats[userId] ?? { wins: 0, losses: 0, parries: 0, xp: 0 };
}

export function recordDuelResult(
  winnerId: string,
  loserId: string,
  winnerParries: number,
  loserParries: number
): void {
  const data = readStore();
  const wPrev = data.duelStats[winnerId] ?? { wins: 0, losses: 0, parries: 0, xp: 0 };
  data.duelStats[winnerId] = {
    wins: wPrev.wins + 1,
    losses: wPrev.losses,
    parries: wPrev.parries + winnerParries,
    xp: wPrev.xp + 50 + winnerParries * 10,
  };

  if (loserId !== winnerId && loserId !== "CPU_KAIROS") {
    const lPrev = data.duelStats[loserId] ?? { wins: 0, losses: 0, parries: 0, xp: 0 };
    data.duelStats[loserId] = {
      wins: lPrev.wins,
      losses: lPrev.losses + 1,
      parries: lPrev.parries + loserParries,
      xp: lPrev.xp + 15 + loserParries * 10,
    };
  }
  writeStore(data);
}

export function getTopDuelists(limit = 5): Array<{ userId: string } & DuelPlayerStats> {
  const data = readStore();
  return Object.entries(data.duelStats)
    .map(([userId, st]) => ({ userId, ...st }))
    .sort((a, b) => b.xp - a.xp || b.wins - a.wins)
    .slice(0, limit);
}

export function toggleUpvote(messageId: string, userId: string): { count: number; added: boolean } {
  const data = readStore();
  const list = data.upvotes[messageId] ?? [];
  const exists = list.includes(userId);
  const next = exists ? list.filter((id) => id !== userId) : [...list, userId];
  data.upvotes[messageId] = next;
  writeStore(data);
  return { count: next.length, added: !exists };
}

export function getLeaderboardPointer(): BoardPointer | null {
  return readStore().leaderboardMessage;
}

export function setLeaderboardPointer(ptr: BoardPointer): void {
  const data = readStore();
  data.leaderboardMessage = ptr;
  writeStore(data);
}
