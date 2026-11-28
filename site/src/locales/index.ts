import { en } from "./en";
import { es } from "./es";
import { ptBR } from "./pt-BR";
import type { SiteDictionary, SiteLocale } from "./types";

export const DICTIONARIES: Record<SiteLocale, SiteDictionary> = {
  en,
  "pt-BR": ptBR,
  es,
};

export function getDictionary(locale: SiteLocale): SiteDictionary {
  return DICTIONARIES[locale] ?? en;
}
