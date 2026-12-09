import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

export type BotLocale = "en" | "pt-BR" | "es";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const LOCALES_DIR = path.resolve(__dirname, "..", "locales");

type JsonDict = Record<string, unknown>;

function loadLocaleJson(locale: BotLocale): JsonDict {
  const filePath = path.join(LOCALES_DIR, `${locale}.json`);
  const raw = fs.readFileSync(filePath, "utf8");
  return JSON.parse(raw) as JsonDict;
}

const DICTS: Record<BotLocale, JsonDict> = {
  en: loadLocaleJson("en"),
  "pt-BR": loadLocaleJson("pt-BR"),
  es: loadLocaleJson("es"),
};

export function resolveLocale(discordLocale?: string | null): BotLocale {
  if (!discordLocale) return "en";
  const norm = discordLocale.trim().toLowerCase();
  if (norm === "pt-br" || norm === "pt" || norm.startsWith("pt-")) {
    return "pt-BR";
  }
  if (norm === "es" || norm.startsWith("es-")) {
    return "es";
  }
  return "en";
}

function lookupRaw(dict: JsonDict, dottedKey: string): string | undefined {
  let cursor: unknown = dict;
  for (const part of dottedKey.split(".")) {
    if (cursor && typeof cursor === "object" && part in (cursor as JsonDict)) {
      cursor = (cursor as JsonDict)[part];
    } else {
      return undefined;
    }
  }
  return typeof cursor === "string" ? cursor : undefined;
}

export function t(
  locale: BotLocale,
  key: string,
  vars?: Record<string, string | number>
): string {
  const template = lookupRaw(DICTS[locale], key) ?? lookupRaw(DICTS.en, key) ?? key;
  if (!vars) return template;
  return template.replace(/\{([a-zA-Z0-9_]+)\}/g, (match, name) =>
    name in vars ? String(vars[name]) : match
  );
}

/**
 * Returns Discord API `description_localizations` / `name_localizations` compatible map
 * covering Portuguese (Brazil) and Spanish variants while English remains the default description.
 */
export function discordLocalizations(key: string): Record<string, string> {
  return {
    "pt-BR": t("pt-BR", key),
    "es-ES": t("es", key),
    "es-419": t("es", key),
  };
}

export function collectAllKeys(locale: BotLocale): string[] {
  const out: string[] = [];
  const walk = (node: unknown, prefix: string) => {
    if (typeof node === "string") {
      out.push(prefix);
      return;
    }
    if (node && typeof node === "object") {
      for (const [k, v] of Object.entries(node as JsonDict)) {
        walk(v, prefix ? `${prefix}.${k}` : k);
      }
    }
  };
  walk(DICTS[locale], "");
  return out.sort();
}

export function getRawDict(locale: BotLocale): JsonDict {
  return DICTS[locale];
}
