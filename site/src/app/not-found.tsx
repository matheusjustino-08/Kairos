"use client";

import { useMemo, useState } from "react";
import { withBasePath } from "@/lib/basePath";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { SiteFooter } from "@/components/SiteFooter";
import { SiteHeader } from "@/components/SiteHeader";

export default function NotFoundPage() {
  const [locale, setLocale] = useState<SiteLocale>("en");
  const dict = useMemo(() => getDictionary(locale), [locale]);
  const nf = dict.notFoundPage;
  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);
  const downloadHref = withBasePath(locale === "en" ? "/download/" : `/${locale}/download/`);

  return (
    <div className="min-h-screen bg-[#090A0C] text-[#F4F3EF] flex flex-col justify-between">
      <SiteHeader dict={dict} locale={locale} onLocaleChange={setLocale} />

      <main className="mx-auto w-full max-w-[1440px] flex-1 border-x border-[#242832] flex items-center justify-center px-5 py-20">
        <div className="max-w-xl w-full border border-[#242832] bg-[#111318] p-8 sm:p-12 text-center space-y-5">
          <div className="inline-block border border-[#FF4F17] bg-[#FF4F17]/10 px-3 py-1 font-mono text-[11px] uppercase tracking-[0.18em] text-[#FF4F17]">
            {nf.badge}
          </div>
          <h1 className="font-display text-[clamp(2.8rem,6vw,5rem)] uppercase leading-[0.9] text-[#F4F3EF]">
            {nf.heading}
          </h1>
          <p className="text-sm sm:text-base text-[#A8AFBC] leading-relaxed">{nf.body}</p>
          <div className="flex flex-wrap items-center justify-center gap-3 pt-2">
            <a
              href={homeHref}
              className="border border-[#FF4F17] bg-[#FF4F17] px-6 py-3 font-mono text-xs font-bold uppercase tracking-[0.14em] text-[#090A0C] hover:bg-[#F4F3EF] transition-colors"
            >
              {nf.homeBtn}
            </a>
            <a
              href={downloadHref}
              className="border border-[#242832] bg-[#090A0C] px-6 py-3 font-mono text-xs uppercase tracking-[0.14em] text-[#F4F3EF] hover:border-[#FF4F17] transition-colors"
            >
              {nf.downloadBtn}
            </a>
          </div>
        </div>
      </main>

      <SiteFooter dict={dict} locale={locale} />
    </div>
  );
}
