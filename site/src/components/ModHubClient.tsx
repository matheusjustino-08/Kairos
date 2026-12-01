"use client";

import { useMemo, useState } from "react";
import type { ModCatalogEntry, ModCategory } from "@/lib/modsCatalog";
import { siteConfig } from "@/lib/siteConfig";
import { DICTIONARIES, getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { SUPPORTED_LOCALES } from "@/locales/types";

interface ModHubClientProps {
  initialLocale: SiteLocale;
  mods: ModCatalogEntry[];
  localizedRoutePrefix?: boolean;
}

const LOCALE_LABELS: Record<SiteLocale, string> = {
  en: "EN",
  "pt-BR": "PT-BR",
  es: "ES",
};

type CategoryFilter = "all" | ModCategory;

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
  const activeLocaleIndex = Math.max(0, SUPPORTED_LOCALES.indexOf(locale));

  const switchLocale = (next: SiteLocale) => {
    setLocale(next);
    const nextDict = DICTIONARIES[next] ?? DICTIONARIES.en;
    if (typeof document !== "undefined") {
      document.documentElement.lang = next;
      document.title = `${nextDict.nav.modHub} // ${siteConfig.project}`;
    }
    if (typeof window !== "undefined" && localizedRoutePrefix) {
      window.history.replaceState(null, "", `/${next}/mods/`);
    }
  };

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return mods.filter((m) => {
      if (category !== "all" && m.category !== category) {
        return false;
      }
      if (!q) return true;
      return (
        m.id.toLowerCase().includes(q) ||
        m.name.toLowerCase().includes(q) ||
        m.author.toLowerCase().includes(q) ||
        m.tags.some((t) => t.toLowerCase().includes(q))
      );
    });
  }, [mods, query, category]);

  const copyDigest = async (id: string, hash: string) => {
    try {
      await navigator.clipboard.writeText(hash);
      setCopiedId(id);
      window.setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 2000);
    } catch {
      setCopiedId(null);
    }
  };

  const detailBase = localizedRoutePrefix ? `/${locale}/mods` : "/mods";
  const homeHref = `/${locale}/`;

  const filterButtons: { id: CategoryFilter; label: string }[] = [
    { id: "all", label: dict.modHub.filterAll },
    { id: "fighter", label: dict.modHub.filterFighter },
    { id: "arena", label: dict.modHub.filterArena },
    { id: "bgm", label: dict.modHub.filterBgm },
    { id: "sfx_vfx", label: dict.modHub.filterSfxVfx },
    { id: "visual", label: dict.modHub.filterVisual },
    { id: "logic", label: dict.modHub.filterLogic },
    { id: "modpack", label: dict.modHub.filterModpack },
  ];

  return (
    <div className="min-h-screen bg-[#0B0C0E] text-[#F4F5F6]">
      <header className="sticky top-0 z-50 border-b border-[#252932] bg-[#0B0C0E]/95 backdrop-blur-xs">
        <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-4 px-4 sm:px-6 py-3">
          <div className="flex items-center gap-4">
            <a
              href={homeHref}
              className="border border-[#FF4F17] bg-[#FF4F17]/10 px-2.5 py-1 font-mono text-xs font-bold tracking-[0.22em] text-[#F4F5F6]"
            >
              {siteConfig.project}
            </a>
            <span className="font-mono text-xs uppercase tracking-[0.16em] text-[#FF4F17]">
              // {dict.nav.modHub}
            </span>
          </div>

          <div className="flex items-center gap-3">
            <a
              href={homeHref}
              className="border border-[#2A303C] px-3 py-1.5 font-mono text-[11px] uppercase tracking-[0.14em] text-[#9AA3B2] hover:border-[#F3F1EC] hover:text-[#F3F1EC] transition-colors"
            >
              {dict.modHub.backToHome}
            </a>
            <div
              role="group"
              aria-label={dict.nav.langSwitchAria}
              className="relative grid grid-cols-3 border border-[#2A303C] bg-[#0D1016] p-0.5 font-mono text-[11px]"
            >
              <div
                aria-hidden="true"
                className="pointer-events-none absolute top-0.5 bottom-0.5 left-0.5 w-[calc((100%-4px)/3)] bg-[#F3F1EC] transition-transform duration-200 ease-out"
                style={{ transform: `translateX(${activeLocaleIndex * 100}%)` }}
              />
              {SUPPORTED_LOCALES.map((loc) => (
                <button
                  key={loc}
                  type="button"
                  onClick={() => switchLocale(loc)}
                  className={`relative z-10 px-2.5 py-1 uppercase tracking-[0.12em] transition-colors ${
                    locale === loc ? "text-[#090A0D] font-bold" : "text-[#9AA3B2]"
                  }`}
                >
                  {LOCALE_LABELS[loc]}
                </button>
              ))}
            </div>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-7xl px-4 sm:px-6 py-12 space-y-8">
        <section className="border border-[#22262E] bg-[#0D1016] p-6 sm:p-8 space-y-4">
          <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#00E5B3]">
            {dict.modHub.badge}
          </p>
          <h1 className="text-3xl sm:text-5xl font-black tracking-tight uppercase">
            {dict.modHub.heading}
          </h1>
          <p className="max-w-3xl text-sm sm:text-base text-[#9AA3B2]">{dict.modHub.sub}</p>
          <p className="border-t border-[#1D222B] pt-3 font-mono text-[11px] text-[#788296]">
            {dict.modHub.r2StatusNote}
          </p>
        </section>

        <section className="flex flex-col md:flex-row gap-4 items-stretch md:items-center justify-between border border-[#22262E] bg-[#0B0D12] p-4">
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={dict.modHub.searchPlaceholder}
            className="w-full md:max-w-sm border border-[#2A303C] bg-[#090A0D] px-3 py-2 font-mono text-xs text-[#F3F1EC] placeholder:text-[#5B6475] focus:border-[#00E5B3] focus:outline-none"
          />

          <div className="flex flex-wrap gap-2">
            {filterButtons.map((btn) => {
              const active = category === btn.id;
              return (
                <button
                  key={btn.id}
                  type="button"
                  onClick={() => setCategory(btn.id)}
                  className={`border px-3 py-1.5 font-mono text-[11px] uppercase tracking-[0.14em] transition-colors ${
                    active
                      ? "border-[#FF4F17] bg-[#FF4F17] text-[#0B0C0E] font-bold"
                      : "border-[#252932] bg-[#0B0C0E] text-[#8C93A1] hover:border-[#F4F5F6] hover:text-[#F4F5F6]"
                  }`}
                >
                  {btn.label}
                </button>
              );
            })}
          </div>
        </section>

        {filtered.length === 0 ? (
          <div className="border border-[#22262E] bg-[#0D1016] p-12 text-center font-mono text-xs text-[#9AA3B2]">
            {dict.modHub.emptyResult}
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
            {filtered.map((mod) => {
              const isLogic = mod.modType === "logic";
              const isCopied = copiedId === mod.id;
              return (
                <article
                  key={mod.id}
                  className="flex flex-col justify-between border border-[#22262E] bg-[#0D1016] p-5 space-y-4 hover:border-[#3A4252] transition-colors"
                >
                  <div className="space-y-3">
                    <div className="flex items-center justify-between gap-2 font-mono text-[10px] uppercase tracking-[0.14em]">
                      <span
                        className={`border px-2 py-0.5 ${
                          isLogic
                            ? "border-[#FF4F17] text-[#FF4F17]"
                            : "border-[#8C93A1] text-[#F4F5F6]"
                        }`}
                      >
                        {isLogic ? dict.modHub.logicTag : dict.modHub.cosmeticTag}
                      </span>
                      <span className="text-[#8C93A1]">
                        v{mod.version} · {mod.sizeLabel}
                      </span>
                    </div>

                    <h2 className="text-lg font-bold tracking-tight text-[#F4F5F6]">
                      {mod.name}
                    </h2>
                    <p className="text-xs leading-relaxed text-[#8C93A1]">
                      {mod.summary[locale] ?? mod.summary.en}
                    </p>
                  </div>

                  <div className="space-y-3 border-t border-[#252932] pt-3">
                    <div className="space-y-1">
                      <div className="flex items-center justify-between font-mono text-[10px] text-[#8C93A1]">
                        <span>{dict.modHub.logicHashLabel}</span>
                        <span>API v{mod.modApi}</span>
                      </div>
                      <div className="flex items-center justify-between gap-2 border border-[#252932] bg-[#0B0C0E] px-2.5 py-1.5 font-mono text-[11px] text-[#F4F5F6]">
                        <span className="truncate">{mod.blake3LogicHash}</span>
                        <button
                          type="button"
                          onClick={() => copyDigest(mod.id, mod.blake3LogicHash)}
                          className="shrink-0 border border-[#252932] px-2 py-0.5 text-[10px] uppercase text-[#F4F5F6] hover:border-[#FF4F17]"
                        >
                          {isCopied ? dict.modHub.copiedHash : dict.modHub.copyHash}
                        </button>
                      </div>
                    </div>

                    <div className="grid grid-cols-2 gap-2 pt-1">
                      <a
                        href={mod.launcherUri}
                        className="border border-[#FF4F17] bg-[#FF4F17] px-3 py-2 text-center font-mono text-[11px] font-bold uppercase tracking-[0.1em] text-[#0B0C0E] hover:bg-[#FF6938] transition-colors"
                      >
                        {dict.modHub.openInLauncher}
                      </a>
                      <a
                        href={`${detailBase}/${mod.slug}/`}
                        className="border border-[#252932] bg-[#121418] px-3 py-2 text-center font-mono text-[11px] uppercase tracking-[0.1em] text-[#F4F5F6] hover:border-[#FF4F17] transition-colors"
                      >
                        {dict.modHub.inspectMod}
                      </a>
                    </div>
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </main>
    </div>
  );
}
