import type { Metadata } from "next";
import { FeedbackClient } from "@/components/FeedbackClient";
import { en } from "@/locales/en";

export const metadata: Metadata = {
  title: `${en.feedbackPage.heading} — KAIROS`,
  description: en.feedbackPage.sub,
};

export default function FeedbackPage() {
  return <FeedbackClient initialLocale="en" />;
}
