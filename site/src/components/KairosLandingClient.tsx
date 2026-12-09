"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import gsap from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { isExternalUrlConfigured, siteConfig } from "@/lib/siteConfig";
import { withBasePath } from "@/lib/basePath";
import { applyDesignTokenVars } from "@/lib/designTokens";
import { getDictionary } from "@/locales";
import type { DevlogPost, SiteLocale } from "@/locales/types";
import { ScrambleButton } from "./ScrambleButton";
import { SiteHeader } from "./SiteHeader";
import { SiteFooter } from "./SiteFooter";

interface KairosLandingClientProps {
  initialLocale: SiteLocale;
  devlogsByLocale: Record<SiteLocale, DevlogPost[]>;
}

interface PublicLobbySummary {
  code: string;
  name: string;
  player_count: number;
  max_players: number;
  region: string;
  logic_hash_short: string;
  require_spectator_ready: boolean;
}

interface LeaderboardEntry {
  player_name: string;
  elo: number;
  wins: number;
  losses: number;
  wo_wins: number;
  wo_losses: number;
}

function localizedRoute(locale: SiteLocale, subPath: string): string {
  const cleanSub = subPath.startsWith("/") ? subPath : `/${subPath}`;
  const withSlash = cleanSub.endsWith("/") ? cleanSub : `${cleanSub}/`;
  const route = locale === "en" ? withSlash : `/${locale}${withSlash}`;
  return withBasePath(route);
}

export function KairosLandingClient({
  initialLocale,
  devlogsByLocale,
}: KairosLandingClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const [activePillarIdx, setActivePillarIdx] = useState<number>(0);
  const [activeFighterIdx, setActiveFighterIdx] = useState<number>(0);
  const [activeShotIdx, setActiveShotIdx] = useState<number>(0);
  const [activePhaseId, setActivePhaseId] = useState<string>("phase-4");
  const [expandedSlug, setExpandedSlug] = useState<string | null>(
    devlogsByLocale[initialLocale]?.[0]?.slug ?? null
  );
  const [readProgress, setReadProgress] = useState<number>(0);

  const [publicLobbies, setPublicLobbies] = useState<PublicLobbySummary[]>([]);
  const [leaderboard, setLeaderboard] = useState<LeaderboardEntry[]>([]);
  const [signalLoaded, setSignalLoaded] = useState<boolean>(false);
  const [wakingServer, setWakingServer] = useState<boolean>(false);

  const rootRef = useRef<HTMLDivElement | null>(null);

  const dict = useMemo(() => getDictionary(locale), [locale]);
  const devlogs = useMemo(
    () => devlogsByLocale[locale] ?? devlogsByLocale.en ?? [],
    [devlogsByLocale, locale]
  );

  const activePhase = useMemo(
    () =>
      dict.roadmap.phases.find((p) => p.id === activePhaseId) ??
      dict.roadmap.phases[dict.roadmap.phases.length - 1],
    [dict.roadmap.phases, activePhaseId]
  );

  const activeFighter =
    dict.roster.fighters[activeFighterIdx] ?? dict.roster.fighters[0];

  const activeShot =
    dict.mediaShowcase.gallery[activeShotIdx] ?? dict.mediaShowcase.gallery[0];

  const arenaMediaMap: Record<string, string> = {
    octagon_dojo: "/media/showcase-combat-dojo.webp",
    sky_platform: "/media/showcase-sky-platform.webp",
    grand_hall: "/media/showcase-grand-hall.webp",
  };

  useEffect(() => {
    applyDesignTokenVars(document.documentElement);
  }, []);

  useEffect(() => {
    setExpandedSlug((prev) => {
      if (prev && devlogs.some((d) => d.slug === prev)) return prev;
      return devlogs[0]?.slug ?? null;
    });
  }, [devlogs]);

  useEffect(() => {
    let active = true;
    const base = siteConfig.signalingHttpUrl.replace(/\/+$/, "");
    const wakeTimer = window.setTimeout(() => {
      if (active) setWakingServer(true);
    }, 3000);
    fetch(`${base}/healthz`).catch(() => {});
    Promise.allSettled([
      fetch(`${base}/lobbies/public`).then((r) => (r.ok ? r.json() : [])),
      fetch(`${base}/leaderboard`).then((r) => (r.ok ? r.json() : [])),
    ])
      .then(([lobbiesRes, rankRes]) => {
        if (!active) return;
        if (lobbiesRes.status === "fulfilled" && Array.isArray(lobbiesRes.value)) {
          setPublicLobbies(lobbiesRes.value);
        }
        if (rankRes.status === "fulfilled" && Array.isArray(rankRes.value)) {
          setLeaderboard(rankRes.value);
        }
      })
      .finally(() => {
        window.clearTimeout(wakeTimer);
        if (active) {
          setWakingServer(false);
          setSignalLoaded(true);
        }
      });
    return () => {
      active = false;
      window.clearTimeout(wakeTimer);
    };
  }, []);

  useEffect(() => {
    const onScroll = () => {
      const maxScroll = document.documentElement.scrollHeight - window.innerHeight;
      if (maxScroll <= 0) {
        setReadProgress(0);
        return;
      }
      setReadProgress(Math.min(100, Math.max(0, (window.scrollY / maxScroll) * 100)));
    };
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  useEffect(() => {
    const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (prefersReduced || !rootRef.current) return;

    gsap.registerPlugin(ScrollTrigger);
    const ctx = gsap.context(() => {
      const sections = gsap.utils.toArray<HTMLElement>(".kairos-reveal-section");
      sections.forEach((sec) => {
        gsap.from(sec, {
          y: 26,
          opacity: 0,
          duration: 0.55,
          ease: "power3.out",
          clearProps: "transform,opacity",
          scrollTrigger: {
            trigger: sec,
            start: "top 88%",
            once: true,
          },
        });
      });
    }, rootRef);

    return () => ctx.revert();
  }, []);

  return (
    <div ref={rootRef} className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      <div className="sticky top-0 z-50">
        <div
          className="h-[2px] bg-[#FF4F17] transition-[width] duration-75"
          style={{ width: `${readProgress}%` }}
          aria-hidden="true"
        />
      </div>

      <SiteHeader
        dict={dict}
        locale={locale}
        onLocaleChange={setLocale}
      />

      <main className="mx-auto max-w-[1440px] border-x border-[#242832]">
        {/* GAME-FIRST COMMERCIAL HERO */}
        <section id="hero" className="relative overflow-hidden border-b border-[#242832]">
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 border-b border-[#242832] bg-[#111318]">
            {dict.hero.specs.map((spec) => (
              <div
                key={spec.label}
                className="min-w-0 border-r last:border-r-0 border-b lg:border-b-0 border-[#242832] px-4 sm:px-6 py-3 flex items-baseline justify-between gap-2"
              >
                <span className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#8A919E] truncate">
                  {spec.label}
                </span>
                <span className="font-mono text-xs font-bold text-[#F4F3EF] truncate">
                  {spec.value}
                </span>
              </div>
            ))}
          </div>

          <div className="relative grid lg:grid-cols-12">
            <div
              className="pointer-events-none select-none absolute -top-8 -right-6 font-display text-[clamp(6rem,18vw,16rem)] leading-none tracking-[-0.03em] text-[#111318]/90"
              aria-hidden="true"
            >
              KAIROS
            </div>

            <div className="relative z-10 min-w-0 lg:col-span-7 border-b lg:border-b-0 lg:border-r border-[#242832] px-5 sm:px-10 py-10 sm:py-14 flex flex-col justify-between gap-10">
              <div>
                <div className="inline-flex items-center gap-2.5 border border-[#FF4F17] bg-[#FF4F17]/10 px-3 py-1 font-mono text-[11px] uppercase tracking-[0.16em] text-[#FF4F17]">
                  <span className="inline-block h-1.5 w-1.5 bg-[#FF4F17]" aria-hidden="true" />
                  <span>{dict.hero.phaseTag}</span>
                </div>

                <h1 className="mt-7 font-display text-[clamp(2.4rem,5.5vw,5.4rem)] uppercase leading-[0.9] tracking-[-0.015em] text-[#F4F3EF]">
                  {dict.hero.headline}
                </h1>

                <p className="mt-6 max-w-2xl text-base sm:text-lg leading-relaxed text-[#A8AFBC]">
                  {dict.hero.lead}
                </p>
              </div>

              <div>
                <div className="flex flex-wrap items-center gap-3 pt-2">
                  <ScrambleButton
                    label={dict.hero.ctaPlayNow}
                    href={localizedRoute(locale, "/download")}
                    variant="primary"
                  />
                  <ScrambleButton
                    label={dict.nav.mods}
                    href={localizedRoute(locale, "/mods")}
                  />
                  {isExternalUrlConfigured(siteConfig.discordUrl) && (
                    <ScrambleButton
                      label={dict.nav.discord}
                      href={siteConfig.discordUrl}
                      target="_blank"
                      rel="noreferrer"
                    />
                  )}
                  <ScrambleButton
                    label={dict.hero.ctaInfrastructure}
                    href={localizedRoute(locale, "/engine")}
                  />
                </div>
                <p className="mt-3 text-xs text-[#8A919E]">
                  {dict.hero.downloadHint}
                </p>
              </div>
            </div>

            <div className="relative z-10 min-w-0 lg:col-span-5 bg-[#090A0C] p-5 sm:p-8 flex flex-col justify-between gap-5">
              {/* Roster Interactive Spotlight (Technical Arena Lab lives exclusively on /engine) */}
              <div className="border border-[#242832] bg-[#111318] p-5 space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#FF4F17]">
                    {dict.hero.showcaseBadge}
                  </span>
                  <span className="text-xs text-[#8A919E]">
                    {dict.hero.showcaseSub}
                  </span>
                </div>

                <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                  {dict.roster.fighters.map((fighter, idx) => {
                    const active = idx === activeFighterIdx;
                    return (
                      <button
                        key={fighter.id}
                        type="button"
                        onClick={() => setActiveFighterIdx(idx)}
                        className={`border px-2.5 py-2 text-left transition-colors cursor-pointer ${
                          active
                            ? "border-[#FF4F17] bg-[#171A21] text-[#F4F3EF]"
                            : "border-[#242832] bg-[#090A0C] text-[#8A919E] hover:text-[#F4F3EF]"
                        }`}
                      >
                        <div className="font-display text-lg uppercase leading-none truncate">
                          {fighter.name}
                        </div>
                      </button>
                    );
                  })}
                </div>

                {activeFighter && (
                  <div className="border border-[#242832] bg-[#090A0C] p-4 space-y-3">
                    <div className="flex items-baseline justify-between gap-2">
                      <h2 className="font-display text-3xl uppercase text-[#F4F3EF]">
                        {activeFighter.name}
                      </h2>
                      <span
                        className="font-mono text-[10px] uppercase tracking-[0.12em]"
                        style={{ color: activeFighter.accentHex }}
                      >
                        {activeFighter.archetype}
                      </span>
                    </div>
                    <p className="text-xs leading-relaxed text-[#A8AFBC]">
                      {activeFighter.bio}
                    </p>
                    <div className="flex flex-wrap gap-1.5 pt-1">
                      {activeFighter.signatureMoves.map((mv) => (
                        <span
                          key={mv}
                          className="border border-[#242832] bg-[#111318] px-2 py-0.5 font-mono text-[10px] text-[#F4F3EF]"
                        >
                          {mv}
                        </span>
                      ))}
                    </div>
                  </div>
                )}

                <div className="flex flex-wrap gap-2.5">
                  <ScrambleButton
                    label={dict.hero.ctaWatchTrailer}
                    href="#fighters"
                  />
                </div>
              </div>

              <div className="border border-[#242832] bg-[#111318] overflow-hidden">
                <div className="aspect-video w-full overflow-hidden border-b border-[#242832] bg-[#090A0C] relative">
                  <img
                    src={withBasePath("/media/gameplay-reel.webp")}
                    alt={dict.mediaShowcase.reelTitle}
                    className="h-full w-full object-cover"
                  />
                  <span className="absolute top-3 left-3 border border-[#FF4F17] bg-[#090A0C]/90 px-2.5 py-1 font-mono text-[10px] font-bold uppercase tracking-[0.16em] text-[#FF4F17]">
                    {dict.mediaShowcase.reelBadge}
                  </span>
                </div>
                <div className="p-4 flex flex-wrap items-center justify-between gap-3">
                  <div className="min-w-0">
                    <div className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#8A919E]">
                      {dict.hero.mediaSlotTag}
                    </div>
                    <div className="mt-1 font-display text-lg sm:text-xl uppercase text-[#F4F3EF] truncate">
                      {dict.mediaShowcase.reelTitle}
                    </div>
                  </div>
                  <ScrambleButton
                    label={dict.mediaShowcase.reelCta}
                    href="#media-gallery"
                  />
                </div>
              </div>
            </div>
          </div>
        </section>

        {/* IN-ENGINE MEDIA SHOWCASE GALLERY */}
        <section id="media-gallery" className="kairos-reveal-section border-b border-[#242832] bg-[#090A0C]">
          <div className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-9 flex flex-wrap items-end justify-between gap-4">
            <div className="min-w-0">
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.mediaShowcase.index}
              </div>
              <h2 className="mt-2 font-display text-[clamp(1.8rem,3.6vw,3.2rem)] uppercase leading-[0.92] text-[#F4F3EF]">
                {dict.mediaShowcase.heading}
              </h2>
            </div>
            <p className="max-w-lg text-xs sm:text-sm text-[#8A919E]">
              {dict.mediaShowcase.sub}
            </p>
          </div>

          <div className="p-5 sm:p-10 space-y-5">
            {activeShot && (
              <div className="border border-[#242832] bg-[#111318] grid lg:grid-cols-12">
                <div className="lg:col-span-8 aspect-video w-full overflow-hidden border-b lg:border-b-0 lg:border-r border-[#242832] bg-[#090A0C]">
                  <img
                    src={withBasePath(activeShot.src)}
                    alt={activeShot.alt}
                    className="h-full w-full object-cover"
                  />
                </div>
                <div className="lg:col-span-4 p-6 flex flex-col justify-between gap-4">
                  <div>
                    <span className="inline-block border border-[#FF4F17] bg-[#FF4F17]/10 px-2.5 py-0.5 font-mono text-[10px] uppercase tracking-[0.16em] text-[#FF4F17]">
                      {activeShot.tag}
                    </span>
                    <h3 className="mt-4 font-display text-2xl sm:text-3xl uppercase leading-[0.95] text-[#F4F3EF]">
                      {activeShot.title}
                    </h3>
                    <p className="mt-3 text-xs sm:text-sm leading-relaxed text-[#A8AFBC]">
                      {activeShot.caption}
                    </p>
                  </div>
                  <div className="border-t border-[#242832] pt-3 font-mono text-[11px] text-[#8A919E] uppercase tracking-[0.14em]">
                    0{activeShotIdx + 1} / 0{dict.mediaShowcase.gallery.length}
                  </div>
                </div>
              </div>
            )}

            <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-3">
              {dict.mediaShowcase.gallery.map((shot, idx) => {
                const selected = idx === activeShotIdx;
                return (
                  <button
                    key={shot.id}
                    type="button"
                    onClick={() => setActiveShotIdx(idx)}
                    className={`group text-left border transition-colors cursor-pointer overflow-hidden ${
                      selected
                        ? "border-[#FF4F17] bg-[#171A21]"
                        : "border-[#242832] bg-[#111318] hover:border-[#8A919E]"
                    }`}
                  >
                    <div className="aspect-video w-full overflow-hidden border-b border-[#242832] bg-[#090A0C]">
                      <img
                        src={withBasePath(shot.src)}
                        alt={shot.alt}
                        loading="lazy"
                        className="h-full w-full object-cover"
                      />
                    </div>
                    <div className="px-3 py-2">
                      <div
                        className={`font-mono text-[10px] uppercase tracking-[0.14em] truncate ${
                          selected ? "text-[#FF4F17]" : "text-[#8A919E]"
                        }`}
                      >
                        {shot.tag}
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>
        </section>

        {/* INTERACTIVE 4-FIGHTER ROSTER & 3 ARENAS SHOWCASE */}
        <section id="fighters" className="kairos-reveal-section border-b border-[#242832]">
          <div className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-10 flex flex-wrap items-end justify-between gap-4">
            <div className="min-w-0">
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.roster.index}
              </div>
              <h2 className="mt-2 font-display text-[clamp(1.9rem,4vw,3.6rem)] uppercase leading-[0.92] text-[#F4F3EF]">
                {dict.roster.heading}
              </h2>
            </div>
            <p className="max-w-md text-xs sm:text-sm text-[#8A919E]">{dict.roster.sub}</p>
          </div>

          {/* Interactive Fighter Selector Tabs + Spotlight Card */}
          <div className="grid lg:grid-cols-12 border-b border-[#242832]">
            <div className="min-w-0 lg:col-span-4 border-b lg:border-b-0 lg:border-r border-[#242832] divide-y divide-[#242832] bg-[#090A0C]">
              {dict.roster.fighters.map((f, idx) => {
                const selected = idx === activeFighterIdx;
                return (
                  <button
                    key={f.id}
                    type="button"
                    onClick={() => setActiveFighterIdx(idx)}
                    className={`w-full text-left px-6 py-5 flex items-center justify-between gap-4 transition-colors cursor-pointer ${
                      selected ? "bg-[#111318]" : "hover:bg-[#0D0F14]"
                    }`}
                  >
                    <div className="flex items-center gap-3.5 min-w-0">
                      <span
                        className="inline-block h-10 w-1.5 shrink-0"
                        style={{ backgroundColor: selected ? f.accentHex : "#242832" }}
                      />
                      <div className="min-w-0">
                        <div className="font-display text-3xl uppercase leading-none text-[#F4F3EF] truncate">
                          {f.name}
                        </div>
                        <div className="mt-1 font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E] truncate">
                          {f.archetype}
                        </div>
                      </div>
                    </div>
                    <span
                      className="h-2.5 w-2.5 shrink-0"
                      style={{ backgroundColor: selected ? f.accentHex : "#242832" }}
                    />
                  </button>
                );
              })}
            </div>

            {activeFighter && (
              <div className="min-w-0 lg:col-span-8 bg-[#090A0C] p-6 sm:p-10 flex flex-col justify-between gap-6">
                <div>
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <span className="font-mono text-[11px] uppercase tracking-[0.16em] text-[#8A919E]">
                      {dict.roster.archetypeLabel}:{" "}
                      <strong style={{ color: activeFighter.accentHex }}>
                        {activeFighter.archetype}
                      </strong>
                    </span>
                    <span
                      className="border px-3 py-0.5 font-mono text-xs font-bold uppercase tracking-[0.14em]"
                      style={{
                        borderColor: activeFighter.accentHex,
                        color: activeFighter.accentHex,
                      }}
                    >
                      {activeFighter.name}
                    </span>
                  </div>

                  <h3 className="mt-4 font-display text-[clamp(2.4rem,4.5vw,4.4rem)] uppercase leading-[0.88] text-[#F4F3EF]">
                    {activeFighter.name}
                  </h3>
                  <div className="mt-1 font-mono text-xs uppercase tracking-[0.16em] text-[#8A919E]">
                    {activeFighter.title}
                  </div>
                  <p className="mt-5 max-w-2xl text-sm sm:text-base leading-relaxed text-[#A8AFBC]">
                    {activeFighter.bio}
                  </p>
                </div>

                <div className="space-y-5">
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 border-t border-[#242832] pt-5 font-mono text-[11px]">
                    {[
                      { label: dict.roster.statSpeed, value: activeFighter.ratings.speed },
                      { label: dict.roster.statRange, value: activeFighter.ratings.range },
                      { label: dict.roster.statDamage, value: activeFighter.ratings.damage },
                      { label: dict.roster.statDefense, value: activeFighter.ratings.defense },
                    ].map((stat) => (
                      <div key={stat.label}>
                        <div className="text-[#8A919E] mb-1.5">{stat.label}</div>
                        <div className="flex gap-1">
                          {[1, 2, 3, 4, 5].map((pip) => (
                            <span
                              key={pip}
                              className="inline-block h-2.5 w-3.5 border border-[#242832]"
                              style={{
                                backgroundColor:
                                  pip <= stat.value ? activeFighter.accentHex : "#111318",
                              }}
                            />
                          ))}
                        </div>
                      </div>
                    ))}
                  </div>

                  <div className="border-t border-[#242832] pt-4">
                    <div className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#8A919E]">
                      {dict.roster.movesLabel}
                    </div>
                    <div className="mt-2.5 flex flex-wrap gap-2">
                      {activeFighter.signatureMoves.map((move) => (
                        <span
                          key={move}
                          className="border border-[#242832] bg-[#111318] px-3 py-1 font-mono text-xs text-[#F4F3EF]"
                        >
                          {move}
                        </span>
                      ))}
                    </div>
                  </div>
                </div>
              </div>
            )}
          </div>

          {/* 3 Base Selectable Arenas + Moddable Rules */}
          <div className="bg-[#111318] px-5 sm:px-10 py-8">
            <div className="font-mono text-[11px] uppercase tracking-[0.18em] text-[#FF4F17] mb-4">
              {dict.roster.arenasTitle}
            </div>
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
              {dict.roster.arenas.map((arena) => (
                <div key={arena.id} className="min-w-0 border border-[#242832] bg-[#090A0C] overflow-hidden">
                  <div className="aspect-video w-full overflow-hidden border-b border-[#242832] bg-[#111318]">
                    <img
                      src={withBasePath(arenaMediaMap[arena.id] ?? "/media/showcase-combat-dojo.webp")}
                      alt={arena.name}
                      loading="lazy"
                      className="h-full w-full object-cover"
                    />
                  </div>
                  <div className="p-5">
                    <div className="font-mono text-[10px] uppercase tracking-[0.14em] text-[#18D26E]">
                      {arena.tag}
                    </div>
                    <h4 className="mt-2 font-display text-2xl uppercase text-[#F4F3EF]">
                      {arena.name}
                    </h4>
                    <p className="mt-2 text-xs leading-relaxed text-[#8A919E]">{arena.desc}</p>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>

        {/* MODES & VISUAL MOD STUDIO SHOWCASE */}
        <section id="open-arena" className="kairos-reveal-section border-b border-[#242832]">
          <div className="grid lg:grid-cols-12 border-b border-[#242832] bg-[#111318]">
            <div className="min-w-0 lg:col-span-7 border-b lg:border-b-0 lg:border-r border-[#242832] px-5 sm:px-10 py-10">
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.openArena.index}
              </div>
              <h2 className="mt-2 font-display text-[clamp(1.9rem,4vw,3.6rem)] uppercase leading-[0.92] text-[#F4F3EF]">
                {dict.openArena.heading}
              </h2>
            </div>
            <div className="min-w-0 lg:col-span-5 px-5 sm:px-10 py-10 flex items-end">
              <p className="text-xs sm:text-sm leading-relaxed text-[#8A919E]">
                {dict.openArena.sub}
              </p>
            </div>
          </div>

          <div className="divide-y divide-[#242832]">
            {dict.openArena.pillars.map((pillar, idx) => {
              const active = idx === activePillarIdx;
              return (
                <button
                  key={pillar.code}
                  type="button"
                  onMouseEnter={() => setActivePillarIdx(idx)}
                  onFocus={() => setActivePillarIdx(idx)}
                  onClick={() => setActivePillarIdx(idx)}
                  className={`w-full text-left grid lg:grid-cols-12 transition-colors duration-200 cursor-pointer ${
                    active ? "bg-[#111318]" : "bg-[#090A0C] hover:bg-[#0D0F14]"
                  }`}
                >
                  <div className="min-w-0 lg:col-span-3 border-b lg:border-b-0 lg:border-r border-[#242832] px-5 sm:px-10 py-6 flex items-center gap-3">
                    <span
                      className={`inline-block h-8 w-1.5 shrink-0 transition-colors ${
                        active ? "bg-[#FF4F17]" : "bg-[#242832]"
                      }`}
                    />
                    <span className="font-mono text-[11px] uppercase tracking-[0.14em] text-[#FF4F17]">
                      {pillar.code}
                    </span>
                  </div>
                  <div className="min-w-0 lg:col-span-4 border-b lg:border-b-0 lg:border-r border-[#242832] px-5 sm:px-10 py-6 flex items-center">
                    <h3 className="font-display text-2xl sm:text-3xl uppercase leading-[0.95] text-[#F4F3EF]">
                      {pillar.title}
                    </h3>
                  </div>
                  <div className="min-w-0 lg:col-span-5 px-5 sm:px-10 py-6 flex items-center">
                    <p className="text-sm leading-relaxed text-[#A8AFBC]">{pillar.body}</p>
                  </div>
                </button>
              );
            })}
          </div>

          <div className="border-t border-[#242832] bg-[#0B0C0F] px-5 sm:px-10 py-10">
            <div className="flex flex-wrap items-end justify-between gap-4 pb-6 border-b border-dashed border-[#2A303D]">
              <div className="min-w-0">
                <h3 className="font-display text-2xl sm:text-4xl uppercase text-[#F4F3EF]">
                  {dict.openArena.examplesTitle}
                </h3>
              </div>
              <p className="max-w-xl text-xs sm:text-sm text-[#8A919E]">
                {dict.openArena.examplesSub}
              </p>
            </div>

            <div className="mt-6 grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
              {dict.openArena.examples.map((ex) => (
                <div
                  key={ex.id}
                  className="min-w-0 kairos-chamfer border border-[#242832] bg-[#111318] p-5 flex flex-col justify-between gap-5"
                >
                  <div>
                    <div className="flex items-center justify-between gap-2 font-mono text-[10px] uppercase tracking-[0.14em]">
                      <span className="text-[#FF4F17] truncate">
                        {ex.badge}
                      </span>
                      <span className="shrink-0 border border-[#242832] bg-[#090A0C] px-2 py-0.5 text-[#8A919E]">
                        {ex.size}
                      </span>
                    </div>
                    <h4 className="mt-3 font-display text-2xl sm:text-3xl uppercase leading-none text-[#F4F3EF]">
                      {ex.title}
                    </h4>
                    <p className="mt-2.5 text-sm leading-relaxed text-[#A8AFBC]">{ex.summary}</p>
                  </div>

                  <div className="border-t border-dashed border-[#242832] pt-4 flex items-center justify-between gap-3">
                    <span className="font-mono text-[10px] text-[#8A919E] truncate">
                      {ex.id}.kpack
                    </span>
                    <ScrambleButton label={dict.openArena.downloadCta} href={withBasePath(ex.href)} />
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>

        {/* ONLINE COMPETITIVE, PUBLIC LOBBIES & LEADERBOARD */}
        <section id="online" className="kairos-reveal-section border-b border-[#242832]">
          <div className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-10 flex flex-wrap items-end justify-between gap-4">
            <div className="min-w-0">
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.onlineSection.index}
              </div>
              <h2 className="mt-2 font-display text-[clamp(1.9rem,4vw,3.6rem)] uppercase leading-[0.92] text-[#F4F3EF]">
                {dict.onlineSection.heading}
              </h2>
            </div>
            {isExternalUrlConfigured(siteConfig.discordUrl) && (
              <ScrambleButton
                label={dict.onlineSection.joinDiscordCta}
                href={siteConfig.discordUrl}
                target="_blank"
                rel="noreferrer"
                variant="primary"
              />
            )}
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 border-b border-[#242832] divide-y md:divide-y-0 md:divide-x divide-[#242832] bg-[#090A0C]">
            <div className="min-w-0 p-6 sm:p-8">
              <h3 className="font-display text-2xl uppercase text-[#F4F3EF]">
                {dict.onlineSection.quickPlayTitle}
              </h3>
              <p className="mt-2 text-xs sm:text-sm leading-relaxed text-[#A8AFBC]">
                {dict.onlineSection.quickPlayDesc}
              </p>
            </div>
            <div className="min-w-0 p-6 sm:p-8">
              <h3 className="font-display text-2xl uppercase text-[#F4F3EF]">
                {dict.onlineSection.tournamentsTitle}
              </h3>
              <p className="mt-2 text-xs sm:text-sm leading-relaxed text-[#A8AFBC]">
                {dict.onlineSection.tournamentsDesc}
              </p>
            </div>
            <div className="min-w-0 p-6 sm:p-8">
              <h3 className="font-display text-2xl uppercase text-[#F4F3EF]">
                {dict.onlineSection.antiRagequitTitle}
              </h3>
              <p className="mt-2 text-xs sm:text-sm leading-relaxed text-[#A8AFBC]">
                {dict.onlineSection.antiRagequitDesc}
              </p>
            </div>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-2 divide-y lg:divide-y-0 lg:divide-x divide-[#242832] bg-[#0B0C0F]">
            <div className="min-w-0 p-6 sm:p-8">
              <div className="font-mono text-[11px] uppercase tracking-[0.16em] text-[#FF4F17] mb-4">
                {dict.onlineSection.liveLobbiesLabel}
              </div>
              {!signalLoaded ? (
                <p className="text-xs text-[#8A919E]">
                  {wakingServer ? dict.onlineSection.wakingServerNote : dict.onlineSection.loadingSignal}
                </p>
              ) : publicLobbies.length === 0 ? (
                <p className="text-xs text-[#8A919E]">{dict.onlineSection.noLobbies}</p>
              ) : (
                <div className="divide-y divide-[#242832] border border-[#242832] bg-[#111318]">
                  {publicLobbies.slice(0, 5).map((room) => (
                    <div
                      key={room.code}
                      className="flex items-center justify-between gap-3 px-4 py-2.5 font-mono text-xs"
                    >
                      <div className="min-w-0 truncate">
                        <span className="text-[#FF4F17] font-bold mr-2">[{room.code}]</span>
                        <span className="text-[#F4F3EF]">{room.name}</span>
                      </div>
                      <div className="shrink-0 text-[#8A919E]">
                        {room.player_count}/{room.max_players} · {room.region}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="min-w-0 p-6 sm:p-8">
              <div className="font-mono text-[11px] uppercase tracking-[0.16em] text-[#18D26E] mb-4">
                {dict.onlineSection.leaderboardLabel}
              </div>
              {!signalLoaded ? (
                <p className="text-xs text-[#8A919E]">{dict.onlineSection.loadingSignal}</p>
              ) : leaderboard.length === 0 ? (
                <p className="text-xs text-[#8A919E]">{dict.onlineSection.noRanking}</p>
              ) : (
                <div className="divide-y divide-[#242832] border border-[#242832] bg-[#111318]">
                  {leaderboard.slice(0, 5).map((row, idx) => (
                    <div
                      key={row.player_name}
                      className="flex items-center justify-between gap-3 px-4 py-2.5 font-mono text-xs"
                    >
                      <div className="min-w-0 truncate">
                        <span className="text-[#8A919E] mr-2">#{idx + 1}</span>
                        <span className="text-[#F4F3EF] font-bold">{row.player_name}</span>
                      </div>
                      <div className="shrink-0 tabular-nums text-[#18D26E]">
                        {row.elo} ELO ({row.wins}W / {row.losses}L)
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </section>

        {/* SUPPORT / TRANSPARENT FUNDING */}
        <section id="support" className="kairos-reveal-section border-b border-[#242832] px-5 sm:px-10 py-14 bg-[#090A0C]">
          <div className="mb-8 flex flex-wrap items-end justify-between gap-4 border-b border-[#242832] pb-5">
            <div className="min-w-0">
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.supportSection.index}
              </div>
              <h2 className="mt-2 font-display text-[clamp(1.9rem,4vw,3.6rem)] uppercase leading-[0.92] text-[#F4F3EF]">
                {dict.supportSection.heading}
              </h2>
            </div>
            <p className="max-w-md text-xs sm:text-sm text-[#8A919E]">
              {dict.supportSection.sub}
            </p>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
            {dict.supportSection.cards.map((card) => {
              const rawUrl = siteConfig[card.hrefKey];
              const configured = isExternalUrlConfigured(rawUrl);
              return (
                <article
                  key={card.code}
                  className="min-w-0 border border-[#242832] bg-[#111318] p-6 flex flex-col justify-between gap-5"
                >
                  <div>
                    <div className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#FF4F17]">
                      {card.code}
                    </div>
                    <h3 className="mt-2 font-display text-2xl uppercase text-[#F4F3EF]">
                      {card.title}
                    </h3>
                    <p className="mt-2.5 text-sm leading-relaxed text-[#A8AFBC]">{card.body}</p>
                  </div>
                  <ScrambleButton
                    label={configured ? card.cta : dict.supportSection.unconfiguredCta}
                    href={configured ? rawUrl : siteConfig.githubUrl}
                    target="_blank"
                    rel="noreferrer"
                  />
                </article>
              );
            })}
          </div>

          <p className="mt-6 border border-[#242832] bg-[#111318] px-4 py-3 text-xs text-[#8A919E]">
            {dict.supportSection.transparencyNote}
          </p>
        </section>

        {/* ROADMAP + DEVLOG READER */}
        <section id="roadmap" className="kairos-reveal-section border-b border-[#242832]">
          <div className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-10 flex flex-wrap items-end justify-between gap-4">
            <div className="min-w-0">
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.roadmap.index}
              </div>
              <h2 className="mt-2 font-display text-[clamp(1.9rem,4vw,3.6rem)] uppercase leading-[0.92] text-[#F4F3EF]">
                {dict.roadmap.heading}
              </h2>
            </div>
            <p className="max-w-md text-xs sm:text-sm text-[#8A919E]">{dict.roadmap.sub}</p>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 border-b border-[#242832]">
            {dict.roadmap.phases.map((phase) => {
              const selected = phase.id === activePhase?.id;
              return (
                <button
                  key={phase.id}
                  type="button"
                  onClick={() => setActivePhaseId(phase.id)}
                  className={`min-w-0 border-r last:border-r-0 border-b lg:border-b-0 border-[#242832] p-5 text-left transition-colors cursor-pointer ${
                    selected ? "bg-[#171A21]" : "bg-[#090A0C] hover:bg-[#111318]"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2 font-mono text-[10px] uppercase tracking-[0.14em]">
                    <span className={selected ? "text-[#FF4F17] font-bold" : "text-[#8A919E]"}>
                      {phase.badge}
                    </span>
                    <span className="text-[#18D26E]">{phase.statusLabel}</span>
                  </div>
                  <div className="mt-3 font-display text-2xl uppercase leading-none text-[#F4F3EF]">
                    {phase.title}
                  </div>
                </button>
              );
            })}
          </div>

          {activePhase && (
            <div className="bg-[#090A0C] px-5 sm:px-10 py-8">
              <div className="font-mono text-[11px] uppercase tracking-[0.16em] text-[#FF4F17]">
                {activePhase.badge} · {activePhase.statusLabel}
              </div>
              <h3 className="mt-2 font-display text-3xl uppercase text-[#F4F3EF]">
                {activePhase.title}
              </h3>
              <p className="mt-2 max-w-3xl text-sm text-[#A8AFBC]">{activePhase.summary}</p>
              <ul className="mt-6 grid grid-cols-1 sm:grid-cols-2 gap-3">
                {activePhase.items.map((item) => (
                  <li
                    key={item.text}
                    className="min-w-0 flex items-start gap-3 border border-[#242832] bg-[#111318] p-3.5 text-xs"
                  >
                    <span className="mt-0.5 shrink-0 inline-block border border-[#18D26E] px-1.5 py-0.5 font-mono text-[10px] text-[#18D26E]">
                      ✓
                    </span>
                    <span className="text-[#F4F3EF]">{item.text}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </section>

        {/* DEVLOG */}
        <section id="devlog" className="kairos-reveal-section">
          <div className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-10 flex flex-wrap items-end justify-between gap-4">
            <div className="min-w-0">
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.devlog.index}
              </div>
              <h2 className="mt-2 font-display text-[clamp(1.9rem,4vw,3.6rem)] uppercase leading-[0.92] text-[#F4F3EF]">
                {dict.devlog.heading}
              </h2>
            </div>
            <p className="max-w-md text-xs sm:text-sm text-[#8A919E]">{dict.devlog.sub}</p>
          </div>

          {devlogs.length === 0 ? (
            <div className="px-5 sm:px-10 py-10 text-xs text-[#8A919E]">
              {dict.devlog.empty}
            </div>
          ) : (
            <div className="divide-y divide-[#242832]">
              {devlogs.map((post) => {
                const open = expandedSlug === post.slug;
                return (
                  <article key={post.slug} className="bg-[#090A0C]">
                    <div className="px-5 sm:px-10 py-6 flex flex-wrap items-center justify-between gap-4 hover:bg-[#111318] transition-colors">
                      <div className="min-w-0">
                        <div className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#8A919E]">
                          {post.date} · {post.wordCount} WORDS
                        </div>
                        <h3 className="mt-1.5 font-display text-2xl sm:text-3xl uppercase leading-none text-[#F4F3EF]">
                          {post.title}
                        </h3>
                        <p className="mt-2 text-sm text-[#A8AFBC]">{post.summary}</p>
                      </div>
                      <ScrambleButton
                        label={open ? dict.devlog.closePost : dict.devlog.openPost}
                        variant={open ? "primary" : "secondary"}
                        onClick={() => setExpandedSlug(open ? null : post.slug)}
                      />
                    </div>
                    {open && (
                      <div
                        className="border-t border-[#242832] bg-[#111318] px-5 sm:px-10 py-8 prose prose-invert prose-sm max-w-none prose-headings:font-display prose-headings:uppercase prose-code:font-mono prose-code:text-[#FF4F17]"
                        dangerouslySetInnerHTML={{ __html: post.html }}
                      />
                    )}
                  </article>
                );
              })}
            </div>
          )}
        </section>
      </main>

      <SiteFooter dict={dict} locale={locale} />
    </div>
  );
}
