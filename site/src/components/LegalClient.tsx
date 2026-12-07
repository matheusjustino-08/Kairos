"use client";

import { useMemo, useState } from "react";
import { withBasePath } from "@/lib/basePath";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { SiteFooter } from "./SiteFooter";
import { SiteHeader } from "./SiteHeader";

interface LegalClientProps {
  initialLocale: SiteLocale;
  localizedRoutePrefix?: boolean;
}

export function LegalClient({
  initialLocale,
  localizedRoutePrefix = false,
}: LegalClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const dict = useMemo(() => getDictionary(locale), [locale]);
  const lg = dict.legalPage;
  const prefix = localizedRoutePrefix || locale !== "en" ? `/${locale}` : "";
  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);
  const modsHref = withBasePath(`${prefix}/mods/`);

  return (
    <div className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      <SiteHeader
        dict={dict}
        locale={locale}
        onLocaleChange={setLocale}
        localizedPrefix={localizedRoutePrefix}
      />

      <main className="mx-auto max-w-[1440px] border-x border-[#242832]">
        <section className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-12">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <span className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
              {lg.badge}
            </span>
            <a
              href={homeHref}
              className="font-mono text-xs uppercase tracking-[0.14em] text-[#8A919E] hover:text-[#FF4F17]"
            >
              ← {lg.backHome}
            </a>
          </div>
          <h1 className="mt-3 font-display text-[clamp(2.2rem,5vw,4.5rem)] uppercase leading-[0.92] text-[#F4F3EF]">
            {lg.heading}
          </h1>
          <p className="mt-3 max-w-2xl text-sm sm:text-base text-[#A8AFBC]">{lg.sub}</p>
        </section>

        <section className="grid grid-cols-1 lg:grid-cols-2 divide-y lg:divide-y-0 lg:divide-x divide-[#242832] border-b border-[#242832]">
          <div className="min-w-0 p-6 sm:p-10 space-y-4">
            <h2 className="font-display text-3xl uppercase text-[#F4F3EF]">{lg.sourceTitle}</h2>
            <p className="text-sm leading-relaxed text-[#A8AFBC]">{lg.sourceBody}</p>
            <p className="border border-[#242832] bg-[#111318] p-4 text-sm leading-relaxed text-[#F4F3EF]">
              {lg.sourceSdkBody}
            </p>
          </div>

          <div className="min-w-0 p-6 sm:p-10 space-y-4 bg-[#0B0C0F]">
            <h2 className="font-display text-3xl uppercase text-[#F4F3EF]">{lg.moddingTitle}</h2>
            <ul className="space-y-2.5 text-sm leading-relaxed text-[#A8AFBC]">
              {lg.moddingRules.map((rule) => (
                <li
                  key={rule}
                  className="border border-[#242832] bg-[#111318] px-4 py-3 text-[#F4F3EF]"
                >
                  {rule}
                </li>
              ))}
            </ul>
            <p className="text-xs text-[#8A919E]">{lg.dmcaNote}</p>
            <a
              href={modsHref}
              className="inline-block border border-[#FF4F17] px-4 py-2 font-mono text-xs uppercase text-[#FF4F17] hover:bg-[#FF4F17] hover:text-[#090A0C] transition-colors"
            >
              {lg.reportModLink}
            </a>
          </div>
        </section>

        <section className="border-b border-[#242832] p-6 sm:p-10 space-y-5">
          <div>
            <h2 className="font-display text-3xl uppercase text-[#F4F3EF]">{lg.creditsTitle}</h2>
            <p className="mt-2 text-sm text-[#8A919E]">{lg.creditsBody}</p>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
            {lg.creditsItems.map((item) => (
              <div
                key={item.name}
                className="min-w-0 border border-[#242832] bg-[#111318] p-5 space-y-2"
              >
                <span className="inline-block border border-[#FF4F17] px-2 py-0.5 font-mono text-[10px] uppercase text-[#FF4F17]">
                  {item.license}
                </span>
                <h3 className="font-display text-xl uppercase text-[#F4F3EF]">{item.name}</h3>
                <p className="text-xs leading-relaxed text-[#8A919E]">{item.note}</p>
              </div>
            ))}
          </div>
        </section>

        <section className="p-6 sm:p-10 bg-[#111318] space-y-4">
          <h2 className="font-display text-3xl uppercase text-[#F4F3EF]">{lg.privacyTitle}</h2>
          <p className="max-w-3xl text-sm leading-relaxed text-[#A8AFBC]">{lg.privacyBody}</p>
          <ul className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {lg.privacyPoints.map((pt) => (
              <li
                key={pt}
                className="min-w-0 border border-[#242832] bg-[#090A0C] p-4 text-xs leading-relaxed text-[#F4F3EF]"
              >
                {pt}
              </li>
            ))}
          </ul>
        </section>
      </main>

      <SiteFooter dict={dict} locale={locale} localizedPrefix={localizedRoutePrefix} />
    </div>
  );
}
