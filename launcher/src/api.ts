import { invoke } from "@tauri-apps/api/core";
import type { Locale } from "./i18n";

export interface ModProfileEntry {
  mod_id: string;
  path: string;
  enabled: boolean;
  priority: number;
}

export interface ModProfile {
  name: string;
  mods: ModProfileEntry[];
}

export interface LocalModInfo {
  mod_id: string;
  name: string;
  version: string;
  mod_type: string;
  path: string;
  logic_blake3: string;
  valid: boolean;
}

export interface HubModItem {
  id: string;
  slug: string;
  name: string;
  version: string;
  modApi: number;
  category: string;
  modType: string;
  author: string;
  blake3LogicHash: string;
  packageBlake3Hash: string;
  maxGlbTriangles: number;
  sizeLabel: string;
  downloadUrl: string;
  launcherUri: string;
  summary: Record<string, string>;
  tags: string[];
}

export interface UpdateStatus {
  current_version: string;
  latest_version: string | null;
  update_available: boolean;
  notes: string;
  download_url: string | null;
  offline: boolean;
}

export interface LauncherAccount {
  id: string;
  email: string;
  displayName: string;
  username?: string;
  provider: "email" | "google" | "guest";
  accessToken?: string;
  refreshToken?: string;
  expiresAt?: number;
}

export type LauncherAuthErrorCode =
  | "invalid_credentials"
  | "email_not_confirmed"
  | "email_already_registered"
  | "google_disabled"
  | "weak_password"
  | "rate_limited"
  | "network_error"
  | "timeout"
  | "unknown";

export class LauncherAuthError extends Error {
  readonly code: LauncherAuthErrorCode;

  constructor(code: LauncherAuthErrorCode, message?: string) {
    super(message || code);
    this.name = "LauncherAuthError";
    this.code = code;
  }
}

export function classifyLauncherAuthError(err: unknown): LauncherAuthErrorCode {
  if (err instanceof LauncherAuthError) return err.code;
  const msg = String(err instanceof Error ? err.message : err || "").toLowerCase();
  if (msg.includes("timeout") || msg.includes("timed out") || msg.includes("abort")) {
    return "timeout";
  }
  if (msg.includes("email not confirmed")) return "email_not_confirmed";
  if (msg.includes("invalid login credentials") || msg.includes("invalid credentials")) {
    return "invalid_credentials";
  }
  if (msg.includes("user already registered") || msg.includes("already exists")) {
    return "email_already_registered";
  }
  if (msg.includes("provider is not enabled") || msg.includes("unsupported provider")) {
    return "google_disabled";
  }
  if (msg.includes("password should be at least") || msg.includes("weak_password")) {
    return "weak_password";
  }
  if (msg.includes("rate limit") || msg.includes("too many requests")) {
    return "rate_limited";
  }
  if (
    msg.includes("failed to fetch") ||
    msg.includes("networkerror") ||
    msg.includes("network request failed") ||
    msg.includes("load failed")
  ) {
    return "network_error";
  }
  return "unknown";
}

export interface StudioMoveSpec {
  id: string;
  label: string;
  button: "Light" | "GuardBreak" | "Projectile" | "Throw" | "ExSpecial" | "Super";
  kind: "Melee" | "Projectile" | "Throw" | "CommandGrab" | "Super";
  startup: number;
  active: number;
  recovery: number;
  damage: number;
  reach: string;
  radius: string;
  launcher: boolean;
  ground_bounce: boolean;
  anti_air: boolean;
  guard_break: boolean;
  meter_cost: number;
  cancel_into: string[];
}

export interface StudioExportRequest {
  mode: "fighter" | "arena" | "rules";
  mod_id: string;
  mod_name: string;
  author: string;
  glb_path: string;
  archetype: string;
  max_hp: number;
  run_speed: string;
  jump_velocity: string;
  gravity: string;
  move_name: string;
  startup: number;
  active: number;
  recovery: number;
  damage: number;
  reach: string;
  radius: string;
  moves: StudioMoveSpec[];
  sfx_path: string;
  bgm_path: string;
  vfx_primary: string;
  vfx_secondary: string;
  arena_radius: string;
  arena_shape: string;
  rules_preset: string;
  one_hit_ko: boolean;
  infinite_kairos: boolean;
  hp_scale: string;
  damage_scale: string;
  gravity_scale: string;
}

export interface StudioExportResult {
  mod_dir: string;
  kpack_path: string;
  logic_blake3: string;
  package_blake3: string;
  max_glb_triangles: number;
}

const RAW_META_ENV =
  (import.meta as unknown as { env?: Record<string, string | undefined> }).env ?? {};

export const DISCORD_URL = String(RAW_META_ENV.VITE_KAIROS_DISCORD_URL ?? "").trim();
const SIGNAL_HTTP_URL = String(
  RAW_META_ENV.VITE_SIGNALING_HTTP_URL ?? "https://kairos-signal.onrender.com",
)
  .trim()
  .replace(/\/+$/, "");

const ACCOUNT_STORAGE_KEY = "kairos_launcher_account_v1";
const ANON_LAUNCHER_ID_KEY = "kairos_launcher_anon_id_v1";

function getLauncherAnonId(): string {
  try {
    const existing = window.localStorage.getItem(ANON_LAUNCHER_ID_KEY);
    if (existing && existing.length >= 6) return existing;
    const bytes = new Uint8Array(8);
    window.crypto.getRandomValues(bytes);
    const id = "ln_" + Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
    window.localStorage.setItem(ANON_LAUNCHER_ID_KEY, id);
    return id;
  } catch {
    return "";
  }
}

function detectLauncherOs(): string {
  const ua = typeof navigator !== "undefined" ? navigator.userAgent.toLowerCase() : "";
  if (ua.includes("windows")) return "windows";
  if (ua.includes("linux")) return "linux";
  if (ua.includes("mac")) return "macos";
  return "desktop";
}

export function trackLauncherEvent(
  eventName: string,
  meta: Record<string, unknown> = {},
  locale = "en",
): void {
  if (!isTauriRuntime()) return;
  const sb = supabaseEnv();
  const payload = {
    source: "launcher",
    event_name: eventName,
    session_id: getLauncherAnonId(),
    locale,
    os: detectLauncherOs(),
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
    } else if (SIGNAL_HTTP_URL) {
      void fetch(`${SIGNAL_HTTP_URL}/insights/event`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
        keepalive: true,
      }).catch(() => {});
    }
  } catch {
    // ignore analytics errors
  }
}

export function loadSavedAccount(): LauncherAccount | null {
  try {
    const raw = window.localStorage.getItem(ACCOUNT_STORAGE_KEY);
    return raw ? (JSON.parse(raw) as LauncherAccount) : null;
  } catch {
    return null;
  }
}

export function saveAccount(acc: LauncherAccount | null): void {
  try {
    if (!acc) window.localStorage.removeItem(ACCOUNT_STORAGE_KEY);
    else window.localStorage.setItem(ACCOUNT_STORAGE_KEY, JSON.stringify(acc));
  } catch {
    // ignore storage errors
  }
}

function supabaseEnv(): { url: string; anonKey: string; configured: boolean } {
  const metaEnv = (import.meta as unknown as { env?: Record<string, string | undefined> }).env ?? {};
  const url = String(metaEnv.VITE_SUPABASE_URL ?? "").trim().replace(/\/+$/, "");
  const anonKey = String(metaEnv.VITE_SUPABASE_ANON_KEY ?? "").trim();
  return { url, anonKey, configured: Boolean(url && anonKey) };
}

export function getGoogleOAuthAuthorizeUrl(): string | null {
  const sb = supabaseEnv();
  if (!sb.configured) return null;
  const q = new URLSearchParams({ provider: "google" });
  if (typeof window !== "undefined" && window.location.origin.startsWith("http")) {
    q.set("redirect_to", window.location.origin);
  }
  return `${sb.url}/auth/v1/authorize?${q.toString()}`;
}

async function fetchWithTimeout(
  url: string,
  init: RequestInit,
  timeoutMs = 8000,
): Promise<Response> {
  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), timeoutMs);
  try {
    return await fetch(url, { ...init, signal: controller.signal });
  } catch (err) {
    if (err instanceof DOMException && err.name === "AbortError") {
      throw new LauncherAuthError("timeout", "Request timeout");
    }
    throw new LauncherAuthError("network_error", err instanceof Error ? err.message : String(err));
  } finally {
    window.clearTimeout(timer);
  }
}

async function fetchRemoteProfileName(
  sb: { url: string; anonKey: string },
  userId: string,
  accessToken: string,
): Promise<{ display_name?: string; username?: string } | null> {
  try {
    const res = await fetchWithTimeout(
      `${sb.url}/rest/v1/profiles?id=eq.${encodeURIComponent(userId)}&select=display_name,username&limit=1`,
      {
        headers: {
          apikey: sb.anonKey,
          Authorization: `Bearer ${accessToken}`,
        },
      },
      5000,
    );
    if (!res.ok) return null;
    const rows = (await res.json()) as { display_name?: string; username?: string }[];
    return Array.isArray(rows) && rows[0] ? rows[0] : null;
  } catch {
    return null;
  }
}

export async function authSignInEmail(email: string, password: string): Promise<LauncherAccount> {
  const sb = supabaseEnv();
  const cleanEmail = email.trim().toLowerCase();
  if (sb.configured) {
    const res = await fetchWithTimeout(`${sb.url}/auth/v1/token?grant_type=password`, {
      method: "POST",
      headers: { "Content-Type": "application/json", apikey: sb.anonKey },
      body: JSON.stringify({ email: cleanEmail, password }),
    });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      const msg = data?.error_description || data?.msg || "Invalid login credentials";
      throw new LauncherAuthError(classifyLauncherAuthError(msg), msg);
    }
    const userId = String(data?.user?.id || `sb_${Date.now()}`);
    const accessToken = typeof data?.access_token === "string" ? data.access_token : undefined;
    const refreshToken = typeof data?.refresh_token === "string" ? data.refresh_token : undefined;
    const expiresIn = typeof data?.expires_in === "number" ? data.expires_in : 3600;
    const remote = accessToken ? await fetchRemoteProfileName(sb, userId, accessToken) : null;
    const displayName =
      remote?.display_name?.trim() ||
      data?.user?.user_metadata?.display_name ||
      cleanEmail.split("@")[0] ||
      "Player";
    const acc: LauncherAccount = {
      id: userId,
      email: cleanEmail,
      displayName: String(displayName).slice(0, 24),
      username: remote?.username || data?.user?.user_metadata?.username,
      provider: "email",
      accessToken,
      refreshToken,
      expiresAt: Date.now() + expiresIn * 1000,
    };
    saveAccount(acc);
    return acc;
  }
  const acc: LauncherAccount = {
    id: `local_${Date.now()}`,
    email: cleanEmail,
    displayName: (cleanEmail.split("@")[0] || "Player").slice(0, 24),
    provider: "email",
  };
  saveAccount(acc);
  return acc;
}

export async function authSignUpEmail(
  email: string,
  password: string,
  displayName: string,
): Promise<{ account: LauncherAccount | null; requiresEmailConfirmation: boolean }> {
  const sb = supabaseEnv();
  const cleanEmail = email.trim().toLowerCase();
  const tag = (displayName.trim() || cleanEmail.split("@")[0] || "Challenger").slice(0, 24);
  const cleanUser = tag.toLowerCase().replace(/[^a-z0-9_-]/g, "_").slice(0, 20) || "fighter";
  if (sb.configured) {
    const res = await fetchWithTimeout(`${sb.url}/auth/v1/signup`, {
      method: "POST",
      headers: { "Content-Type": "application/json", apikey: sb.anonKey },
      body: JSON.stringify({
        email: cleanEmail,
        password,
        data: { display_name: tag, username: cleanUser },
      }),
    });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      const msg = data?.msg || data?.error_description || "Signup failed";
      throw new LauncherAuthError(classifyLauncherAuthError(msg), msg);
    }
    if (Array.isArray(data?.user?.identities) && data.user.identities.length === 0) {
      throw new LauncherAuthError("email_already_registered", "User already registered");
    }
    const accessToken = typeof data?.access_token === "string" ? data.access_token : undefined;
    if (!accessToken) {
      return { account: null, requiresEmailConfirmation: true };
    }
    const expiresIn = typeof data?.expires_in === "number" ? data.expires_in : 3600;
    const acc: LauncherAccount = {
      id: data?.user?.id || `sb_${Date.now()}`,
      email: cleanEmail,
      displayName: tag,
      username: cleanUser,
      provider: "email",
      accessToken,
      refreshToken: typeof data?.refresh_token === "string" ? data.refresh_token : undefined,
      expiresAt: Date.now() + expiresIn * 1000,
    };
    saveAccount(acc);
    return { account: acc, requiresEmailConfirmation: false };
  }
  const acc: LauncherAccount = {
    id: `local_${Date.now()}`,
    email: cleanEmail,
    displayName: tag,
    username: cleanUser,
    provider: "email",
  };
  saveAccount(acc);
  return { account: acc, requiresEmailConfirmation: false };
}

export async function authRecoverEmail(email: string): Promise<void> {
  const sb = supabaseEnv();
  if (!sb.configured) return;
  const res = await fetchWithTimeout(`${sb.url}/auth/v1/recover`, {
    method: "POST",
    headers: { "Content-Type": "application/json", apikey: sb.anonKey },
    body: JSON.stringify({ email: email.trim().toLowerCase() }),
  });
  if (!res.ok) {
    const data = await res.json().catch(() => ({}));
    const msg = data?.msg || "Recovery failed";
    throw new LauncherAuthError(classifyLauncherAuthError(msg), msg);
  }
}

export async function refreshSavedAccount(): Promise<LauncherAccount | null> {
  const sb = supabaseEnv();

  // Check URL hash for returning OAuth redirect tokens (#access_token=...)
  if (typeof window !== "undefined" && window.location.hash.includes("access_token=") && sb.configured) {
    const params = new URLSearchParams(window.location.hash.replace(/^#/, ""));
    const accessToken = params.get("access_token");
    const refreshToken = params.get("refresh_token") || undefined;
    const expiresIn = Number(params.get("expires_in") || "3600");
    if (accessToken) {
      try {
        const userRes = await fetchWithTimeout(`${sb.url}/auth/v1/user`, {
          headers: { apikey: sb.anonKey, Authorization: `Bearer ${accessToken}` },
        });
        if (userRes.ok) {
          const u = (await userRes.json()) as {
            id?: string;
            email?: string;
            app_metadata?: { provider?: string };
            user_metadata?: { display_name?: string; full_name?: string; username?: string };
          };
          if (u?.id) {
            const remote = await fetchRemoteProfileName(sb, u.id, accessToken);
            const email = (u.email || "").trim().toLowerCase();
            const rawName =
              remote?.display_name ||
              u.user_metadata?.display_name ||
              u.user_metadata?.full_name ||
              email.split("@")[0] ||
              "Challenger";
            const acc: LauncherAccount = {
              id: u.id,
              email,
              displayName: String(rawName).trim().slice(0, 24) || "Challenger",
              username: remote?.username || u.user_metadata?.username,
              provider: u.app_metadata?.provider === "google" ? "google" : "email",
              accessToken,
              refreshToken,
              expiresAt: Date.now() + (Number.isFinite(expiresIn) ? expiresIn : 3600) * 1000,
            };
            saveAccount(acc);
            window.history.replaceState({}, document.title, window.location.pathname + window.location.search);
            return acc;
          }
        }
      } catch {
        // ignore network error on startup
      }
    }
  }

  const saved = loadSavedAccount();
  if (!saved || saved.provider === "guest" || !sb.configured) {
    return saved;
  }

  let current = { ...saved };
  const nearExpiry = !current.expiresAt || Date.now() + 60_000 >= current.expiresAt;
  if (nearExpiry && current.refreshToken) {
    try {
      const res = await fetchWithTimeout(`${sb.url}/auth/v1/token?grant_type=refresh_token`, {
        method: "POST",
        headers: { "Content-Type": "application/json", apikey: sb.anonKey },
        body: JSON.stringify({ refresh_token: current.refreshToken }),
      });
      if (res.ok) {
        const data = await res.json();
        if (typeof data?.access_token === "string") {
          current.accessToken = data.access_token;
          current.refreshToken =
            typeof data?.refresh_token === "string" ? data.refresh_token : current.refreshToken;
          current.expiresAt =
            Date.now() + (typeof data?.expires_in === "number" ? data.expires_in : 3600) * 1000;
        }
      }
    } catch {
      return current;
    }
  }

  if (current.accessToken) {
    const remote = await fetchRemoteProfileName(sb, current.id, current.accessToken);
    if (remote?.display_name?.trim()) {
      current.displayName = remote.display_name.trim().slice(0, 24);
    }
    if (remote?.username) {
      current.username = remote.username;
    }
  }

  saveAccount(current);
  return current;
}

export async function authSignOut(acc: LauncherAccount | null): Promise<void> {
  const sb = supabaseEnv();
  if (sb.configured && acc && acc.provider !== "guest" && acc.accessToken) {
    try {
      await fetchWithTimeout(
        `${sb.url}/auth/v1/logout`,
        {
          method: "POST",
          headers: {
            apikey: sb.anonKey,
            Authorization: `Bearer ${acc.accessToken}`,
          },
        },
        3000,
      );
    } catch {
      // clear local session even when offline
    }
  }
  saveAccount(null);
}

export function authContinueGuest(displayName = "Guest"): LauncherAccount {
  const clean = (displayName.trim() || "Guest").slice(0, 24);
  const acc: LauncherAccount = {
    id: `guest_${Date.now()}`,
    email: "",
    displayName: clean,
    provider: "guest",
  };
  saveAccount(acc);
  return acc;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function listProfiles(): Promise<ModProfile[]> {
  if (!isTauriRuntime()) {
    return [
      {
        name: "default",
        mods: [
          {
            mod_id: "base",
            path: "mods/base",
            enabled: true,
            priority: 0,
          },
        ],
      },
    ];
  }
  return invoke<ModProfile[]>("list_profiles");
}

export async function saveProfile(profile: ModProfile): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("save_profile", { profile });
}

export async function deleteProfile(name: string): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("delete_profile", { name });
}

export async function duplicateProfile(sourceName: string, newName: string): Promise<ModProfile> {
  if (!isTauriRuntime()) {
    return { name: newName, mods: [] };
  }
  return invoke<ModProfile>("duplicate_profile", { sourceName, newName });
}

export async function computeProfileHash(profile: ModProfile): Promise<string> {
  if (!isTauriRuntime()) {
    return "5b72079cb892f7ac8cee9d4d4d4a83f9827f9bf3752acb5ba985ba5856ff2436";
  }
  return invoke<string>("compute_profile_hash", { profile });
}

export async function listInstalledMods(): Promise<LocalModInfo[]> {
  if (!isTauriRuntime()) {
    return [
      {
        mod_id: "base",
        name: "KAIROS Base Pack",
        version: "1.0.0",
        mod_type: "logic",
        path: "mods/base",
        logic_blake3: "5b72079cb892f7ac8cee9d4d4d4a83f9827f9bf3752acb5ba985ba5856ff2436",
        valid: true,
      },
    ];
  }
  return invoke<LocalModInfo[]>("list_installed_mods");
}

export async function isGameRunning(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>("is_game_running");
}

export async function subscribeGameState(
  onChange: (status: "running" | "exited") => void,
): Promise<() => void> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  try {
    const { listen } = await import("@tauri-apps/api/event");
    const unlisten = await listen<string>("kairos://game-state", (event) => {
      if (event.payload === "running" || event.payload === "exited") {
        onChange(event.payload);
      }
    });
    return unlisten;
  } catch {
    return () => {};
  }
}

export async function launchGame(
  profile: string,
  lang: Locale,
  uri?: string | null,
  user?: string | null,
): Promise<string> {
  if (!isTauriRuntime()) {
    return `preview: kairos-app --profile ${profile} --lang ${lang}${
      user ? ` --user ${user}` : ""
    }${uri ? ` --uri ${uri}` : ""}`;
  }
  return invoke<string>("launch_game", {
    profile,
    lang,
    uri: uri ?? null,
    user: user ?? null,
  });
}

export async function launchTrainingTest(
  modDir: string,
  fighterId: string,
  lang: Locale,
  user?: string | null,
): Promise<string> {
  if (!isTauriRuntime()) {
    return `preview: kairos-app --mod ${modDir} --mode training --fighter ${fighterId} --lang ${lang}${
      user ? ` --user ${user}` : ""
    }`;
  }
  return invoke<string>("launch_training_test", {
    modDir,
    fighterId,
    lang,
    user: user ?? null,
  });
}

export async function studioCreateAndExportMod(
  req: StudioExportRequest,
): Promise<StudioExportResult> {
  if (!isTauriRuntime()) {
    return {
      mod_dir: `mods/${req.mod_id}`,
      kpack_path: `mods/${req.mod_id}.kpack`,
      logic_blake3: "preview_blake3_run_inside_tauri_to_compute_real_digest",
      package_blake3: "preview_package_blake3",
      max_glb_triangles: 108,
    };
  }
  return invoke<StudioExportResult>("studio_create_and_export_mod", { req });
}

export async function runImportFighter(
  glbPath: string,
  fighterId: string,
  outputDir: string,
): Promise<string> {
  if (!isTauriRuntime()) {
    return `preview: import-fighter ${glbPath} --id ${fighterId} --out ${outputDir}`;
  }
  return invoke<string>("run_import_fighter", {
    glbPath,
    fighterId,
    outputDir,
  });
}

export async function fetchModHub(indexUrl: string): Promise<HubModItem[]> {
  if (!isTauriRuntime()) {
    const res = await fetch(indexUrl);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const parsed = (await res.json()) as { mods?: HubModItem[] };
    return parsed.mods ?? [];
  }
  return invoke<HubModItem[]>("fetch_mod_hub", { indexUrl });
}

export async function installModFromHub(
  modId: string,
  url: string,
  expectedBlake3: string,
): Promise<string> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime required for verified download");
  }
  return invoke<string>("install_mod_from_hub", {
    modId,
    url,
    expectedBlake3,
  });
}

export async function handleKairosUri(uri: string): Promise<string> {
  if (!isTauriRuntime()) {
    return `preview: parsed ${uri}`;
  }
  return invoke<string>("handle_kairos_uri", { uri });
}

export async function checkUpdates(manifestUrl: string): Promise<UpdateStatus> {
  if (!isTauriRuntime()) {
    return {
      current_version: "1.0.5",
      latest_version: null,
      update_available: false,
      notes: "",
      download_url: null,
      offline: true,
    };
  }
  return invoke<UpdateStatus>("check_updates", { manifestUrl });
}
