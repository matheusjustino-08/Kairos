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
    return "5d04c4d62c5627e1adc7d06e3d69b29fa93b27d97ef1f96189f7d9ac32f79b58";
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
        logic_blake3: "5d04c4d62c5627e1adc7d06e3d69b29fa93b27d97ef1f96189f7d9ac32f79b58",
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
): Promise<string> {
  if (!isTauriRuntime()) {
    return `preview: kairos-app --profile ${profile} --lang ${lang}${uri ? ` --uri ${uri}` : ""}`;
  }
  return invoke<string>("launch_game", {
    profile,
    lang,
    uri: uri ?? null,
  });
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
