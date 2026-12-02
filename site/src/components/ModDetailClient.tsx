"use client";

import { useMemo, useState } from "react";
import type { ModCatalogEntry } from "@/lib/modsCatalog";
import { withBasePath } from "@/lib/basePath";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { SUPPORTED_LOCALES } from "@/locales/types";
import { ScrambleButton } from "./ScrambleButton";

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
  const hub = dict.modHub;

  const hubHref = withBasePath(
    localizedRoutePrefix || locale !== "en" ? `/${locale}/mods/` : "/mods/"
  );
  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);
  const isLogic = mod.modType === "logic";

  const copyValue = async (field: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedField(field);
      window.setTimeout(() => setCopiedField((cur) => (cur === field ? null : cur)), 1600);
    } catch {
      setCopiedField(null);
    }
  };

  return (
    <div className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      <header className="sticky top-0 z-40 border-b border-[#242832] bg-[#090A0C]/92 backdrop-blur-md">
        <div className="mx-auto flex max-w-[1280px] items-center justify-between gap-4 px-5 sm:px-8 py-3">
          <div className="flex items-center gap-4">
            <a href={homeHref} className="flex items-center gap-2.5">
              <span className="inline-block h-6 w-1.5 bg-[#FF4F17]" />
              <span className="font-display text-3xl leading-none tracking-[0.04em] text-[#F4F3EF]">
                KAIROS
              </span>
            </a>
            <a
              href={hubHref}
              className="border-l border-[#242832] pl-4 font-mono text-[10px] uppercase tracking-[0.16em] text-[#8A919E] hover:text-[#FF4F17]"
            >
              ← {hub.backToHub}
            </a>
          </div>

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
      </header>

      <main className="mx-auto max-w-[1280px] border-x border-[#242832]">
        <section className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-12">
          <div className="flex flex-wrap items-center gap-3 font-mono text-[11px] uppercase tracking-[0.16em]">
            <span className="text-[#8A919E]">
              {mod.id} // V{mod.version} // {mod.category}
            </span>
            <span
              className={`border px-2.5 py-0.5 ${
                isLogic
                  ? "border-[#FF4F17] bg-[#FF4F17]/12 text-[#FF4F17]"
                  : "border-[#18D26E] bg-[#18D26E]/10 text-[#18D26E]"
              }`}
            >
              {isLogic ? hub.logicTag : hub.cosmeticTag}
            </span>
          </div>

          <h1 className="mt-4 font-display text-[clamp(3.2rem,6vw,5.4rem)] uppercase leading-[0.88] text-[#F4F3EF]">
            {mod.name}
          </h1>

          <p className="mt-4 max-w-3xl text-base leading-relaxed text-[#A8AFBC]">
            {mod.summary[locale] ?? mod.summary.en}
          </p>

          <div className="mt-8 flex flex-wrap gap-3">
            <ScrambleButton
              label={mod.id === "base" ? hub.viewSourceRepo : hub.downloadKpack}
              href={withBasePath(mod.downloadUrl)}
              target={mod.downloadUrl.startsWith("http") ? "_blank" : undefined}
              rel={mod.downloadUrl.startsWith("http") ? "noreferrer" : undefined}
              variant="primary"
            />
            <ScrambleButton label={hub.openInLauncher} href={mod.launcherUri} />
            <ScrambleButton label={hub.backToHub} href={hubHref} />
          </div>
        </section>

        <section className="grid sm:grid-cols-2 lg:grid-cols-4 border-b border-[#242832] bg-[#090A0C] font-mono text-xs">
          <div className="border-r border-b lg:border-b-0 border-[#242832] p-5">
            <div className="text-[10px] uppercase tracking-[0.14em] text-[#8A919E]">
              {hub.authorLabel}
            </div>
            <div className="mt-1.5 text-[#F4F3EF] font-bold">{mod.author}</div>
          </div>
          <div className="border-r border-b lg:border-b-0 border-[#242832] p-5">
            <div className="text-[10px] uppercase tracking-[0.14em] text-[#8A919E]">
              {hub.apiLabel}
            </div>
            <div className="mt-1.5 text-[#F4F3EF] font-bold">v{mod.modApi}</div>
          </div>
          <div className="border-r border-b sm:border-b-0 border-[#242832] p-5">
            <div className="text-[10px] uppercase tracking-[0.14em] text-[#8A919E]">
              {hub.trisLabel}
            </div>
            <div className="mt-1.5 text-[#F4F3EF] font-bold tabular-nums">
              {mod.maxGlbTriangles}
            </div>
          </div>
          <div className="p-5">
            <div className="text-[10px] uppercase tracking-[0.14em] text-[#8A919E]">
              {hub.sizeLabel}
            </div>
            <div className="mt-1.5 text-[#F4F3EF] font-bold tabular-nums">{mod.sizeLabel}</div>
          </div>
        </section>

        <section className="grid lg:grid-cols-2 divide-y lg:divide-y-0 lg:divide-x divide-[#242832]">
          <div className="p-6 sm:p-8 space-y-4">
            <div className="font-mono text-[10px] uppercase tracking-[0.18em] text-[#FF4F17]">
              BLAKE3 VERIFICATION
            </div>

            <div className="border border-[#242832] bg-[#111318] p-4 space-y-2 font-mono text-xs">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[#8A919E]">{hub.logicHashLabel}</span>
                <button
                  type="button"
                  onClick={() => copyValue("logic", mod.blake3LogicHash)}
                  className="border border-[#242832] px-2 py-0.5 text-[10px] text-[#F4F3EF] hover:border-[#FF4F17] cursor-pointer"
                >
                  {copiedField === "logic" ? hub.copiedHash : hub.copyHash}
                </button>
              </div>
              <div className="text-[#F4F3EF] break-all">{mod.blake3LogicHash}</div>
            </div>

            <div className="border border-[#242832] bg-[#111318] p-4 space-y-2 font-mono text-xs">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[#8A919E]">{hub.packageHashLabel}</span>
                <button
                  type="button"
                  onClick={() => copyValue("pkg", mod.packageBlake3Hash)}
                  className="border border-[#242832] px-2 py-0.5 text-[10px] text-[#F4F3EF] hover:border-[#FF4F17] cursor-pointer"
                >
                  {copiedField === "pkg" ? hub.copiedHash : hub.copyHash}
                </button>
              </div>
              <div className="text-[#F4F3EF] break-all">{mod.packageBlake3Hash}</div>
            </div>
          </div>

          <div className="p-6 sm:p-8 space-y-4">
            <div className="font-mono text-[10px] uppercase tracking-[0.18em] text-[#FF4F17]">
              {hub.cliTitle}
            </div>
            <pre className="border border-[#242832] bg-[#111318] p-4 font-mono text-xs text-[#F4F3EF] overflow-x-auto">
{`kairos-app --mod-pack ${mod.id}.kpack
${mod.launcherUri}`}
            </pre>
            <div className="flex flex-wrap gap-1.5">
              {mod.tags.map((tag) => (
                <span
                  key={tag}
                  className="border border-[#242832] bg-[#111318] px-2.5 py-1 font-mono text-[10px] uppercase text-[#8A919E]"
                >
                  #{tag}
                </span>
              ))}
            </div>
          </div>
        </section>
      </main>
    </div>
  );
}
