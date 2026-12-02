import "./styles.css";
import { getDict, type Locale } from "./i18n";
import {
  checkUpdates,
  computeProfileHash,
  deleteProfile,
  duplicateProfile,
  fetchModHub,
  handleKairosUri,
  installModFromHub,
  isTauriRuntime,
  launchGame,
  listInstalledMods,
  listProfiles,
  runImportFighter,
  saveProfile,
  type HubModItem,
  type LocalModInfo,
  type ModProfile,
  type UpdateStatus,
} from "./api";

type TabId = "profiles" | "modHub" | "importFighter" | "protocol";

interface LauncherState {
  locale: Locale;
  activeTab: TabId;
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
}

const state: LauncherState = {
  locale: "en",
  activeTab: "profiles",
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
  statusLine: "READY",
  updateStatus: null,
  hashCopied: false,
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
  if (/^https?:\/\//i.test(trimmed)) {
    return trimmed;
  }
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
}

function railSvg(tab: TabId): string {
  switch (tab) {
    case "profiles":
      return `<svg viewBox="0 0 24 24" aria-hidden="true"><polygon points="6,4 20,12 6,20"/></svg>`;
    case "modHub":
      return `<svg viewBox="0 0 24 24" aria-hidden="true"><polygon points="12,3 21,8 12,13 3,8"/><polyline points="3,13 12,18 21,13"/><polyline points="3,17 12,22 21,17"/></svg>`;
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
    ? `${d.labels.updaterTitle}: v1.0.0`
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
        : state.activeTab === "importFighter"
          ? d.tabs.importFighter
          : d.tabs.protocol;

  app.innerHTML = `
    <div class="shell">
      <aside class="rail">
        <div class="rail-brand">
          <div class="rail-k">K</div>
          <div class="rail-ver">v1.0</div>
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
          <div>
            <div class="stage-eyebrow">${esc(d.brandSub)}</div>
            <h1 class="stage-title">${esc(currentTabTitle)}</h1>
          </div>
          <div class="toolbar-row">
            <span class="muted" style="font-family:var(--font-mono);font-size:10px">${esc(updaterText)}</span>
            <button id="btn-check-updates" class="btn">${esc(d.actions.checkUpdates)}</button>
            ${
              state.activeTab !== "profiles"
                ? `<button id="btn-play" class="btn btn-primary">${esc(d.actions.play)}</button>`
                : ""
            }
          </div>
        </header>

        <div class="tab-panel">
          ${state.activeTab === "profiles" ? renderProfilesTab(prof) : ""}
          ${state.activeTab === "modHub" ? renderModHubTab() : ""}
          ${state.activeTab === "importFighter" ? renderImportTab() : ""}
          ${state.activeTab === "protocol" ? renderProtocolTab() : ""}
        </div>
      </main>

      <footer class="status-bar">
        <span>STATUS // ${esc(state.statusLine)}</span>
        <span>${isTauriRuntime() ? "TAURI NATIVE RUNTIME" : esc(d.labels.previewMode)}</span>
      </footer>
    </div>
  `;

  bindEvents();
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

  return `
    <section class="hero-deck">
      <div>
        <div class="hero-meta-row">
          <span>${esc(d.labels.activeProfile)} // ${enabledCount}/${sortedMods.length} ${esc(d.hero.activeLayers)}</span>
        </div>
        <h2 class="hero-profile-name">${esc(prof.name)}</h2>
        <div class="hero-hash-bar">
          <span style="color:var(--muted)">${esc(d.labels.logicBlake3)}:</span>
          <span class="hero-hash-value">${esc(state.profileHash)}</span>
          <button id="btn-copy-hash" class="btn">${state.hashCopied ? esc(d.hero.copiedHash) : esc(d.hero.copyHash)}</button>
        </div>
      </div>

      <div class="hero-actions">
        <button id="btn-play" class="btn-play">${esc(d.actions.play)}</button>
        <div class="toolbar-row">
          <button id="btn-save-profile" class="btn">${esc(d.actions.save)}</button>
        </div>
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
          <span>${esc(d.labels.modOrder)}</span>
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
                const ord = String(entry.priority + 1).padStart(2, "0");
                return `
                <article class="vfs-card ${state.lastReorderedModId === entry.mod_id ? "flash-reorder" : ""}">
                  <div class="vfs-priority">${ord}</div>
                  <div>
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

function bindEvents(): void {
  const localeEl = document.getElementById("locale-select") as HTMLSelectElement | null;
  localeEl?.addEventListener("change", () => {
    state.locale = localeEl.value as Locale;
    render();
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

  document.getElementById("btn-play")?.addEventListener("click", async () => {
    try {
      state.statusLine = await launchGame(activeProfile().name, state.locale, null);
    } catch (err) {
      state.statusLine = String(err);
    }
    render();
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

  document.getElementById("btn-save-profile")?.addEventListener("click", async () => {
    await saveProfile(activeProfile());
    await refreshHash();
    state.statusLine = `SAVED ${activeProfile().name}`;
    render();
  });

  document.querySelectorAll<HTMLButtonElement>("[data-toggle-mod]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.dataset.toggleMod!;
      const prof = activeProfile();
      const target = prof.mods.find((m) => m.mod_id === id);
      if (target) target.enabled = !target.enabled;
      await refreshHash();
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
      await refreshHash();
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
      await refreshHash();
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
      await refreshHash();
      render();
    });
  });

  const hubUrlInput = document.getElementById("hub-url-input") as HTMLInputElement | null;
  hubUrlInput?.addEventListener("change", () => {
    state.hubIndexUrl = hubUrlInput.value;
  });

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
      if (state.hubMods.length === 0) {
        void loadHub();
      } else {
        render();
      }
    });
  });

  document.getElementById("btn-fetch-hub")?.addEventListener("click", () => {
    void loadHub();
  });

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
      } catch (err) {
        state.statusLine = String(err);
      } finally {
        state.installingModId = null;
        render();
      }
    });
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
      const parsed = await handleKairosUri(state.uriInput);
      const launched = await launchGame(activeProfile().name, state.locale, state.uriInput);
      state.statusLine = `${parsed} | ${launched}`;
    } catch (err) {
      state.statusLine = String(err);
    }
    render();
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

void reloadAll();
