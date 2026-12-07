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
  provider: "email" | "google" | "guest";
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

const ACCOUNT_STORAGE_KEY = "kairos_launcher_account_v1";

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
  return `${sb.url}/auth/v1/authorize?${q.toString()}`;
}

export async function authSignInEmail(email: string, password: string): Promise<LauncherAccount> {
  const sb = supabaseEnv();
  const cleanEmail = email.trim().toLowerCase();
  if (sb.configured) {
    const res = await fetch(`${sb.url}/auth/v1/token?grant_type=password`, {
      method: "POST",
      headers: { "Content-Type": "application/json", apikey: sb.anonKey },
      body: JSON.stringify({ email: cleanEmail, password }),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data?.error_description || data?.msg || "Auth failed");
    const acc: LauncherAccount = {
      id: data?.user?.id || `sb_${Date.now()}`,
      email: cleanEmail,
      displayName: data?.user?.user_metadata?.display_name || cleanEmail.split("@")[0] || "Player",
      provider: "email",
    };
    saveAccount(acc);
    return acc;
  }
  const acc: LauncherAccount = {
    id: `local_${Date.now()}`,
    email: cleanEmail,
    displayName: cleanEmail.split("@")[0] || "Player",
    provider: "email",
  };
  saveAccount(acc);
  return acc;
}

export async function authSignUpEmail(
  email: string,
  password: string,
  displayName: string,
): Promise<LauncherAccount> {
  const sb = supabaseEnv();
  const cleanEmail = email.trim().toLowerCase();
  const tag = displayName.trim() || cleanEmail.split("@")[0] || "Challenger";
  if (sb.configured) {
    const res = await fetch(`${sb.url}/auth/v1/signup`, {
      method: "POST",
      headers: { "Content-Type": "application/json", apikey: sb.anonKey },
      body: JSON.stringify({
        email: cleanEmail,
        password,
        data: { display_name: tag, username: tag.toLowerCase().replace(/[^a-z0-9_-]/g, "") },
      }),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data?.msg || data?.error_description || "Signup failed");
    const acc: LauncherAccount = {
      id: data?.user?.id || `sb_${Date.now()}`,
      email: cleanEmail,
      displayName: tag,
      provider: "email",
    };
    saveAccount(acc);
    return acc;
  }
  const acc: LauncherAccount = {
    id: `local_${Date.now()}`,
    email: cleanEmail,
    displayName: tag,
    provider: "email",
  };
  saveAccount(acc);
  return acc;
}

export async function authRecoverEmail(email: string): Promise<void> {
  const sb = supabaseEnv();
  if (!sb.configured) return;
  const res = await fetch(`${sb.url}/auth/v1/recover`, {
    method: "POST",
    headers: { "Content-Type": "application/json", apikey: sb.anonKey },
    body: JSON.stringify({ email: email.trim().toLowerCase() }),
  });
  if (!res.ok) {
    const data = await res.json().catch(() => ({}));
    throw new Error(data?.msg || "Recovery failed");
  }
}

export function authContinueGuest(displayName = "Guest"): LauncherAccount {
  const acc: LauncherAccount = {
    id: `guest_${Date.now()}`,
    email: "",
    displayName: displayName.trim() || "Guest",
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
      current_version: "1.0.0",
      latest_version: null,
      update_available: false,
      notes: "",
      download_url: null,
      offline: true,
    };
  }
  return invoke<UpdateStatus>("check_updates", { manifestUrl });
}
