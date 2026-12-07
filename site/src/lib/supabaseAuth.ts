export interface KairosAuthUser {
  id: string;
  email: string;
  username: string;
  displayName: string;
  favoriteFighter: string;
  avatarBadge?: string;
  preferredLang?: string;
  accessToken?: string;
  provider: "email" | "google" | "offline";
  createdAt: string;
}

export interface SupabaseAuthConfig {
  url: string;
  anonKey: string;
  configured: boolean;
}

const LOCAL_SESSION_KEY = "kairos_auth_session_v1";
const LOCAL_USERS_KEY = "kairos_offline_users_v1";

export function getSupabaseConfig(): SupabaseAuthConfig {
  const url = (process.env.NEXT_PUBLIC_SUPABASE_URL || "").trim().replace(/\/+$/, "");
  const anonKey = (process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY || "").trim();
  return {
    url,
    anonKey,
    configured: Boolean(url && anonKey),
  };
}

interface StoredOfflineUser {
  id: string;
  email: string;
  password: string;
  username: string;
  displayName: string;
  favoriteFighter: string;
  createdAt: string;
}

function readOfflineUsers(): StoredOfflineUser[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(LOCAL_USERS_KEY);
    return raw ? (JSON.parse(raw) as StoredOfflineUser[]) : [];
  } catch {
    return [];
  }
}

function writeOfflineUsers(users: StoredOfflineUser[]): void {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(LOCAL_USERS_KEY, JSON.stringify(users));
  } catch {
    // ignore storage quota errors
  }
}

export function getSavedSession(): KairosAuthUser | null {
  if (typeof window === "undefined") return null;
  try {
    const raw = window.localStorage.getItem(LOCAL_SESSION_KEY);
    return raw ? (JSON.parse(raw) as KairosAuthUser) : null;
  } catch {
    return null;
  }
}

export function saveSession(user: KairosAuthUser | null): void {
  if (typeof window === "undefined") return;
  try {
    if (!user) {
      window.localStorage.removeItem(LOCAL_SESSION_KEY);
    } else {
      window.localStorage.setItem(LOCAL_SESSION_KEY, JSON.stringify(user));
    }
  } catch {
    // ignore
  }
}

function sanitizeUsername(raw: string): string {
  const clean = raw
    .toLowerCase()
    .replace(/[^a-z0-9_-]/g, "")
    .slice(0, 20);
  return clean.length >= 2 ? clean : `fighter_${Math.floor(1000 + Math.random() * 9000)}`;
}

export async function signUpWithEmail(params: {
  email: string;
  password: string;
  displayName: string;
  favoriteFighter?: string;
}): Promise<{ user: KairosAuthUser; mode: "supabase" | "offline" }> {
  const cfg = getSupabaseConfig();
  const email = params.email.trim().toLowerCase();
  const displayName = params.displayName.trim() || email.split("@")[0] || "Challenger";
  const username = sanitizeUsername(displayName);
  const favoriteFighter = params.favoriteFighter || "kuro";

  if (cfg.configured) {
    const res = await fetch(`${cfg.url}/auth/v1/signup`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        apikey: cfg.anonKey,
      },
      body: JSON.stringify({
        email,
        password: params.password,
        data: {
          username,
          display_name: displayName,
          favorite_fighter: favoriteFighter,
        },
      }),
    });
    const data = await res.json();
    if (!res.ok) {
      throw new Error(data?.msg || data?.error_description || "Auth signup failed");
    }
    const user: KairosAuthUser = {
      id: data?.user?.id || `sb_${Date.now()}`,
      email,
      username,
      displayName,
      favoriteFighter,
      avatarBadge: "CHALLENGER",
      preferredLang: "en",
      accessToken: typeof data?.access_token === "string" ? data.access_token : undefined,
      provider: "email",
      createdAt: new Date().toISOString(),
    };
    saveSession(user);
    return { user, mode: "supabase" };
  }

  const users = readOfflineUsers();
  if (users.some((u) => u.email === email)) {
    throw new Error("Account already exists locally for this email.");
  }
  const stored: StoredOfflineUser = {
    id: `local_${Date.now()}`,
    email,
    password: params.password,
    username,
    displayName,
    favoriteFighter,
    createdAt: new Date().toISOString(),
  };
  writeOfflineUsers([...users, stored]);
  const user: KairosAuthUser = {
    id: stored.id,
    email: stored.email,
    username: stored.username,
    displayName: stored.displayName,
    favoriteFighter: stored.favoriteFighter,
    provider: "offline",
    createdAt: stored.createdAt,
  };
  saveSession(user);
  return { user, mode: "offline" };
}

export async function signInWithEmail(params: {
  email: string;
  password: string;
}): Promise<{ user: KairosAuthUser; mode: "supabase" | "offline" }> {
  const cfg = getSupabaseConfig();
  const email = params.email.trim().toLowerCase();

  if (cfg.configured) {
    const res = await fetch(`${cfg.url}/auth/v1/token?grant_type=password`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        apikey: cfg.anonKey,
      },
      body: JSON.stringify({ email, password: params.password }),
    });
    const data = await res.json();
    if (!res.ok) {
      throw new Error(data?.error_description || data?.msg || "Invalid credentials");
    }
    const meta = data?.user?.user_metadata || {};
    const displayName = meta.display_name || email.split("@")[0] || "Challenger";
    const user: KairosAuthUser = {
      id: data?.user?.id || `sb_${Date.now()}`,
      email,
      username: meta.username || sanitizeUsername(displayName),
      displayName,
      favoriteFighter: meta.favorite_fighter || "kuro",
      avatarBadge: meta.avatar_badge || "CHALLENGER",
      preferredLang: meta.preferred_lang || "en",
      accessToken: typeof data?.access_token === "string" ? data.access_token : undefined,
      provider: "email",
      createdAt: data?.user?.created_at || new Date().toISOString(),
    };
    saveSession(user);
    return { user, mode: "supabase" };
  }

  const users = readOfflineUsers();
  const found = users.find((u) => u.email === email && u.password === params.password);
  if (!found) {
    throw new Error("Invalid email or password (offline profile store).");
  }
  const user: KairosAuthUser = {
    id: found.id,
    email: found.email,
    username: found.username,
    displayName: found.displayName,
    favoriteFighter: found.favoriteFighter,
    provider: "offline",
    createdAt: found.createdAt,
  };
  saveSession(user);
  return { user, mode: "offline" };
}

export async function requestPasswordRecovery(emailRaw: string): Promise<"supabase" | "offline"> {
  const cfg = getSupabaseConfig();
  const email = emailRaw.trim().toLowerCase();
  if (cfg.configured) {
    const res = await fetch(`${cfg.url}/auth/v1/recover`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        apikey: cfg.anonKey,
      },
      body: JSON.stringify({ email }),
    });
    if (!res.ok) {
      const data = await res.json().catch(() => ({}));
      throw new Error(data?.msg || "Recovery request failed");
    }
    return "supabase";
  }
  return "offline";
}

export function buildGoogleOAuthUrl(redirectTo?: string): string | null {
  const cfg = getSupabaseConfig();
  if (!cfg.configured) return null;
  const target = redirectTo || (typeof window !== "undefined" ? window.location.href : "");
  const q = new URLSearchParams({
    provider: "google",
    redirect_to: target,
  });
  return `${cfg.url}/auth/v1/authorize?${q.toString()}`;
}

export function signInAsGuest(displayName = "Guest"): KairosAuthUser {
  const clean = displayName.trim() || "Guest";
  const user: KairosAuthUser = {
    id: `guest_${Date.now()}`,
    email: "",
    username: sanitizeUsername(clean),
    displayName: clean,
    favoriteFighter: "kuro",
    provider: "offline",
    createdAt: new Date().toISOString(),
  };
  saveSession(user);
  return user;
}

export type SuggestionCategory =
  | "gameplay"
  | "fighter"
  | "modding"
  | "ui"
  | "bug"
  | "other";

export type SuggestionStatus = "open" | "planned" | "done";

export interface SuggestionItem {
  id: string;
  category: SuggestionCategory;
  title: string;
  description: string;
  author_name: string;
  votes: number;
  status: SuggestionStatus;
  created_at: string;
}

const LOCAL_SUGGESTIONS_KEY = "kairos_suggestions_v1";
const LOCAL_VOTED_KEY = "kairos_voted_suggestions_v1";

function readLocalSuggestions(): SuggestionItem[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(LOCAL_SUGGESTIONS_KEY);
    return raw ? (JSON.parse(raw) as SuggestionItem[]) : [];
  } catch {
    return [];
  }
}

function writeLocalSuggestions(items: SuggestionItem[]): void {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(LOCAL_SUGGESTIONS_KEY, JSON.stringify(items.slice(0, 50)));
  } catch {
    // ignore storage errors
  }
}

export function getVotedSuggestionIds(): string[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(LOCAL_VOTED_KEY);
    return raw ? (JSON.parse(raw) as string[]) : [];
  } catch {
    return [];
  }
}

function markSuggestionVoted(id: string): void {
  if (typeof window === "undefined") return;
  try {
    const cur = getVotedSuggestionIds();
    if (!cur.includes(id)) {
      window.localStorage.setItem(LOCAL_VOTED_KEY, JSON.stringify([...cur, id]));
    }
  } catch {
    // ignore
  }
}

export async function fetchSuggestions(): Promise<{
  items: SuggestionItem[];
  source: "supabase" | "local";
}> {
  const cfg = getSupabaseConfig();
  if (cfg.configured) {
    try {
      const res = await fetch(
        `${cfg.url}/rest/v1/suggestions?select=id,category,title,description,author_name,votes,status,created_at&order=votes.desc,created_at.desc&limit=50`,
        {
          headers: {
            apikey: cfg.anonKey,
            Authorization: `Bearer ${cfg.anonKey}`,
          },
        }
      );
      if (res.ok) {
        const rows = (await res.json()) as SuggestionItem[];
        return { items: Array.isArray(rows) ? rows : [], source: "supabase" };
      }
    } catch {
      // fall through to local cache
    }
  }
  return { items: readLocalSuggestions(), source: "local" };
}

export async function createSuggestion(payload: {
  category: SuggestionCategory;
  title: string;
  description: string;
  author_name: string;
}): Promise<{ item: SuggestionItem; mode: "supabase" | "local" }> {
  const cfg = getSupabaseConfig();
  const clean = {
    category: payload.category,
    title: payload.title.trim(),
    description: payload.description.trim(),
    author_name: payload.author_name.trim(),
  };

  if (cfg.configured) {
    try {
      const res = await fetch(`${cfg.url}/rest/v1/suggestions`, {
        method: "POST",
        headers: {
          apikey: cfg.anonKey,
          Authorization: `Bearer ${cfg.anonKey}`,
          "Content-Type": "application/json",
          Prefer: "return=representation",
        },
        body: JSON.stringify(clean),
      });
      if (res.ok) {
        const rows = (await res.json()) as SuggestionItem[];
        const item = rows[0] ?? {
          id: `sb_${Date.now()}`,
          ...clean,
          votes: 1,
          status: "open" as const,
          created_at: new Date().toISOString(),
        };
        return { item, mode: "supabase" };
      }
    } catch {
      // fall back to local + issue
    }
  }

  const localItem: SuggestionItem = {
    id: `local_${Date.now()}`,
    ...clean,
    votes: 1,
    status: "open",
    created_at: new Date().toISOString(),
  };
  writeLocalSuggestions([localItem, ...readLocalSuggestions()]);
  return { item: localItem, mode: "local" };
}

export async function upvoteSuggestion(id: string): Promise<number | null> {
  if (getVotedSuggestionIds().includes(id)) {
    return null;
  }
  const cfg = getSupabaseConfig();
  if (cfg.configured && !id.startsWith("local_")) {
    try {
      const res = await fetch(`${cfg.url}/rest/v1/rpc/vote_suggestion`, {
        method: "POST",
        headers: {
          apikey: cfg.anonKey,
          Authorization: `Bearer ${cfg.anonKey}`,
          "Content-Type": "application/json",
        },
        body: JSON.stringify({ p_id: id }),
      });
      if (res.ok) {
        const nextVotes = (await res.json()) as number;
        markSuggestionVoted(id);
        return typeof nextVotes === "number" ? nextVotes : null;
      }
    } catch {
      // fallback below
    }
  }

  const list = readLocalSuggestions();
  let updatedVotes: number | null = null;
  const nextList = list.map((item) => {
    if (item.id !== id) return item;
    updatedVotes = item.votes + 1;
    return { ...item, votes: updatedVotes };
  });
  writeLocalSuggestions(nextList);
  markSuggestionVoted(id);
  return updatedVotes;
}

export interface PlayerProfileData {
  id: string;
  username: string;
  display_name: string;
  avatar_badge: string;
  preferred_lang: string;
  favorite_fighter: string;
}

export interface PlayerStatsData {
  wins: number;
  losses: number;
  tournaments_won: number;
  elo_rating: number;
}

export interface MatchHistoryItem {
  id: string;
  p1_user_id: string | null;
  p2_user_id: string | null;
  p1_name: string;
  p2_name: string;
  p1_fighter: string;
  p2_fighter: string;
  winner_side: number | null;
  p1_rounds: number;
  p2_rounds: number;
  elo_delta_p1: number;
  played_at: string;
}

export interface CloudModpackItem {
  id: string;
  profile_name: string;
  logic_blake3: string;
  mods_json: unknown[];
  is_public: boolean;
  updated_at: string;
}

export interface ProfileBundle {
  profile: PlayerProfileData;
  stats: PlayerStatsData;
  matches: MatchHistoryItem[];
  modpacks: CloudModpackItem[];
  source: "supabase" | "local";
}

function authBearer(user: KairosAuthUser, anonKey: string): string {
  return `Bearer ${user.accessToken || anonKey}`;
}

export async function fetchProfileBundle(user: KairosAuthUser): Promise<ProfileBundle> {
  const fallbackProfile: PlayerProfileData = {
    id: user.id,
    username: user.username,
    display_name: user.displayName,
    avatar_badge: user.avatarBadge || "CHALLENGER",
    preferred_lang: user.preferredLang || "en",
    favorite_fighter: user.favoriteFighter || "kuro",
  };
  const fallbackStats: PlayerStatsData = {
    wins: 0,
    losses: 0,
    tournaments_won: 0,
    elo_rating: 1200,
  };

  const cfg = getSupabaseConfig();
  if (!cfg.configured || user.provider === "offline") {
    return {
      profile: fallbackProfile,
      stats: fallbackStats,
      matches: [],
      modpacks: [],
      source: "local",
    };
  }

  const headers = {
    apikey: cfg.anonKey,
    Authorization: authBearer(user, cfg.anonKey),
  };

  const [profRes, statsRes, matchRes, modsRes] = await Promise.allSettled([
    fetch(
      `${cfg.url}/rest/v1/profiles?id=eq.${encodeURIComponent(user.id)}&select=id,username,display_name,avatar_badge,preferred_lang,favorite_fighter&limit=1`,
      { headers }
    ).then((r) => (r.ok ? r.json() : [])),
    fetch(
      `${cfg.url}/rest/v1/player_stats?user_id=eq.${encodeURIComponent(user.id)}&select=wins,losses,tournaments_won,elo_rating&limit=1`,
      { headers }
    ).then((r) => (r.ok ? r.json() : [])),
    fetch(
      `${cfg.url}/rest/v1/match_history?or=(p1_user_id.eq.${encodeURIComponent(user.id)},p2_user_id.eq.${encodeURIComponent(user.id)})&order=played_at.desc&limit=10`,
      { headers }
    ).then((r) => (r.ok ? r.json() : [])),
    fetch(
      `${cfg.url}/rest/v1/cloud_modpacks?user_id=eq.${encodeURIComponent(user.id)}&order=updated_at.desc&limit=20`,
      { headers }
    ).then((r) => (r.ok ? r.json() : [])),
  ]);

  const profRow =
    profRes.status === "fulfilled" && Array.isArray(profRes.value) ? profRes.value[0] : null;
  const statsRow =
    statsRes.status === "fulfilled" && Array.isArray(statsRes.value) ? statsRes.value[0] : null;
  const matches =
    matchRes.status === "fulfilled" && Array.isArray(matchRes.value)
      ? (matchRes.value as MatchHistoryItem[])
      : [];
  const modpacks =
    modsRes.status === "fulfilled" && Array.isArray(modsRes.value)
      ? (modsRes.value as CloudModpackItem[])
      : [];

  return {
    profile: profRow ? (profRow as PlayerProfileData) : fallbackProfile,
    stats: statsRow ? (statsRow as PlayerStatsData) : fallbackStats,
    matches,
    modpacks,
    source: "supabase",
  };
}

export async function updatePlayerProfile(
  user: KairosAuthUser,
  patch: {
    display_name: string;
    avatar_badge: string;
    favorite_fighter: string;
    preferred_lang: string;
  }
): Promise<KairosAuthUser> {
  const nextUser: KairosAuthUser = {
    ...user,
    displayName: patch.display_name.trim() || user.displayName,
    avatarBadge: patch.avatar_badge.trim() || "CHALLENGER",
    favoriteFighter: patch.favorite_fighter,
    preferredLang: patch.preferred_lang,
  };

  const cfg = getSupabaseConfig();
  if (cfg.configured && user.provider !== "offline" && user.accessToken) {
    const res = await fetch(
      `${cfg.url}/rest/v1/profiles?id=eq.${encodeURIComponent(user.id)}`,
      {
        method: "PATCH",
        headers: {
          apikey: cfg.anonKey,
          Authorization: `Bearer ${user.accessToken}`,
          "Content-Type": "application/json",
          Prefer: "return=minimal",
        },
        body: JSON.stringify({
          display_name: nextUser.displayName,
          avatar_badge: nextUser.avatarBadge,
          favorite_fighter: nextUser.favoriteFighter,
          preferred_lang: nextUser.preferredLang,
          updated_at: new Date().toISOString(),
        }),
      }
    );
    if (!res.ok) {
      throw new Error(`Profile update HTTP ${res.status}`);
    }
  }

  saveSession(nextUser);
  return nextUser;
}

export async function deleteCloudModpack(user: KairosAuthUser, modpackId: string): Promise<void> {
  const cfg = getSupabaseConfig();
  if (!cfg.configured || user.provider === "offline" || !user.accessToken) {
    return;
  }
  const res = await fetch(
    `${cfg.url}/rest/v1/cloud_modpacks?id=eq.${encodeURIComponent(modpackId)}`,
    {
      method: "DELETE",
      headers: {
        apikey: cfg.anonKey,
        Authorization: `Bearer ${user.accessToken}`,
      },
    }
  );
  if (!res.ok) {
    throw new Error(`Delete modpack HTTP ${res.status}`);
  }
}
