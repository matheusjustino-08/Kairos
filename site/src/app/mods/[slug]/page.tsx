import { notFound } from "next/navigation";
import { ModDetailClient } from "@/components/ModDetailClient";
import { findModBySlug, loadModsCatalog } from "@/lib/modsCatalog";

export function generateStaticParams() {
  return loadModsCatalog().mods.map((m) => ({ slug: m.slug }));
}

export default async function ModDetailPage({
  params,
}: {
  params: Promise<{ slug: string }>;
}) {
  const { slug } = await params;
  const mod = findModBySlug(slug);
  if (!mod) notFound();
  return <ModDetailClient initialLocale="en" mod={mod} />;
}
