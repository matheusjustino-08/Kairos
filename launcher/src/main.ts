import "./styles.css";
import { applyLauncherDesignTokens } from "./tokens";
import { getDict, type Locale } from "./i18n";
import {
  DISCORD_URL,
  authContinueGuest,
  authRecoverEmail,
  authSignInEmail,
  authSignOut,
  authSignUpEmail,
  checkUpdates,
  classifyLauncherAuthError,
  computeProfileHash,
  deleteProfile,
  duplicateProfile,
  fetchModHub,
  getGoogleOAuthAuthorizeUrl,
  handleKairosUri,
  installModFromHub,
  isGameRunning,
  isTauriRuntime,
  launchGame,
  launchTrainingTest,
  listInstalledMods,
  listProfiles,
  loadSavedAccount,
  refreshSavedAccount,
  runImportFighter,
  saveProfile,
  studioCreateAndExportMod,
  subscribeGameState,
  trackLauncherEvent,
  type HubModItem,
  type LauncherAccount,
  type LocalModInfo,
  type ModProfile,
  type StudioExportRequest,
  type StudioExportResult,
  type StudioMoveSpec,
  type UpdateStatus,
} from "./api";

type TabId = "profiles" | "modHub" | "modStudio" | "importFighter" | "protocol";
type AuthTab = "signin" | "signup" | "recover";
type GameState = "idle" | "launching" | "running";

interface LauncherState {
  locale: Locale;
  activeTab: TabId;
  gameState: GameState;
  profiles: ModProfile[];
  selectedProfileName: string;
  profileHash: string;
  installedMods: LocalModInfo[];
  hubIndexUrl: string;
  hubMods: HubModItem[];
  hubSearch: string;
  hubFilterType: string;
  hubFilterCategory: string;
  lastReorderedModId: string | null;
  installingModId: string | null;
  importGlbPath: string;
  importFighterId: string;
  importOutputDir: string;
  uriInput: string;
  statusLine: string;
  updateStatus: UpdateStatus | null;
  hashCopied: boolean;
  account: LauncherAccount | null;
  authModalOpen: boolean;
  authTab: AuthTab;
  authEmail: string;
  authPassword: string;
  authDisplayName: string;
  authNotice: string | null;
  authIsError: boolean;
  authBusy: boolean;
  studioSelectedMoveIdx: number;
  studio: StudioExportRequest;
  studioResult: StudioExportResult | null;
  sfxPreviewUrl: string | null;
  bgmPreviewUrl: string | null;
}

const state: LauncherState = {
  locale: "en",
  activeTab: "profiles",
  gameState: "idle",
  profiles: [],
  selectedProfileName: "default",
  profileHash: "----",
  installedMods: [],
  hubIndexUrl: "https://matheusjustino-08.github.io/Kairos/mods-index.json",
  hubMods: [],
  hubSearch: "",
  hubFilterType: "all",
  hubFilterCategory: "all",
  lastReorderedModId: null,
  installingModId: null,
  importGlbPath: "mods/template/fighters/template/model.glb",
  importFighterId: "custom_fighter",
  importOutputDir: "mods/custom_fighter",
  uriInput: "kairos://join/K9P4X2",
  statusLine: getDict("en").labels.ready,
  updateStatus: null,
  hashCopied: false,
  account: loadSavedAccount(),
  authModalOpen: false,
  authTab: "signin",
  authEmail: "",
  authPassword: "",
  authDisplayName: "Challenger",
  authNotice: null,
  authIsError: false,
  authBusy: false,
  studioSelectedMoveIdx: 0,
  studio: {
    mode: "fighter",
    mod_id: "studio_fighter",
    mod_name: "Studio Striker",
    author: "Creator",
    glb_path: "mods/base/fighters/kuro/model.glb",
    archetype: "ALL_ROUNDER",
    max_hp: 1000,
    run_speed: "0.095",
    jump_velocity: "0.220",
    gravity: "0.015",
    move_name: "Studio Slash",
    startup: 6,
    active: 4,
    recovery: 11,
    damage: 75,
    reach: "1.65",
    radius: "0.45",
    moves: [
      {
        id: "jab",
        label: "Studio Slash",
        button: "Light",
        kind: "Melee",
        startup: 6,
        active: 4,
        recovery: 11,
        damage: 75,
        reach: "1.35",
        radius: "0.28",
        launcher: false,
        ground_bounce: false,
        anti_air: false,
        guard_break: false,
        meter_cost: 0,
        cancel_into: ["cross_slash", "heavy_break"],
      },
      {
        id: "cross_slash",
        label: "Cross Launcher",
        button: "Light",
        kind: "Melee",
        startup: 8,
        active: 5,
        recovery: 14,
        damage: 105,
        reach: "1.45",
        radius: "0.30",
        launcher: true,
        ground_bounce: false,
        anti_air: true,
        guard_break: false,
        meter_cost: 0,
        cancel_into: ["heavy_break"],
      },
      {
        id: "heavy_break",
        label: "Sky Breaker",
        button: "GuardBreak",
        kind: "Melee",
        startup: 12,
        active: 5,
        recovery: 20,
        damage: 155,
        reach: "1.55",
        radius: "0.34",
        launcher: false,
        ground_bounce: true,
        anti_air: false,
        guard_break: true,
        meter_cost: 0,
        cancel_into: [],
      },
    ],
    sfx_path: "",
    bgm_path: "",
    vfx_primary: "#FF4F17",
    vfx_secondary: "#00D4AA",
    arena_radius: "11.5",
    arena_shape: "octagon",
    rules_preset: "custom",
    one_hit_ko: false,
    infinite_kairos: false,
    hp_scale: "1.0",
    damage_scale: "1.0",
    gravity_scale: "1.0",
  },
  studioResult: null,
  sfxPreviewUrl: null,
  bgmPreviewUrl: null,
};

function esc(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function resolveHubDownloadUrl(rawUrl: string, indexUrl: string): string {
  const trimmed = rawUrl.trim();
  if (/^https?:\/\//i.test(trimmed)) return trimmed;
  const cleaned = trimmed.replace(/^\/+/, "");
  try {
    return new URL(cleaned, indexUrl.trim()).toString();
  } catch {
    return trimmed;
  }
}

function activeProfile(): ModProfile {
  return (
    state.profiles.find((p) => p.name === state.selectedProfileName) ??
    state.profiles[0] ?? { name: "default", mods: [] }
  );
}

async function refreshHash(): Promise<void> {
  try {
    state.profileHash = await computeProfileHash(activeProfile());
  } catch (err) {
    state.profileHash = String(err);
  }
}

async function reloadAll(): Promise<void> {
  const dict = getDict(state.locale);
  state.profiles = await listProfiles();
  if (!state.profiles.some((p) => p.name === state.selectedProfileName) && state.profiles[0]) {
    state.selectedProfileName = state.profiles[0].name;
  }
  state.installedMods = await listInstalledMods();
  await refreshHash();
  state.statusLine = dict.labels.ready;
  render();

  void refreshSavedAccount().then((refreshed) => {
    if (
      refreshed &&
      (!state.account ||
        refreshed.id !== state.account.id ||
        refreshed.displayName !== state.account.displayName ||
        refreshed.accessToken !== state.account.accessToken)
    ) {
      state.account = refreshed;
      render();
    }
  });
}

function railSvg(tab: TabId): string {
  switch (tab) {
    case "profiles":
      return `<svg viewBox="0 0 24 24" aria-hidden="true"><polygon points="6,4 20,12 6,20"/></svg>`;
    case "modHub":
      return `<svg viewBox="0 0 24 24" aria-hidden="true"><polygon points="12,3 21,8 12,13 3,8"/><polyline points="3,13 12,18 21,13"/><polyline points="3,17 12,22 21,17"/></svg>`;
    case "modStudio":
      return `<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="3" width="8" height="8"/><rect x="13" y="3" width="8" height="8"/><rect x="3" y="13" width="8" height="8"/><polygon points="13,17 21,13 21,21"/></svg>`;
    case "importFighter":
      return `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3v12"/><polyline points="7 8 12 3 17 8"/><path d="M4 17v3h16v-3"/></svg>`;
    case "protocol":
      return `<svg viewBox="0 0 24 24" aria-hidden="true"><polyline points="4 7 10 12 4 17"/><line x1="12" y1="17" x2="20" y2="17"/></svg>`;
  }
}

function render(): void {
  const app = document.getElementById("app");
  if (!app) return;
  const d = getDict(state.locale);
  const prof = activeProfile();
  const updaterText = !state.updateStatus
    ? `${d.labels.updaterTitle}: v1.0.5`
    : state.updateStatus.offline
      ? `${d.labels.updaterTitle}: ${d.labels.updateOffline}`
      : state.updateStatus.update_available
        ? `${d.labels.updateAvailable}: v${state.updateStatus.latest_version ?? ""}`
        : `${d.labels.updateUpToDate} (v${state.updateStatus.current_version})`;

  const currentTabTitle =
    state.activeTab === "profiles"
      ? d.tabs.profiles
      : state.activeTab === "modHub"
        ? d.tabs.modHub
        : state.activeTab === "modStudio"
          ? d.tabs.modStudio
          : state.activeTab === "importFighter"
            ? d.tabs.importFighter
            : d.tabs.protocol;

  const accountChip = state.account
    ? `<div class="account-pill">
         <span class="account-dot"></span>
         <span>${esc(state.account.displayName)} [${state.account.provider === "guest" ? esc(d.auth.guestBadge) : esc(d.auth.cloudBadge)}]</span>
         <button id="btn-signout" class="btn" style="padding:2px 6px">${esc(d.auth.signOut)}</button>
       </div>`
    : `<button id="btn-open-auth" class="btn">${esc(d.auth.accountBtn)}</button>`;

  app.innerHTML = `
    <div class="shell">
      <aside class="rail">
        <div class="rail-brand">
          <div class="rail-k">K</div>
          <div class="rail-ver">v1.0.5</div>
        </div>

        <nav class="rail-nav" aria-label="Launcher Navigation">
          <button class="rail-btn ${state.activeTab === "profiles" ? "active" : ""}" data-tab="profiles" title="${esc(d.tabs.profiles)}">
            ${railSvg("profiles")}
            <span>${esc(d.rail.play)}</span>
          </button>
          <button class="rail-btn ${state.activeTab === "modHub" ? "active" : ""}" data-tab="modHub" title="${esc(d.tabs.modHub)}">
            ${railSvg("modHub")}
            <span>${esc(d.rail.mods)}</span>
          </button>
          <button class="rail-btn ${state.activeTab === "modStudio" ? "active" : ""}" data-tab="modStudio" title="${esc(d.tabs.modStudio)}">
            ${railSvg("modStudio")}
            <span>${esc(d.rail.studio)}</span>
          </button>
          <button class="rail-btn ${state.activeTab === "importFighter" ? "active" : ""}" data-tab="importFighter" title="${esc(d.tabs.importFighter)}">
            ${railSvg("importFighter")}
            <span>${esc(d.rail.import)}</span>
          </button>
          <button class="rail-btn ${state.activeTab === "protocol" ? "active" : ""}" data-tab="protocol" title="${esc(d.tabs.protocol)}">
            ${railSvg("protocol")}
            <span>${esc(d.rail.config)}</span>
          </button>
        </nav>

        <div class="rail-foot">
          <select id="locale-select" class="rail-locale" aria-label="${esc(d.labels.language)}">
            <option value="en" ${state.locale === "en" ? "selected" : ""}>EN</option>
            <option value="pt-BR" ${state.locale === "pt-BR" ? "selected" : ""}>PT</option>
            <option value="es" ${state.locale === "es" ? "selected" : ""}>ES</option>
          </select>
        </div>
      </aside>

      <main class="stage">
        <header class="stage-header">
          <div style="min-width:0">
            <div class="stage-eyebrow">${esc(d.brandSub)}</div>
            <h1 class="stage-title">${esc(currentTabTitle)}</h1>
          </div>
          <div class="toolbar-row">
            ${accountChip}
            ${/^https?:\/\//i.test(DISCORD_URL) ? `<a class="btn" href="${esc(DISCORD_URL)}" target="_blank" rel="noreferrer">${esc(d.actions.discord)}</a>` : ""}
            <button id="btn-check-updates" class="btn" title="${esc(updaterText)}">${esc(d.actions.checkUpdates)}</button>
            ${
              state.activeTab !== "profiles"
                ? `<button id="btn-play" class="btn btn-primary" ${state.gameState !== "idle" ? "disabled" : ""}>${esc(
                    state.gameState === "launching"
                      ? d.actions.launching
                      : state.gameState === "running"
                        ? d.actions.inGame
                        : d.actions.play,
                  )}</button>`
                : ""
            }
          </div>
        </header>

        <div class="tab-panel">
          ${state.activeTab === "profiles" ? renderProfilesTab(prof) : ""}
          ${state.activeTab === "modHub" ? renderModHubTab() : ""}
          ${state.activeTab === "modStudio" ? renderModStudioTab() : ""}
          ${state.activeTab === "importFighter" ? renderImportTab() : ""}
          ${state.activeTab === "protocol" ? renderProtocolTab() : ""}
        </div>
      </main>

      <footer class="status-bar">
        <span class="truncate-text">${esc(state.statusLine)}</span>
        <span>${isTauriRuntime() ? "KAIROS v1.0.5" : esc(d.labels.previewMode)}</span>
      </footer>
    </div>

    ${state.authModalOpen ? renderAuthModal() : ""}
  `;

  bindEvents();
}

function renderAuthModal(): string {
  const d = getDict(state.locale);
  const googleUrl = getGoogleOAuthAuthorizeUrl();
  return `
    <div class="modal-backdrop">
      <div class="modal-card">
        <div class="modal-header">
          <span style="font-family:var(--font-mono);font-size:11px;color:var(--accent)">${esc(d.auth.modalTitle)}</span>
          <button id="btn-close-auth" class="btn">${esc(d.auth.close)}</button>
        </div>

        <div class="studio-tabs">
          <button class="btn ${state.authTab === "signin" ? "btn-primary" : ""}" data-auth-tab="signin">${esc(d.auth.tabSignIn)}</button>
          <button class="btn ${state.authTab === "signup" ? "btn-primary" : ""}" data-auth-tab="signup">${esc(d.auth.tabSignUp)}</button>
          <button class="btn ${state.authTab === "recover" ? "btn-primary" : ""}" data-auth-tab="recover">${esc(d.auth.tabRecover)}</button>
        </div>

        <form id="auth-form" class="form-grid" style="gap:10px">
          ${
            state.authTab === "signup"
              ? `<div>
                   <label class="form-label" for="auth-name">${esc(d.auth.displayName)}</label>
                   <input id="auth-name" class="input-field" style="width:100%" value="${esc(state.authDisplayName)}" required />
                 </div>`
              : ""
          }
          <div>
            <label class="form-label" for="auth-email">${esc(d.auth.email)}</label>
            <input id="auth-email" type="email" class="input-field" style="width:100%" value="${esc(state.authEmail)}" required />
          </div>
          ${
            state.authTab !== "recover"
              ? `<div>
                   <label class="form-label" for="auth-pass">${esc(d.auth.password)}</label>
                   <input id="auth-pass" type="password" minlength="6" class="input-field" style="width:100%" value="${esc(state.authPassword)}" required />
                 </div>`
              : ""
          }
          ${
            state.authNotice
              ? `<div style="border:1px solid ${state.authIsError ? "var(--accent)" : "var(--ok)"};padding:8px;font-family:var(--font-mono);font-size:11px;color:${state.authIsError ? "var(--accent)" : "var(--ok)"}">${esc(state.authNotice)}</div>`
              : ""
          }
          <button type="submit" class="btn btn-primary" style="width:100%;padding:10px" ${state.authBusy ? "disabled" : ""}>
            ${
              state.authBusy
                ? esc(d.auth.submitting)
                : state.authTab === "signin"
                  ? esc(d.auth.submitSignIn)
                  : state.authTab === "signup"
                    ? esc(d.auth.submitSignUp)
                    : esc(d.auth.submitRecover)
            }
          </button>
        </form>

        <div style="border-top:1px solid var(--hairline);margin-top:12px;padding-top:12px;display:grid;gap:8px">
          ${
            googleUrl
              ? `<a class="btn" style="text-align:center" href="${esc(googleUrl)}" target="_blank" rel="noreferrer">${esc(d.auth.continueGoogle)}</a>`
              : `<button id="btn-google-hint" class="btn" style="width:100%">${esc(d.auth.continueGoogle)}</button>`
          }
          <button id="btn-guest-login" class="btn" style="width:100%;border-color:var(--ok);color:var(--ok)">
            ${esc(d.auth.guestOffline)}
          </button>
        </div>
      </div>
    </div>
  `;
}

function renderProfilesTab(prof: ModProfile): string {
  const d = getDict(state.locale);
  const installedIds = new Map(state.installedMods.map((m) => [m.mod_id, m]));
  const sortedMods = [...prof.mods].sort(
    (a, b) => a.priority - b.priority || a.mod_id.localeCompare(b.mod_id),
  );
  const enabledCount = sortedMods.filter((m) => m.enabled).length;
  const availableToAdd = state.installedMods.filter(
    (m) => !prof.mods.some((e) => e.mod_id === m.mod_id),
  );
  const fighterTag = state.account?.displayName || d.auth.guestBadge;
  const statusPillClass =
    state.gameState === "launching"
      ? "is-launching"
      : state.gameState === "running"
        ? "is-running"
        : "";
  const statusText =
    state.gameState === "launching"
      ? d.hero.statusLaunching
      : state.gameState === "running"
        ? d.hero.statusRunning
        : d.hero.statusReady;
  const playBtnClass =
    state.gameState === "launching"
      ? "btn-play is-launching"
      : state.gameState === "running"
        ? "btn-play is-running"
        : "btn-play";
  const playBtnLabel =
    state.gameState === "launching"
      ? d.actions.launching
      : state.gameState === "running"
        ? d.actions.inGame
        : d.actions.play;

  return `
    <section class="hero-deck">
      <div style="min-width:0">
        <div class="hero-meta-row">
          <span class="hero-status-pill ${statusPillClass}">
            <span class="hero-status-dot"></span>
            <span>${esc(statusText)}</span>
          </span>
          <span>${enabledCount} ${esc(d.hero.modsActive)}</span>
          <span>${esc(d.hero.fighterLabel)}: ${esc(fighterTag)}</span>
        </div>
        <h2 class="hero-profile-name">${esc(prof.name)}</h2>
        <p class="muted" style="margin:0 0 12px;max-width:520px">${esc(d.hero.playSubtitle)}</p>
        <div class="toolbar-row">
          <label class="muted" for="profile-select" style="font-size:11px">${esc(d.hero.profileSelectLabel)}:</label>
          <select id="profile-select" class="select-field" style="min-width:160px">
            ${state.profiles
              .map(
                (p) =>
                  `<option value="${esc(p.name)}" ${p.name === prof.name ? "selected" : ""}>${esc(p.name)}</option>`,
              )
              .join("")}
          </select>
        </div>
      </div>

      <div class="hero-actions">
        <button id="btn-play" class="${playBtnClass}" ${state.gameState !== "idle" ? "disabled" : ""}>
          ${state.gameState === "idle" ? `<span class="btn-play-tri" aria-hidden="true"></span>` : ""}
          <span>${esc(playBtnLabel)}</span>
        </button>
      </div>
    </section>

    <div class="grid-two">
      <section class="card">
        <div class="card-header">
          <span>${esc(d.labels.profilesTitle)}</span>
          <div class="toolbar-row">
            <button id="btn-new-profile" class="btn">${esc(d.actions.newProfile)}</button>
            <button id="btn-refresh-all" class="btn">${esc(d.actions.refresh)}</button>
          </div>
        </div>

        <div>
          ${state.profiles
            .map(
              (p) => `
              <button class="profile-item ${p.name === prof.name ? "selected" : ""}" data-profile="${esc(p.name)}">
                <span>${esc(p.name)}</span>
                <span class="tag-badge">${p.mods.filter((m) => m.enabled).length}</span>
              </button>`,
            )
            .join("")}
        </div>

        <div class="toolbar-row" style="margin-top:12px">
          <button id="btn-dup-profile" class="btn">${esc(d.actions.duplicate)}</button>
          <button id="btn-ren-profile" class="btn">${esc(d.actions.rename)}</button>
          <button id="btn-del-profile" class="btn btn-danger" ${prof.name === "default" ? "disabled" : ""}>${esc(d.actions.delete)}</button>
        </div>
      </section>

      <section class="card">
        <div class="card-header">
          <span>${esc(d.hero.vfsTitle)}</span>
          <span>${enabledCount}/${sortedMods.length}</span>
        </div>

        ${
          sortedMods.length === 0
            ? `<p class="muted">${esc(d.labels.noModsInProfile)}</p>`
            : `
          <div class="vfs-stack">
            ${sortedMods
              .map((entry, idx) => {
                const meta = installedIds.get(entry.mod_id);
                const cls = meta?.mod_type ?? "logic";
                const clsBadge =
                  cls === "cosmetic"
                    ? `<span class="tag-badge tag-cosmetic">${esc(d.labels.cosmeticBadge)}</span>`
                    : `<span class="tag-badge tag-logic">${esc(d.labels.logicBadge)}</span>`;
                return `
                <article class="vfs-card vfs-card-clean ${state.lastReorderedModId === entry.mod_id ? "flash-reorder" : ""}">
                  <div style="min-width:0">
                    <div class="vfs-title">${esc(entry.mod_id)}</div>
                    <div class="vfs-path">${esc(entry.path)}</div>
                  </div>
                  <div class="toolbar-row">
                    ${clsBadge}
                    <button class="vfs-switch ${entry.enabled ? "on" : ""}" data-toggle-mod="${esc(entry.mod_id)}">
                      <span class="vfs-switch-dot"></span>
                      <span>${entry.enabled ? esc(d.actions.disable) : esc(d.actions.enable)}</span>
                    </button>
                  </div>
                  <div class="toolbar-row">
                    <button class="btn" data-move-up="${esc(entry.mod_id)}" ${idx === 0 ? "disabled" : ""}>${esc(d.actions.moveUp)}</button>
                    <button class="btn" data-move-down="${esc(entry.mod_id)}" ${idx === sortedMods.length - 1 ? "disabled" : ""}>${esc(d.actions.moveDown)}</button>
                  </div>
                </article>`;
              })
              .join("")}
          </div>`
        }

        ${
          availableToAdd.length > 0
            ? `
          <div style="margin-top:14px;padding-top:12px;border-top:1px solid var(--hairline)">
            <div class="form-label">${esc(d.labels.installedModsTitle)}</div>
            <div class="toolbar-row">
              ${availableToAdd
                .map(
                  (m) => `
                  <button class="btn" data-add-mod="${esc(m.mod_id)}" data-add-path="${esc(m.path)}">
                    + ${esc(m.mod_id)}
                  </button>`,
                )
                .join("")}
            </div>
          </div>`
            : ""
        }
      </section>
    </div>

    <details class="tech-details">
      <summary>${esc(d.hero.technicalDetails)}</summary>
      <div class="tech-details-body">
        <div class="hero-hash-bar">
          <span style="color:var(--muted)">${esc(d.labels.logicBlake3)}:</span>
          <span class="hero-hash-value">${esc(state.profileHash)}</span>
          <button id="btn-copy-hash" class="btn">${state.hashCopied ? esc(d.hero.copiedHash) : esc(d.hero.copyHash)}</button>
        </div>
        <p class="muted" style="margin:8px 0 0">${esc(d.labels.modOrder)}</p>
      </div>
    </details>
  `;
}

function renderModHubTab(): string {
  const d = getDict(state.locale);
  const installedIds = new Set(state.installedMods.map((m) => m.mod_id));
  const query = state.hubSearch.trim().toLowerCase();
  const filtered = state.hubMods.filter((item) => {
    const matchesType = state.hubFilterType === "all" || item.modType === state.hubFilterType;
    const matchesCat =
      state.hubFilterCategory === "all" || item.category === state.hubFilterCategory;
    const matchesSearch =
      !query ||
      item.id.toLowerCase().includes(query) ||
      item.name.toLowerCase().includes(query) ||
      item.tags.some((t) => t.toLowerCase().includes(query));
    return matchesType && matchesCat && matchesSearch;
  });

  return `
    <div class="hub-banner">
      <div>
        <div style="font-family:var(--font-mono);font-size:10px;color:var(--accent);letter-spacing:0.14em">${esc(d.labels.examplesBannerTitle)}</div>
        <div class="muted" style="margin-top:2px">${esc(d.labels.examplesBannerHint)}</div>
      </div>
      <div class="toolbar-row">
        <button class="btn" data-quick-cat="bgm">${esc(d.labels.catBgm)}</button>
        <button class="btn" data-quick-cat="sfx_vfx">${esc(d.labels.catSfxVfx)}</button>
        <button class="btn" data-quick-cat="all">${esc(d.labels.allCategories)}</button>
      </div>
    </div>

    <section class="card" style="margin-bottom:14px">
      <div class="toolbar-row">
        <input id="hub-url-input" class="input-field" style="flex:1;min-width:200px" value="${esc(state.hubIndexUrl)}" placeholder="${esc(d.labels.hubIndexUrl)}" />
        <input id="hub-search-input" class="input-field" style="flex:1;min-width:200px" value="${esc(state.hubSearch)}" placeholder="${esc(d.labels.searchMods)}" />
        <select id="hub-cat-select" class="select-field">
          <option value="all" ${state.hubFilterCategory === "all" ? "selected" : ""}>${esc(d.labels.allCategories)}</option>
          <option value="fighter" ${state.hubFilterCategory === "fighter" ? "selected" : ""}>${esc(d.labels.catFighter)}</option>
          <option value="arena" ${state.hubFilterCategory === "arena" ? "selected" : ""}>${esc(d.labels.catArena)}</option>
          <option value="bgm" ${state.hubFilterCategory === "bgm" ? "selected" : ""}>${esc(d.labels.catBgm)}</option>
          <option value="sfx_vfx" ${state.hubFilterCategory === "sfx_vfx" ? "selected" : ""}>${esc(d.labels.catSfxVfx)}</option>
        </select>
        <select id="hub-type-select" class="select-field">
          <option value="all" ${state.hubFilterType === "all" ? "selected" : ""}>${esc(d.labels.allTypes)}</option>
          <option value="logic" ${state.hubFilterType === "logic" ? "selected" : ""}>${esc(d.labels.logicBadge)}</option>
          <option value="cosmetic" ${state.hubFilterType === "cosmetic" ? "selected" : ""}>${esc(d.labels.cosmeticBadge)}</option>
        </select>
        <button id="btn-fetch-hub" class="btn btn-primary">${esc(d.actions.refresh)}</button>
      </div>
    </section>

    <div class="hub-grid">
      ${filtered
        .map((m) => {
          const isInstalled = installedIds.has(m.id);
          const isBusy = state.installingModId === m.id;
          const summary = m.summary[state.locale] ?? m.summary.en ?? "";
          return `
          <article class="hub-card">
            <div>
              <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:8px">
                <div>
                  <div class="muted" style="font-family:var(--font-mono);font-size:10px">${esc(m.id)} // v${esc(m.version)} // ${esc(m.sizeLabel)}</div>
                  <h3 class="hub-card-title">${esc(m.name)}</h3>
                </div>
                <span class="tag-badge ${m.modType === "cosmetic" ? "tag-cosmetic" : "tag-logic"}">
                  ${m.modType === "cosmetic" ? esc(d.labels.cosmeticBadge) : esc(d.labels.logicBadge)}
                </span>
              </div>
              <p class="hub-card-summary">${esc(summary)}</p>
            </div>

            <div>
              <div class="muted" style="font-family:var(--font-mono);font-size:10px;margin-bottom:8px">BLAKE3 // ${esc(m.blake3LogicHash.slice(0, 22))}…</div>
              ${isBusy ? `<div class="progress-track-2px"><div class="progress-fill-2px"></div></div>` : ""}
              <div class="toolbar-row" style="margin-top:8px">
                <button
                  class="btn ${isInstalled ? "" : "btn-primary"}"
                  data-install-mod="${esc(m.id)}"
                  data-install-url="${esc(resolveHubDownloadUrl(m.downloadUrl, state.hubIndexUrl))}"
                  data-install-hash="${esc(m.blake3LogicHash)}"
                  ${isBusy || isInstalled ? "disabled" : ""}
                >
                  ${isBusy ? esc(d.actions.installing) : isInstalled ? esc(d.actions.installed) : esc(d.actions.install)}
                </button>
              </div>
            </div>
          </article>`;
        })
        .join("")}
    </div>
  `;
}

function activeStudioMove(): StudioMoveSpec {
  const idx = Math.max(0, Math.min(state.studioSelectedMoveIdx, state.studio.moves.length - 1));
  state.studioSelectedMoveIdx = idx;
  return state.studio.moves[idx]!;
}

function renderModStudioTab(): string {
  const d = getDict(state.locale);
  const st = state.studio;
  const mv = st.moves.length > 0 ? activeStudioMove() : null;
  return `
    <section class="card" style="margin-bottom:14px">
      <div class="card-header">
        <span>${esc(d.studio.title)}</span>
      </div>
      <p class="muted" style="margin:0 0 12px">${esc(d.studio.subtitle)}</p>

      <div class="studio-tabs">
        <button class="btn ${st.mode === "fighter" ? "btn-primary" : ""}" data-studio-mode="fighter">${esc(d.studio.modeFighter)}</button>
        <button class="btn ${st.mode === "arena" ? "btn-primary" : ""}" data-studio-mode="arena">${esc(d.studio.modeArena)}</button>
        <button class="btn ${st.mode === "rules" ? "btn-primary" : ""}" data-studio-mode="rules">${esc(d.studio.modeRules)}</button>
      </div>

      <div class="studio-grid">
        <div>
          <label class="form-label" for="st-id">${esc(d.studio.modIdLabel)}</label>
          <input id="st-id" class="input-field" style="width:100%" value="${esc(st.mod_id)}" />
        </div>
        <div>
          <label class="form-label" for="st-name">${esc(d.studio.modNameLabel)}</label>
          <input id="st-name" class="input-field" style="width:100%" value="${esc(st.mod_name)}" />
        </div>
        <div>
          <label class="form-label" for="st-author">${esc(d.studio.authorLabel)}</label>
          <input id="st-author" class="input-field" style="width:100%" value="${esc(st.author)}" />
        </div>
      </div>
    </section>

    ${
      st.mode === "fighter"
        ? `
      <section class="card" style="margin-bottom:14px">
        <div class="card-header"><span>${esc(d.studio.modeFighter)}</span></div>
        <div class="studio-grid">
          <div>
            <label class="form-label" for="st-glb">${esc(d.studio.glbPickerLabel)}</label>
            <input id="st-glb" class="input-field" style="width:100%" value="${esc(st.glb_path)}" />
          </div>
          <div>
            <label class="form-label" for="st-arch">${esc(d.studio.archetypeLabel)}</label>
            <select id="st-arch" class="select-field" style="width:100%">
              <option value="ALL_ROUNDER" ${st.archetype === "ALL_ROUNDER" ? "selected" : ""}>All-Rounder (Kuro)</option>
              <option value="RUSHDOWN" ${st.archetype === "RUSHDOWN" ? "selected" : ""}>Rushdown (Kaze)</option>
              <option value="GRAPPLER" ${st.archetype === "GRAPPLER" ? "selected" : ""}>Heavy Grappler (Tetsuo)</option>
              <option value="AERIAL_ZONER" ${st.archetype === "AERIAL_ZONER" ? "selected" : ""}>Aerial Zoner (Vex)</option>
            </select>
          </div>
          <div>
            <label class="form-label" for="st-hp">${esc(d.studio.hpLabel)}</label>
            <input id="st-hp" type="number" class="input-field" style="width:100%" value="${st.max_hp}" />
          </div>
          <div>
            <label class="form-label" for="st-speed">${esc(d.studio.speedLabel)}</label>
            <input id="st-speed" class="input-field" style="width:100%" value="${esc(st.run_speed)}" />
          </div>
          <div>
            <label class="form-label" for="st-jump">${esc(d.studio.jumpLabel)}</label>
            <input id="st-jump" class="input-field" style="width:100%" value="${esc(st.jump_velocity)}" />
          </div>
          <div>
            <label class="form-label" for="st-grav">${esc(d.studio.gravityLabel)}</label>
            <input id="st-grav" class="input-field" style="width:100%" value="${esc(st.gravity)}" />
          </div>
        </div>

        <div class="card-header" style="margin-top:16px">
          <span>${esc(d.studio.movesListTitle)} (${st.moves.length})</span>
          <div class="toolbar-row">
            <button id="btn-studio-add-move" class="btn">${esc(d.studio.addMoveBtn)}</button>
            ${
              st.moves.length > 1
                ? `<button id="btn-studio-del-move" class="btn">${esc(d.studio.removeMoveBtn)}</button>`
                : ""
            }
          </div>
        </div>
        <div class="toolbar-row" style="margin-bottom:10px;flex-wrap:wrap">
          ${st.moves
            .map(
              (m, i) => `
            <button class="btn ${i === state.studioSelectedMoveIdx ? "btn-primary" : ""}" data-studio-move-idx="${i}">
              ${esc(m.id)} · ${m.startup}/${m.active}/${m.recovery}
            </button>`,
            )
            .join("")}
        </div>
        ${
          mv
            ? `
        <div class="studio-grid">
          <div>
            <label class="form-label" for="st-mv-id">${esc(d.studio.moveIdLabel)}</label>
            <input id="st-mv-id" class="input-field" style="width:100%" value="${esc(mv.id)}" />
          </div>
          <div>
            <label class="form-label" for="st-mv-label">${esc(d.studio.moveNameLabel)}</label>
            <input id="st-mv-label" class="input-field" style="width:100%" value="${esc(mv.label)}" />
          </div>
          <div>
            <label class="form-label" for="st-mv-button">${esc(d.studio.moveButtonLabel)}</label>
            <select id="st-mv-button" class="select-field" style="width:100%">
              <option value="Light" ${mv.button === "Light" ? "selected" : ""}>Light (LMB)</option>
              <option value="GuardBreak" ${mv.button === "GuardBreak" ? "selected" : ""}>GuardBreak (F)</option>
              <option value="Projectile" ${mv.button === "Projectile" ? "selected" : ""}>Projectile (E)</option>
              <option value="Throw" ${mv.button === "Throw" ? "selected" : ""}>Throw (G)</option>
              <option value="ExSpecial" ${mv.button === "ExSpecial" ? "selected" : ""}>ExSpecial (25%)</option>
              <option value="Super" ${mv.button === "Super" ? "selected" : ""}>Super (100%)</option>
            </select>
          </div>
          <div>
            <label class="form-label" for="st-mv-kind">${esc(d.studio.moveKindLabel)}</label>
            <select id="st-mv-kind" class="select-field" style="width:100%">
              <option value="Melee" ${mv.kind === "Melee" ? "selected" : ""}>Melee</option>
              <option value="Projectile" ${mv.kind === "Projectile" ? "selected" : ""}>Projectile</option>
              <option value="Throw" ${mv.kind === "Throw" ? "selected" : ""}>Throw</option>
              <option value="CommandGrab" ${mv.kind === "CommandGrab" ? "selected" : ""}>CommandGrab</option>
              <option value="Super" ${mv.kind === "Super" ? "selected" : ""}>Super (14f Flash)</option>
            </select>
          </div>
          <div>
            <label class="form-label" for="st-mv-startup">${esc(d.studio.startupLabel)}</label>
            <input id="st-mv-startup" type="number" class="input-field" style="width:100%" value="${mv.startup}" />
          </div>
          <div>
            <label class="form-label" for="st-mv-active">${esc(d.studio.activeLabel)}</label>
            <input id="st-mv-active" type="number" class="input-field" style="width:100%" value="${mv.active}" />
          </div>
          <div>
            <label class="form-label" for="st-mv-recovery">${esc(d.studio.recoveryLabel)}</label>
            <input id="st-mv-recovery" type="number" class="input-field" style="width:100%" value="${mv.recovery}" />
          </div>
          <div>
            <label class="form-label" for="st-mv-damage">${esc(d.studio.damageLabel)}</label>
            <input id="st-mv-damage" type="number" class="input-field" style="width:100%" value="${mv.damage}" />
          </div>
          <div>
            <label class="form-label" for="st-mv-reach">${esc(d.studio.reachLabel)}</label>
            <input id="st-mv-reach" class="input-field" style="width:100%" value="${esc(mv.reach)}" />
          </div>
          <div>
            <label class="form-label" for="st-mv-radius">${esc(d.studio.radiusLabel)}</label>
            <input id="st-mv-radius" class="input-field" style="width:100%" value="${esc(mv.radius)}" />
          </div>
          <div>
            <label class="form-label" for="st-mv-meter">${esc(d.studio.meterCostLabel)}</label>
            <input id="st-mv-meter" type="number" class="input-field" style="width:100%" value="${mv.meter_cost}" />
          </div>
        </div>
        <div class="toolbar-row" style="margin-top:10px;flex-wrap:wrap">
          <label class="studio-check"><input id="st-mv-launcher" type="checkbox" ${mv.launcher ? "checked" : ""} /> ${esc(d.studio.flagLauncher)}</label>
          <label class="studio-check"><input id="st-mv-gbounce" type="checkbox" ${mv.ground_bounce ? "checked" : ""} /> ${esc(d.studio.flagGroundBounce)}</label>
          <label class="studio-check"><input id="st-mv-antiair" type="checkbox" ${mv.anti_air ? "checked" : ""} /> ${esc(d.studio.flagAntiAir)}</label>
          <label class="studio-check"><input id="st-mv-gbreak" type="checkbox" ${mv.guard_break ? "checked" : ""} /> ${esc(d.studio.flagGuardBreak)}</label>
        </div>
        <div style="margin-top:10px">
          <div class="form-label">${esc(d.studio.cancelIntoLabel)}</div>
          <div class="toolbar-row" style="flex-wrap:wrap">
            ${st.moves
              .filter((other) => other.id !== mv.id)
              .map(
                (other) => `
              <label class="studio-check">
                <input type="checkbox" data-cancel-target="${esc(other.id)}" ${mv.cancel_into.includes(other.id) ? "checked" : ""} />
                ${esc(mv.id)} -> ${esc(other.id)}
              </label>`,
              )
              .join("")}
          </div>
        </div>`
            : ""
        }

        <div class="card-header" style="margin-top:16px"><span>${esc(d.studio.audioVfxTitle)}</span></div>
        <div class="studio-grid">
          <div>
            <label class="form-label" for="st-sfx-file">${esc(d.studio.sfxPickerLabel)}</label>
            <input id="st-sfx-path" class="input-field" style="width:100%" value="${esc(st.sfx_path)}" placeholder="assets/sfx_hit.ogg" />
            <div class="audio-preview-row">
              <input id="st-sfx-file" type="file" accept="audio/*" style="max-width:160px;font-size:10px" />
              ${state.sfxPreviewUrl ? `<audio controls src="${esc(state.sfxPreviewUrl)}"></audio>` : ""}
            </div>
          </div>
          <div>
            <label class="form-label" for="st-bgm-file">${esc(d.studio.bgmPickerLabel)}</label>
            <input id="st-bgm-path" class="input-field" style="width:100%" value="${esc(st.bgm_path)}" placeholder="assets/bgm_theme.ogg" />
            <div class="audio-preview-row">
              <input id="st-bgm-file" type="file" accept="audio/*" style="max-width:160px;font-size:10px" />
              ${state.bgmPreviewUrl ? `<audio controls src="${esc(state.bgmPreviewUrl)}"></audio>` : ""}
            </div>
          </div>
          <div>
            <label class="form-label" for="st-vfx1">${esc(d.studio.vfxPrimaryLabel)}</label>
            <input id="st-vfx1" type="color" value="${esc(st.vfx_primary)}" style="width:100%;height:34px;border:1px solid var(--hairline);background:#090A0C" />
          </div>
          <div>
            <label class="form-label" for="st-vfx2">${esc(d.studio.vfxSecondaryLabel)}</label>
            <input id="st-vfx2" type="color" value="${esc(st.vfx_secondary)}" style="width:100%;height:34px;border:1px solid var(--hairline);background:#090A0C" />
          </div>
        </div>
      </section>`
        : st.mode === "arena"
          ? `
      <section class="card" style="margin-bottom:14px">
        <div class="card-header"><span>${esc(d.studio.modeArena)}</span></div>
        <div class="studio-grid">
          <div>
            <label class="form-label" for="st-arena-rad">${esc(d.studio.arenaRadiusLabel)}</label>
            <input id="st-arena-rad" class="input-field" style="width:100%" value="${esc(st.arena_radius)}" />
          </div>
          <div>
            <label class="form-label" for="st-arena-shape">${esc(d.studio.arenaShapeLabel)}</label>
            <select id="st-arena-shape" class="select-field" style="width:100%">
              <option value="octagon" ${st.arena_shape === "octagon" ? "selected" : ""}>Octagon Dojo</option>
              <option value="platform" ${st.arena_shape === "platform" ? "selected" : ""}>Elevated Platform</option>
              <option value="hall" ${st.arena_shape === "hall" ? "selected" : ""}>Grand Monolith Hall</option>
            </select>
          </div>
        </div>
      </section>`
          : `
      <section class="card" style="margin-bottom:14px">
        <div class="card-header"><span>${esc(d.studio.modeRules)}</span></div>
        <div class="studio-grid">
          <div>
            <label class="form-label" for="st-rules-preset">${esc(d.studio.rulesPresetLabel)}</label>
            <select id="st-rules-preset" class="select-field" style="width:100%">
              <option value="custom" ${st.rules_preset === "custom" ? "selected" : ""}>Custom</option>
              <option value="one_hit_ko" ${st.rules_preset === "one_hit_ko" ? "selected" : ""}>1-Hit KO</option>
              <option value="low_gravity" ${st.rules_preset === "low_gravity" ? "selected" : ""}>Low Gravity</option>
              <option value="infinite_kairos" ${st.rules_preset === "infinite_kairos" ? "selected" : ""}>Infinite Kairós</option>
            </select>
          </div>
          <div>
            <label class="form-label" for="st-hp-scale">${esc(d.studio.rulesHpScaleLabel)}</label>
            <input id="st-hp-scale" class="input-field" style="width:100%" value="${esc(st.hp_scale)}" />
          </div>
          <div>
            <label class="form-label" for="st-dmg-scale">${esc(d.studio.rulesDmgScaleLabel)}</label>
            <input id="st-dmg-scale" class="input-field" style="width:100%" value="${esc(st.damage_scale)}" />
          </div>
          <div>
            <label class="form-label" for="st-grav-scale">${esc(d.studio.rulesGravScaleLabel)}</label>
            <input id="st-grav-scale" class="input-field" style="width:100%" value="${esc(st.gravity_scale)}" />
          </div>
        </div>
        <div class="toolbar-row" style="margin-top:8px">
          <label class="studio-check"><input id="st-one-hit" type="checkbox" ${st.one_hit_ko ? "checked" : ""} /> ${esc(d.studio.rulesOneHitLabel)}</label>
          <label class="studio-check"><input id="st-inf-kairos" type="checkbox" ${st.infinite_kairos ? "checked" : ""} /> ${esc(d.studio.rulesInfKairosLabel)}</label>
        </div>
      </section>`
    }

    <section class="card">
      <div class="toolbar-row" style="justify-content:space-between;flex-wrap:wrap;gap:10px">
        <div class="toolbar-row">
          <button id="btn-studio-export" class="btn btn-primary">${esc(d.actions.exportKpack)}</button>
          ${
            st.mode === "fighter"
              ? `<button id="btn-studio-test-training" class="btn" ${state.studioResult ? "" : 'title="' + esc(d.studio.testTrainingNeedExport) + '"'}>${esc(d.studio.testTrainingBtn)}</button>`
              : ""
          }
        </div>
        ${
          state.studioResult
            ? `<div style="font-family:var(--font-mono);font-size:11px;color:var(--ok)">
                 ${esc(d.studio.exportSuccessTitle)}: ${esc(state.studioResult.kpack_path)} // LOGIC BLAKE3: ${esc(state.studioResult.logic_blake3)}
               </div>`
            : ""
        }
      </div>
    </section>
  `;
}

function renderImportTab(): string {
  const d = getDict(state.locale);
  return `
    <section class="card">
      <div class="card-header">
        <span>${esc(d.labels.importTitle)}</span>
      </div>
      <p class="muted" style="margin-top:0">${esc(d.labels.importHint)}</p>
      <div class="form-grid">
        <div>
          <label class="form-label" for="import-glb">${esc(d.labels.glbPath)}</label>
          <input id="import-glb" class="input-field" style="width:100%" value="${esc(state.importGlbPath)}" />
        </div>
        <div>
          <label class="form-label" for="import-id">${esc(d.labels.fighterId)}</label>
          <input id="import-id" class="input-field" style="width:100%" value="${esc(state.importFighterId)}" />
        </div>
        <div>
          <label class="form-label" for="import-out">${esc(d.labels.outputDir)}</label>
          <input id="import-out" class="input-field" style="width:100%" value="${esc(state.importOutputDir)}" />
        </div>
      </div>
      <div class="toolbar-row" style="margin-top:16px">
        <button id="btn-run-import" class="btn btn-primary">${esc(d.actions.runImport)}</button>
      </div>
    </section>
  `;
}

function renderProtocolTab(): string {
  const d = getDict(state.locale);
  return `
    <section class="card">
      <div class="card-header">
        <span>${esc(d.labels.uriTitle)}</span>
      </div>
      <p class="muted" style="margin-top:0">${esc(d.labels.uriHint)}</p>
      <div class="toolbar-row">
        <label class="form-label" for="uri-input" style="margin:0">${esc(d.labels.uriInput)}</label>
        <input id="uri-input" class="input-field" style="flex:1;min-width:240px" value="${esc(state.uriInput)}" />
        <button id="btn-dispatch-uri" class="btn btn-primary">${esc(d.actions.executeUri)}</button>
      </div>
    </section>
  `;
}

async function runGameProcess(
  fn: () => Promise<string>,
  onSuccessMessage: (raw: string) => string,
): Promise<void> {
  const d = getDict(state.locale);
  if (state.gameState !== "idle") {
    state.statusLine = d.hero.alreadyRunning;
    render();
    return;
  }
  state.gameState = "launching";
  state.statusLine = d.hero.statusLaunching;
  render();

  try {
    const res = await fn();
    if (isTauriRuntime()) {
      state.gameState = "running";
      state.statusLine = onSuccessMessage(res);
    } else {
      state.statusLine = res;
      window.setTimeout(() => {
        if (state.gameState === "launching") {
          state.gameState = "idle";
          render();
        }
      }, 900);
    }
  } catch (err) {
    const msg = String(err);
    if (msg.includes("GAME_ALREADY_RUNNING")) {
      state.gameState = "running";
      state.statusLine = d.hero.alreadyRunning;
    } else {
      state.gameState = "idle";
      state.statusLine = msg;
    }
  }
  render();
}

async function triggerPlayLaunch(uri: string | null = null): Promise<void> {
  const d = getDict(state.locale);
  const prof = activeProfile();
  const enabledMods = prof.mods.filter((m) => m.enabled).length;
  await runGameProcess(
    async () => {
      await saveProfile(prof).catch(() => {});
      const out = await launchGame(
        prof.name,
        state.locale,
        uri,
        state.account?.displayName ?? null,
      );
      trackLauncherEvent(
        "game_launch",
        {
          profile: prof.name,
          mods_enabled: enabledMods,
          has_account: Boolean(state.account && state.account.provider !== "guest"),
        },
        state.locale,
      );
      return out;
    },
    () => d.hero.launchSuccess,
  );
}

function bindEvents(): void {
  const localeEl = document.getElementById("locale-select") as HTMLSelectElement | null;
  localeEl?.addEventListener("change", () => {
    state.locale = localeEl.value as Locale;
    render();
  });

  document.getElementById("btn-open-auth")?.addEventListener("click", () => {
    state.authNotice = null;
    state.authIsError = false;
    state.authBusy = false;
    state.authModalOpen = true;
    render();
  });
  document.getElementById("btn-close-auth")?.addEventListener("click", () => {
    state.authModalOpen = false;
    state.authBusy = false;
    render();
  });
  document.getElementById("btn-signout")?.addEventListener("click", () => {
    const prev = state.account;
    state.account = null;
    state.authPassword = "";
    state.authNotice = null;
    state.authIsError = false;
    state.statusLine = getDict(state.locale).auth.signedOutStatus;
    render();
    void authSignOut(prev);
  });
  document.querySelectorAll<HTMLButtonElement>("[data-auth-tab]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.authTab = btn.dataset.authTab as AuthTab;
      state.authNotice = null;
      state.authIsError = false;
      render();
    });
  });
  document.getElementById("btn-guest-login")?.addEventListener("click", () => {
    const nameInput = (document.getElementById("auth-name") as HTMLInputElement | null)?.value;
    const guestTag = (nameInput || state.authDisplayName || "Guest").trim() || "Guest";
    state.account = authContinueGuest(guestTag);
    state.authModalOpen = false;
    state.authNotice = null;
    state.authIsError = false;
    state.statusLine = `${getDict(state.locale).auth.guestActiveStatus}: ${state.account.displayName}`;
    render();
  });
  document.getElementById("btn-google-hint")?.addEventListener("click", () => {
    state.authIsError = false;
    state.authNotice = getDict(state.locale).auth.googleHint;
    render();
  });
  const authForm = document.getElementById("auth-form") as HTMLFormElement | null;
  authForm?.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (state.authBusy) return;
    const email = (document.getElementById("auth-email") as HTMLInputElement | null)?.value ?? "";
    const pass = (document.getElementById("auth-pass") as HTMLInputElement | null)?.value ?? "";
    const name = (document.getElementById("auth-name") as HTMLInputElement | null)?.value ?? state.authDisplayName;
    state.authEmail = email;
    state.authPassword = pass;
    state.authDisplayName = name;
    state.authNotice = null;
    state.authIsError = false;
    state.authBusy = true;
    render();
    const d = getDict(state.locale);
    try {
      if (state.authTab === "signin") {
        state.account = await authSignInEmail(email, pass);
        state.authModalOpen = false;
      } else if (state.authTab === "signup") {
        const res = await authSignUpEmail(email, pass, name);
        if (res.requiresEmailConfirmation || !res.account) {
          state.authIsError = false;
          state.authNotice = d.auth.confirmEmailNotice;
        } else {
          state.account = res.account;
          state.authModalOpen = false;
        }
      } else {
        await authRecoverEmail(email);
        state.authIsError = false;
        state.authNotice = d.auth.recoverySent;
      }
    } catch (err) {
      const code = classifyLauncherAuthError(err);
      state.authIsError = true;
      state.authNotice = d.auth.errors[code];
    } finally {
      state.authBusy = false;
      render();
    }
  });

  document.querySelectorAll<HTMLButtonElement>("[data-tab]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.activeTab = btn.dataset.tab as TabId;
      if (state.activeTab === "modHub" && state.hubMods.length === 0) {
        void loadHub();
      } else {
        render();
      }
    });
  });

  document.getElementById("btn-play")?.addEventListener("click", () => {
    void triggerPlayLaunch(null);
  });

  document.getElementById("btn-copy-hash")?.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(state.profileHash);
      state.hashCopied = true;
      render();
      window.setTimeout(() => {
        state.hashCopied = false;
        render();
      }, 1500);
    } catch {
      state.hashCopied = false;
    }
  });

  document.getElementById("btn-check-updates")?.addEventListener("click", async () => {
    state.updateStatus = await checkUpdates(
      "https://github.com/matheusjustino-08/Kairos/releases/latest/download/latest.json",
    );
    render();
  });

  document.getElementById("btn-refresh-all")?.addEventListener("click", () => {
    void reloadAll();
  });

  document.querySelectorAll<HTMLElement>("[data-profile]").forEach((el) => {
    el.addEventListener("click", async () => {
      state.selectedProfileName = el.dataset.profile ?? "default";
      await refreshHash();
      render();
    });
  });

  const profileSelect = document.getElementById("profile-select") as HTMLSelectElement | null;
  profileSelect?.addEventListener("change", async () => {
    state.selectedProfileName = profileSelect.value || "default";
    await refreshHash();
    render();
  });

  document.getElementById("btn-new-profile")?.addEventListener("click", async () => {
    const name = window.prompt(getDict(state.locale).labels.profileName, "tournament_custom");
    if (!name || !name.trim()) return;
    const base = activeProfile();
    const created: ModProfile = {
      name: name.trim(),
      mods: base.mods.map((m) => ({ ...m })),
    };
    await saveProfile(created);
    state.selectedProfileName = created.name;
    await reloadAll();
  });

  document.getElementById("btn-dup-profile")?.addEventListener("click", async () => {
    const cur = activeProfile();
    const name = window.prompt(getDict(state.locale).labels.profileName, `${cur.name}_copy`);
    if (!name || !name.trim()) return;
    const created = await duplicateProfile(cur.name, name.trim());
    state.selectedProfileName = created.name;
    await reloadAll();
  });

  document.getElementById("btn-ren-profile")?.addEventListener("click", async () => {
    const cur = activeProfile();
    const name = window.prompt(getDict(state.locale).labels.profileName, cur.name);
    if (!name || !name.trim() || name.trim() === cur.name) return;
    const renamed: ModProfile = { name: name.trim(), mods: cur.mods.map((m) => ({ ...m })) };
    await saveProfile(renamed);
    if (cur.name !== "default") {
      await deleteProfile(cur.name);
    }
    state.selectedProfileName = renamed.name;
    await reloadAll();
  });

  document.getElementById("btn-del-profile")?.addEventListener("click", async () => {
    const cur = activeProfile();
    if (cur.name === "default") return;
    await deleteProfile(cur.name);
    state.selectedProfileName = "default";
    await reloadAll();
  });

  document.querySelectorAll<HTMLButtonElement>("[data-toggle-mod]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.dataset.toggleMod!;
      const prof = activeProfile();
      const target = prof.mods.find((m) => m.mod_id === id);
      if (target) target.enabled = !target.enabled;
      await saveProfile(prof).catch(() => {});
      await refreshHash();
      state.statusLine = getDict(state.locale).hero.autoSaved;
      render();
    });
  });

  document.querySelectorAll<HTMLButtonElement>("[data-move-up]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.dataset.moveUp!;
      reorderProfileMod(id, -1);
      state.lastReorderedModId = id;
      window.setTimeout(() => {
        if (state.lastReorderedModId === id) state.lastReorderedModId = null;
      }, 550);
      await saveProfile(activeProfile()).catch(() => {});
      await refreshHash();
      state.statusLine = getDict(state.locale).hero.autoSaved;
      render();
    });
  });

  document.querySelectorAll<HTMLButtonElement>("[data-move-down]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.dataset.moveDown!;
      reorderProfileMod(id, 1);
      state.lastReorderedModId = id;
      window.setTimeout(() => {
        if (state.lastReorderedModId === id) state.lastReorderedModId = null;
      }, 550);
      await saveProfile(activeProfile()).catch(() => {});
      await refreshHash();
      state.statusLine = getDict(state.locale).hero.autoSaved;
      render();
    });
  });

  document.querySelectorAll<HTMLButtonElement>("[data-add-mod]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const prof = activeProfile();
      const maxPrio = prof.mods.reduce((acc, m) => Math.max(acc, m.priority), -1);
      prof.mods.push({
        mod_id: btn.dataset.addMod!,
        path: btn.dataset.addPath!,
        enabled: true,
        priority: maxPrio + 1,
      });
      await saveProfile(prof).catch(() => {});
      await refreshHash();
      state.statusLine = getDict(state.locale).hero.autoSaved;
      render();
    });
  });

  const hubUrlInput = document.getElementById("hub-url-input") as HTMLInputElement | null;
  hubUrlInput?.addEventListener("change", () => (state.hubIndexUrl = hubUrlInput.value));
  const hubSearchInput = document.getElementById("hub-search-input") as HTMLInputElement | null;
  hubSearchInput?.addEventListener("input", () => {
    state.hubSearch = hubSearchInput.value;
    render();
  });
  const hubTypeSelect = document.getElementById("hub-type-select") as HTMLSelectElement | null;
  hubTypeSelect?.addEventListener("change", () => {
    state.hubFilterType = hubTypeSelect.value;
    render();
  });
  const hubCatSelect = document.getElementById("hub-cat-select") as HTMLSelectElement | null;
  hubCatSelect?.addEventListener("change", () => {
    state.hubFilterCategory = hubCatSelect.value;
    render();
  });
  document.querySelectorAll<HTMLButtonElement>("[data-quick-cat]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.hubFilterCategory = btn.dataset.quickCat ?? "all";
      if (state.hubMods.length === 0) void loadHub();
      else render();
    });
  });
  document.getElementById("btn-fetch-hub")?.addEventListener("click", () => void loadHub());

  document.querySelectorAll<HTMLButtonElement>("[data-install-mod]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.dataset.installMod!;
      const url = btn.dataset.installUrl!;
      const hash = btn.dataset.installHash!;
      state.installingModId = id;
      render();
      try {
        const res = await installModFromHub(id, url, hash);
        state.installedMods = await listInstalledMods();
        state.statusLine = res;
        trackLauncherEvent("mod_install", { mod_id: id }, state.locale);
      } catch (err) {
        state.statusLine = String(err);
      } finally {
        state.installingModId = null;
        render();
      }
    });
  });

  // Mod Studio events
  document.querySelectorAll<HTMLButtonElement>("[data-studio-mode]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.studio.mode = btn.dataset.studioMode as "fighter" | "arena" | "rules";
      render();
    });
  });
  const readStudioField = (id: string, cb: (v: string) => void) => {
    const el = document.getElementById(id) as HTMLInputElement | HTMLSelectElement | null;
    el?.addEventListener("change", () => cb(el.value));
  };
  readStudioField("st-id", (v) => (state.studio.mod_id = v));
  readStudioField("st-name", (v) => (state.studio.mod_name = v));
  readStudioField("st-author", (v) => (state.studio.author = v));
  readStudioField("st-glb", (v) => (state.studio.glb_path = v));
  readStudioField("st-arch", (v) => (state.studio.archetype = v));
  readStudioField("st-hp", (v) => (state.studio.max_hp = Number(v) || 1000));
  readStudioField("st-speed", (v) => (state.studio.run_speed = v));
  readStudioField("st-jump", (v) => (state.studio.jump_velocity = v));
  readStudioField("st-grav", (v) => (state.studio.gravity = v));

  document.querySelectorAll<HTMLButtonElement>("[data-studio-move-idx]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.studioSelectedMoveIdx = Number(btn.dataset.studioMoveIdx || "0") || 0;
      render();
    });
  });

  document.getElementById("btn-studio-add-move")?.addEventListener("click", () => {
    const nextNum = state.studio.moves.length + 1;
    state.studio.moves.push({
      id: `special_${nextNum}`,
      label: `Special ${nextNum}`,
      button: "Projectile",
      kind: "Melee",
      startup: 10,
      active: 5,
      recovery: 16,
      damage: 130,
      reach: "1.45",
      radius: "0.30",
      launcher: false,
      ground_bounce: false,
      anti_air: false,
      guard_break: false,
      meter_cost: 0,
      cancel_into: [],
    });
    state.studioSelectedMoveIdx = state.studio.moves.length - 1;
    render();
  });

  document.getElementById("btn-studio-del-move")?.addEventListener("click", () => {
    if (state.studio.moves.length <= 1) return;
    const removedId = state.studio.moves[state.studioSelectedMoveIdx]?.id;
    state.studio.moves.splice(state.studioSelectedMoveIdx, 1);
    if (removedId) {
      state.studio.moves.forEach((m) => {
        m.cancel_into = m.cancel_into.filter((t) => t !== removedId);
      });
    }
    state.studioSelectedMoveIdx = Math.max(0, state.studioSelectedMoveIdx - 1);
    render();
  });

  if (state.studio.moves.length > 0 && state.activeTab === "modStudio" && state.studio.mode === "fighter") {
    const curMv = activeStudioMove();
    readStudioField("st-mv-id", (v) => {
      const cleaned = v.trim().toLowerCase().replace(/[^a-z0-9_]/g, "_") || "move";
      const oldId = curMv.id;
      curMv.id = cleaned;
      if (oldId !== cleaned) {
        state.studio.moves.forEach((m) => {
          m.cancel_into = m.cancel_into.map((t) => (t === oldId ? cleaned : t));
        });
      }
      render();
    });
    readStudioField("st-mv-label", (v) => {
      curMv.label = v;
      if (state.studioSelectedMoveIdx === 0) state.studio.move_name = v;
    });
    readStudioField("st-mv-button", (v) => (curMv.button = v as StudioMoveSpec["button"]));
    readStudioField("st-mv-kind", (v) => (curMv.kind = v as StudioMoveSpec["kind"]));
    readStudioField("st-mv-startup", (v) => (curMv.startup = Number(v) || 6));
    readStudioField("st-mv-active", (v) => (curMv.active = Number(v) || 4));
    readStudioField("st-mv-recovery", (v) => (curMv.recovery = Number(v) || 12));
    readStudioField("st-mv-damage", (v) => (curMv.damage = Number(v) || 80));
    readStudioField("st-mv-reach", (v) => (curMv.reach = v));
    readStudioField("st-mv-radius", (v) => (curMv.radius = v));
    readStudioField("st-mv-meter", (v) => (curMv.meter_cost = Math.max(0, Number(v) || 0)));

    const bindMoveCheck = (id: string, prop: "launcher" | "ground_bounce" | "anti_air" | "guard_break") => {
      const el = document.getElementById(id) as HTMLInputElement | null;
      el?.addEventListener("change", () => (curMv[prop] = el.checked));
    };
    bindMoveCheck("st-mv-launcher", "launcher");
    bindMoveCheck("st-mv-gbounce", "ground_bounce");
    bindMoveCheck("st-mv-antiair", "anti_air");
    bindMoveCheck("st-mv-gbreak", "guard_break");

    document.querySelectorAll<HTMLInputElement>("[data-cancel-target]").forEach((cb) => {
      cb.addEventListener("change", () => {
        const target = cb.dataset.cancelTarget;
        if (!target) return;
        if (cb.checked && !curMv.cancel_into.includes(target)) {
          curMv.cancel_into.push(target);
        } else if (!cb.checked) {
          curMv.cancel_into = curMv.cancel_into.filter((x) => x !== target);
        }
      });
    });
  }

  readStudioField("st-sfx-path", (v) => (state.studio.sfx_path = v));
  readStudioField("st-bgm-path", (v) => (state.studio.bgm_path = v));
  readStudioField("st-vfx1", (v) => (state.studio.vfx_primary = v));
  readStudioField("st-vfx2", (v) => (state.studio.vfx_secondary = v));
  readStudioField("st-arena-rad", (v) => (state.studio.arena_radius = v));
  readStudioField("st-arena-shape", (v) => (state.studio.arena_shape = v));
  readStudioField("st-rules-preset", (v) => {
    state.studio.rules_preset = v;
    if (v === "one_hit_ko") {
      state.studio.one_hit_ko = true;
      state.studio.hp_scale = "0.01";
    } else if (v === "low_gravity") {
      state.studio.gravity_scale = "0.55";
    } else if (v === "infinite_kairos") {
      state.studio.infinite_kairos = true;
    }
    render();
  });
  readStudioField("st-hp-scale", (v) => (state.studio.hp_scale = v));
  readStudioField("st-dmg-scale", (v) => (state.studio.damage_scale = v));
  readStudioField("st-grav-scale", (v) => (state.studio.gravity_scale = v));

  const oneHitEl = document.getElementById("st-one-hit") as HTMLInputElement | null;
  oneHitEl?.addEventListener("change", () => (state.studio.one_hit_ko = oneHitEl.checked));
  const infEl = document.getElementById("st-inf-kairos") as HTMLInputElement | null;
  infEl?.addEventListener("change", () => (state.studio.infinite_kairos = infEl.checked));

  const sfxFile = document.getElementById("st-sfx-file") as HTMLInputElement | null;
  sfxFile?.addEventListener("change", () => {
    const f = sfxFile.files?.[0];
    if (f) {
      if (state.sfxPreviewUrl) URL.revokeObjectURL(state.sfxPreviewUrl);
      state.sfxPreviewUrl = URL.createObjectURL(f);
      if (!state.studio.sfx_path) state.studio.sfx_path = f.name;
      render();
    }
  });
  const bgmFile = document.getElementById("st-bgm-file") as HTMLInputElement | null;
  bgmFile?.addEventListener("change", () => {
    const f = bgmFile.files?.[0];
    if (f) {
      if (state.bgmPreviewUrl) URL.revokeObjectURL(state.bgmPreviewUrl);
      state.bgmPreviewUrl = URL.createObjectURL(f);
      if (!state.studio.bgm_path) state.studio.bgm_path = f.name;
      render();
    }
  });

  document.getElementById("btn-studio-export")?.addEventListener("click", async () => {
    try {
      const res = await studioCreateAndExportMod(state.studio);
      state.studioResult = res;
      state.installedMods = await listInstalledMods();
      state.statusLine = `EXPORTED ${res.kpack_path} [${res.logic_blake3.slice(0, 12)}...]`;
      trackLauncherEvent(
        "studio_export",
        { mode: state.studio.mode, mod_id: state.studio.mod_id },
        state.locale,
      );
    } catch (err) {
      state.statusLine = String(err);
    }
    render();
  });

  document.getElementById("btn-studio-test-training")?.addEventListener("click", () => {
    const d = getDict(state.locale);
    const modDir = state.studioResult?.mod_dir || `mods/${state.studio.mod_id}`;
    void runGameProcess(
      async () => {
        const out = await launchTrainingTest(
          modDir,
          state.studio.mod_id,
          state.locale,
          state.account?.displayName ?? null,
        );
        trackLauncherEvent(
          "training_launch",
          { fighter_id: state.studio.mod_id },
          state.locale,
        );
        return out;
      },
      (res) => (res === "TRAINING_LAUNCHED" ? d.hero.trainingLaunched : d.hero.launchSuccess),
    );
  });

  const glbInput = document.getElementById("import-glb") as HTMLInputElement | null;
  const idInput = document.getElementById("import-id") as HTMLInputElement | null;
  const outInput = document.getElementById("import-out") as HTMLInputElement | null;
  glbInput?.addEventListener("change", () => (state.importGlbPath = glbInput.value));
  idInput?.addEventListener("change", () => (state.importFighterId = idInput.value));
  outInput?.addEventListener("change", () => (state.importOutputDir = outInput.value));

  document.getElementById("btn-run-import")?.addEventListener("click", async () => {
    try {
      state.statusLine = await runImportFighter(
        state.importGlbPath,
        state.importFighterId,
        state.importOutputDir,
      );
      state.installedMods = await listInstalledMods();
    } catch (err) {
      state.statusLine = String(err);
    }
    render();
  });

  const uriInput = document.getElementById("uri-input") as HTMLInputElement | null;
  uriInput?.addEventListener("change", () => (state.uriInput = uriInput.value));
  document.getElementById("btn-dispatch-uri")?.addEventListener("click", async () => {
    try {
      await handleKairosUri(state.uriInput);
      await triggerPlayLaunch(state.uriInput);
    } catch (err) {
      state.statusLine = String(err);
      render();
    }
  });
}

function reorderProfileMod(modId: string, delta: number): void {
  const prof = activeProfile();
  prof.mods.sort((a, b) => a.priority - b.priority || a.mod_id.localeCompare(b.mod_id));
  const idx = prof.mods.findIndex((m) => m.mod_id === modId);
  const swapIdx = idx + delta;
  if (idx < 0 || swapIdx < 0 || swapIdx >= prof.mods.length) return;
  const tmp = prof.mods[idx]!;
  prof.mods[idx] = prof.mods[swapIdx]!;
  prof.mods[swapIdx] = tmp;
  prof.mods.forEach((m, i) => {
    m.priority = i;
  });
}

async function loadHub(): Promise<void> {
  try {
    state.hubMods = await fetchModHub(state.hubIndexUrl);
    state.statusLine = `HUB SYNCED (${state.hubMods.length})`;
  } catch (err) {
    state.statusLine = String(err);
  }
  render();
}

async function initGameLifecycle(): Promise<void> {
  trackLauncherEvent("launcher_open", { version: "1.0.5" }, state.locale);
  state.gameState = (await isGameRunning()) ? "running" : "idle";
  await subscribeGameState((ev) => {
    const d = getDict(state.locale);
    if (ev === "running") {
      state.gameState = "running";
      state.statusLine = d.hero.launchSuccess;
    } else {
      state.gameState = "idle";
      state.statusLine = d.hero.gameReturned;
    }
    render();
  });
  window.addEventListener("focus", async () => {
    if (state.gameState === "idle") return;
    const running = await isGameRunning();
    if (!running && state.gameState === "running") {
      state.gameState = "idle";
      state.statusLine = getDict(state.locale).hero.gameReturned;
      render();
    }
  });
}

applyLauncherDesignTokens();
void initGameLifecycle().then(() => reloadAll());
