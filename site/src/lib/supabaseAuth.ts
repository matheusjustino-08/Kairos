import { createClient, type AuthChangeEvent, type Session, type SupabaseClient, type User } from "@supabase/supabase-js";
import { withBasePath } from "@/lib/basePath";
import type { SiteLocale } from "@/locales/types";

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

export type AuthErrorCode =
  | "invalid_credentials"
  | "email_not_confirmed"
  | "email_already_registered"
  | "google_disabled"
  | "weak_password"
  | "rate_limited"
  | "network_error"
  | "username_taken"
  | "invalid_username"
  | "rls_denied"
  | "session_expired"
  | "timeout"
  | "unknown";

export class KairosAuthError extends Error {
  readonly code: AuthErrorCode;
  readonly rawMessage?: string;

  constructor(code: AuthErrorCode, rawMessage?: string) {
    super(rawMessage || code);
    this.name = "KairosAuthError";
    this.code = code;
    this.rawMessage = rawMessage;
  }
}

export function classifyAuthError(err: unknown): AuthErrorCode {
  if (err instanceof KairosAuthError) {
    return err.code;
  }
  const anyErr = err as { code?: string; status?: number; message?: string; msg?: string; error_description?: string } | null;
  const code = String(anyErr?.code || "").toLowerCase();
  const msg = String(
    anyErr?.message || anyErr?.error_description || anyErr?.msg || (err instanceof Error ? err.message : err || "")
  ).toLowerCase();

  if (code === "23505" || msg.includes("duplicate key") || msg.includes("profiles_username_key")) {
    return "username_taken";
  }
  if (code === "42501" || msg.includes("row-level security") || msg.includes("permission denied")) {
    return "rls_denied";
  }
  if (msg.includes("timeout") || msg.includes("timed out") || code === "abort_err") {
    return "timeout";
  }
  if (msg.includes("email not confirmed") || code === "email_not_confirmed") {
    return "email_not_confirmed";
  }
  if (
    msg.includes("invalid login credentials") ||
    msg.includes("invalid credentials") ||
    msg.includes("invalid email or password") ||
    code === "invalid_credentials"
  ) {
    return "invalid_credentials";
  }
  if (
    msg.includes("user already registered") ||
    msg.includes("already been registered") ||
    msg.includes("already exists") ||
    code === "user_already_exists"
  ) {
    return "email_already_registered";
  }
  if (
    msg.includes("provider is not enabled") ||
    msg.includes("unsupported provider") ||
    code === "validation_failed" && msg.includes("provider")
  ) {
    return "google_disabled";
  }
  if (msg.includes("password should be at least") || msg.includes("weak_password") || code === "weak_password") {
    return "weak_password";
  }
  if (msg.includes("rate limit") || msg.includes("too many requests") || anyErr?.status === 429) {
    return "rate_limited";
  }
  if (
    msg.includes("jwt") && (msg.includes("expired") || msg.includes("invalid")) ||
    anyErr?.status === 401
  ) {
    return "session_expired";
  }
  if (
    msg.includes("failed to fetch") ||
    msg.includes("networkerror") ||
    msg.includes("network request failed") ||
    msg.includes("load failed") ||
    msg.includes("err_internet_disconnected")
  ) {
    return "network_error";
  }
  return "unknown";
}

const LOCAL_SESSION_KEY = "kairos_auth_session_v1";
const LOCAL_USERS_KEY = "kairos_offline_users_v1";
const SUPABASE_STORAGE_KEY = "kairos_supabase_auth_v1";
const AUTH_TIMEOUT_MS = 5000;
const FIGHTER_IDS = ["kuro", "kaze", "tetsuo", "vex"] as const;
const VALID_LANGS = ["en", "pt-BR", "es"] as const;

export function getSupabaseConfig(): SupabaseAuthConfig {
  const url = (process.env.NEXT_PUBLIC_SUPABASE_URL || "").trim().replace(/\/+$/, "");
  const anonKey = (process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY || "").trim();
  return {
    url,
    anonKey,
    configured: Boolean(url && anonKey),
  };
}

let singletonClient: SupabaseClient | null = null;

export function getSupabaseClient(): SupabaseClient | null {
  if (typeof window === "undefined") return null;
  const cfg = getSupabaseConfig();
  if (!cfg.configured) return null;
  if (!singletonClient) {
    singletonClient = createClient(cfg.url, cfg.anonKey, {
      auth: {
        persistSession: true,
        autoRefreshToken: true,
        detectSessionInUrl: true,
        storageKey: SUPABASE_STORAGE_KEY,
      },
    });
  }
  return singletonClient;
}

export function buildProfileRedirectUrl(locale?: SiteLocale): string {
  if (typeof window === "undefined") return "";
  const route = locale && locale !== "en" ? `/${locale}/profile/` : "/profile/";
  return `${window.location.origin}${withBasePath(route)}`;
}

async function withTimeout<T>(promise: PromiseLike<T>, ms = AUTH_TIMEOUT_MS): Promise<T> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    return await Promise.race([
      Promise.resolve(promise),
      new Promise<T>((_, reject) => {
        timer = setTimeout(() => reject(new KairosAuthError("timeout", "Request timeout")), ms);
      }),
    ]);
  } finally {
    if (timer) clearTimeout(timer);
  }
}

interface StoredOfflineUser {
  id: string;
  email: string;
  password: string;
  username: string;
  displayName: string;
  favoriteFighter: string;
  avatarBadge?: string;
  preferredLang?: string;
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

function readPersistedSession(): KairosAuthUser | null {
  if (typeof window === "undefined") return null;
  try {
    const raw = window.localStorage.getItem(LOCAL_SESSION_KEY);
    return raw ? (JSON.parse(raw) as KairosAuthUser) : null;
  } catch {
    return null;
  }
}

function writePersistedSession(user: KairosAuthUser | null): void {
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

function sanitizeUsername(raw: string, fallbackSuffix?: string): string {
  const clean = raw
    .toLowerCase()
    .replace(/[^a-z0-9_-]/g, "_")
    .replace(/_+/g, "_")
    .replace(/^[_-]+|[_-]+$/g, "")
    .slice(0, 20);
  if (clean.length >= 3) return clean;
  const suffix = fallbackSuffix || String(Math.floor(1000 + Math.random() * 9000));
  return `${clean || "fighter"}_${suffix}`.slice(0, 24);
}

function sanitizeFighter(raw: unknown): string {
  const val = String(raw || "").toLowerCase();
  return (FIGHTER_IDS as readonly string[]).includes(val) ? val : "kuro";
}

function sanitizeLang(raw: unknown): string {
  const val = String(raw || "");
  return (VALID_LANGS as readonly string[]).includes(val) ? val : "en";
}

function mapSupabaseUser(sbUser: User, accessToken?: string): KairosAuthUser {
  const meta = (sbUser.user_metadata ?? {}) as Record<string, unknown>;
  const appMeta = (sbUser.app_metadata ?? {}) as Record<string, unknown>;
  const email = (sbUser.email || "").trim().toLowerCase();
  const emailPrefix = email.split("@")[0] || "Challenger";
  const rawName = String(
    meta.display_name || meta.full_name || meta.name || meta.preferred_username || emailPrefix || "Challenger"
  ).trim();
  const displayName = (rawName || "Challenger").slice(0, 24);
  const shortId = sbUser.id.replace(/-/g, "").slice(0, 6);
  const username = sanitizeUsername(
    String(meta.username || meta.preferred_username || displayName),
    shortId
  );
  const providerRaw = String(appMeta.provider || "").toLowerCase();
  const provider: "email" | "google" = providerRaw === "google" ? "google" : "email";

  return {
    id: sbUser.id,
    email,
    username,
    displayName,
    favoriteFighter: sanitizeFighter(meta.favorite_fighter),
    avatarBadge: String(meta.avatar_badge || "INITIATE").trim().slice(0, 24) || "INITIATE",
    preferredLang: sanitizeLang(meta.preferred_lang),
    accessToken,
    provider,
    createdAt: sbUser.created_at || new Date().toISOString(),
  };
}

export interface AuthSessionSnapshot {
  user: KairosAuthUser | null;
  ready: boolean;
  oauthError: AuthErrorCode | null;
}

let storeUser: KairosAuthUser | null = null;
let storeReady = false;
let storeOAuthError: AuthErrorCode | null = null;
let initPromise: Promise<AuthSessionSnapshot> | null = null;
let authListenerBound = false;
const sessionListeners = new Set<(snap: AuthSessionSnapshot) => void>();

function getSnapshot(): AuthSessionSnapshot {
  return {
    user: storeUser,
    ready: storeReady,
    oauthError: storeOAuthError,
  };
}

function emitSession(): void {
  const snap = getSnapshot();
  for (const listener of sessionListeners) {
    listener(snap);
  }
}

function setStoreUser(user: KairosAuthUser | null, ready = true): void {
  storeUser = user;
  storeReady = ready;
  writePersistedSession(user);
  emitSession();
}

function inspectOAuthUrlError(): AuthErrorCode | null {
  if (typeof window === "undefined") return null;
  try {
    const url = new URL(window.location.href);
    const hashParams = new URLSearchParams(url.hash.replace(/^#/, ""));
    const err = url.searchParams.get("error") || hashParams.get("error");
    const desc = url.searchParams.get("error_description") || hashParams.get("error_description");
    if (!err && !desc) return null;
    const code = classifyAuthError({ message: `${err || ""} ${desc || ""}` });
    url.searchParams.delete("error");
    url.searchParams.delete("error_code");
    url.searchParams.delete("error_description");
    if (hashParams.has("error") || hashParams.has("error_description")) {
      url.hash = "";
    }
    window.history.replaceState({}, document.title, url.toString());
    return code;
  } catch {
    return null;
  }
}

function bindAuthListeners(): void {
  if (typeof window === "undefined" || authListenerBound) return;
  authListenerBound = true;

  window.addEventListener("storage", (ev) => {
    if (ev.key === LOCAL_SESSION_KEY) {
      storeUser = readPersistedSession();
      storeReady = true;
      emitSession();
    }
  });

  const client = getSupabaseClient();
  if (client) {
    client.auth.onAuthStateChange((event: AuthChangeEvent, session: Session | null) => {
      if (session?.user) {
        const mapped = mapSupabaseUser(session.user, session.access_token);
        const existing = storeUser;
        // Preserve freshly edited display fields until profile fetch syncs
        const merged: KairosAuthUser =
          existing && existing.id === mapped.id
            ? {
                ...mapped,
                displayName: existing.displayName || mapped.displayName,
                username: existing.username || mapped.username,
                avatarBadge: existing.avatarBadge || mapped.avatarBadge,
                favoriteFighter: existing.favoriteFighter || mapped.favoriteFighter,
                preferredLang: existing.preferredLang || mapped.preferredLang,
              }
            : mapped;
        setStoreUser(merged, true);
      } else if (event === "SIGNED_OUT") {
        if (storeUser?.provider !== "offline") {
          setStoreUser(null, true);
        }
      }
    });
  }
}

export async function initAuthSession(): Promise<AuthSessionSnapshot> {
  if (typeof window === "undefined") {
    return { user: null, ready: true, oauthError: null };
  }

  bindAuthListeners();

  if (initPromise) return initPromise;

  initPromise = (async () => {
    const urlError = inspectOAuthUrlError();
    if (urlError) {
      storeOAuthError = urlError;
    }

    const persisted = readPersistedSession();
    const client = getSupabaseClient();

    if (client) {
      try {
        const { data } = await withTimeout(client.auth.getSession(), AUTH_TIMEOUT_MS);
        if (data.session?.user) {
          const mapped = mapSupabaseUser(data.session.user, data.session.access_token);
          const merged =
            persisted && persisted.id === mapped.id
              ? {
                  ...mapped,
                  displayName: persisted.displayName || mapped.displayName,
                  username: persisted.username || mapped.username,
                  avatarBadge: persisted.avatarBadge || mapped.avatarBadge,
                  favoriteFighter: persisted.favoriteFighter || mapped.favoriteFighter,
                  preferredLang: persisted.preferredLang || mapped.preferredLang,
                }
              : mapped;
          storeUser = merged;
          writePersistedSession(merged);
          storeReady = true;
          emitSession();
          return getSnapshot();
        }
      } catch {
        // Timeout or offline: fall back cleanly to persisted session (if guest/offline) or logged-out
      }
    }

    if (persisted?.provider === "offline") {
      storeUser = persisted;
    } else if (!client) {
      storeUser = persisted;
    } else {
      // No active Supabase session in client and persisted session wasn't offline
      storeUser = null;
      writePersistedSession(null);
    }

    storeReady = true;
    emitSession();
    return getSnapshot();
  })();

  return initPromise;
}

export function subscribeAuthSession(listener: (snap: AuthSessionSnapshot) => void): () => void {
  sessionListeners.add(listener);
  if (storeReady) {
    listener(getSnapshot());
  } else {
    listener({ user: readPersistedSession(), ready: false, oauthError: storeOAuthError });
    void initAuthSession();
  }
  return () => {
    sessionListeners.delete(listener);
  };
}

export function getSavedSession(): KairosAuthUser | null {
  return storeUser ?? readPersistedSession();
}

export function saveSession(user: KairosAuthUser | null): void {
  setStoreUser(user, true);
}

export async function signOutAccount(): Promise<void> {
  const client = getSupabaseClient();
  if (client) {
    try {
      await withTimeout(client.auth.signOut(), AUTH_TIMEOUT_MS);
    } catch {
      // Clear local session even if network signout times out
    }
  }
  storeOAuthError = null;
  setStoreUser(null, true);
}

export async function signUpWithEmail(params: {
  email: string;
  password: string;
  displayName: string;
  favoriteFighter?: string;
  locale?: SiteLocale;
}): Promise<{
  user: KairosAuthUser | null;
  requiresEmailConfirmation: boolean;
  mode: "supabase" | "offline";
}> {
  const email = params.email.trim().toLowerCase();
  const displayName = (params.displayName.trim() || email.split("@")[0] || "Challenger").slice(0, 24);
  const username = sanitizeUsername(displayName);
  const favoriteFighter = sanitizeFighter(params.favoriteFighter);
  const preferredLang = sanitizeLang(params.locale);

  const client = getSupabaseClient();
  if (client) {
    let data: { user: User | null; session: Session | null };
    try {
      const res = await withTimeout(
        client.auth.signUp({
          email,
          password: params.password,
          options: {
            emailRedirectTo: buildProfileRedirectUrl(params.locale),
            data: {
              username,
              display_name: displayName,
              favorite_fighter: favoriteFighter,
              preferred_lang: preferredLang,
            },
          },
        }),
        AUTH_TIMEOUT_MS + 3000
      );
      if (res.error) {
        throw new KairosAuthError(classifyAuthError(res.error), res.error.message);
      }
      data = res.data;
    } catch (err) {
      throw new KairosAuthError(classifyAuthError(err), err instanceof Error ? err.message : String(err));
    }

    if (data.user && Array.isArray(data.user.identities) && data.user.identities.length === 0) {
      throw new KairosAuthError("email_already_registered", "Email already registered");
    }

    if (!data.session || !data.user) {
      return {
        user: null,
        requiresEmailConfirmation: true,
        mode: "supabase",
      };
    }

    const mapped = mapSupabaseUser(data.user, data.session.access_token);
    saveSession(mapped);
    return {
      user: mapped,
      requiresEmailConfirmation: false,
      mode: "supabase",
    };
  }

  const users = readOfflineUsers();
  if (users.some((u) => u.email === email)) {
    throw new KairosAuthError("email_already_registered", "Account already exists locally.");
  }
  const stored: StoredOfflineUser = {
    id: `local_${Date.now()}`,
    email,
    password: params.password,
    username,
    displayName,
    favoriteFighter,
    avatarBadge: "INITIATE",
    preferredLang,
    createdAt: new Date().toISOString(),
  };
  writeOfflineUsers([...users, stored]);
  const user: KairosAuthUser = {
    id: stored.id,
    email: stored.email,
    username: stored.username,
    displayName: stored.displayName,
    favoriteFighter: stored.favoriteFighter,
    avatarBadge: stored.avatarBadge,
    preferredLang: stored.preferredLang,
    provider: "offline",
    createdAt: stored.createdAt,
  };
  saveSession(user);
  return { user, requiresEmailConfirmation: false, mode: "offline" };
}

export async function signInWithEmail(params: {
  email: string;
  password: string;
}): Promise<{ user: KairosAuthUser; mode: "supabase" | "offline" }> {
  const email = params.email.trim().toLowerCase();
  const client = getSupabaseClient();

  if (client) {
    try {
      const res = await withTimeout(
        client.auth.signInWithPassword({ email, password: params.password }),
        AUTH_TIMEOUT_MS + 3000
      );
      if (res.error || !res.data.user || !res.data.session) {
        throw new KairosAuthError(
          classifyAuthError(res.error || "Invalid credentials"),
          res.error?.message || "Invalid credentials"
        );
      }
      const user = mapSupabaseUser(res.data.user, res.data.session.access_token);
      saveSession(user);
      return { user, mode: "supabase" };
    } catch (err) {
      throw new KairosAuthError(classifyAuthError(err), err instanceof Error ? err.message : String(err));
    }
  }

  const users = readOfflineUsers();
  const found = users.find((u) => u.email === email && u.password === params.password);
  if (!found) {
    throw new KairosAuthError("invalid_credentials", "Invalid email or password.");
  }
  const user: KairosAuthUser = {
    id: found.id,
    email: found.email,
    username: found.username,
    displayName: found.displayName,
    favoriteFighter: found.favoriteFighter,
    avatarBadge: found.avatarBadge || "INITIATE",
    preferredLang: found.preferredLang || "en",
    provider: "offline",
    createdAt: found.createdAt,
  };
  saveSession(user);
  return { user, mode: "offline" };
}

export async function signInWithGoogle(locale?: SiteLocale): Promise<void> {
  const client = getSupabaseClient();
  if (!client) {
    throw new KairosAuthError("google_disabled", "Supabase is not configured");
  }
  try {
    const res = await withTimeout(
      client.auth.signInWithOAuth({
        provider: "google",
        options: {
          redirectTo: buildProfileRedirectUrl(locale),
        },
      }),
      AUTH_TIMEOUT_MS + 3000
    );
    if (res.error) {
      throw new KairosAuthError(classifyAuthError(res.error), res.error.message);
    }
    if (res.data?.url && typeof window !== "undefined") {
      window.location.assign(res.data.url);
    }
  } catch (err) {
    throw new KairosAuthError(classifyAuthError(err), err instanceof Error ? err.message : String(err));
  }
}

export async function requestPasswordRecovery(
  emailRaw: string,
  locale?: SiteLocale
): Promise<"supabase" | "offline"> {
  const email = emailRaw.trim().toLowerCase();
  const client = getSupabaseClient();
  if (client) {
    try {
      const res = await withTimeout(
        client.auth.resetPasswordForEmail(email, {
          redirectTo: buildProfileRedirectUrl(locale),
        }),
        AUTH_TIMEOUT_MS + 3000
      );
      if (res.error) {
        throw new KairosAuthError(classifyAuthError(res.error), res.error.message);
      }
      return "supabase";
    } catch (err) {
      throw new KairosAuthError(classifyAuthError(err), err instanceof Error ? err.message : String(err));
    }
  }
  return "offline";
}

export function buildGoogleOAuthUrl(redirectTo?: string): string | null {
  const cfg = getSupabaseConfig();
  if (!cfg.configured) return null;
  const target = redirectTo || buildProfileRedirectUrl();
  const q = new URLSearchParams({
    provider: "google",
    redirect_to: target,
  });
  return `${cfg.url}/auth/v1/authorize?${q.toString()}`;
}

export function signInAsGuest(displayName = "Guest"): KairosAuthUser {
  const clean = (displayName.trim() || "Guest").slice(0, 24);
  const user: KairosAuthUser = {
    id: `guest_${Date.now()}`,
    email: "",
    username: sanitizeUsername(clean),
    displayName: clean,
    favoriteFighter: "kuro",
    avatarBadge: "GUEST",
    preferredLang: "en",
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
  timedOut?: boolean;
}

function sanitizeStats(raw?: Partial<PlayerStatsData> | null): PlayerStatsData {
  const num = (v: unknown, def: number) =>
    typeof v === "number" && Number.isFinite(v) ? Math.max(0, Math.trunc(v)) : def;
  return {
    wins: num(raw?.wins, 0),
    losses: num(raw?.losses, 0),
    tournaments_won: num(raw?.tournaments_won, 0),
    elo_rating:
      typeof raw?.elo_rating === "number" && Number.isFinite(raw.elo_rating)
        ? Math.trunc(raw.elo_rating)
        : 1000,
  };
}

export async function fetchProfileBundle(user: KairosAuthUser): Promise<ProfileBundle> {
  const fallbackProfile: PlayerProfileData = {
    id: user.id,
    username: user.username,
    display_name: user.displayName,
    avatar_badge: user.avatarBadge || "INITIATE",
    preferred_lang: sanitizeLang(user.preferredLang),
    favorite_fighter: sanitizeFighter(user.favoriteFighter),
  };
  const fallbackStats: PlayerStatsData = sanitizeStats(null);

  const client = getSupabaseClient();
  if (!client || user.provider === "offline") {
    return {
      profile: fallbackProfile,
      stats: fallbackStats,
      matches: [],
      modpacks: [],
      source: "local",
    };
  }

  let timedOut = false;

  try {
    const queryBundle = Promise.allSettled([
      client
        .from("profiles")
        .select("id,username,display_name,avatar_badge,preferred_lang,favorite_fighter")
        .eq("id", user.id)
        .maybeSingle(),
      client
        .from("player_stats")
        .select("wins,losses,tournaments_won,elo_rating")
        .eq("user_id", user.id)
        .maybeSingle(),
      client
        .from("match_history")
        .select("id,p1_user_id,p2_user_id,p1_name,p2_name,p1_fighter,p2_fighter,winner_side,p1_rounds,p2_rounds,elo_delta_p1,played_at")
        .or(`p1_user_id.eq.${user.id},p2_user_id.eq.${user.id}`)
        .order("played_at", { ascending: false })
        .limit(10),
      client
        .from("cloud_modpacks")
        .select("id,profile_name,logic_blake3,mods_json,is_public,updated_at")
        .eq("user_id", user.id)
        .order("updated_at", { ascending: false })
        .limit(20),
    ]);

    const [profRes, statsRes, matchRes, modsRes] = await withTimeout(queryBundle, AUTH_TIMEOUT_MS);

    let profRow =
      profRes.status === "fulfilled" && !profRes.value.error && profRes.value.data
        ? (profRes.value.data as PlayerProfileData)
        : null;

    // Auto-bootstrap profile row via upsert when authenticated user has no row yet
    if (!profRow) {
      const shortSuffix = user.id.replace(/-/g, "").slice(0, 6);
      const uniqueUsername = `${sanitizeUsername(user.username, shortSuffix).slice(0, 17)}_${shortSuffix}`;
      const payload = {
        id: user.id,
        username: uniqueUsername,
        display_name: fallbackProfile.display_name,
        avatar_badge: fallbackProfile.avatar_badge,
        preferred_lang: fallbackProfile.preferred_lang,
        favorite_fighter: fallbackProfile.favorite_fighter,
        updated_at: new Date().toISOString(),
      };
      const upserted = await withTimeout(
        client
          .from("profiles")
          .upsert(payload, { onConflict: "id" })
          .select("id,username,display_name,avatar_badge,preferred_lang,favorite_fighter")
          .maybeSingle(),
        AUTH_TIMEOUT_MS
      ).catch(() => null);

      if (upserted && !upserted.error && upserted.data) {
        profRow = upserted.data as PlayerProfileData;
      }
    }

    let statsRow =
      statsRes.status === "fulfilled" && !statsRes.value.error && statsRes.value.data
        ? sanitizeStats(statsRes.value.data as Partial<PlayerStatsData>)
        : null;

    if (!statsRow) {
      await withTimeout(
        client
          .from("player_stats")
          .upsert(
            {
              user_id: user.id,
              elo_rating: 1000,
              wins: 0,
              losses: 0,
              tournaments_won: 0,
            },
            { onConflict: "user_id", ignoreDuplicates: true }
          ),
        AUTH_TIMEOUT_MS
      ).catch(() => null);
      statsRow = fallbackStats;
    }

    const matches =
      matchRes.status === "fulfilled" && !matchRes.value.error && Array.isArray(matchRes.value.data)
        ? (matchRes.value.data as MatchHistoryItem[])
        : [];
    const modpacks =
      modsRes.status === "fulfilled" && !modsRes.value.error && Array.isArray(modsRes.value.data)
        ? (modsRes.value.data as CloudModpackItem[])
        : [];

    const finalProfile = profRow || fallbackProfile;

    // Keep global header & session store synchronized with authoritative profile row
    if (
      profRow &&
      (profRow.display_name !== user.displayName ||
        profRow.username !== user.username ||
        profRow.avatar_badge !== user.avatarBadge ||
        profRow.favorite_fighter !== user.favoriteFighter ||
        profRow.preferred_lang !== user.preferredLang)
    ) {
      saveSession({
        ...user,
        displayName: profRow.display_name,
        username: profRow.username,
        avatarBadge: profRow.avatar_badge,
        favoriteFighter: profRow.favorite_fighter,
        preferredLang: profRow.preferred_lang,
      });
    }

    return {
      profile: finalProfile,
      stats: statsRow,
      matches,
      modpacks,
      source: "supabase",
    };
  } catch (err) {
    if (classifyAuthError(err) === "timeout") {
      timedOut = true;
    }
    return {
      profile: fallbackProfile,
      stats: fallbackStats,
      matches: [],
      modpacks: [],
      source: "supabase",
      timedOut,
    };
  }
}

export async function updatePlayerProfile(
  user: KairosAuthUser,
  patch: {
    display_name: string;
    username?: string;
    avatar_badge: string;
    favorite_fighter: string;
    preferred_lang: string;
  }
): Promise<KairosAuthUser> {
  const cleanDisplay = patch.display_name.trim().slice(0, 24) || user.displayName;
  const rawUsername = (patch.username ?? user.username).trim().toLowerCase();
  if (!/^[a-z0-9_-]{3,24}$/.test(rawUsername)) {
    throw new KairosAuthError("invalid_username", "Invalid username format");
  }
  const cleanBadge = patch.avatar_badge.trim().slice(0, 24) || "INITIATE";
  const cleanFighter = sanitizeFighter(patch.favorite_fighter);
  const cleanLang = sanitizeLang(patch.preferred_lang);

  const client = getSupabaseClient();
  if (client && user.provider !== "offline") {
    const attemptUpsert = async () =>
      withTimeout(
        client
          .from("profiles")
          .upsert(
            {
              id: user.id,
              username: rawUsername,
              display_name: cleanDisplay,
              avatar_badge: cleanBadge,
              favorite_fighter: cleanFighter,
              preferred_lang: cleanLang,
              updated_at: new Date().toISOString(),
            },
            { onConflict: "id" }
          )
          .select("id,username,display_name,avatar_badge,preferred_lang,favorite_fighter")
          .single(),
        AUTH_TIMEOUT_MS + 3000
      );

    let res = await attemptUpsert();
    if (res.error && classifyAuthError(res.error) === "session_expired") {
      await withTimeout(client.auth.refreshSession(), AUTH_TIMEOUT_MS).catch(() => null);
      res = await attemptUpsert();
    }

    if (res.error) {
      throw new KairosAuthError(classifyAuthError(res.error), res.error.message);
    }

    await withTimeout(
      client.auth.updateUser({
        data: {
          username: rawUsername,
          display_name: cleanDisplay,
          avatar_badge: cleanBadge,
          favorite_fighter: cleanFighter,
          preferred_lang: cleanLang,
        },
      }),
      AUTH_TIMEOUT_MS
    ).catch(() => null);
  } else if (user.provider === "offline") {
    const users = readOfflineUsers();
    const updated = users.map((u) =>
      u.id === user.id
        ? {
            ...u,
            username: rawUsername,
            displayName: cleanDisplay,
            avatarBadge: cleanBadge,
            favoriteFighter: cleanFighter,
            preferredLang: cleanLang,
          }
        : u
    );
    writeOfflineUsers(updated);
  }

  const nextUser: KairosAuthUser = {
    ...user,
    username: rawUsername,
    displayName: cleanDisplay,
    avatarBadge: cleanBadge,
    favoriteFighter: cleanFighter,
    preferredLang: cleanLang,
  };
  saveSession(nextUser);
  return nextUser;
}

export async function deleteCloudModpack(user: KairosAuthUser, modpackId: string): Promise<void> {
  const client = getSupabaseClient();
  if (!client || user.provider === "offline") {
    return;
  }
  const { error } = await withTimeout(
    client.from("cloud_modpacks").delete().eq("id", modpackId).eq("user_id", user.id),
    AUTH_TIMEOUT_MS
  );
  if (error) {
    throw new KairosAuthError(classifyAuthError(error), error.message);
  }
}
