"use client";

import { useEffect, useState } from "react";
import { withBasePath } from "@/lib/basePath";
import { getSavedSession, saveSession, type KairosAuthUser } from "@/lib/supabaseAuth";
import type { SiteDictionary, SiteLocale } from "@/locales/types";
import { SUPPORTED_LOCALES } from "@/locales/types";
import { AuthModal } from "./AuthModal";

interface SiteHeaderProps {
  dict: SiteDictionary;
  locale: SiteLocale;
  onLocaleChange: (loc: SiteLocale) => void;
  localizedPrefix?: boolean;
  rightBadge?: string;
}

const LOCALE_LABELS: Record<SiteLocale, string> = {
  en: "EN",
  "pt-BR": "PT-BR",
  es: "ES",
};

export function SiteHeader({
  dict,
  locale,
  onLocaleChange,
  localizedPrefix = false,
  rightBadge,
}: SiteHeaderProps) {
  const [authOpen, setAuthOpen] = useState(false);
  const [user, setUser] = useState<KairosAuthUser | null>(null);

  useEffect(() => {
    setUser(getSavedSession());
  }, []);

  const prefix = localizedPrefix || locale !== "en" ? `/${locale}` : "";
  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);
  const modsHref = withBasePath(`${prefix}/mods/`);
  const downloadHref = withBasePath(`${prefix}/download/`);

  return (
    <>
      <header className="sticky top-0 z-40 border-b border-[#242832] bg-[#090A0C]/92 backdrop-blur-md">
        <div className="mx-auto flex max-w-[1440px] items-center justify-between gap-4 px-5 sm:px-8 py-3">
          <div className="flex items-center gap-4 min-w-0">
            <a href={homeHref} className="flex items-center gap-2.5 shrink-0 group">
              <span className="inline-block h-6 w-1.5 bg-[#FF4F17] transition-transform duration-300 group-hover:scale-y-125" />
              <span className="font-display text-3xl leading-none tracking-[0.04em] text-[#F4F3EF]">
                KAIROS
              </span>
            </a>
            {rightBadge && (
              <span className="hidden lg:inline-block border-l border-[#242832] pl-4 font-mono text-[10px] uppercase tracking-[0.2em] text-[#FF4F17] truncate">
                {rightBadge}
              </span>
            )}
          </div>

          {/* Strictly max 5 top-level navigation links */}
          <nav
            aria-label="Primary Navigation"
            className="hidden md:flex items-center gap-6 font-mono text-[11px] uppercase tracking-[0.16em]"
          >
            <a
              href={`${homeHref}#fighters`}
              className="text-[#8A919E] hover:text-[#F4F3EF] transition-colors"
            >
              {dict.nav.game}
            </a>
            <a
              href={modsHref}
              className="text-[#8A919E] hover:text-[#F4F3EF] transition-colors"
            >
              {dict.nav.mods}
            </a>
            <a
              href={`${homeHref}#online`}
              className="text-[#8A919E] hover:text-[#F4F3EF] transition-colors"
            >
              {dict.nav.online}
            </a>
            <a
              href={`${homeHref}#devlog`}
              className="text-[#8A919E] hover:text-[#F4F3EF] transition-colors"
            >
              {dict.nav.devlog}
            </a>
            <a
              href={downloadHref}
              className="border border-[#FF4F17] bg-[#FF4F17]/15 px-3 py-1 font-bold text-[#FF4F17] hover:bg-[#FF4F17] hover:text-[#090A0C] transition-colors"
            >
              {dict.nav.download}
            </a>
          </nav>

          <div className="flex items-center gap-2.5">
            {user ? (
              <div className="hidden sm:flex items-center gap-2 border border-[#242832] bg-[#111318] px-2.5 py-1 font-mono text-[10px] uppercase tracking-[0.12em]">
                <span className="inline-block h-1.5 w-1.5 bg-[#18D26E]" />
                <span className="text-[#F4F3EF] max-w-[110px] truncate">
                  {user.displayName}
                </span>
                <button
                  type="button"
                  onClick={() => {
                    saveSession(null);
                    setUser(null);
                  }}
                  className="text-[#8A919E] hover:text-[#FF4F17] cursor-pointer"
                >
                  {dict.nav.signOut}
                </button>
              </div>
            ) : (
              <button
                type="button"
                onClick={() => setAuthOpen(true)}
                className="border border-[#242832] bg-[#111318] px-2.5 py-1 font-mono text-[10px] uppercase tracking-[0.14em] text-[#F4F3EF] hover:border-[#FF4F17] hover:text-[#FF4F17] cursor-pointer"
              >
                {dict.auth.buttonLabel}
              </button>
            )}

            <div
              role="group"
              aria-label={dict.nav.langSwitchAria}
              className="inline-flex border border-[#242832] bg-[#111318] p-0.5 font-mono text-[10px]"
            >
              {SUPPORTED_LOCALES.map((loc) => {
                const active = loc === locale;
                return (
                  <button
                    key={loc}
                    type="button"
                    onClick={() => onLocaleChange(loc)}
                    className={`px-2 py-1 uppercase tracking-[0.12em] transition-colors cursor-pointer ${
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

      <AuthModal
        open={authOpen}
        onClose={() => setAuthOpen(false)}
        dict={dict.auth}
        onAuthenticated={(u) => setUser(u)}
      />
    </>
  );
}
