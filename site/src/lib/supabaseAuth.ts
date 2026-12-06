export interface KairosAuthUser {
  id: string;
  email: string;
  username: string;
  displayName: string;
  favoriteFighter: string;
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
