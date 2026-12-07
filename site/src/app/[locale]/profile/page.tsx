import type { Metadata } from "next";
import { ProfileClient } from "@/components/ProfileClient";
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
    title: `${dict.profilePage.heading} — KAIROS`,
    description: dict.profilePage.sub,
  };
}

export default async function LocaleProfilePage({
  params,
}: {
  params: Promise<{ locale: string }>;
}) {
  const { locale } = await params;
  const resolved = (SUPPORTED_LOCALES.includes(locale as SiteLocale) ? locale : "en") as SiteLocale;
  return <ProfileClient initialLocale={resolved} localizedRoutePrefix />;
}
