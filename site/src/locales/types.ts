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
    game: string;
    mods: string;
    online: string;
    devlog: string;
    download: string;
    engine: string;
    account: string;
    signOut: string;
    discord: string;
    manifesto: string;
    architecture: string;
    roster: string;
    roadmap: string;
    modHub: string;
    infrastructure: string;
    github: string;
    langSwitchAria: string;
    menuToggle: string;
  };
  hero: {
    phaseTag: string;
    headline: string;
    lead: string;
    ctaPlayNow: string;
    ctaDownloadWin: string;
    ctaDownloadLinux: string;
    ctaGithub: string;
    ctaInfrastructure: string;
    ctaWatchTrailer: string;
    downloadHint: string;
    mediaSlotTag: string;
    mediaSlotTitle: string;
    mediaSlotBody: string;
    showcaseBadge: string;
    showcaseSub: string;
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
    arenasTitle: string;
    arenas: { id: string; name: string; tag: string; desc: string }[];
    fighters: RosterFighterCard[];
  };
  onlineSection: {
    index: string;
    heading: string;
    sub: string;
    quickPlayTitle: string;
    quickPlayDesc: string;
    tournamentsTitle: string;
    tournamentsDesc: string;
    antiRagequitTitle: string;
    antiRagequitDesc: string;
    liveLobbiesLabel: string;
    leaderboardLabel: string;
    loadingSignal: string;
    noLobbies: string;
    noRanking: string;
    wakingServerNote: string;
    joinDiscordCta: string;
  };
  supportSection: {
    index: string;
    heading: string;
    sub: string;
    transparencyNote: string;
    unconfiguredCta: string;
    cards: {
      code: string;
      title: string;
      body: string;
      cta: string;
      hrefKey: "itchUrl" | "kofiUrl" | "githubSponsorsUrl";
    }[];
  };
  auth: {
    buttonLabel: string;
    modalTitle: string;
    tabSignIn: string;
    tabSignUp: string;
    tabRecover: string;
    emailLabel: string;
    passwordLabel: string;
    displayNameLabel: string;
    favoriteFighterLabel: string;
    submitSignIn: string;
    submitSignUp: string;
    submitRecover: string;
    continueWithGoogle: string;
    continueAsGuest: string;
    googleNotConfigured: string;
    recoverySent: string;
    signedInAs: string;
    offlineBadge: string;
    cloudBadge: string;
    close: string;
  };
  downloadPage: {
    badge: string;
    heading: string;
    sub: string;
    detectedOsLabel: string;
    windowsLabel: string;
    linuxLabel: string;
    recommendedBadge: string;
    launcherTitle: string;
    launcherBody: string;
    launcherCtaWin: string;
    launcherCtaLinux: string;
    installerCtaWin: string;
    portableTitle: string;
    portableBody: string;
    portableCtaWin: string;
    portableCtaLinux: string;
    itchCta: string;
    releasesCta: string;
    releasePendingNote: string;
    releaseReadyNote: string;
    stepsTitle: string;
    steps: { num: string; title: string; body: string }[];
    specsTitle: string;
    specs: { label: string; value: string }[];
    smartScreenTitle: string;
    smartScreenBody: string;
    backHome: string;
  };
  enginePage: {
    badge: string;
    heading: string;
    sub: string;
    backHome: string;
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
  infrastructure: {
    index: string;
    heading: string;
    sub: string;
    cards: {
      code: string;
      title: string;
      desc: string;
      hrefKey: "githubUrl" | "releasesUrl" | "deployGuideUrl" | "issuesUrl";
      cta: string;
    }[];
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
    versionLabel: string;
    dependenciesLabel: string;
    noDependencies: string;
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
    viewSourceRepo: string;
    cliTitle: string;
    r2StatusNote: string;
    uploadBoxTitle: string;
    packagesLabel: string;
    techDetailsLabel: string;
    submitModBtn: string;
    submitModalTitle: string;
    submitModName: string;
    submitModCategory: string;
    submitModVersion: string;
    submitModBlake3: string;
    submitModFileLabel: string;
    submitModUrl: string;
    submitModNotes: string;
    submitModConfirm: string;
    submitModUploading: string;
    submitModMissingSource: string;
    submitModUploadError: string;
    submitModSuccess: string;
    submitModCloudSuccess: string;
    openGithubIssueBtn: string;
    reportDmcaBtn: string;
    reportModalTitle: string;
    reportReasonLabel: string;
    reportContactLabel: string;
    reportSubmit: string;
    reportSuccess: string;
    closeModal: string;
  };
  footer: {
    copyright: string;
    licenseNote: string;
    buildNote: string;
    colPlay: string;
    colMods: string;
    colCommunity: string;
    colEngineering: string;
    linkDownload: string;
    linkRoster: string;
    linkTournaments: string;
    linkModHub: string;
    linkModStudio: string;
    linkSubmitMod: string;
    linkDiscord: string;
    linkSupport: string;
    linkIssues: string;
    linkEngine: string;
    linkGithub: string;
    linkDeployGuide: string;
  };
}
