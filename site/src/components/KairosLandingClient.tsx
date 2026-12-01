"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import gsap from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { siteConfig } from "@/lib/siteConfig";
import { DICTIONARIES, getDictionary } from "@/locales";
import type { DevlogPost, SiteLocale } from "@/locales/types";
import { SUPPORTED_LOCALES } from "@/locales/types";
import { ArenaTelemetryHero } from "./ArenaTelemetryHero";
import { ScrambleButton } from "./ScrambleButton";

gsap.registerPlugin(ScrollTrigger);

interface KairosLandingClientProps {
  initialLocale: SiteLocale;
  devlogsByLocale: Record<SiteLocale, DevlogPost[]>;
}

const LOCALE_LABELS: Record<SiteLocale, string> = {
  en: "EN",
  "pt-BR": "PT-BR",
  es: "ES",
};

function isVideoMedia(url?: string): boolean {
  if (!url) return false;
  const lower = url.toLowerCase();
  return lower.endsWith(".mp4") || lower.endsWith(".webm");
}

export function KairosLandingClient({
  initialLocale,
  devlogsByLocale,
}: KairosLandingClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const [activePhaseId, setActivePhaseId] = useState<string>("phase-3");
  const [expandedSlug, setExpandedSlug] = useState<string | null>(
    devlogsByLocale[initialLocale]?.[0]?.slug ?? null,
  );
  const [readProgress, setReadProgress] = useState<number>(0);
  const [pixCopied, setPixCopied] = useState<boolean>(false);

  const rootRef = useRef<HTMLDivElement | null>(null);
  const articleRef = useRef<HTMLElement | null>(null);
  const dict = useMemo(() => getDictionary(locale), [locale]);
  const posts = devlogsByLocale[locale] ?? devlogsByLocale.en ?? [];

  const switchLocale = (next: SiteLocale) => {
    setLocale(next);
    const nextDict = DICTIONARIES[next] ?? DICTIONARIES.en;
    if (typeof document !== "undefined") {
      document.documentElement.lang = next;
      document.title = nextDict.meta.title;
    }
    if (typeof window !== "undefined") {
      window.history.replaceState(null, "", `/${next}/`);
    }
    const firstPost = devlogsByLocale[next]?.[0] ?? null;
    setExpandedSlug(firstPost ? firstPost.slug : null);
  };

  // Choreographed Frame-Data GSAP entrance & section reveals
  useEffect(() => {
    const prefersReduced =
      typeof window !== "undefined" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (prefersReduced || !rootRef.current) return;

    const ctx = gsap.context(() => {
      gsap.from(".kairos-hero-stagger", {
        y: 18,
        opacity: 0,
        duration: 0.42,
        stagger: 0.06,
        ease: "power3.out",
        clearProps: "transform",
      });

      gsap.utils.toArray<HTMLElement>(".kairos-reveal-section").forEach((el) => {
        gsap.from(el, {
          y: 20,
          opacity: 0,
          duration: 0.38,
          ease: "power2.out",
          clearProps: "transform",
          scrollTrigger: {
            trigger: el,
            start: "top 88%",
            once: true,
          },
        });
      });
    }, rootRef);

    return () => ctx.revert();
  }, []);

  // Reading progress bar when a devlog article is open
  useEffect(() => {
    if (!expandedSlug) {
      setReadProgress(0);
      return;
    }
    const onScroll = () => {
      const el = articleRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      const total = Math.max(1, rect.height - window.innerHeight * 0.45);
      const passed = Math.max(0, window.innerHeight * 0.55 - rect.top);
      setReadProgress(Math.min(100, Math.round((passed / total) * 100)));
    };
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, [expandedSlug]);

  const handleCopyPix = async () => {
    try {
      await navigator.clipboard.writeText(siteConfig.donations.pix.key);
      setPixCopied(true);
      window.setTimeout(() => setPixCopied(false), 2200);
    } catch {
      setPixCopied(false);
    }
  };

  const activePhase =
    dict.roadmap.phases.find((p) => p.id === activePhaseId) ?? dict.roadmap.phases[0]!;

  const goal = siteConfig.donations.infraGoal;
  const isBrazilLocale = locale === "pt-BR";
  const currentNum = isBrazilLocale ? goal.currentBrl : goal.currentUsd;
  const targetNum = isBrazilLocale ? goal.targetBrl : goal.targetUsd;
  const goalPct = targetNum > 0 ? Math.min(100, Math.round((currentNum / targetNum) * 100)) : 0;

  const activeLocaleIndex = Math.max(0, SUPPORTED_LOCALES.indexOf(locale));

  const donationOrder: ("pix" | "apoiase" | "kofi" | "sponsors")[] = isBrazilLocale
    ? ["pix", "apoiase", "kofi", "sponsors"]
    : ["kofi", "sponsors", "pix", "apoiase"];

  return (
    <div ref={rootRef} className="min-h-screen bg-[#0B0C0E] text-[#F4F5F6]">
      {/* Architectural Top Bar */}
      <header className="sticky top-0 z-50 border-b border-[#252932] bg-[#0B0C0E]/95 backdrop-blur-xs">
        <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-4 px-4 sm:px-6 py-3">
          <div className="flex items-center gap-4">
            <a
              href="#top"
              className="border border-[#FF4F17] bg-[#FF4F17]/10 px-2.5 py-1 font-mono text-xs font-bold tracking-[0.22em] text-[#F4F5F6]"
            >
              {siteConfig.project}
            </a>
            <nav className="hidden md:flex items-center gap-6 font-mono text-[11px] uppercase tracking-[0.14em] text-[#9AA3B2]">
              <a href="#manifesto" className="hover:text-[#F3F1EC] transition-colors">
                {dict.nav.manifesto}
              </a>
              <a href="#architecture" className="hover:text-[#F3F1EC] transition-colors">
                {dict.nav.architecture}
              </a>
              <a href="#roster" className="hover:text-[#F3F1EC] transition-colors">
                {dict.nav.roster}
              </a>
              <a href="#roadmap" className="hover:text-[#F3F1EC] transition-colors">
                {dict.nav.roadmap}
              </a>
              <a href="#devlog" className="hover:text-[#F3F1EC] transition-colors">
                {dict.nav.devlog}
              </a>
              <a href={`/${locale}/mods/`} className="text-[#FF3B1D] hover:text-[#F3F1EC] transition-colors">
                {dict.nav.modHub}
              </a>
              <a href="#donations" className="hover:text-[#F3F1EC] transition-colors">
                {dict.nav.donations}
              </a>
            </nav>
          </div>

          <div className="flex items-center gap-3">
            {/* Sliding Indicator Rectilinear Locale Selector */}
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
                  className={`relative z-10 px-2.5 py-1 text-center tracking-[0.12em] transition-colors cursor-pointer ${
                    locale === loc ? "text-[#090A0D] font-bold" : "text-[#9AA3B2] hover:text-[#F3F1EC]"
                  }`}
                >
                  {LOCALE_LABELS[loc]}
                </button>
              ))}
            </div>

            <ScrambleButton
              label={dict.nav.github}
              href={siteConfig.githubUrl}
              target="_blank"
              rel="noreferrer"
              className="hidden sm:inline-flex"
            />
          </div>
        </div>
      </header>

      {/* Hero Section */}
      <main id="top" className="mx-auto max-w-7xl border-x border-[#22262E]">
        <section className="border-b border-[#22262E] px-4 sm:px-8 py-12 lg:py-16">
          <div className="grid gap-10 lg:grid-cols-12 lg:items-start">
            <div className="lg:col-span-6 space-y-6">
              <div className="kairos-hero-stagger inline-block border border-[#FF3B1D]/70 bg-[#FF3B1D]/10 px-3 py-1 font-mono text-[11px] tracking-[0.16em] text-[#FF3B1D]">
                {dict.hero.phaseTag}
              </div>

              <h1 className="kairos-hero-stagger text-3xl sm:text-5xl font-bold tracking-[-0.03em] leading-[1.03] text-[#F3F1EC]">
                {dict.hero.headline}
              </h1>

              <p className="kairos-hero-stagger max-w-xl text-base leading-relaxed text-[#AEB6C4]">
                {dict.hero.lead}
              </p>

              <div className="kairos-hero-stagger flex flex-wrap gap-3 pt-1">
                <ScrambleButton
                  label={dict.hero.ctaGithub}
                  href={siteConfig.githubUrl}
                  target="_blank"
                  rel="noreferrer"
                  variant="primary"
                />
                <ScrambleButton label={dict.hero.ctaDonate} href="#donations" />
              </div>

              <div className="kairos-hero-stagger grid grid-cols-2 border border-[#22262E] bg-[#0D1016]">
                {dict.hero.specs.map((spec, idx) => (
                  <div
                    key={spec.label}
                    className={`p-3 font-mono ${
                      idx % 2 === 0 ? "border-r border-[#22262E]" : ""
                    } ${idx < 2 ? "border-b border-[#22262E]" : ""}`}
                  >
                    <div className="text-[10px] tracking-[0.14em] text-[#7A869A]">
                      {spec.label}
                    </div>
                    <div className="mt-1 text-xs text-[#F3F1EC]">{spec.value}</div>
                  </div>
                ))}
              </div>
            </div>

            <div className="kairos-hero-stagger lg:col-span-6">
              <ArenaTelemetryHero labels={dict.arenaLab} />
            </div>
          </div>
        </section>

        {/* 00 // Open 3D Arena Pillars & Official Downloadable Examples */}
        <section
          id="open-arena"
          className="kairos-reveal-section border-b border-[#252932] bg-[#0B0C0E] px-4 sm:px-8 py-14"
        >
          <div className="mb-8 flex flex-wrap items-end justify-between gap-4 border-b border-[#252932] pb-4">
            <div>
              <div className="font-mono text-xs tracking-[0.16em] text-[#FF4F17]">
                {dict.openArena.index} //
              </div>
              <h2 className="mt-1 text-2xl sm:text-3xl font-bold tracking-tight text-[#F4F5F6]">
                {dict.openArena.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8C93A1]">{dict.openArena.sub}</p>
          </div>

          <div className="grid gap-px border border-[#252932] bg-[#252932] md:grid-cols-3">
            {dict.openArena.pillars.map((pillar) => (
              <article
                key={pillar.code}
                className="bg-[#121418] p-6 transition-colors hover:bg-[#181B21]"
              >
                <div className="font-mono text-[10px] tracking-[0.18em] text-[#FF4F17]">
                  {pillar.code}
                </div>
                <h3 className="mt-2 text-lg font-bold text-[#F4F5F6]">{pillar.title}</h3>
                <p className="mt-2.5 text-sm leading-relaxed text-[#8C93A1]">{pillar.body}</p>
              </article>
            ))}
          </div>

          <div className="mt-8 border border-[#252932] bg-[#121418] p-6 space-y-5">
            <div className="flex flex-wrap items-baseline justify-between gap-3">
              <div>
                <h3 className="text-lg font-bold tracking-tight text-[#F4F5F6]">
                  {dict.openArena.examplesTitle}
                </h3>
                <p className="mt-1 font-mono text-xs text-[#8C93A1]">
                  {dict.openArena.examplesSub}
                </p>
              </div>
              <a
                href={`/${locale}/mods/`}
                className="border border-[#252932] bg-[#181B21] px-3 py-1.5 font-mono text-[11px] uppercase tracking-[0.14em] text-[#F4F5F6] hover:border-[#FF4F17] transition-colors"
              >
                {dict.nav.modHub} →
              </a>
            </div>

            <div className="grid gap-4 md:grid-cols-3">
              {dict.openArena.examples.map((ex) => (
                <div
                  key={ex.id}
                  className="flex flex-col justify-between border border-[#252932] bg-[#0B0C0E] p-4 space-y-4 hover:border-[#FF4F17] transition-colors"
                >
                  <div className="space-y-2">
                    <div className="flex items-center justify-between gap-2 font-mono text-[10px] tracking-[0.14em]">
                      <span className="text-[#FF4F17]">{ex.badge}</span>
                      <span className="text-[#8C93A1]">{ex.size}</span>
                    </div>
                    <h4 className="text-base font-bold text-[#F4F5F6]">{ex.title}</h4>
                    <p className="text-xs leading-relaxed text-[#8C93A1]">{ex.summary}</p>
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    <a
                      href={ex.href}
                      download
                      className="border border-[#FF4F17] bg-[#FF4F17] px-3 py-2 text-center font-mono text-[11px] font-bold uppercase tracking-[0.1em] text-[#0B0C0E] hover:bg-[#FF6938] transition-colors"
                    >
                      {dict.openArena.downloadCta}
                    </a>
                    <a
                      href={`kairos://mod/${ex.id}`}
                      className="border border-[#252932] bg-[#121418] px-3 py-2 text-center font-mono text-[11px] uppercase tracking-[0.1em] text-[#F4F5F6] hover:border-[#F4F5F6] transition-colors"
                    >
                      kairos://
                    </a>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>

        {/* 01 // Manifesto */}
        <section
          id="manifesto"
          className="kairos-reveal-section border-b border-[#22262E] px-4 sm:px-8 py-14"
        >
          <div className="mb-8 flex flex-wrap items-end justify-between gap-4 border-b border-[#22262E] pb-4">
            <div>
              <div className="font-mono text-xs tracking-[0.16em] text-[#FF3B1D]">
                {dict.manifesto.index} //
              </div>
              <h2 className="mt-1 text-2xl sm:text-3xl font-bold tracking-tight">
                {dict.manifesto.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8D96A6]">{dict.manifesto.sub}</p>
          </div>

          <div className="grid gap-px bg-[#22262E] border border-[#22262E] md:grid-cols-2">
            {dict.manifesto.cards.map((card) => (
              <article
                key={card.code}
                className="bg-[#0B0D12] p-6 transition-colors hover:bg-[#10141C]"
              >
                <div className="font-mono text-[11px] tracking-[0.16em] text-[#18D26E]">
                  {card.code}
                </div>
                <h3 className="mt-2 text-xl font-bold text-[#F3F1EC]">{card.title}</h3>
                <p className="mt-3 text-sm leading-relaxed text-[#AEB6C4]">{card.body}</p>
              </article>
            ))}
          </div>

          <div className="mt-6 border border-[#22262E] bg-[#0D1016] p-6">
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div>
                <h3 className="text-lg font-bold text-[#F3F1EC]">{dict.manifesto.licenseTitle}</h3>
                <p className="mt-1 max-w-3xl text-sm text-[#AEB6C4]">
                  {dict.manifesto.licenseBody}
                </p>
              </div>
              <div className="flex flex-wrap gap-2 font-mono text-[11px]">
                {dict.manifesto.licenseTags.map((tag) => (
                  <span key={tag} className="border border-[#2D333F] bg-[#090A0D] px-2.5 py-1 text-[#D8DEE9]">
                    {tag}
                  </span>
                ))}
              </div>
            </div>
          </div>
        </section>

        {/* 02 // Architecture Matrix */}
        <section
          id="architecture"
          className="kairos-reveal-section border-b border-[#22262E] px-4 sm:px-8 py-14"
        >
          <div className="mb-8 flex flex-wrap items-end justify-between gap-4 border-b border-[#22262E] pb-4">
            <div>
              <div className="font-mono text-xs tracking-[0.16em] text-[#FF3B1D]">
                {dict.architecture.index} //
              </div>
              <h2 className="mt-1 text-2xl sm:text-3xl font-bold tracking-tight">
                {dict.architecture.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8D96A6]">{dict.architecture.sub}</p>
          </div>

          <div className="overflow-x-auto border border-[#22262E]">
            <table className="w-full border-collapse text-left font-mono text-xs">
              <thead>
                <tr className="border-b border-[#22262E] bg-[#0D1016] text-[10px] tracking-[0.16em] text-[#7A869A]">
                  <th className="p-3.5">{dict.architecture.colCrate}</th>
                  <th className="p-3.5">{dict.architecture.colRole}</th>
                  <th className="p-3.5">{dict.architecture.colTech}</th>
                  <th className="p-3.5">{dict.architecture.colStatus}</th>
                </tr>
              </thead>
              <tbody>
                {dict.architecture.crates.map((row) => (
                  <tr
                    key={row.name}
                    className="border-b last:border-b-0 border-[#1C2029] bg-[#0B0D12] hover:bg-[#11151E] transition-colors"
                  >
                    <td className="p-3.5 font-bold text-[#F3F1EC] whitespace-nowrap">{row.name}</td>
                    <td className="p-3.5 font-sans text-sm text-[#AEB6C4]">{row.role}</td>
                    <td className="p-3.5 text-[#9AA3B2] whitespace-nowrap">{row.tech}</td>
                    <td className="p-3.5 whitespace-nowrap">
                      <span className="border border-[#18D26E]/60 bg-[#18D26E]/10 px-2 py-0.5 text-[10px] tracking-[0.12em] text-[#18D26E]">
                        {row.status}
                      </span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        {/* 03 // Official Core Pack Roster */}
        <section
          id="roster"
          className="kairos-reveal-section border-b border-[#22262E] px-4 sm:px-8 py-14"
        >
          <div className="mb-8 flex flex-wrap items-end justify-between gap-4 border-b border-[#22262E] pb-4">
            <div>
              <div className="font-mono text-xs tracking-[0.16em] text-[#FF3B1D]">
                {dict.roster.index} //
              </div>
              <h2 className="mt-1 text-2xl sm:text-3xl font-bold tracking-tight">
                {dict.roster.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8D96A6]">{dict.roster.sub}</p>
          </div>

          <div className="grid gap-6 md:grid-cols-2">
            {dict.roster.fighters.map((fighter) => {
              const statRows = [
                { label: dict.roster.statSpeed, value: fighter.ratings.speed },
                { label: dict.roster.statRange, value: fighter.ratings.range },
                { label: dict.roster.statDamage, value: fighter.ratings.damage },
                { label: dict.roster.statDefense, value: fighter.ratings.defense },
              ];
              return (
                <article
                  key={fighter.id}
                  className="border border-[#22262E] bg-[#0B0D12] p-6 relative"
                  style={{ borderTopWidth: "3px", borderTopColor: fighter.accentHex }}
                >
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div>
                      <div className="font-mono text-[10px] tracking-[0.18em] text-[#7A869A]">
                        {dict.roster.archetypeLabel} //{" "}
                        <span style={{ color: fighter.accentHex }}>{fighter.archetype}</span>
                      </div>
                      <h3 className="mt-1.5 text-2xl font-bold tracking-tight text-[#F3F1EC]">
                        {fighter.name}
                      </h3>
                      <div className="font-mono text-xs text-[#9AA3B2]">{fighter.title}</div>
                    </div>
                    <span
                      className="border px-2.5 py-1 font-mono text-[11px] font-bold tracking-[0.14em] uppercase"
                      style={{
                        borderColor: fighter.accentHex,
                        color: fighter.accentHex,
                        backgroundColor: `${fighter.accentHex}14`,
                      }}
                    >
                      {fighter.id}
                    </span>
                  </div>

                  <p className="mt-4 text-sm leading-relaxed text-[#AEB6C4]">{fighter.bio}</p>

                  <div className="mt-5 grid grid-cols-2 gap-3 border-t border-[#1C2029] pt-4 font-mono text-[11px]">
                    {statRows.map((stat) => (
                      <div key={stat.label} className="flex items-center justify-between gap-2">
                        <span className="text-[#8D96A6]">{stat.label}</span>
                        <div className="flex gap-1" aria-label={`${stat.label}: ${stat.value}/5`}>
                          {[1, 2, 3, 4, 5].map((pip) => (
                            <span
                              key={pip}
                              className="inline-block h-2.5 w-3 border border-[#2A303C]"
                              style={{
                                backgroundColor:
                                  pip <= stat.value ? fighter.accentHex : "#0D1016",
                              }}
                            />
                          ))}
                        </div>
                      </div>
                    ))}
                  </div>

                  <div className="mt-5 border-t border-[#1C2029] pt-4">
                    <div className="font-mono text-[10px] tracking-[0.14em] text-[#7A869A]">
                      {dict.roster.movesLabel}
                    </div>
                    <div className="mt-2 flex flex-wrap gap-2">
                      {fighter.signatureMoves.map((move) => (
                        <span
                          key={move}
                          className="border border-[#2A303C] bg-[#0D1016] px-2 py-0.5 font-mono text-[11px] text-[#D8DEE9]"
                        >
                          {move}
                        </span>
                      ))}
                    </div>
                  </div>
                </article>
              );
            })}
          </div>
        </section>

        {/* 04 // Interactive Roadmap */}
        <section
          id="roadmap"
          className="kairos-reveal-section border-b border-[#22262E] px-4 sm:px-8 py-14"
        >
          <div className="mb-8 flex flex-wrap items-end justify-between gap-4 border-b border-[#22262E] pb-4">
            <div>
              <div className="font-mono text-xs tracking-[0.16em] text-[#FF3B1D]">
                {dict.roadmap.index} //
              </div>
              <h2 className="mt-1 text-2xl sm:text-3xl font-bold tracking-tight">
                {dict.roadmap.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8D96A6]">{dict.roadmap.sub}</p>
          </div>

          <div className="grid grid-cols-2 lg:grid-cols-4 border border-[#22262E] bg-[#0D1016]">
            {dict.roadmap.phases.map((phase) => {
              const selected = phase.id === activePhase.id;
              return (
                <button
                  key={phase.id}
                  type="button"
                  onClick={() => setActivePhaseId(phase.id)}
                  className={`border-r last:border-r-0 border-b lg:border-b-0 border-[#22262E] p-4 text-left transition-colors cursor-pointer ${
                    selected ? "bg-[#141923]" : "hover:bg-[#10141C]"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2 font-mono text-[10px] tracking-[0.14em]">
                    <span className={selected ? "text-[#FF3B1D]" : "text-[#7A869A]"}>
                      {phase.badge}
                    </span>
                    <span
                      className={
                        phase.status === "complete"
                          ? "text-[#18D26E]"
                          : phase.status === "active"
                            ? "text-[#E5A91A]"
                            : "text-[#7A869A]"
                      }
                    >
                      {phase.statusLabel}
                    </span>
                  </div>
                  <div className="mt-2 text-sm font-bold text-[#F3F1EC] line-clamp-2">
                    {phase.title}
                  </div>
                </button>
              );
            })}
          </div>

          <div className="border-x border-b border-[#22262E] bg-[#0B0D12] p-6">
            <div className="font-mono text-[11px] uppercase tracking-[0.14em] text-[#FF3B1D]">
              {activePhase.badge} // {activePhase.statusLabel}
            </div>
            <h3 className="mt-1 text-xl font-bold text-[#F3F1EC]">{activePhase.title}</h3>
            <p className="mt-2 text-sm text-[#AEB6C4]">{activePhase.summary}</p>
            <ul className="mt-5 grid gap-2.5 sm:grid-cols-2">
              {activePhase.items.map((item) => (
                <li
                  key={item.text}
                  className="flex items-start gap-2.5 border border-[#1E232D] bg-[#090A0D] p-3 text-xs font-mono"
                >
                  <span
                    className={`mt-0.5 inline-block border px-1.5 py-0.5 text-[10px] ${
                      item.done
                        ? "border-[#18D26E] text-[#18D26E]"
                        : "border-[#384050] text-[#7A869A]"
                    }`}
                  >
                    {item.done ? "OK" : ".."}
                  </span>
                  <span className="font-sans text-sm text-[#D8DEE9]">{item.text}</span>
                </li>
              ))}
            </ul>
          </div>
        </section>

        {/* 04 // Typed Markdown Devlog */}
        <section
          id="devlog"
          className="kairos-reveal-section border-b border-[#22262E] px-4 sm:px-8 py-14"
        >
          <div className="mb-8 flex flex-wrap items-end justify-between gap-4 border-b border-[#22262E] pb-4">
            <div>
              <div className="font-mono text-xs tracking-[0.16em] text-[#FF3B1D]">
                {dict.devlog.index} //
              </div>
              <h2 className="mt-1 text-2xl sm:text-3xl font-bold tracking-tight">
                {dict.devlog.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8D96A6]">{dict.devlog.sub}</p>
          </div>

          {posts.length === 0 ? (
            <div className="border border-[#22262E] bg-[#0B0D12] p-6 font-mono text-xs text-[#9AA3B2]">
              {dict.devlog.empty}
            </div>
          ) : (
            <div className="space-y-6">
              {posts.map((post) => {
                const isOpen = expandedSlug === post.slug;
                return (
                  <article
                    key={post.slug}
                    ref={isOpen ? articleRef : null}
                    className="border border-[#22262E] bg-[#0B0D12]"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#22262E] bg-[#0D1016] px-5 py-3 font-mono text-[11px]">
                      <div className="flex items-center gap-3">
                        <span className="border border-[#FF3B1D] px-2 py-0.5 text-[#FF3B1D]">
                          {post.phase}
                        </span>
                        <time className="text-[#9AA3B2]">{post.date}</time>
                      </div>
                      <ScrambleButton
                        label={isOpen ? dict.devlog.closePost : dict.devlog.openPost}
                        variant={isOpen ? "active" : "secondary"}
                        onClick={() => setExpandedSlug(isOpen ? null : post.slug)}
                      />
                    </div>

                    <div className="p-6">
                      <h3 className="text-xl font-bold text-[#F3F1EC]">{post.title}</h3>
                      <p className="mt-2 text-sm leading-relaxed text-[#AEB6C4]">{post.summary}</p>

                      {post.media && (
                        <div className="mt-5 border border-[#22262E] bg-[#07080B] p-2">
                          {isVideoMedia(post.media) ? (
                            <video
                              src={post.media}
                              controls
                              muted
                              loop
                              playsInline
                              className="w-full max-h-[420px] object-contain"
                            />
                          ) : (
                            <img
                              src={post.media}
                              alt={post.mediaAlt ?? post.title}
                              className="w-full max-h-[420px] object-contain"
                            />
                          )}
                        </div>
                      )}

                      {isOpen && (
                        <div className="mt-6 border-t border-[#22262E] pt-5">
                          <div className="mb-4 flex items-center justify-between gap-4 border border-[#1E232D] bg-[#090A0D] px-3 py-2 font-mono text-[10px]">
                            <span className="text-[#7A869A]">{dict.devlog.readingLabel}</span>
                            <div className="flex items-center gap-3 w-44">
                              <div className="h-1.5 flex-1 bg-[#1B2029]">
                                <div
                                  className="h-full bg-[#18D26E] transition-all duration-150"
                                  style={{ width: `${readProgress}%` }}
                                />
                              </div>
                              <span className="text-[#F3F1EC] tabular-nums">{readProgress}%</span>
                            </div>
                          </div>
                          <div dangerouslySetInnerHTML={{ __html: post.html }} />
                        </div>
                      )}
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </section>

        {/* 05 // Infrastructure Donations */}
        <section
          id="donations"
          className="kairos-reveal-section px-4 sm:px-8 py-14"
        >
          <div className="mb-8 flex flex-wrap items-end justify-between gap-4 border-b border-[#22262E] pb-4">
            <div>
              <div className="font-mono text-xs tracking-[0.16em] text-[#FF3B1D]">
                {dict.donations.index} //
              </div>
              <h2 className="mt-1 text-2xl sm:text-3xl font-bold tracking-tight">
                {dict.donations.heading}
              </h2>
            </div>
            <p className="max-w-md font-mono text-xs text-[#8D96A6]">{dict.donations.sub}</p>
          </div>

          {/* Goal Progress */}
          <div className="mb-8 border border-[#22262E] bg-[#0D1016] p-5">
            <div className="flex flex-wrap items-baseline justify-between gap-2 font-mono text-xs">
              <div>
                <div className="text-[#F3F1EC] font-bold tracking-[0.14em]">
                  {dict.donations.goalTitle}
                </div>
                <div className="mt-1 font-sans text-sm text-[#9AA3B2]">
                  {dict.donations.goalSubtitle}
                </div>
              </div>
              <div className="text-right">
                <span className="text-lg font-bold text-[#18D26E]">
                  {dict.donations.currentFormatted}
                </span>{" "}
                <span className="text-[#7A869A]">/ {dict.donations.targetFormatted}</span>{" "}
                <span className="border border-[#2A303C] px-2 py-0.5 text-[11px] text-[#F3F1EC]">
                  {goalPct}%
                </span>
              </div>
            </div>
            <div className="mt-4 h-3 border border-[#2A303C] bg-[#090A0D] p-0.5">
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
                    className={`border p-6 bg-[#0B0D12] ${
                      isHighlighted ? "border-[#18D26E]/60" : "border-[#22262E]"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <h3 className="text-lg font-bold text-[#F3F1EC]">{dict.donations.pix.title}</h3>
                      {isHighlighted && (
                        <span className="border border-[#18D26E] px-2 py-0.5 font-mono text-[10px] text-[#18D26E]">
                          {dict.donations.priorityTag}
                        </span>
                      )}
                    </div>
                    <p className="mt-2 text-sm text-[#AEB6C4]">{dict.donations.pix.desc}</p>

                    <div className="mt-4 flex flex-col sm:flex-row gap-4 items-start">
                      <div className="border border-[#2A303C] bg-[#F3F1EC] p-2 shrink-0">
                        <svg viewBox="0 0 64 64" className="h-20 w-20" aria-label={dict.donations.pix.qrLabel}>
                          <rect width="64" height="64" fill="#F3F1EC" />
                          <rect x="6" y="6" width="18" height="18" stroke="#090A0D" strokeWidth="4" fill="none" />
                          <rect x="12" y="12" width="6" height="6" fill="#090A0D" />
                          <rect x="40" y="6" width="18" height="18" stroke="#090A0D" strokeWidth="4" fill="none" />
                          <rect x="46" y="12" width="6" height="6" fill="#090A0D" />
                          <rect x="6" y="40" width="18" height="18" stroke="#090A0D" strokeWidth="4" fill="none" />
                          <rect x="12" y="46" width="6" height="6" fill="#090A0D" />
                          <rect x="30" y="10" width="5" height="5" fill="#090A0D" />
                          <rect x="30" y="22" width="6" height="12" fill="#090A0D" />
                          <rect x="40" y="34" width="14" height="6" fill="#090A0D" />
                          <rect x="32" y="42" width="8" height="14" fill="#090A0D" />
                          <rect x="46" y="46" width="10" height="10" fill="#FF3B1D" />
                        </svg>
                      </div>

                      <div className="flex-1 space-y-2.5 w-full">
                        <div className="font-mono text-[11px] text-[#7A869A]">
                          {dict.donations.pix.beneficiaryLabel}:{" "}
                          <span className="text-[#D8DEE9]">{siteConfig.donations.pix.beneficiary}</span>
                        </div>
                        <div className="border border-[#22262E] bg-[#090A0D] px-3 py-2 font-mono text-xs text-[#F3F1EC] break-all">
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
                    className={`border p-6 bg-[#0B0D12] flex flex-col justify-between ${
                      isHighlighted ? "border-[#18D26E]/60" : "border-[#22262E]"
                    }`}
                  >
                    <div>
                      <div className="flex items-center justify-between gap-2">
                        <h3 className="text-lg font-bold text-[#F3F1EC]">{dict.donations.apoiase.title}</h3>
                        {isHighlighted && (
                          <span className="border border-[#18D26E] px-2 py-0.5 font-mono text-[10px] text-[#18D26E]">
                            {dict.donations.priorityTag}
                          </span>
                        )}
                      </div>
                      <p className="mt-2 text-sm text-[#AEB6C4]">{dict.donations.apoiase.desc}</p>
                      <div className="mt-3 font-mono text-xs text-[#7A869A]">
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
                    className={`border p-6 bg-[#0B0D12] flex flex-col justify-between ${
                      isHighlighted ? "border-[#FF3B1D]/70" : "border-[#22262E]"
                    }`}
                  >
                    <div>
                      <div className="flex items-center justify-between gap-2">
                        <h3 className="text-lg font-bold text-[#F3F1EC]">{dict.donations.kofi.title}</h3>
                        {isHighlighted && (
                          <span className="border border-[#FF3B1D] px-2 py-0.5 font-mono text-[10px] text-[#FF3B1D]">
                            {dict.donations.priorityTag}
                          </span>
                        )}
                      </div>
                      <p className="mt-2 text-sm text-[#AEB6C4]">{dict.donations.kofi.desc}</p>
                      <div className="mt-3 font-mono text-xs text-[#7A869A]">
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
                  className={`border p-6 bg-[#0B0D12] flex flex-col justify-between ${
                    isHighlighted ? "border-[#FF3B1D]/70" : "border-[#22262E]"
                  }`}
                >
                  <div>
                    <div className="flex items-center justify-between gap-2">
                      <h3 className="text-lg font-bold text-[#F3F1EC]">{dict.donations.sponsors.title}</h3>
                      {isHighlighted && (
                        <span className="border border-[#FF3B1D] px-2 py-0.5 font-mono text-[10px] text-[#FF3B1D]">
                          {dict.donations.priorityTag}
                        </span>
                      )}
                    </div>
                    <p className="mt-2 text-sm text-[#AEB6C4]">{dict.donations.sponsors.desc}</p>
                    <div className="mt-3 font-mono text-xs text-[#7A869A]">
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

      <footer className="border-t border-[#22262E] bg-[#07080B] px-4 sm:px-6 py-8">
        <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-4 font-mono text-[11px] text-[#7A869A]">
          <div>{dict.footer.copyright}</div>
          <div>{dict.footer.licenseNote}</div>
          <div>{dict.footer.buildNote}</div>
        </div>
      </footer>
    </div>
  );
}
