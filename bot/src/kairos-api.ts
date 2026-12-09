export interface SignalHealth {
  ok: boolean;
  latencyMs: number;
  statusCode: number | null;
}

export interface PublicLobby {
  code: string;
  name: string;
  player_count: number;
  max_players: number;
  region: string;
  logic_hash_short: string;
  require_spectator_ready?: boolean;
}

export interface LeaderboardRow {
  player_name: string;
  elo: number;
  wins: number;
  losses: number;
  wo_wins?: number;
  wo_losses?: number;
}

export interface LatestReleaseInfo {
  tag: string;
  htmlUrl: string;
  winInstallerUrl: string;
  winZipUrl: string;
  linuxTarUrl: string;
}

const HTTP_TIMEOUT_MS = 6000;

export async function fetchSignalHealth(baseUrl: string): Promise<SignalHealth> {
  const started = Date.now();
  try {
    const res = await fetch(`${baseUrl}/healthz`, {
      signal: AbortSignal.timeout(HTTP_TIMEOUT_MS),
    });
    return {
      ok: res.ok,
      latencyMs: Date.now() - started,
      statusCode: res.status,
    };
  } catch {
    return {
      ok: false,
      latencyMs: Date.now() - started,
      statusCode: null,
    };
  }
}

export async function fetchPublicLobbies(baseUrl: string): Promise<PublicLobby[]> {
  try {
    const res = await fetch(`${baseUrl}/lobbies/public`, {
      signal: AbortSignal.timeout(HTTP_TIMEOUT_MS),
    });
    if (!res.ok) return [];
    const data = await res.json();
    return Array.isArray(data) ? (data as PublicLobby[]) : [];
  } catch {
    return [];
  }
}

export async function fetchLeaderboard(baseUrl: string): Promise<LeaderboardRow[]> {
  try {
    const res = await fetch(`${baseUrl}/leaderboard`, {
      signal: AbortSignal.timeout(HTTP_TIMEOUT_MS),
    });
    if (!res.ok) return [];
    const data = await res.json();
    return Array.isArray(data) ? (data as LeaderboardRow[]) : [];
  } catch {
    return [];
  }
}

export async function fetchLatestRelease(repo: string): Promise<LatestReleaseInfo> {
  const fallback: LatestReleaseInfo = {
    tag: "v1.0.5",
    htmlUrl: `https://github.com/${repo}/releases/latest`,
    winInstallerUrl: `https://github.com/${repo}/releases/latest/download/KAIROS-Setup-v1.0.5.exe`,
    winZipUrl: `https://github.com/${repo}/releases/latest/download/kairos-v1.0.5-windows.zip`,
    linuxTarUrl: `https://github.com/${repo}/releases/latest/download/kairos-v1.0.5-linux.tar.gz`,
  };

  try {
    const res = await fetch(`https://api.github.com/repos/${repo}/releases/latest`, {
      headers: {
        Accept: "application/vnd.github+json",
        "User-Agent": "kairos-discord-bot",
      },
      signal: AbortSignal.timeout(HTTP_TIMEOUT_MS),
    });
    if (!res.ok) return fallback;

    const data = (await res.json()) as {
      tag_name?: string;
      html_url?: string;
      assets?: Array<{ name?: string; browser_download_url?: string }>;
    };
    const assets = Array.isArray(data.assets) ? data.assets : [];
    const findUrl = (pred: (name: string) => boolean): string | undefined =>
      assets.find((a) => typeof a.name === "string" && pred(a.name.toLowerCase()))
        ?.browser_download_url;

    return {
      tag: typeof data.tag_name === "string" ? data.tag_name : fallback.tag,
      htmlUrl: typeof data.html_url === "string" ? data.html_url : fallback.htmlUrl,
      winInstallerUrl:
        findUrl((n) => n.endsWith(".exe") && n.includes("setup")) ?? fallback.winInstallerUrl,
      winZipUrl:
        findUrl((n) => n.endsWith(".zip") && n.includes("win")) ?? fallback.winZipUrl,
      linuxTarUrl:
        findUrl((n) => n.endsWith(".tar.gz") && n.includes("linux")) ?? fallback.linuxTarUrl,
    };
  } catch {
    return fallback;
  }
}
