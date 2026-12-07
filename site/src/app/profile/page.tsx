import type { Metadata } from "next";
import { ProfileClient } from "@/components/ProfileClient";
import { en } from "@/locales/en";

export const metadata: Metadata = {
  title: `${en.profilePage.heading} — KAIROS`,
  description: en.profilePage.sub,
};

export default function ProfilePage() {
  return <ProfileClient initialLocale="en" />;
}
