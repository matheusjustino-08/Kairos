import type { Metadata } from "next";
import { LegalClient } from "@/components/LegalClient";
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
    title: `${dict.legalPage.heading} — KAIROS`,
    description: dict.legalPage.sub,
  };
}

export default async function LocaleLegalPage({
  params,
}: {
  params: Promise<{ locale: string }>;
}) {
  const { locale } = await params;
  const resolved = (SUPPORTED_LOCALES.includes(locale as SiteLocale) ? locale : "en") as SiteLocale;
  return <LegalClient initialLocale={resolved} localizedRoutePrefix />;
}
