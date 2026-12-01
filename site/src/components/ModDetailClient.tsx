"use client";

import { useMemo, useState } from "react";
import type { ModCatalogEntry } from "@/lib/modsCatalog";
import { siteConfig } from "@/lib/siteConfig";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { SUPPORTED_LOCALES } from "@/locales/types";

interface ModDetailClientProps {
  initialLocale: SiteLocale;
  mod: ModCatalogEntry;
  localizedRoutePrefix?: boolean;
}

const LOCALE_LABELS: Record<SiteLocale, string> = {
  en: "EN",
  "pt-BR": "PT-BR",
  es: "ES",
};

export function ModDetailClient({
  initialLocale,
  mod,
  localizedRoutePrefix = false,
}: ModDetailClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const [copiedField, setCopiedField] = useState<string | null>(null);
  const dict = useMemo(() => getDictionary(locale), [locale]);
  const activeLocaleIndex = Math.max(0, SUPPORTED_LOCALES.indexOf(locale));

  const copyVal = async (field: string, val: string) => {
    try {
      await navigator.clipboard.writeText(val);
      setCopiedField(field);
      window.setTimeout(() => setCopiedField(null), 2000);
    } catch {
      setCopiedField(null);
    }
  };

  const hubHref = localizedRoutePrefix ? `/${locale}/mods/` : "/mods/";
  const homeHref = `/${locale}/`;

  return (
    <div className="min-h-screen bg-[#0B0C0E] text-[#F4F5F6]">
      <header className="sticky top-0 z-50 border-b border-[#252932] bg-[#0B0C0E]/95 backdrop-blur-xs">
        <div className="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-4 px-4 sm:px-6 py-3">
          <div className="flex items-center gap-4">
            <a
              href={homeHref}
              className="border border-[#FF4F17] bg-[#FF4F17]/10 px-2.5 py-1 font-mono text-xs font-bold tracking-[0.22em] text-[#F4F5F6]"
            >
              {siteConfig.project}
            </a>
            <a
              href={hubHref}
              className="font-mono text-xs uppercase tracking-[0.14em] text-[#FF4F17] hover:underline"
            >
              {dict.modHub.backToHub}
            </a>
          </div>

          <div className="relative grid grid-cols-3 border border-[#2A303C] bg-[#0D1016] p-0.5 font-mono text-[11px]">
            <div
              aria-hidden="true"
              className="pointer-events-none absolute top-0.5 bottom-0.5 left-0.5 w-[calc((100%-4px)/3)] bg-[#F3F1EC] transition-transform duration-200 ease-out"
              style={{ transform: `translateX(${activeLocaleIndex * 100}%)` }}
            />
            {SUPPORTED_LOCALES.map((loc) => (
              <button
                key={loc}
                type="button"
                onClick={() => setLocale(loc)}
                className={`relative z-10 px-2.5 py-1 uppercase tracking-[0.12em] ${
                  locale === loc ? "text-[#090A0D] font-bold" : "text-[#9AA3B2]"
                }`}
              >
                {LOCALE_LABELS[loc]}
              </button>
            ))}
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-5xl px-4 sm:px-6 py-12 space-y-6">
        <div className="border border-[#22262E] bg-[#0D1016] p-6 sm:p-8 space-y-5">
          <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-xs uppercase tracking-[0.14em]">
            <span
              className={`border px-2.5 py-1 ${
                mod.modType === "logic"
                  ? "border-[#FF3B1D] text-[#FF3B1D]"
                  : "border-[#00E5B3] text-[#00E5B3]"
              }`}
            >
              {mod.modType === "logic" ? dict.modHub.logicTag : dict.modHub.cosmeticTag}
            </span>
            <span className="text-[#9AA3B2]">
              {mod.id} // v{mod.version}
            </span>
          </div>

          <h1 className="text-3xl sm:text-4xl font-black tracking-tight uppercase">{mod.name}</h1>
          <p className="text-sm sm:text-base leading-relaxed text-[#B4BCCB]">
            {mod.summary[locale] ?? mod.summary.en}
          </p>

          <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 pt-2 font-mono text-xs">
            <div className="border border-[#1E2430] bg-[#090A0D] p-3">
              <div className="text-[10px] text-[#788296] uppercase">{dict.modHub.authorLabel}</div>
              <div className="mt-1 font-bold text-[#F3F1EC]">{mod.author}</div>
            </div>
            <div className="border border-[#1E2430] bg-[#090A0D] p-3">
              <div className="text-[10px] text-[#788296] uppercase">{dict.modHub.apiLabel}</div>
              <div className="mt-1 font-bold text-[#F3F1EC]">v{mod.modApi}</div>
            </div>
            <div className="border border-[#1E2430] bg-[#090A0D] p-3">
              <div className="text-[10px] text-[#788296] uppercase">{dict.modHub.trisLabel}</div>
              <div className="mt-1 font-bold text-[#F3F1EC]">
                {mod.maxGlbTriangles.toLocaleString()}
              </div>
            </div>
            <div className="border border-[#1E2430] bg-[#090A0D] p-3">
              <div className="text-[10px] text-[#788296] uppercase">{dict.modHub.sizeLabel}</div>
              <div className="mt-1 font-bold text-[#F3F1EC]">{mod.sizeLabel}</div>
            </div>
          </div>

          <div className="space-y-3 pt-2">
            <div>
              <div className="mb-1 font-mono text-[10px] uppercase tracking-[0.14em] text-[#788296]">
                {dict.modHub.logicHashLabel}
              </div>
              <div className="flex items-center justify-between gap-2 border border-[#1E2430] bg-[#090A0D] px-3 py-2 font-mono text-xs text-[#00E5B3]">
                <span className="break-all">{mod.blake3LogicHash}</span>
                <button
                  type="button"
                  onClick={() => copyVal("logic", mod.blake3LogicHash)}
                  className="shrink-0 border border-[#2A303C] px-2.5 py-1 text-[10px] uppercase text-[#F3F1EC] hover:border-[#00E5B3]"
                >
                  {copiedField === "logic" ? dict.modHub.copiedHash : dict.modHub.copyHash}
                </button>
              </div>
            </div>

            <div>
              <div className="mb-1 font-mono text-[10px] uppercase tracking-[0.14em] text-[#788296]">
                {dict.modHub.packageHashLabel}
              </div>
              <div className="flex items-center justify-between gap-2 border border-[#1E2430] bg-[#090A0D] px-3 py-2 font-mono text-xs text-[#9AA3B2]">
                <span className="break-all">{mod.packageBlake3Hash}</span>
                <button
                  type="button"
                  onClick={() => copyVal("pkg", mod.packageBlake3Hash)}
                  className="shrink-0 border border-[#2A303C] px-2.5 py-1 text-[10px] uppercase text-[#F3F1EC] hover:border-[#00E5B3]"
                >
                  {copiedField === "pkg" ? dict.modHub.copiedHash : dict.modHub.copyHash}
                </button>
              </div>
            </div>

            <div className="border border-[#1E2430] bg-[#090A0D] p-3 font-mono text-xs">
              <div className="mb-1 text-[10px] uppercase text-[#788296]">
                {dict.modHub.cliTitle}
              </div>
              <code className="text-[#F3F1EC]">
                validate-mod mods/{mod.id}.kpack --json
              </code>
            </div>
          </div>

          <div className="flex flex-wrap gap-3 pt-2">
            <a
              href={mod.launcherUri}
              className="border border-[#FF4F17] bg-[#FF4F17] px-5 py-2.5 font-mono text-xs font-bold uppercase tracking-[0.14em] text-[#0B0C0E] hover:bg-[#FF6938] transition-colors"
            >
              {dict.modHub.openInLauncher} ({mod.launcherUri})
            </a>
            <a
              href={mod.downloadUrl}
              download
              className="border border-[#252932] bg-[#121418] px-5 py-2.5 font-mono text-xs uppercase tracking-[0.14em] text-[#F4F5F6] hover:border-[#FF4F17] transition-colors"
            >
              {dict.modHub.downloadKpack}
            </a>
          </div>
        </div>
      </main>
    </div>
  );
}
