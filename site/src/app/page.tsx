import { KairosLandingClient } from "@/components/KairosLandingClient";
import { loadAllDevlogs } from "@/lib/devlog";

export default function HomePage() {
  const devlogsByLocale = loadAllDevlogs();
  return <KairosLandingClient initialLocale="en" devlogsByLocale={devlogsByLocale} />;
}
