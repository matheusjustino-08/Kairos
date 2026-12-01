import { notFound } from "next/navigation";
import { ModDetailClient } from "@/components/ModDetailClient";
import { findModBySlug, loadModsCatalog } from "@/lib/modsCatalog";
import type { SiteLocale } from "@/locales/types";
import { SUPPORTED_LOCALES } from "@/locales/types";

export function generateStaticParams() {
  const mods = loadModsCatalog().mods;
  const out: { locale: SiteLocale; slug: string }[] = [];
  for (const locale of SUPPORTED_LOCALES) {
    for (const m of mods) {
      out.push({ locale, slug: m.slug });
    }
  }
  return out;
}

export default async function LocalizedModDetailPage({
  params,
}: {
  params: Promise<{ locale: string; slug: string }>;
}) {
  const { locale, slug } = await params;
  const resolved = (SUPPORTED_LOCALES.includes(locale as SiteLocale) ? locale : "en") as SiteLocale;
  const mod = findModBySlug(slug);
  if (!mod) notFound();
  return <ModDetailClient initialLocale={resolved} mod={mod} localizedRoutePrefix />;
}
