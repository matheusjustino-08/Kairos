"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import gsap from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { siteConfig } from "@/lib/siteConfig";
import { getDictionary } from "@/locales";
import type { DevlogPost, SiteLocale } from "@/locales/types";
import { SUPPORTED_LOCALES } from "@/locales/types";
import { ArenaTelemetryHero } from "./ArenaTelemetryHero";
import { ScrambleButton } from "./ScrambleButton";

interface KairosLandingClientProps {
  initialLocale: SiteLocale;
  devlogsByLocale: Record<SiteLocale, DevlogPost[]>;
}

const LOCALE_LABELS: Record<SiteLocale, string> = {
  en: "EN",
  "pt-BR": "PT-BR",
  es: "ES",
};

function localizedRoute(locale: SiteLocale, subPath: string): string {
  const cleanSub = subPath.startsWith("/") ? subPath : `/${subPath}`;
  const withSlash = cleanSub.endsWith("/") ? cleanSub : `${cleanSub}/`;
  if (locale === "en") return withSlash;
  return `/${locale}${withSlash}`;
}

export function KairosLandingClient({
  initialLocale,
  devlogsByLocale,
}: KairosLandingClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const [activePillarIdx, setActivePillarIdx] = useState<number>(0);
  const [activePhaseId, setActivePhaseId] = useState<string>("phase-4");
  const [expandedSlug, setExpandedSlug] = useState<string | null>(
    devlogsByLocale[initialLocale]?.[0]?.slug ?? null
  );
  const [readProgress, setReadProgress] = useState<number>(0);
  const [pixCopied, setPixCopied] = useState<boolean>(false);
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

  const goalPct = useMemo(() => {
    const goal = siteConfig.donations.infraGoal;
    if (!goal.targetUsd) return 0;
    return Math.min(100, Math.round((goal.currentUsd / goal.targetUsd) * 100));
  }, []);

  const donationOrder = useMemo<("pix" | "apoiase" | "kofi" | "sponsors")[]>(() => {
    if (locale === "pt-BR") {
      return ["pix", "apoiase", "kofi", "sponsors"];
    }
    return ["kofi", "sponsors", "pix", "apoiase"];
  }, [locale]);

  useEffect(() => {
    setExpandedSlug((prev) => {
      if (prev && devlogs.some((d) => d.slug === prev)) return prev;
      return devlogs[0]?.slug ?? null;
    });
  }, [devlogs]);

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

  const handleCopyPix = async () => {
    try {
      await navigator.clipboard.writeText(siteConfig.donations.pix.key);
      setPixCopied(true);
      window.setTimeout(() => setPixCopied(false), 1800);
    } catch {
      setPixCopied(false);
    }
  };

  return (
    <div ref={rootRef} className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      {/* Sticky Brutalist Instrument Topbar */}
      <header className="sticky top-0 z-50 border-b border-[#242832] bg-[#090A0C]/92 backdrop-blur-md">
        <div
          className="h-[2px] bg-[#FF4F17] transition-[width] duration-75"
          style={{ width: `${readProgress}%` }}
          aria-hidden="true"
        />
        <div className="mx-auto flex max-w-[1440px] items-center justify-between gap-4 px-4 sm:px-8 py-3">
          <div className="flex items-center gap-4">
            <a
              href="#hero"
              className="flex items-center gap-2.5 group"
            >
              <span className="inline-block h-6 w-1.5 bg-[#FF4F17] transition-transform duration-200 group-hover:scale-y-125" />
              <span className="font-display text-3xl leading-none tracking-[0.04em] text-[#F4F3EF]">
                KAIROS
              </span>
            </a>
            <span className="hidden xl:inline-block border-l border-[#242832] pl-4 font-mono text-[10px] uppercase tracking-[0.2em] text-[#8A919E]">
              RUST // I48F16 // BLAKE3 // WEBRTC
            </span>
          </div>

          <nav className="hidden lg:flex items-center gap-6 font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E]">
            <a href="#open-arena" className="hover:text-[#F4F3EF] transition-colors">
              {dict.openArena.index}
            </a>
            <a href="#manifesto" className="hover:text-[#F4F3EF] transition-colors">
              {dict.nav.manifesto}
            </a>
            <a href="#architecture" className="hover:text-[#F4F3EF] transition-colors">
              {dict.nav.architecture}
            </a>
            <a href="#roster" className="hover:text-[#F4F3EF] transition-colors">
              {dict.nav.roster}
            </a>
            <a href="#roadmap" className="hover:text-[#F4F3EF] transition-colors">
              {dict.nav.roadmap}
            </a>
            <a
              href={localizedRoute(locale, "/mods")}
              className="kairos-chamfer border border-[#FF4F17] bg-[#FF4F17]/10 px-3 py-1 text-[#FF4F17] hover:bg-[#FF4F17] hover:text-[#090A0C] transition-colors"
            >
              {dict.nav.modHub}
            </a>
            <a href="#devlog" className="hover:text-[#F4F3EF] transition-colors">
              {dict.nav.devlog}
            </a>
            <a href="#donations" className="hover:text-[#F4F3EF] transition-colors">
              {dict.nav.donations}
            </a>
          </nav>

          <div
            className="inline-flex border border-[#242832] bg-[#111318] p-0.5 font-mono text-[10px]"
            aria-label={dict.nav.langSwitchAria}
          >
            {SUPPORTED_LOCALES.map((loc) => {
              const active = loc === locale;
              return (
                <button
                  key={loc}
                  type="button"
                  onClick={() => setLocale(loc)}
                  className={`px-2.5 py-1 uppercase tracking-[0.12em] transition-colors cursor-pointer ${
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

      <main className="mx-auto max-w-[1440px] border-x border-[#242832]">
        {/* 00 // POSTER HERO: GIANT DISPLAY WATERMARK + ASYMMETRIC TELEMETRY STAGE */}
        <section id="hero" className="relative overflow-hidden border-b border-[#242832]">
          {/* Structural Spec Ribbon */}
          <div className="grid grid-cols-2 lg:grid-cols-4 border-b border-[#242832] bg-[#111318]">
            {dict.hero.specs.map((spec, idx) => (
              <div
                key={spec.label}
                className="border-r last:border-r-0 border-b lg:border-b-0 border-[#242832] px-4 sm:px-6 py-3 flex items-baseline justify-between gap-2"
              >
                <span className="font-mono text-[10px] uppercase tracking-[0.18em] text-[#8A919E]">
                  0{idx + 1} / {spec.label}
                </span>
                <span className="font-mono text-xs font-bold text-[#F4F3EF] tabular-nums">
                  {spec.value}
                </span>
              </div>
            ))}
          </div>

          <div className="relative grid lg:grid-cols-12">
            {/* Ghost architectural typography */}
            <div
              className="pointer-events-none select-none absolute -top-8 -right-6 font-display text-[clamp(8rem,22vw,20rem)] leading-none tracking-[-0.03em] text-[#111318]/90"
              aria-hidden="true"
            >
              60HZ
            </div>

            <div className="relative z-10 lg:col-span-7 border-b lg:border-b-0 lg:border-r border-[#242832] px-5 sm:px-10 py-10 sm:py-14 flex flex-col justify-between gap-10">
              <div>
                <div className="inline-flex items-center gap-2.5 border border-[#FF4F17] bg-[#FF4F17]/10 px-3 py-1 font-mono text-[11px] uppercase tracking-[0.18em] text-[#FF4F17]">
                  <span className="inline-block h-1.5 w-1.5 bg-[#FF4F17]" aria-hidden="true" />
                  <span>{dict.hero.phaseTag}</span>
                </div>

                <h1 className="mt-7 font-display text-[clamp(3.6rem,7.8vw,6.8rem)] uppercase leading-[0.88] tracking-[-0.015em] text-[#F4F3EF]">
                  {dict.hero.headline}
                </h1>

                <p className="mt-6 max-w-2xl text-base sm:text-lg leading-relaxed text-[#A8AFBC]">
                  {dict.hero.lead}
                </p>
              </div>

              <div className="flex flex-wrap items-center gap-3 pt-2">
                <ScrambleButton
                  label={dict.nav.modHub}
                  href={localizedRoute(locale, "/mods")}
                  variant="primary"
                />
                <ScrambleButton
                  label={dict.hero.ctaGithub}
                  href={siteConfig.githubUrl}
                  target="_blank"
                  rel="noreferrer"
                />
                <ScrambleButton label={dict.hero.ctaDonate} href="#donations" />
              </div>
            </div>

            <div className="relative z-10 lg:col-span-5 bg-[#090A0C] p-5 sm:p-8 flex flex-col justify-center">
              <ArenaTelemetryHero labels={dict.arenaLab} />
            </div>
          </div>
        </section>

        {/* 01 // OPEN ARENA: INTERACTIVE GIANT TYPOGRAPHIC PILLARS + PERFORATED .KPACK STRIP */}
        <section
          id="open-arena"
          className="kairos-reveal-section border-b border-[#242832]"
        >
          <div className="grid lg:grid-cols-12 border-b border-[#242832] bg-[#111318]">
            <div className="lg:col-span-7 border-b lg:border-b-0 lg:border-r border-[#242832] px-5 sm:px-10 py-10">
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.openArena.index} //
              </div>
              <h2 className="mt-2 font-display text-[clamp(2.8rem,5.4vw,4.5rem)] uppercase leading-[0.9] text-[#F4F3EF]">
                {dict.openArena.heading}
              </h2>
            </div>
            <div className="lg:col-span-5 px-5 sm:px-10 py-10 flex items-end">
              <p className="font-mono text-xs leading-relaxed text-[#8A919E]">
                {dict.openArena.sub}
              </p>
            </div>
          </div>

          {/* Typographic Index Accordion/Rail Rows (NOT 3 equal icon boxes) */}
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
                  <div className="lg:col-span-2 border-b lg:border-b-0 lg:border-r border-[#242832] px-5 sm:px-10 py-6 flex items-center gap-3">
                    <span
                      className={`inline-block h-8 w-1.5 transition-colors ${
                        active ? "bg-[#FF4F17]" : "bg-[#242832]"
                      }`}
                      aria-hidden="true"
                    />
                    <span className="font-display text-4xl leading-none text-[#F4F3EF] tabular-nums">
                      0{idx + 1}
                    </span>
                    <span className="font-mono text-[10px] uppercase tracking-[0.14em] text-[#FF4F17]">
                      {pillar.code}
                    </span>
                  </div>
                  <div className="lg:col-span-4 border-b lg:border-b-0 lg:border-r border-[#242832] px-5 sm:px-10 py-6 flex items-center">
                    <h3 className="font-display text-3xl uppercase leading-[0.95] text-[#F4F3EF]">
                      {pillar.title}
                    </h3>
                  </div>
                  <div className="lg:col-span-6 px-5 sm:px-10 py-6 flex items-center">
                    <p className="text-sm leading-relaxed text-[#A8AFBC]">{pillar.body}</p>
                  </div>
                </button>
              );
            })}
          </div>

          {/* Horizontal Perforated .KPACK Starter Strip */}
          <div className="border-t border-[#242832] bg-[#0B0C0F] px-5 sm:px-10 py-10">
            <div className="flex flex-wrap items-end justify-between gap-4 pb-6 border-b border-dashed border-[#2A303D]">
              <div>
                <div className="font-mono text-[10px] uppercase tracking-[0.2em] text-[#FF4F17]">
                  STARTER .KPACK MODULES
                </div>
                <h3 className="mt-1 font-display text-3xl sm:text-4xl uppercase text-[#F4F3EF]">
                  {dict.openArena.examplesTitle}
                </h3>
              </div>
              <p className="max-w-xl font-mono text-xs text-[#8A919E]">
                {dict.openArena.examplesSub}
              </p>
            </div>

            <div className="mt-6 grid gap-4 md:grid-cols-3">
              {dict.openArena.examples.map((ex, idx) => (
                <div
                  key={ex.id}
                  className="kairos-chamfer border border-[#242832] bg-[#111318] p-5 flex flex-col justify-between gap-5"
                >
                  <div>
                    <div className="flex items-center justify-between gap-2 font-mono text-[10px] uppercase tracking-[0.14em]">
                      <span className="text-[#FF4F17]">
                        PACK 0{idx + 1} // {ex.badge}
                      </span>
                      <span className="border border-[#242832] bg-[#090A0C] px-2 py-0.5 text-[#8A919E]">
                        {ex.size}
                      </span>
                    </div>
                    <h4 className="mt-3 font-display text-3xl uppercase leading-none text-[#F4F3EF]">
                      {ex.title}
                    </h4>
                    <p className="mt-2.5 text-sm leading-relaxed text-[#A8AFBC]">{ex.summary}</p>
                  </div>

                  <div className="border-t border-dashed border-[#242832] pt-4 flex items-center justify-between gap-3">
                    <span className="font-mono text-[10px] text-[#8A919E] truncate">
                      {ex.id}.kpack
                    </span>
                    <ScrambleButton label={dict.openArena.downloadCta} href={ex.href} />
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>

        {/* 02 // MANIFESTO (STICKY LAW LEDGER) & 7-CRATE ARCHITECTURE MATRIX */}
        <section id="manifesto" className="kairos-reveal-section border-b border-[#242832]">
          <div className="grid lg:grid-cols-12">
            {/* Sticky Editorial Thesis */}
            <div className="lg:col-span-5 border-b lg:border-b-0 lg:border-r border-[#242832] bg-[#111318] px-5 sm:px-10 py-12">
              <div className="lg:sticky lg:top-20 space-y-8">
                <div>
                  <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                    {dict.manifesto.index} //
                  </div>
                  <h2 className="mt-2 font-display text-[clamp(3rem,5.5vw,4.8rem)] uppercase leading-[0.88] text-[#F4F3EF]">
                    {dict.manifesto.heading}
                  </h2>
                  <p className="mt-4 text-sm sm:text-base leading-relaxed text-[#A8AFBC]">
                    {dict.manifesto.sub}
                  </p>
                </div>

                <div className="border-t border-[#242832] pt-6">
                  <div className="font-mono text-[10px] uppercase tracking-[0.18em] text-[#FF4F17]">
                    {dict.manifesto.licenseTitle}
                  </div>
                  <p className="mt-2 text-xs leading-relaxed text-[#8A919E]">
                    {dict.manifesto.licenseBody}
                  </p>
                  <div className="mt-4 flex flex-wrap gap-2">
                    {dict.manifesto.licenseTags.map((tag) => (
                      <span
                        key={tag}
                        className="border border-[#242832] bg-[#090A0C] px-2.5 py-1 font-mono text-[10px] uppercase tracking-[0.12em] text-[#F4F3EF]"
                      >
                        {tag}
                      </span>
                    ))}
                  </div>
                </div>
              </div>
            </div>

            {/* Laws of Engineering Ledger */}
            <div className="lg:col-span-7 divide-y divide-[#242832] bg-[#090A0C]">
              {dict.manifesto.cards.map((card, idx) => (
                <article
                  key={card.code}
                  className="px-5 sm:px-10 py-8 flex flex-col sm:flex-row sm:items-start gap-6 hover:bg-[#0D0F14] transition-colors"
                >
                  <div className="shrink-0 flex items-center gap-3 sm:w-32">
                    <span className="font-display text-5xl leading-none text-[#FF4F17] tabular-nums">
                      0{idx + 1}
                    </span>
                    <span className="font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E]">
                      {card.code}
                    </span>
                  </div>
                  <div className="flex-1">
                    <h3 className="font-display text-3xl uppercase leading-[0.95] text-[#F4F3EF]">
                      {card.title}
                    </h3>
                    <p className="mt-2.5 text-sm leading-relaxed text-[#A8AFBC]">{card.body}</p>
                  </div>
                </article>
              ))}
            </div>
          </div>

          {/* Integrated 7-Crate Workspace Matrix */}
          <div id="architecture" className="border-t border-[#242832] bg-[#0B0C0F] px-5 sm:px-10 py-12">
            <div className="flex flex-wrap items-end justify-between gap-4 pb-6 border-b border-[#242832]">
              <div>
                <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                  {dict.architecture.index} //
                </div>
                <h2 className="mt-2 font-display text-[clamp(2.4rem,4.5vw,3.8rem)] uppercase leading-[0.9] text-[#F4F3EF]">
                  {dict.architecture.heading}
                </h2>
              </div>
              <p className="max-w-md font-mono text-xs text-[#8A919E]">{dict.architecture.sub}</p>
            </div>

            <div className="mt-6 overflow-x-auto border border-[#242832]">
              <table className="w-full border-collapse text-left font-mono text-xs">
                <thead className="border-b border-[#242832] bg-[#111318] text-[10px] uppercase tracking-[0.16em] text-[#8A919E]">
                  <tr>
                    <th className="px-4 py-3 border-r border-[#242832]">{dict.architecture.colCrate}</th>
                    <th className="px-4 py-3 border-r border-[#242832]">{dict.architecture.colRole}</th>
                    <th className="px-4 py-3 border-r border-[#242832]">{dict.architecture.colTech}</th>
                    <th className="px-4 py-3">{dict.architecture.colStatus}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[#242832] bg-[#090A0C]">
                  {dict.architecture.crates.map((crate) => (
                    <tr key={crate.name} className="hover:bg-[#111318] transition-colors">
                      <td className="px-4 py-3.5 border-r border-[#242832] font-bold text-[#F4F3EF]">
                        {crate.name}
                      </td>
                      <td className="px-4 py-3.5 border-r border-[#242832] text-[#A8AFBC]">
                        {crate.role}
                      </td>
                      <td className="px-4 py-3.5 border-r border-[#242832] text-[#8A919E]">
                        {crate.tech}
                      </td>
                      <td className="px-4 py-3.5 text-[#18D26E] uppercase tracking-[0.1em]">
                        {crate.status}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </section>

        {/* 03 // FIGHTER ROSTER: 50/50 SPLIT POSTER CARDS */}
        <section id="roster" className="kairos-reveal-section border-b border-[#242832]">
          <div className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-10 flex flex-wrap items-end justify-between gap-4">
            <div>
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.roster.index} //
              </div>
              <h2 className="mt-2 font-display text-[clamp(2.8rem,5vw,4.4rem)] uppercase leading-[0.9] text-[#F4F3EF]">
                {dict.roster.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8A919E]">{dict.roster.sub}</p>
          </div>

          <div className="grid md:grid-cols-2 divide-y md:divide-y-0 md:divide-x divide-[#242832]">
            {dict.roster.fighters.map((fighter, idx) => {
              const statRows = [
                { label: dict.roster.statSpeed, value: fighter.ratings.speed },
                { label: dict.roster.statRange, value: fighter.ratings.range },
                { label: dict.roster.statDamage, value: fighter.ratings.damage },
                { label: dict.roster.statDefense, value: fighter.ratings.defense },
              ];
              return (
                <article
                  key={fighter.id}
                  className="relative overflow-hidden bg-[#090A0C] p-6 sm:p-10 flex flex-col justify-between gap-6"
                >
                  <div
                    className="pointer-events-none select-none absolute right-4 top-2 font-display text-[9rem] leading-none text-[#111318]"
                    aria-hidden="true"
                  >
                    0{idx + 1}
                  </div>

                  <div className="relative z-10">
                    <div className="flex items-center justify-between gap-3">
                      <span className="font-mono text-[10px] uppercase tracking-[0.18em] text-[#8A919E]">
                        {dict.roster.archetypeLabel} //{" "}
                        <strong style={{ color: fighter.accentHex }}>{fighter.archetype}</strong>
                      </span>
                      <span
                        className="border px-2.5 py-0.5 font-mono text-[10px] font-bold uppercase tracking-[0.14em]"
                        style={{
                          borderColor: fighter.accentHex,
                          color: fighter.accentHex,
                        }}
                      >
                        {fighter.id}
                      </span>
                    </div>

                    <div className="mt-5 flex items-stretch gap-4">
                      <div
                        className="w-2 shrink-0"
                        style={{ backgroundColor: fighter.accentHex }}
                        aria-hidden="true"
                      />
                      <div>
                        <h3 className="font-display text-6xl uppercase leading-[0.86] text-[#F4F3EF]">
                          {fighter.name}
                        </h3>
                        <div className="mt-1.5 font-mono text-xs uppercase tracking-[0.14em] text-[#8A919E]">
                          {fighter.title}
                        </div>
                      </div>
                    </div>

                    <p className="mt-6 text-sm leading-relaxed text-[#A8AFBC]">{fighter.bio}</p>
                  </div>

                  <div className="relative z-10 space-y-5">
                    <div className="grid grid-cols-2 gap-3 border-t border-[#242832] pt-5 font-mono text-[11px]">
                      {statRows.map((stat) => (
                        <div key={stat.label} className="flex items-center justify-between gap-2">
                          <span className="text-[#8A919E]">{stat.label}</span>
                          <div className="flex gap-1" aria-label={`${stat.label}: ${stat.value}/5`}>
                            {[1, 2, 3, 4, 5].map((pip) => (
                              <span
                                key={pip}
                                className="inline-block h-2.5 w-3 border border-[#242832]"
                                style={{
                                  backgroundColor:
                                    pip <= stat.value ? fighter.accentHex : "#111318",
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
                        {fighter.signatureMoves.map((move) => (
                          <span
                            key={move}
                            className="border border-[#242832] bg-[#111318] px-2.5 py-1 font-mono text-[11px] text-[#F4F3EF]"
                          >
                            {move}
                          </span>
                        ))}
                      </div>
                    </div>
                  </div>
                </article>
              );
            })}
          </div>
        </section>

        {/* 04 // ROADMAP SWITCHBOARD & EDITORIAL DEVLOG READER */}
        <section id="roadmap" className="kairos-reveal-section border-b border-[#242832]">
          <div className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-10 flex flex-wrap items-end justify-between gap-4">
            <div>
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.roadmap.index} //
              </div>
              <h2 className="mt-2 font-display text-[clamp(2.8rem,5vw,4.2rem)] uppercase leading-[0.9] text-[#F4F3EF]">
                {dict.roadmap.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8A919E]">{dict.roadmap.sub}</p>
          </div>

          <div className="grid grid-cols-2 lg:grid-cols-4 border-b border-[#242832]">
            {dict.roadmap.phases.map((phase) => {
              const selected = phase.id === activePhase?.id;
              return (
                <button
                  key={phase.id}
                  type="button"
                  onClick={() => setActivePhaseId(phase.id)}
                  className={`border-r last:border-r-0 border-b lg:border-b-0 border-[#242832] p-5 text-left transition-colors cursor-pointer ${
                    selected ? "bg-[#171A21]" : "bg-[#090A0C] hover:bg-[#111318]"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2 font-mono text-[10px] uppercase tracking-[0.14em]">
                    <span className={selected ? "text-[#FF4F17] font-bold" : "text-[#8A919E]"}>
                      {phase.badge}
                    </span>
                    <span
                      className={
                        phase.status === "complete"
                          ? "text-[#18D26E]"
                          : phase.status === "active"
                            ? "text-[#E5A91A]"
                            : "text-[#8A919E]"
                      }
                    >
                      {phase.statusLabel}
                    </span>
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
                {activePhase.badge} // {activePhase.statusLabel}
              </div>
              <h3 className="mt-2 font-display text-3xl uppercase text-[#F4F3EF]">
                {activePhase.title}
              </h3>
              <p className="mt-2 max-w-3xl text-sm text-[#A8AFBC]">{activePhase.summary}</p>
              <ul className="mt-6 grid gap-3 sm:grid-cols-2">
                {activePhase.items.map((item) => (
                  <li
                    key={item.text}
                    className="flex items-start gap-3 border border-[#242832] bg-[#111318] p-3.5 font-mono text-xs"
                  >
                    <span
                      className={`mt-0.5 inline-block border px-1.5 py-0.5 text-[10px] ${
                        item.done
                          ? "border-[#18D26E] text-[#18D26E]"
                          : "border-[#242832] text-[#8A919E]"
                      }`}
                    >
                      {item.done ? "OK" : ".."}
                    </span>
                    <span className={item.done ? "text-[#F4F3EF]" : "text-[#8A919E]"}>
                      {item.text}
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          )}
        </section>

        {/* 05 // EDITORIAL DEVLOG READER */}
        <section id="devlog" className="kairos-reveal-section border-b border-[#242832]">
          <div className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-10 flex flex-wrap items-end justify-between gap-4">
            <div>
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.devlog.index} //
              </div>
              <h2 className="mt-2 font-display text-[clamp(2.8rem,5vw,4.2rem)] uppercase leading-[0.9] text-[#F4F3EF]">
                {dict.devlog.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8A919E]">{dict.devlog.sub}</p>
          </div>

          {devlogs.length === 0 ? (
            <div className="px-5 sm:px-10 py-10 font-mono text-xs text-[#8A919E]">
              {dict.devlog.empty}
            </div>
          ) : (
            <div className="divide-y divide-[#242832]">
              {devlogs.map((post) => {
                const open = expandedSlug === post.slug;
                return (
                  <article key={post.slug} className="bg-[#090A0C]">
                    <div className="px-5 sm:px-10 py-6 flex flex-wrap items-center justify-between gap-4 hover:bg-[#111318] transition-colors">
                      <div>
                        <div className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#8A919E]">
                          {post.date} // {post.wordCount} WORDS // {dict.devlog.readingLabel}
                        </div>
                        <h3 className="mt-1.5 font-display text-3xl uppercase leading-none text-[#F4F3EF]">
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

        {/* 06 // INFRASTRUCTURE LEDGER & SUPPORT */}
        <section id="donations" className="kairos-reveal-section px-5 sm:px-10 py-14 bg-[#090A0C]">
          <div className="mb-8 flex flex-wrap items-end justify-between gap-4 border-b border-[#242832] pb-5">
            <div>
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {dict.donations.index} //
              </div>
              <h2 className="mt-2 font-display text-[clamp(2.8rem,5vw,4.2rem)] uppercase leading-[0.9] text-[#F4F3EF]">
                {dict.donations.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8A919E]">{dict.donations.sub}</p>
          </div>

          <div className="mb-8 border border-[#242832] bg-[#111318] p-6">
            <div className="flex flex-wrap items-center justify-between gap-4 font-mono text-xs">
              <div>
                <div className="text-[#F4F3EF] font-bold uppercase tracking-[0.12em]">
                  {dict.donations.goalTitle}
                </div>
                <div className="mt-1 text-[11px] text-[#8A919E]">{dict.donations.goalSubtitle}</div>
              </div>
              <div className="text-right tabular-nums">
                <span className="font-display text-3xl text-[#18D26E]">
                  {dict.donations.currentFormatted}
                </span>{" "}
                <span className="text-[#8A919E]">/ {dict.donations.targetFormatted}</span>{" "}
                <span className="ml-2 border border-[#242832] bg-[#090A0C] px-2 py-0.5 text-[11px] text-[#F4F3EF]">
                  {goalPct}%
                </span>
              </div>
            </div>
            <div className="mt-4 h-2.5 border border-[#242832] bg-[#090A0C]">
              <div
                className="h-full bg-[#18D26E] transition-all duration-300"
                style={{ width: `${Math.max(2, goalPct)}%` }}
              />
            </div>
          </div>

          <div className="grid gap-4 md:grid-cols-2">
            {donationOrder.map((kind, idx) => {
              const isHighlighted = idx < 2;
              if (kind === "pix") {
                return (
                  <div
                    key="pix"
                    className={`border p-6 bg-[#111318] ${
                      isHighlighted ? "border-[#18D26E]/60" : "border-[#242832]"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <h3 className="font-display text-3xl uppercase text-[#F4F3EF]">
                        {dict.donations.pix.title}
                      </h3>
                      {isHighlighted && (
                        <span className="border border-[#18D26E] px-2 py-0.5 font-mono text-[10px] text-[#18D26E]">
                          {dict.donations.priorityTag}
                        </span>
                      )}
                    </div>
                    <p className="mt-2 text-sm text-[#A8AFBC]">{dict.donations.pix.desc}</p>

                    <div className="mt-4 flex flex-col sm:flex-row gap-4 items-start">
                      <div className="border border-[#242832] bg-[#F4F3EF] p-2 shrink-0">
                        <svg viewBox="0 0 64 64" className="h-20 w-20" aria-label={dict.donations.pix.qrLabel}>
                          <rect width="64" height="64" fill="#F4F3EF" />
                          <rect x="6" y="6" width="18" height="18" stroke="#090A0C" strokeWidth="4" fill="none" />
                          <rect x="12" y="12" width="6" height="6" fill="#090A0C" />
                          <rect x="40" y="6" width="18" height="18" stroke="#090A0C" strokeWidth="4" fill="none" />
                          <rect x="46" y="12" width="6" height="6" fill="#090A0C" />
                          <rect x="6" y="40" width="18" height="18" stroke="#090A0C" strokeWidth="4" fill="none" />
                          <rect x="12" y="46" width="6" height="6" fill="#090A0C" />
                          <rect x="30" y="10" width="5" height="5" fill="#090A0C" />
                          <rect x="30" y="22" width="6" height="12" fill="#090A0C" />
                          <rect x="40" y="34" width="14" height="6" fill="#090A0C" />
                          <rect x="32" y="42" width="8" height="14" fill="#090A0C" />
                          <rect x="46" y="46" width="10" height="10" fill="#FF4F17" />
                        </svg>
                      </div>

                      <div className="flex-1 space-y-2.5 w-full">
                        <div className="font-mono text-[11px] text-[#8A919E]">
                          {dict.donations.pix.beneficiaryLabel}:{" "}
                          <span className="text-[#F4F3EF]">{siteConfig.donations.pix.beneficiary}</span>
                        </div>
                        <div className="border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF] break-all">
                          {siteConfig.donations.pix.key}
                        </div>
                        <ScrambleButton
                          label={pixCopied ? dict.donations.pix.copiedBtn : dict.donations.pix.copyBtn}
                          variant={pixCopied ? "active" : "primary"}
                          onClick={handleCopyPix}
                        />
                      </div>
                    </div>
                  </div>
                );
              }

              if (kind === "apoiase") {
                return (
                  <div
                    key="apoiase"
                    className={`border p-6 bg-[#111318] flex flex-col justify-between ${
                      isHighlighted ? "border-[#18D26E]/60" : "border-[#242832]"
                    }`}
                  >
                    <div>
                      <div className="flex items-center justify-between gap-2">
                        <h3 className="font-display text-3xl uppercase text-[#F4F3EF]">
                          {dict.donations.apoiase.title}
                        </h3>
                        {isHighlighted && (
                          <span className="border border-[#18D26E] px-2 py-0.5 font-mono text-[10px] text-[#18D26E]">
                            {dict.donations.priorityTag}
                          </span>
                        )}
                      </div>
                      <p className="mt-2 text-sm text-[#A8AFBC]">{dict.donations.apoiase.desc}</p>
                      <div className="mt-3 font-mono text-xs text-[#8A919E]">
                        {siteConfig.donations.apoiase.handle}
                      </div>
                    </div>
                    <div className="mt-5">
                      <ScrambleButton
                        label={dict.donations.apoiase.cta}
                        href={siteConfig.donations.apoiase.url}
                        target="_blank"
                        rel="noreferrer"
                      />
                    </div>
                  </div>
                );
              }

              if (kind === "kofi") {
                return (
                  <div
                    key="kofi"
                    className={`border p-6 bg-[#111318] flex flex-col justify-between ${
                      isHighlighted ? "border-[#FF4F17]/70" : "border-[#242832]"
                    }`}
                  >
                    <div>
                      <div className="flex items-center justify-between gap-2">
                        <h3 className="font-display text-3xl uppercase text-[#F4F3EF]">
                          {dict.donations.kofi.title}
                        </h3>
                        {isHighlighted && (
                          <span className="border border-[#FF4F17] px-2 py-0.5 font-mono text-[10px] text-[#FF4F17]">
                            {dict.donations.priorityTag}
                          </span>
                        )}
                      </div>
                      <p className="mt-2 text-sm text-[#A8AFBC]">{dict.donations.kofi.desc}</p>
                      <div className="mt-3 font-mono text-xs text-[#8A919E]">
                        {siteConfig.donations.kofi.handle}
                      </div>
                    </div>
                    <div className="mt-5">
                      <ScrambleButton
                        label={dict.donations.kofi.cta}
                        href={siteConfig.donations.kofi.url}
                        target="_blank"
                        rel="noreferrer"
                        variant={isHighlighted ? "primary" : "secondary"}
                      />
                    </div>
                  </div>
                );
              }

              return (
                <div
                  key="sponsors"
                  className={`border p-6 bg-[#111318] flex flex-col justify-between ${
                    isHighlighted ? "border-[#FF4F17]/70" : "border-[#242832]"
                  }`}
                >
                  <div>
                    <div className="flex items-center justify-between gap-2">
                      <h3 className="font-display text-3xl uppercase text-[#F4F3EF]">
                        {dict.donations.sponsors.title}
                      </h3>
                      {isHighlighted && (
                        <span className="border border-[#FF4F17] px-2 py-0.5 font-mono text-[10px] text-[#FF4F17]">
                          {dict.donations.priorityTag}
                        </span>
                      )}
                    </div>
                    <p className="mt-2 text-sm text-[#A8AFBC]">{dict.donations.sponsors.desc}</p>
                    <div className="mt-3 font-mono text-xs text-[#8A919E]">
                      {siteConfig.donations.githubSponsors.handle}
                    </div>
                  </div>
                  <div className="mt-5">
                    <ScrambleButton
                      label={dict.donations.sponsors.cta}
                      href={siteConfig.donations.githubSponsors.url}
                      target="_blank"
                      rel="noreferrer"
                    />
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      </main>

      <footer className="border-t border-[#242832] bg-[#07080A] px-5 sm:px-8 py-8">
        <div className="mx-auto flex max-w-[1440px] flex-wrap items-center justify-between gap-4 font-mono text-[11px] text-[#8A919E]">
          <div>{dict.footer.copyright}</div>
          <div>{dict.footer.licenseNote}</div>
          <div>{dict.footer.buildNote}</div>
        </div>
      </footer>
    </div>
  );
}
