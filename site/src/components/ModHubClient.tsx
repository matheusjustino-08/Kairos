"use client";

import { useMemo, useState } from "react";
import type { ModCatalogEntry, ModCategory } from "@/lib/modsCatalog";
import { siteConfig } from "@/lib/siteConfig";
import { withBasePath } from "@/lib/basePath";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { SUPPORTED_LOCALES } from "@/locales/types";
import { ScrambleButton } from "./ScrambleButton";

interface ModHubClientProps {
  initialLocale: SiteLocale;
  mods: ModCatalogEntry[];
  localizedRoutePrefix?: boolean;
}

type CategoryFilter = "all" | ModCategory;

const LOCALE_LABELS: Record<SiteLocale, string> = {
  en: "EN",
  "pt-BR": "PT-BR",
  es: "ES",
};

export function ModHubClient({
  initialLocale,
  mods,
  localizedRoutePrefix = false,
}: ModHubClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const [query, setQuery] = useState<string>("");
  const [category, setCategory] = useState<CategoryFilter>("all");
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const dict = useMemo(() => getDictionary(locale), [locale]);
  const hub = dict.modHub;

  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);
  const detailHref = (slug: string) =>
    withBasePath(
      localizedRoutePrefix || locale !== "en" ? `/${locale}/mods/${slug}/` : `/mods/${slug}/`
    );

  const categories: { id: CategoryFilter; label: string }[] = [
    { id: "all", label: hub.filterAll },
    { id: "fighter", label: hub.filterFighter },
    { id: "arena", label: hub.filterArena },
    { id: "visual", label: hub.filterVisual },
    { id: "bgm", label: hub.filterBgm },
    { id: "sfx_vfx", label: hub.filterSfxVfx },
    { id: "logic", label: hub.filterLogic },
    { id: "modpack", label: hub.filterModpack },
  ];

  const filteredMods = useMemo(() => {
    const q = query.trim().toLowerCase();
    return mods.filter((entry) => {
      if (category !== "all" && entry.category !== category) return false;
      if (!q) return true;
      const summary = (entry.summary[locale] ?? entry.summary.en ?? "").toLowerCase();
      return (
        entry.name.toLowerCase().includes(q) ||
        entry.id.toLowerCase().includes(q) ||
        entry.author.toLowerCase().includes(q) ||
        entry.tags.some((t) => t.toLowerCase().includes(q)) ||
        summary.includes(q)
      );
    });
  }, [mods, category, query, locale]);

  const handleCopyHash = async (entry: ModCatalogEntry) => {
    try {
      await navigator.clipboard.writeText(entry.blake3LogicHash);
      setCopiedId(entry.id);
      window.setTimeout(() => setCopiedId((cur) => (cur === entry.id ? null : cur)), 1600);
    } catch {
      setCopiedId(null);
    }
  };

  return (
    <div className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      <header className="sticky top-0 z-40 border-b border-[#242832] bg-[#090A0C]/92 backdrop-blur-md">
        <div className="mx-auto flex max-w-[1440px] items-center justify-between gap-4 px-5 sm:px-8 py-3">
          <div className="flex items-center gap-4">
            <a href={homeHref} className="flex items-center gap-2.5 group">
              <span className="inline-block h-6 w-1.5 bg-[#FF4F17]" />
              <span className="font-display text-3xl leading-none tracking-[0.04em] text-[#F4F3EF]">
                KAIROS
              </span>
            </a>
            <span className="border-l border-[#242832] pl-4 font-mono text-[10px] uppercase tracking-[0.2em] text-[#FF4F17]">
              {hub.badge}
            </span>
          </div>

          <div className="flex items-center gap-4">
            <a
              href={homeHref}
              className="hidden sm:inline-block font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E] hover:text-[#F4F3EF]"
            >
              {hub.backToHome}
            </a>
            <div className="inline-flex border border-[#242832] bg-[#111318] p-0.5 font-mono text-[10px]">
              {SUPPORTED_LOCALES.map((loc) => {
                const active = loc === locale;
                return (
                  <button
                    key={loc}
                    type="button"
                    onClick={() => setLocale(loc)}
                    className={`px-2.5 py-1 uppercase tracking-[0.12em] cursor-pointer transition-colors ${
                      active
                        ? "bg-[#FF4F17] font-bold text-[#090A0C]"
                        : "text-[#8A919E] hover:text-[#F4F3EF]"
                    }`}
                  >
                    {LOCALE_LABELS[loc]}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-[1440px] border-x border-[#242832]">
        {/* Editorial Masthead */}
        <section className="relative overflow-hidden border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-12">
          <div
            className="pointer-events-none select-none absolute right-6 top-2 font-display text-[8rem] leading-none text-[#171A21]"
            aria-hidden="true"
          >
            VFS
          </div>
          <div className="relative z-10 grid lg:grid-cols-12 gap-6 items-end">
            <div className="lg:col-span-8">
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {hub.badge} // {mods.length} PACKAGES
              </div>
              <h1 className="mt-2 font-display text-[clamp(3.2rem,6vw,5.6rem)] uppercase leading-[0.88] text-[#F4F3EF]">
                {hub.heading}
              </h1>
              <p className="mt-4 max-w-2xl text-sm sm:text-base text-[#A8AFBC]">{hub.sub}</p>
            </div>
            <div className="lg:col-span-4 border border-[#242832] bg-[#090A0C] p-4 font-mono text-[11px] text-[#8A919E]">
              <div className="text-[#FF4F17] uppercase tracking-[0.14em] font-bold">R2 / VFS</div>
              <div className="mt-1.5 leading-relaxed">{hub.r2StatusNote}</div>
            </div>
          </div>
        </section>

        {/* Search + Filter Switchboard */}
        <section className="border-b border-[#242832] bg-[#090A0C] px-5 sm:px-10 py-6 space-y-4">
          <div className="flex flex-col md:flex-row gap-4 items-stretch md:items-center justify-between">
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={hub.searchPlaceholder}
              className="w-full md:max-w-md border border-[#242832] bg-[#111318] px-4 py-2.5 font-mono text-xs text-[#F4F3EF] placeholder:text-[#8A919E] focus:border-[#FF4F17] focus:outline-none"
            />
            <div className="font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E]">
              {filteredMods.length} / {mods.length} // {siteConfig.project}
            </div>
          </div>

          <div className="flex flex-wrap gap-1.5">
            {categories.map((cat) => {
              const active = category === cat.id;
              return (
                <button
                  key={cat.id}
                  type="button"
                  onClick={() => setCategory(cat.id)}
                  className={`border px-3 py-1.5 font-mono text-[10px] uppercase tracking-[0.14em] cursor-pointer transition-colors ${
                    active
                      ? "border-[#FF4F17] bg-[#FF4F17] font-bold text-[#090A0C]"
                      : "border-[#242832] bg-[#111318] text-[#8A919E] hover:border-[#3A4152] hover:text-[#F4F3EF]"
                  }`}
                >
                  {cat.label}
                </button>
              );
            })}
          </div>
        </section>

        {/* Catalog Grid */}
        <section className="px-5 sm:px-10 py-10">
          {filteredMods.length === 0 ? (
            <div className="border border-[#242832] bg-[#111318] p-10 text-center font-mono text-xs text-[#8A919E]">
              {hub.emptyResult}
            </div>
          ) : (
            <div className="grid gap-5 md:grid-cols-2">
              {filteredMods.map((entry, idx) => {
                const isLogic = entry.modType === "logic";
                const copied = copiedId === entry.id;
                return (
                  <article
                    key={entry.id}
                    className="border border-[#242832] bg-[#111318] p-6 flex flex-col justify-between gap-6 hover:border-[#3A4152] transition-colors"
                  >
                    <div>
                      <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-[10px] uppercase tracking-[0.14em]">
                        <span className="text-[#8A919E]">
                          0{idx + 1} // {entry.category} // V{entry.version}
                        </span>
                        <span
                          className={`border px-2 py-0.5 ${
                            isLogic
                              ? "border-[#FF4F17] bg-[#FF4F17]/12 text-[#FF4F17]"
                              : "border-[#18D26E] bg-[#18D26E]/10 text-[#18D26E]"
                          }`}
                        >
                          {isLogic ? hub.logicTag : hub.cosmeticTag}
                        </span>
                      </div>

                      <div className="mt-4 flex items-baseline justify-between gap-3">
                        <h2 className="font-display text-4xl uppercase leading-[0.9] text-[#F4F3EF]">
                          {entry.name}
                        </h2>
                        <span className="font-mono text-[11px] text-[#8A919E]">
                          {entry.sizeLabel}
                        </span>
                      </div>

                      <p className="mt-3 text-sm leading-relaxed text-[#A8AFBC]">
                        {entry.summary[locale] ?? entry.summary.en}
                      </p>

                      <div className="mt-4 flex flex-wrap gap-1.5">
                        {entry.tags.map((tag) => (
                          <span
                            key={tag}
                            className="border border-[#242832] bg-[#090A0C] px-2 py-0.5 font-mono text-[10px] uppercase text-[#8A919E]"
                          >
                            #{tag}
                          </span>
                        ))}
                      </div>
                    </div>

                    <div className="space-y-4">
                      <div className="grid grid-cols-3 gap-2 border-t border-[#242832] pt-4 font-mono text-[10px]">
                        <div>
                          <div className="text-[#8A919E] uppercase">{hub.authorLabel}</div>
                          <div className="text-[#F4F3EF] truncate">{entry.author}</div>
                        </div>
                        <div>
                          <div className="text-[#8A919E] uppercase">{hub.apiLabel}</div>
                          <div className="text-[#F4F3EF]">API {entry.modApi}</div>
                        </div>
                        <div>
                          <div className="text-[#8A919E] uppercase">{hub.trisLabel}</div>
                          <div className="text-[#F4F3EF] tabular-nums">{entry.maxGlbTriangles}</div>
                        </div>
                      </div>

                      <div className="flex items-center justify-between gap-2 border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-[10px]">
                        <span className="text-[#8A919E] truncate">
                          {hub.logicHashLabel}:{" "}
                          <strong className="text-[#F4F3EF]">
                            {entry.blake3LogicHash.slice(0, 18)}…
                          </strong>
                        </span>
                        <button
                          type="button"
                          onClick={() => handleCopyHash(entry)}
                          className={`shrink-0 border px-2 py-0.5 uppercase cursor-pointer transition-colors ${
                            copied
                              ? "border-[#18D26E] text-[#18D26E]"
                              : "border-[#242832] text-[#8A919E] hover:text-[#F4F3EF]"
                          }`}
                        >
                          {copied ? hub.copiedHash : hub.copyHash}
                        </button>
                      </div>

                      <div className="flex flex-wrap gap-2">
                        <ScrambleButton
                          label={entry.id === "base" ? hub.viewSourceRepo : hub.downloadKpack}
                          href={withBasePath(entry.downloadUrl)}
                          target={entry.downloadUrl.startsWith("http") ? "_blank" : undefined}
                          rel={entry.downloadUrl.startsWith("http") ? "noreferrer" : undefined}
                          variant="primary"
                        />
                        <ScrambleButton
                          label={hub.openInLauncher}
                          href={entry.launcherUri}
                        />
                        <ScrambleButton
                          label={hub.inspectMod}
                          href={detailHref(entry.slug)}
                        />
                      </div>
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </section>
      </main>
    </div>
  );
}
