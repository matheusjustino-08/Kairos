import type { Metadata } from "next";
import { ModHubClient } from "@/components/ModHubClient";
import { loadModsCatalog } from "@/lib/modsCatalog";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { SUPPORTED_LOCALES } from "@/locales/types";

export function generateStaticParams() {
  return SUPPORTED_LOCALES.map((locale) => ({ locale }));
}

export async function generateMetadata({
  params,
}: {
  params: Promise<{ locale: string }>;
}): Promise<Metadata> {
  const { locale } = await params;
  const resolved = (SUPPORTED_LOCALES.includes(locale as SiteLocale) ? locale : "en") as SiteLocale;
  const dict = getDictionary(resolved);
  return {
    title: `${dict.nav.modHub} // KAIROS`,
    description: dict.modHub.sub,
  };
}

export default async function LocalizedModsPage({
  params,
}: {
  params: Promise<{ locale: string }>;
}) {
  const { locale } = await params;
  const resolved = (SUPPORTED_LOCALES.includes(locale as SiteLocale) ? locale : "en") as SiteLocale;
  const catalog = loadModsCatalog();
  return (
    <ModHubClient initialLocale={resolved} mods={catalog.mods} localizedRoutePrefix />
  );
}
