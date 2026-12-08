import { siteConfig } from "@/lib/siteConfig";
import { getSupabaseConfig } from "@/lib/supabaseAuth";

const SITE_SESSION_KEY = "kairos_site_sid_v1";

function getAnonymousSiteSessionId(): string {
  if (typeof window === "undefined") return "";
  try {
    const existing = window.sessionStorage.getItem(SITE_SESSION_KEY);
    if (existing && existing.length >= 6) return existing;
    const bytes = new Uint8Array(8);
    window.crypto.getRandomValues(bytes);
    const id = "st_" + Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
    window.sessionStorage.setItem(SITE_SESSION_KEY, id);
    return id;
  } catch {
    return "";
  }
}

export function detectClientOs(): string {
  if (typeof navigator === "undefined") return "web";
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes("windows")) return "windows";
  if (ua.includes("android")) return "android";
  if (ua.includes("iphone") || ua.includes("ipad")) return "ios";
  if (ua.includes("mac")) return "macos";
  if (ua.includes("linux")) return "linux";
  return "web";
}

export function inferLocaleFromPath(pathname: string): string {
  if (pathname.startsWith("/pt-BR") || pathname.includes("/pt-BR/")) return "pt-BR";
  if (pathname.startsWith("/es") || pathname.includes("/es/")) return "es";
  return "en";
}

export function trackSiteEvent(
  eventName: string,
  meta: Record<string, unknown> = {},
  locale?: string,
): void {
  if (typeof window === "undefined") return;
  try {
    const dnt =
      navigator.doNotTrack === "1" ||
      (window as unknown as { doNotTrack?: string }).doNotTrack === "1";
    if (dnt) return;
  } catch {
    // ignore DNT check errors
  }

  const sb = getSupabaseConfig();
  const signalBase = siteConfig.signalingHttpUrl.trim().replace(/\/+$/, "");
  const payload = {
    source: "site",
    event_name: eventName,
    session_id: getAnonymousSiteSessionId(),
    locale: locale || inferLocaleFromPath(window.location.pathname || "/"),
    os: detectClientOs(),
    app_version: "1.0.5",
    meta,
  };

  try {
    if (sb.configured) {
      void fetch(`${sb.url}/rest/v1/ecosystem_events`, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          apikey: sb.anonKey,
          Authorization: `Bearer ${sb.anonKey}`,
        },
        body: JSON.stringify(payload),
        keepalive: true,
      }).catch(() => {});
    } else if (signalBase) {
      void fetch(`${signalBase}/insights/event`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
        keepalive: true,
      }).catch(() => {});
    }
  } catch {
    // ignore client telemetry failures
  }
}

export interface GithubReleaseAssetInsight {
  name: string;
  downloadCount: number;
  sizeBytes: number;
  platform: "windows_installer" | "windows_zip" | "linux_tar" | "other";
}

export interface GithubReleaseInsight {
  tag: string;
  name: string;
  publishedAt: string;
  totalDownloads: number;
  assets: GithubReleaseAssetInsight[];
}

export interface GithubReleasesInsightsResult {
  ok: boolean;
  totalDownloads: number;
  windowsInstallerDownloads: number;
  windowsZipDownloads: number;
  linuxTarDownloads: number;
  releases: GithubReleaseInsight[];
}

function classifyReleaseAsset(name: string): GithubReleaseAssetInsight["platform"] {
  const lower = name.toLowerCase();
  if (lower.endsWith(".msi") || (lower.endsWith(".exe") && (lower.includes("setup") || lower.includes("kairos")))) {
    return "windows_installer";
  }
  if (lower.endsWith(".zip") && lower.includes("win")) {
    return "windows_zip";
  }
  if (lower.endsWith(".tar.gz") && lower.includes("linux")) {
    return "linux_tar";
  }
  return "other";
}

export async function fetchGithubReleasesInsights(): Promise<GithubReleasesInsightsResult> {
  const match = siteConfig.githubUrl
    .trim()
    .match(/^https?:\/\/github\.com\/([^/]+)\/([^/#?]+)/i);
  const owner = match?.[1] || "matheusjustino-08";
  const repo = (match?.[2] || "Kairos").replace(/\.git$/i, "");
  const url = `https://api.github.com/repos/${owner}/${repo}/releases?per_page=20`;

  try {
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 7000);
    const res = await fetch(url, {
      headers: { Accept: "application/vnd.github+json" },
      signal: controller.signal,
    });
    window.clearTimeout(timer);
    if (!res.ok) {
      return {
        ok: false,
        totalDownloads: 0,
        windowsInstallerDownloads: 0,
        windowsZipDownloads: 0,
        linuxTarDownloads: 0,
        releases: [],
      };
    }
    const rawList = (await res.json()) as Array<{
      tag_name?: string;
      name?: string;
      published_at?: string;
      draft?: boolean;
      assets?: Array<{ name?: string; download_count?: number; size?: number }>;
    }>;

    let totalDownloads = 0;
    let windowsInstallerDownloads = 0;
    let windowsZipDownloads = 0;
    let linuxTarDownloads = 0;

    const releases: GithubReleaseInsight[] = rawList
      .filter((r) => !r.draft && typeof r.tag_name === "string")
      .map((r) => {
        const assets: GithubReleaseAssetInsight[] = (r.assets ?? [])
          .filter((a) => typeof a.name === "string")
          .map((a) => {
            const name = a.name || "";
            const downloadCount = Number(a.download_count || 0);
            const platform = classifyReleaseAsset(name);
            if (platform === "windows_installer") windowsInstallerDownloads += downloadCount;
            else if (platform === "windows_zip") windowsZipDownloads += downloadCount;
            else if (platform === "linux_tar") linuxTarDownloads += downloadCount;
            return {
              name,
              downloadCount,
              sizeBytes: Number(a.size || 0),
              platform,
            };
          });
        const releaseTotal = assets
          .filter((a) => a.platform !== "other")
          .reduce((acc, a) => acc + a.downloadCount, 0);
        totalDownloads += releaseTotal;
        return {
          tag: r.tag_name || "",
          name: r.name || r.tag_name || "",
          publishedAt: r.published_at || "",
          totalDownloads: releaseTotal,
          assets,
        };
      });

    return {
      ok: true,
      totalDownloads,
      windowsInstallerDownloads,
      windowsZipDownloads,
      linuxTarDownloads,
      releases,
    };
  } catch {
    return {
      ok: false,
      totalDownloads: 0,
      windowsInstallerDownloads: 0,
      windowsZipDownloads: 0,
      linuxTarDownloads: 0,
      releases: [],
    };
  }
}

export interface SignalInsightsData {
  ok: boolean;
  pingMs: number | null;
  uptimeSecs: number;
  activeRooms: number;
  activeLobbies: number;
  activeLobbyPlayers: number;
  quickplayQueueLen: number;
  totalRoomsCreated: number;
  totalLobbiesCreated: number;
  totalMatchesReported: number;
  totalEventsIngested: number;
  leaderboardPlayers: number;
  historyMatches: number;
  supabaseConnected: boolean;
  eventCounts: Record<string, number>;
}

export async function fetchSignalInsights(): Promise<SignalInsightsData> {
  const empty: SignalInsightsData = {
    ok: false,
    pingMs: null,
    uptimeSecs: 0,
    activeRooms: 0,
    activeLobbies: 0,
    activeLobbyPlayers: 0,
    quickplayQueueLen: 0,
    totalRoomsCreated: 0,
    totalLobbiesCreated: 0,
    totalMatchesReported: 0,
    totalEventsIngested: 0,
    leaderboardPlayers: 0,
    historyMatches: 0,
    supabaseConnected: false,
    eventCounts: {},
  };
  const base = siteConfig.signalingHttpUrl.trim().replace(/\/+$/, "");
  if (!base) return empty;

  const t0 = typeof performance !== "undefined" ? performance.now() : Date.now();
  try {
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 7000);
    const res = await fetch(`${base}/insights`, { signal: controller.signal });
    window.clearTimeout(timer);
    const pingMs = Math.max(
      1,
      Math.round((typeof performance !== "undefined" ? performance.now() : Date.now()) - t0),
    );
    if (!res.ok) {
      // Fall back to /healthz check if older signal build doesn't have /insights yet
      const h = await fetch(`${base}/healthz`).catch(() => null);
      return { ...empty, ok: Boolean(h?.ok), pingMs: h?.ok ? pingMs : null };
    }
    const raw = (await res.json()) as Record<string, unknown>;
    return {
      ok: true,
      pingMs,
      uptimeSecs: Number(raw.uptime_secs || 0),
      activeRooms: Number(raw.active_rooms || 0),
      activeLobbies: Number(raw.active_lobbies || 0),
      activeLobbyPlayers: Number(raw.active_lobby_players || 0),
      quickplayQueueLen: Number(raw.quickplay_queue_len || 0),
      totalRoomsCreated: Number(raw.total_rooms_created || 0),
      totalLobbiesCreated: Number(raw.total_lobbies_created || 0),
      totalMatchesReported: Number(raw.total_matches_reported || 0),
      totalEventsIngested: Number(raw.total_events_ingested || 0),
      leaderboardPlayers: Number(raw.leaderboard_players || 0),
      historyMatches: Number(raw.history_matches || 0),
      supabaseConnected: Boolean(raw.supabase_connected),
      eventCounts:
        raw.event_counts && typeof raw.event_counts === "object"
          ? (raw.event_counts as Record<string, number>)
          : {},
    };
  } catch {
    return empty;
  }
}

export interface SupabaseDayRow {
  day: string;
  events: number;
  sessions: number;
  downloads: number;
  launches: number;
  matches: number;
}

export interface SupabaseInsightsData {
  status: "ok" | "unconfigured" | "schema_pending" | "error";
  windowDays: number;
  generatedAt: string | null;
  totals: {
    totalEvents: number;
    uniqueSessions: number;
    siteViews: number;
    downloadClicks: number;
    launcherOpens: number;
    gameLaunches: number;
    trainingLaunches: number;
    gameStarts: number;
    matchesCompleted: number;
    modInstalls: number;
    studioExports: number;
  };
  accounts: {
    totalProfiles: number;
    totalMatchesRecorded: number;
    totalSuggestions: number;
    totalModSubmissions: number;
    totalCloudModpacks: number;
  };
  bySource: { source: string; count: number }[];
  byEvent: { source: string; event_name: string; count: number }[];
  byDay: SupabaseDayRow[];
  byLocale: { locale: string; count: number }[];
  byOs: { os: string; count: number }[];
  topPages: { path: string; count: number }[];
  topFighters: { fighter: string; count: number }[];
  topArenas: { arena: string; count: number }[];
  topMods: { mod_id: string; count: number }[];
}

export async function fetchSupabaseInsights(days = 30): Promise<SupabaseInsightsData> {
  const empty: SupabaseInsightsData = {
    status: "unconfigured",
    windowDays: days,
    generatedAt: null,
    totals: {
      totalEvents: 0,
      uniqueSessions: 0,
      siteViews: 0,
      downloadClicks: 0,
      launcherOpens: 0,
      gameLaunches: 0,
      trainingLaunches: 0,
      gameStarts: 0,
      matchesCompleted: 0,
      modInstalls: 0,
      studioExports: 0,
    },
    accounts: {
      totalProfiles: 0,
      totalMatchesRecorded: 0,
      totalSuggestions: 0,
      totalModSubmissions: 0,
      totalCloudModpacks: 0,
    },
    bySource: [],
    byEvent: [],
    byDay: [],
    byLocale: [],
    byOs: [],
    topPages: [],
    topFighters: [],
    topArenas: [],
    topMods: [],
  };

  const cfg = getSupabaseConfig();
  if (!cfg.configured) return empty;

  try {
    const controller = new AbortController();
    const timer = window.setTimeout(() => controller.abort(), 7000);
    const res = await fetch(`${cfg.url}/rest/v1/rpc/get_ecosystem_insights`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        apikey: cfg.anonKey,
        Authorization: `Bearer ${cfg.anonKey}`,
      },
      body: JSON.stringify({ p_days: days }),
      signal: controller.signal,
    });
    window.clearTimeout(timer);

    if (!res.ok) {
      const txt = await res.text().catch(() => "");
      if (res.status === 404 || txt.includes("get_ecosystem_insights") || txt.includes("PGRST202")) {
        return { ...empty, status: "schema_pending" };
      }
      return { ...empty, status: "error" };
    }

    const raw = (await res.json()) as Record<string, unknown>;
    const t = (raw.totals as Record<string, unknown>) || {};
    const a = (raw.accounts as Record<string, unknown>) || {};

    return {
      status: "ok",
      windowDays: Number(raw.window_days || days),
      generatedAt: typeof raw.generated_at === "string" ? raw.generated_at : null,
      totals: {
        totalEvents: Number(t.total_events || 0),
        uniqueSessions: Number(t.unique_sessions || 0),
        siteViews: Number(t.site_views || 0),
        downloadClicks: Number(t.download_clicks || 0),
        launcherOpens: Number(t.launcher_opens || 0),
        gameLaunches: Number(t.game_launches || 0),
        trainingLaunches: Number(t.training_launches || 0),
        gameStarts: Number(t.game_starts || 0),
        matchesCompleted: Number(t.matches_completed || 0),
        modInstalls: Number(t.mod_installs || 0),
        studioExports: Number(t.studio_exports || 0),
      },
      accounts: {
        totalProfiles: Number(a.total_profiles || 0),
        totalMatchesRecorded: Number(a.total_matches_recorded || 0),
        totalSuggestions: Number(a.total_suggestions || 0),
        totalModSubmissions: Number(a.total_mod_submissions || 0),
        totalCloudModpacks: Number(a.total_cloud_modpacks || 0),
      },
      bySource: Array.isArray(raw.by_source) ? (raw.by_source as SupabaseInsightsData["bySource"]) : [],
      byEvent: Array.isArray(raw.by_event) ? (raw.by_event as SupabaseInsightsData["byEvent"]) : [],
      byDay: Array.isArray(raw.by_day) ? (raw.by_day as SupabaseDayRow[]) : [],
      byLocale: Array.isArray(raw.by_locale) ? (raw.by_locale as SupabaseInsightsData["byLocale"]) : [],
      byOs: Array.isArray(raw.by_os) ? (raw.by_os as SupabaseInsightsData["byOs"]) : [],
      topPages: Array.isArray(raw.top_pages) ? (raw.top_pages as SupabaseInsightsData["topPages"]) : [],
      topFighters: Array.isArray(raw.top_fighters)
        ? (raw.top_fighters as SupabaseInsightsData["topFighters"])
        : [],
      topArenas: Array.isArray(raw.top_arenas) ? (raw.top_arenas as SupabaseInsightsData["topArenas"]) : [],
      topMods: Array.isArray(raw.top_mods) ? (raw.top_mods as SupabaseInsightsData["topMods"]) : [],
    };
  } catch {
    return { ...empty, status: "error" };
  }
}
