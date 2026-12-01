import type { Metadata } from "next";
import { ModHubClient } from "@/components/ModHubClient";
import { loadModsCatalog } from "@/lib/modsCatalog";

export const metadata: Metadata = {
  title: "KAIROS // Mod Hub",
  description: "BLAKE3-verified modpacks, fighters, arenas, and cosmetic layers for KAIROS.",
};

export default function ModsPage() {
  const catalog = loadModsCatalog();
  return <ModHubClient initialLocale="en" mods={catalog.mods} />;
}
