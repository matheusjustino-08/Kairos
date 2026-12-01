export type SiteLocale = "en" | "pt-BR" | "es";

export const SUPPORTED_LOCALES: readonly SiteLocale[] = ["en", "pt-BR", "es"] as const;

export interface CrateEntry {
  name: string;
  role: string;
  tech: string;
  status: string;
}

export interface ManifestoCard {
  code: string;
  title: string;
  body: string;
}

export interface RoadmapPhase {
  id: string;
  badge: string;
  status: "complete" | "active" | "planned";
  statusLabel: string;
  title: string;
  summary: string;
  items: { done: boolean; text: string }[];
}

export interface RosterFighterCard {
  id: string;
  name: string;
  title: string;
  archetype: string;
  accentHex: string;
  bio: string;
  ratings: {
    speed: number;
    range: number;
    damage: number;
    defense: number;
  };
  signatureMoves: string[];
}

export interface DevlogPost {
  slug: string;
  title: string;
  date: string;
  phase: string;
  locale: SiteLocale;
  summary: string;
  media?: string;
  mediaAlt?: string;
  html: string;
  wordCount: number;
}

export interface SiteDictionary {
  meta: {
    title: string;
    description: string;
  };
  nav: {
    manifesto: string;
    architecture: string;
    roster: string;
    roadmap: string;
    modHub: string;
    devlog: string;
    donations: string;
    github: string;
    langSwitchAria: string;
  };
  hero: {
    phaseTag: string;
    headline: string;
    lead: string;
    ctaGithub: string;
    ctaDonate: string;
    specs: { label: string; value: string }[];
  };
  openArena: {
    index: string;
    heading: string;
    sub: string;
    pillars: { code: string; title: string; body: string }[];
    examplesTitle: string;
    examplesSub: string;
    downloadCta: string;
    examples: {
      id: string;
      badge: string;
      title: string;
      summary: string;
      href: string;
      size: string;
    }[];
  };
  arenaLab: {
    title: string;
    subtitle: string;
    triggerMelee: string;
    triggerDash: string;
    triggerProjectile: string;
    triggerRollback: string;
    hintCursor: string;
    metricFrame: string;
    metricPhase: string;
    metricStamina: string;
    metricGuard: string;
    metricAngle: string;
    metricHash: string;
    phaseIdle: string;
    phaseStartup: string;
    phaseActive: string;
    phaseHitstop: string;
    phaseRecovery: string;
    phaseDash: string;
    phaseRollback: string;
  };
  manifesto: {
    index: string;
    heading: string;
    sub: string;
    cards: ManifestoCard[];
    licenseTitle: string;
    licenseBody: string;
    licenseTags: string[];
  };
  architecture: {
    index: string;
    heading: string;
    sub: string;
    colCrate: string;
    colRole: string;
    colTech: string;
    colStatus: string;
    crates: CrateEntry[];
  };
  roster: {
    index: string;
    heading: string;
    sub: string;
    archetypeLabel: string;
    statSpeed: string;
    statRange: string;
    statDamage: string;
    statDefense: string;
    movesLabel: string;
    fighters: RosterFighterCard[];
  };
  roadmap: {
    index: string;
    heading: string;
    sub: string;
    phases: RoadmapPhase[];
  };
  devlog: {
    index: string;
    heading: string;
    sub: string;
    openPost: string;
    closePost: string;
    readingLabel: string;
    empty: string;
  };
  donations: {
    index: string;
    heading: string;
    sub: string;
    goalTitle: string;
    goalSubtitle: string;
    currencyLabel: string;
    currentFormatted: string;
    targetFormatted: string;
    percentFormatted: string;
    priorityTag: string;
    pix: {
      title: string;
      desc: string;
      qrLabel: string;
      beneficiaryLabel: string;
      copyBtn: string;
      copiedBtn: string;
    };
    apoiase: {
      title: string;
      desc: string;
      cta: string;
    };
    kofi: {
      title: string;
      desc: string;
      cta: string;
    };
    sponsors: {
      title: string;
      desc: string;
      cta: string;
    };
  };
  modHub: {
    badge: string;
    heading: string;
    sub: string;
    searchPlaceholder: string;
    filterAll: string;
    filterFighter: string;
    filterArena: string;
    filterVisual: string;
    filterBgm: string;
    filterSfxVfx: string;
    filterLogic: string;
    filterModpack: string;
    logicTag: string;
    cosmeticTag: string;
    logicHashLabel: string;
    packageHashLabel: string;
    copyHash: string;
    copiedHash: string;
    openInLauncher: string;
    inspectMod: string;
    backToHub: string;
    backToHome: string;
    emptyResult: string;
    authorLabel: string;
    apiLabel: string;
    trisLabel: string;
    sizeLabel: string;
    downloadKpack: string;
    cliTitle: string;
    r2StatusNote: string;
  };
  footer: {
    copyright: string;
    licenseNote: string;
    buildNote: string;
  };
}
