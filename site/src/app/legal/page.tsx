import type { Metadata } from "next";
import { LegalClient } from "@/components/LegalClient";
import { en } from "@/locales/en";

export const metadata: Metadata = {
  title: `${en.legalPage.heading} — KAIROS`,
  description: en.legalPage.sub,
};

export default function LegalPage() {
  return <LegalClient initialLocale="en" />;
}
