import type { Metadata } from "next";
import { DownloadClient } from "@/components/DownloadClient";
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
    title: `${dict.downloadPage.heading} // KAIROS`,
    description: dict.downloadPage.sub,
  };
}

export default async function LocaleDownloadPage({
  params,
}: {
  params: Promise<{ locale: string }>;
}) {
  const { locale } = await params;
  const resolved = (SUPPORTED_LOCALES.includes(locale as SiteLocale) ? locale : "en") as SiteLocale;
  return <DownloadClient initialLocale={resolved} localizedRoutePrefix />;
}
