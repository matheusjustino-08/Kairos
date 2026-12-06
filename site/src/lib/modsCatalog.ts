import fs from "node:fs";
import path from "node:path";
import type { SiteLocale } from "@/locales/types";
import { getPublicModAssetUrl, isR2Configured } from "./r2";

export type ModCategory =
  | "fighter"
  | "arena"
  | "visual"
  | "bgm"
  | "sfx_vfx"
  | "logic"
  | "modpack";

export interface ModCatalogEntry {
  id: string;
  slug: string;
  name: string;
  version: string;
  previousVersion?: string;
  changelog?: string;
  dependencies?: string[];
  modApi: number;
  category: ModCategory;
  modType: "logic" | "cosmetic";
  author: string;
  blake3LogicHash: string;
  packageBlake3Hash: string;
  maxGlbTriangles: number;
  sizeLabel: string;
  downloadUrl: string;
  r2Key: string;
  launcherUri: string;
  summary: Record<SiteLocale, string>;
  tags: string[];
}

export interface ModsIndexFile {
  schemaVersion: number;
  generatedAt: string;
  storageMode: string;
  mods: ModCatalogEntry[];
}

export function loadModsCatalog(): ModsIndexFile {
  const indexPath = path.join(process.cwd(), "public", "mods-index.json");
  const raw = fs.readFileSync(indexPath, "utf8");
  const parsed = JSON.parse(raw) as ModsIndexFile;
  const r2Active = isR2Configured();

  return {
    ...parsed,
    mods: parsed.mods.map((m) => ({
      ...m,
      downloadUrl: r2Active && m.r2Key ? getPublicModAssetUrl(m.r2Key) : m.downloadUrl,
    })),
  };
}

export function findModBySlug(slug: string): ModCatalogEntry | null {
  const catalog = loadModsCatalog();
  return catalog.mods.find((m) => m.slug === slug || m.id === slug) ?? null;
}
