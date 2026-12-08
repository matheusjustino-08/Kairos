"use client";

import { isExternalUrlConfigured, siteConfig } from "@/lib/siteConfig";
import { withBasePath } from "@/lib/basePath";
import type { SiteDictionary, SiteLocale } from "@/locales/types";

interface SiteFooterProps {
  dict: SiteDictionary;
  locale: SiteLocale;
  localizedPrefix?: boolean;
}

export function SiteFooter({ dict, locale, localizedPrefix = false }: SiteFooterProps) {
  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);
  const downloadHref = withBasePath(
    localizedPrefix || locale !== "en" ? `/${locale}/download/` : "/download/"
  );
  const modsHref = withBasePath(
    localizedPrefix || locale !== "en" ? `/${locale}/mods/` : "/mods/"
  );
  const engineHref = withBasePath(
    localizedPrefix || locale !== "en" ? `/${locale}/engine/` : "/engine/"
  );
  const feedbackHref = withBasePath(
    localizedPrefix || locale !== "en" ? `/${locale}/feedback/` : "/feedback/"
  );
  const profileHref = withBasePath(
    localizedPrefix || locale !== "en" ? `/${locale}/profile/` : "/profile/"
  );
  const legalHref = withBasePath(
    localizedPrefix || locale !== "en" ? `/${locale}/legal/` : "/legal/"
  );
  const insightsHref = withBasePath(
    localizedPrefix || locale !== "en" ? `/${locale}/insights/` : "/insights/"
  );

  return (
    <footer className="border-t border-[#242832] bg-[#0B0D11]">
      <div className="mx-auto max-w-[1440px] border-x border-[#242832] px-5 sm:px-8 py-12">
        <div className="grid gap-8 sm:grid-cols-2 lg:grid-cols-4 border-b border-[#242832] pb-10">
          <div>
            <p className="font-mono text-[10px] uppercase tracking-[0.2em] text-[#FF4F17] mb-3">
              {dict.footer.colPlay}
            </p>
            <ul className="space-y-2 font-mono text-xs text-[#8A919E]">
              <li>
                <a href={downloadHref} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkDownload}
                </a>
              </li>
              <li>
                <a href={`${homeHref}#fighters`} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkRoster}
                </a>
              </li>
              <li>
                <a href={`${homeHref}#online`} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkTournaments}
                </a>
              </li>
              <li>
                <a href={profileHref} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkProfile}
                </a>
              </li>
            </ul>
          </div>

          <div>
            <p className="font-mono text-[10px] uppercase tracking-[0.2em] text-[#FF4F17] mb-3">
              {dict.footer.colMods}
            </p>
            <ul className="space-y-2 font-mono text-xs text-[#8A919E]">
              <li>
                <a href={modsHref} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkModHub}
                </a>
              </li>
              <li>
                <a href={downloadHref} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkModStudio}
                </a>
              </li>
              <li>
                <a href={`${modsHref}#submit`} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkSubmitMod}
                </a>
              </li>
            </ul>
          </div>

          <div>
            <p className="font-mono text-[10px] uppercase tracking-[0.2em] text-[#FF4F17] mb-3">
              {dict.footer.colCommunity}
            </p>
            <ul className="space-y-2 font-mono text-xs text-[#8A919E]">
              {isExternalUrlConfigured(siteConfig.discordUrl) && (
                <li>
                  <a
                    href={siteConfig.discordUrl}
                    target="_blank"
                    rel="noreferrer"
                    className="hover:text-[#18D26E]"
                  >
                    {dict.footer.linkDiscord}
                  </a>
                </li>
              )}
              <li>
                <a href={`${homeHref}#support`} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkSupport}
                </a>
              </li>
              <li>
                <a href={feedbackHref} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkFeedback}
                </a>
              </li>
              <li>
                <a
                  href={siteConfig.issuesUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="hover:text-[#F4F3EF]"
                >
                  {dict.footer.linkIssues}
                </a>
              </li>
            </ul>
          </div>

          <div>
            <p className="font-mono text-[10px] uppercase tracking-[0.2em] text-[#FF4F17] mb-3">
              {dict.footer.colEngineering}
            </p>
            <ul className="space-y-2 font-mono text-xs text-[#8A919E]">
              <li>
                <a href={engineHref} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkEngine}
                </a>
              </li>
              <li>
                <a href={insightsHref} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkInsights}
                </a>
              </li>
              <li>
                <a href={legalHref} className="hover:text-[#F4F3EF]">
                  {dict.footer.linkLegal}
                </a>
              </li>
              <li>
                <a
                  href={siteConfig.githubUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="hover:text-[#F4F3EF]"
                >
                  {dict.footer.linkGithub}
                </a>
              </li>
              <li>
                <a
                  href={siteConfig.deployGuideUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="hover:text-[#F4F3EF]"
                >
                  {dict.footer.linkDeployGuide}
                </a>
              </li>
            </ul>
          </div>
        </div>

        <div className="mt-6 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-2 font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E]">
          <span>{dict.footer.copyright}</span>
          <span>
            {dict.footer.licenseNote} · {dict.footer.buildNote}
          </span>
        </div>
      </div>
    </footer>
  );
}
