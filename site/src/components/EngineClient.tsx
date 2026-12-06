"use client";

import { useMemo, useState } from "react";
import { siteConfig } from "@/lib/siteConfig";
import { withBasePath } from "@/lib/basePath";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { ArenaTelemetryHero } from "./ArenaTelemetryHero";
import { SiteHeader } from "./SiteHeader";
import { SiteFooter } from "./SiteFooter";

interface EngineClientProps {
  initialLocale: SiteLocale;
  localizedRoutePrefix?: boolean;
}

export function EngineClient({
  initialLocale,
  localizedRoutePrefix = false,
}: EngineClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const dict = useMemo(() => getDictionary(locale), [locale]);
  const ep = dict.enginePage;
  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);

  return (
    <div className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      <SiteHeader
        dict={dict}
        locale={locale}
        onLocaleChange={setLocale}
        localizedPrefix={localizedRoutePrefix}
        rightBadge={ep.badge}
      />

      <main className="mx-auto max-w-[1440px] border-x border-[#242832]">
        <section className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-14">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
              {ep.badge}
            </p>
            <a
              href={homeHref}
              className="font-mono text-xs uppercase tracking-[0.16em] text-[#8A919E] hover:text-[#FF4F17]"
            >
              ← {ep.backHome}
            </a>
          </div>
          <h1 className="mt-4 font-display text-4xl sm:text-6xl uppercase leading-[0.94] text-[#F4F3EF] max-w-4xl">
            {ep.heading}
          </h1>
          <p className="mt-4 max-w-2xl text-sm sm:text-base text-[#8A919E]">{ep.sub}</p>
        </section>

        {/* Interactive Fixed-Point Frame Data Telemetry */}
        <section className="border-b border-[#242832] px-5 sm:px-10 py-12">
          <ArenaTelemetryHero labels={dict.arenaLab} />
        </section>

        {/* Four Inviolable Engineering Laws */}
        <section className="border-b border-[#242832] px-5 sm:px-10 py-14">
          <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17] mb-2">
            {dict.manifesto.index} // DETERMINISTIC LAWS
          </p>
          <h2 className="font-display text-3xl sm:text-5xl uppercase text-[#F4F3EF]">
            {dict.manifesto.heading}
          </h2>
          <p className="mt-2 max-w-2xl text-sm text-[#8A919E]">{dict.manifesto.sub}</p>

          <div className="mt-8 grid gap-5 md:grid-cols-2">
            {dict.manifesto.cards.map((card) => (
              <article key={card.code} className="border border-[#242832] bg-[#111318] p-6">
                <p className="font-mono text-[10px] uppercase tracking-[0.18em] text-[#FF4F17]">
                  {card.code}
                </p>
                <h3 className="mt-2 font-display text-2xl uppercase text-[#F4F3EF]">
                  {card.title}
                </h3>
                <p className="mt-2.5 text-sm leading-relaxed text-[#8A919E]">{card.body}</p>
              </article>
            ))}
          </div>

          <div className="mt-8 border border-[#242832] bg-[#111318] p-6">
            <h3 className="font-mono text-xs uppercase tracking-[0.16em] text-[#F4F3EF]">
              {dict.manifesto.licenseTitle}
            </h3>
            <p className="mt-2 text-sm text-[#8A919E]">{dict.manifesto.licenseBody}</p>
            <div className="mt-4 flex flex-wrap gap-2">
              {dict.manifesto.licenseTags.map((tag) => (
                <span
                  key={tag}
                  className="border border-[#242832] bg-[#090A0C] px-2.5 py-1 font-mono text-[10px] uppercase tracking-[0.14em] text-[#F4F3EF]"
                >
                  {tag}
                </span>
              ))}
            </div>
          </div>
        </section>

        {/* 7-Crate Architecture Matrix */}
        <section className="border-b border-[#242832] px-5 sm:px-10 py-14">
          <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17] mb-2">
            {dict.architecture.index} // WORKSPACE DAG
          </p>
          <h2 className="font-display text-3xl sm:text-5xl uppercase text-[#F4F3EF]">
            {dict.architecture.heading}
          </h2>
          <p className="mt-2 max-w-2xl text-sm text-[#8A919E]">{dict.architecture.sub}</p>

          <div className="mt-8 overflow-x-auto border border-[#242832] bg-[#111318]">
            <table className="w-full text-left font-mono text-xs">
              <thead>
                <tr className="border-b border-[#242832] bg-[#090A0C] text-[10px] uppercase tracking-[0.16em] text-[#8A919E]">
                  <th className="px-4 py-3">{dict.architecture.colCrate}</th>
                  <th className="px-4 py-3">{dict.architecture.colRole}</th>
                  <th className="px-4 py-3">{dict.architecture.colTech}</th>
                  <th className="px-4 py-3">{dict.architecture.colStatus}</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[#242832]">
                {dict.architecture.crates.map((crate) => (
                  <tr key={crate.name} className="hover:bg-[#171A21] transition-colors">
                    <td className="px-4 py-3.5 font-bold text-[#FF4F17]">{crate.name}</td>
                    <td className="px-4 py-3.5 font-sans text-[#F4F3EF]">{crate.role}</td>
                    <td className="px-4 py-3.5 text-[#8A919E]">{crate.tech}</td>
                    <td className="px-4 py-3.5 text-[#18D26E]">{crate.status}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        {/* Zero-Cost Infra Links */}
        <section className="px-5 sm:px-10 py-14">
          <h2 className="font-display text-3xl sm:text-4xl uppercase text-[#F4F3EF]">
            {dict.infrastructure.heading}
          </h2>
          <p className="mt-2 max-w-2xl text-sm text-[#8A919E]">{dict.infrastructure.sub}</p>
          <div className="mt-8 grid gap-5 sm:grid-cols-2 lg:grid-cols-4">
            {dict.infrastructure.cards.map((card) => (
              <div key={card.code} className="border border-[#242832] bg-[#111318] p-5 flex flex-col justify-between">
                <div>
                  <p className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#FF4F17]">
                    {card.code}
                  </p>
                  <h3 className="mt-2 font-display text-xl uppercase text-[#F4F3EF]">{card.title}</h3>
                  <p className="mt-2 text-xs leading-relaxed text-[#8A919E]">{card.desc}</p>
                </div>
                <a
                  href={siteConfig[card.hrefKey]}
                  target="_blank"
                  rel="noreferrer"
                  className="mt-5 inline-block border border-[#242832] bg-[#090A0C] px-3 py-2 text-center font-mono text-[11px] uppercase tracking-[0.14em] text-[#F4F3EF] hover:border-[#FF4F17] hover:text-[#FF4F17]"
                >
                  {card.cta} →
                </a>
              </div>
            ))}
          </div>
        </section>
      </main>

      <SiteFooter dict={dict} locale={locale} localizedPrefix={localizedRoutePrefix} />
    </div>
  );
}
