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
}

const state: LauncherState = {
  locale: "en",
  activeTab: "profiles",
  profiles: [],
  selectedProfileName: "default",
  profileHash: "----",
  installedMods: [],
  hubIndexUrl: "https://kairos.gg/mods-index.json",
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
};

function esc(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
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

  app.innerHTML = `
    <div class="shell">
      <header class="topbar">
        <div class="brand">
          <span class="brand-mark">KAIROS // v1.0</span>
          <span class="brand-title">${esc(d.brandSub)}</span>
        </div>
        <div class="top-actions">
          <label class="muted mono" for="locale-select">${esc(d.labels.language)}</label>
          <select id="locale-select" class="select mono">
            <option value="en" ${state.locale === "en" ? "selected" : ""}>EN</option>
            <option value="pt-BR" ${state.locale === "pt-BR" ? "selected" : ""}>PT-BR</option>
            <option value="es" ${state.locale === "es" ? "selected" : ""}>ES</option>
          </select>
          <button id="btn-play" class="btn btn-primary btn-play">${esc(d.actions.play)}</button>
        </div>
      </header>

      <nav class="navstrip">
        <div class="tabs">
          <button class="tab-btn ${state.activeTab === "profiles" ? "active" : ""}" data-tab="profiles">${esc(d.tabs.profiles)}</button>
          <button class="tab-btn ${state.activeTab === "modHub" ? "active" : ""}" data-tab="modHub">${esc(d.tabs.modHub)}</button>
          <button class="tab-btn ${state.activeTab === "importFighter" ? "active" : ""}" data-tab="importFighter">${esc(d.tabs.importFighter)}</button>
          <button class="tab-btn ${state.activeTab === "protocol" ? "active" : ""}" data-tab="protocol">${esc(d.tabs.protocol)}</button>
        </div>
        <div class="updater-pill mono">
          <span>${esc(updaterText)}</span>
          <button id="btn-check-updates" class="btn">${esc(d.actions.checkUpdates)}</button>
        </div>
      </nav>

      <main class="workspace">
        ${state.activeTab === "profiles" ? renderProfilesTab(prof) : ""}
        ${state.activeTab === "modHub" ? renderModHubTab() : ""}
        ${state.activeTab === "importFighter" ? renderImportTab() : ""}
        ${state.activeTab === "protocol" ? renderProtocolTab() : ""}
      </main>

      <footer class="statusbar mono">
        <span>${esc(state.statusLine)}</span>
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
  const availableToAdd = state.installedMods.filter(
    (m) => !prof.mods.some((e) => e.mod_id === m.mod_id),
  );

  return `
    <div class="grid-2">
      <section class="panel">
        <div class="panel-head">
          <span class="panel-title">${esc(d.labels.profilesTitle)}</span>
          <div class="row">
            <button id="btn-new-profile" class="btn">${esc(d.actions.newProfile)}</button>
            <button id="btn-refresh-all" class="btn">${esc(d.actions.refresh)}</button>
          </div>
        </div>
        <div class="panel-body">
          ${state.profiles
            .map(
              (p) => `
              <div class="profile-item ${p.name === prof.name ? "active" : ""}" data-profile="${esc(p.name)}">
                <span class="mono">${esc(p.name)}</span>
                <span class="badge">${p.mods.filter((m) => m.enabled).length}</span>
              </div>`,
            )
            .join("")}
          <div class="row-wrap">
            <button id="btn-dup-profile" class="btn">${esc(d.actions.duplicate)}</button>
            <button id="btn-ren-profile" class="btn">${esc(d.actions.rename)}</button>
            <button id="btn-del-profile" class="btn btn-danger" ${prof.name === "default" ? "disabled" : ""}>${esc(d.actions.delete)}</button>
          </div>
        </div>
      </section>

      <section class="panel">
        <div class="panel-head">
          <span class="panel-title">${esc(d.labels.activeProfile)}: ${esc(prof.name)}</span>
          <button id="btn-save-profile" class="btn btn-primary">${esc(d.actions.save)}</button>
        </div>
        <div class="panel-body">
          <div class="hash-box">
            <div>
              <div class="hash-label">${esc(d.labels.logicBlake3)}</div>
              <div class="hash-val mono">${esc(state.profileHash)}</div>
            </div>
          </div>

          <div class="panel-title">${esc(d.labels.modOrder)}</div>
          ${
            sortedMods.length === 0
              ? `<p class="muted">${esc(d.labels.noModsInProfile)}</p>`
              : `
            <table class="table">
              <thead>
                <tr>
                  <th>${esc(d.labels.priority)}</th>
                  <th>${esc(d.labels.modId)}</th>
                  <th>${esc(d.labels.modType)}</th>
                  <th>${esc(d.labels.status)}</th>
                  <th>${esc(d.labels.controlsCol)}</th>
                </tr>
              </thead>
              <tbody>
                ${sortedMods
                  .map((entry, idx) => {
                    const meta = installedIds.get(entry.mod_id);
                    const cls = meta?.mod_type ?? "logic";
                    const clsBadge =
                      cls === "cosmetic"
                        ? `<span class="badge badge-cosmetic">${esc(d.labels.cosmeticBadge)}</span>`
                        : `<span class="badge badge-logic">${esc(d.labels.logicBadge)}</span>`;
                    return `
                    <tr class="${state.lastReorderedModId === entry.mod_id ? "row-flash" : ""}">
                      <td class="mono">${entry.priority}</td>
                      <td class="mono">${esc(entry.mod_id)}<div class="muted">${esc(entry.path)}</div></td>
                      <td>${clsBadge}</td>
                      <td>
                        <button class="btn" data-toggle-mod="${esc(entry.mod_id)}">
                          ${entry.enabled ? esc(d.actions.disable) : esc(d.actions.enable)}
                        </button>
                      </td>
                      <td>
                        <div class="row">
                          <button class="btn" data-move-up="${esc(entry.mod_id)}" ${idx === 0 ? "disabled" : ""}>${esc(d.actions.moveUp)}</button>
                          <button class="btn" data-move-down="${esc(entry.mod_id)}" ${idx === sortedMods.length - 1 ? "disabled" : ""}>${esc(d.actions.moveDown)}</button>
                        </div>
                      </td>
                    </tr>`;
                  })
                  .join("")}
              </tbody>
            </table>`
          }

          ${
            availableToAdd.length > 0
              ? `
            <div class="row">
              <span class="panel-title">${esc(d.labels.installedModsTitle)}</span>
              ${availableToAdd
                .map(
                  (m) => `
                  <button class="btn" data-add-mod="${esc(m.mod_id)}" data-add-path="${esc(m.path)}">
                    + ${esc(m.mod_id)}
                  </button>`,
                )
                .join("")}
            </div>`
              : ""
          }
        </div>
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
    <div class="panel">
      <div class="panel-head">
        <span class="panel-title">${esc(d.tabs.modHub)}</span>
        <button id="btn-fetch-hub" class="btn btn-primary">${esc(d.actions.refresh)}</button>
      </div>
      <div class="panel-body">
        <div class="examples-banner">
          <div>
            <div class="panel-title">${esc(d.labels.examplesBannerTitle)}</div>
            <div class="muted">${esc(d.labels.examplesBannerHint)}</div>
          </div>
          <div class="row">
            <button class="btn" data-quick-cat="bgm">${esc(d.labels.catBgm)}</button>
            <button class="btn" data-quick-cat="sfx_vfx">${esc(d.labels.catSfxVfx)}</button>
            <button class="btn" data-quick-cat="all">${esc(d.labels.allCategories)}</button>
          </div>
        </div>

        <div class="row-wrap">
          <input id="hub-url-input" class="input grow mono" value="${esc(state.hubIndexUrl)}" placeholder="${esc(d.labels.hubIndexUrl)}" />
          <input id="hub-search-input" class="input grow" value="${esc(state.hubSearch)}" placeholder="${esc(d.labels.searchMods)}" />
          <select id="hub-cat-select" class="select">
            <option value="all" ${state.hubFilterCategory === "all" ? "selected" : ""}>${esc(d.labels.allCategories)}</option>
            <option value="fighter" ${state.hubFilterCategory === "fighter" ? "selected" : ""}>${esc(d.labels.catFighter)}</option>
            <option value="arena" ${state.hubFilterCategory === "arena" ? "selected" : ""}>${esc(d.labels.catArena)}</option>
            <option value="bgm" ${state.hubFilterCategory === "bgm" ? "selected" : ""}>${esc(d.labels.catBgm)}</option>
            <option value="sfx_vfx" ${state.hubFilterCategory === "sfx_vfx" ? "selected" : ""}>${esc(d.labels.catSfxVfx)}</option>
          </select>
          <select id="hub-type-select" class="select">
            <option value="all" ${state.hubFilterType === "all" ? "selected" : ""}>${esc(d.labels.allTypes)}</option>
            <option value="logic" ${state.hubFilterType === "logic" ? "selected" : ""}>${esc(d.labels.logicBadge)}</option>
            <option value="cosmetic" ${state.hubFilterType === "cosmetic" ? "selected" : ""}>${esc(d.labels.cosmeticBadge)}</option>
          </select>
        </div>

        <div class="cards-grid">
          ${filtered
            .map((m) => {
              const isInstalled = installedIds.has(m.id);
              const isBusy = state.installingModId === m.id;
              const summary = m.summary[state.locale] ?? m.summary.en ?? "";
              return `
              <article class="mod-card">
                <div class="mod-card-head">
                  <div>
                    <div class="panel-title">${esc(m.name)}</div>
                    <div class="mono muted">${esc(m.id)} · v${esc(m.version)} · ${esc(m.sizeLabel)}</div>
                  </div>
                  <span class="badge ${m.modType === "cosmetic" ? "badge-cosmetic" : "badge-logic"}">
                    ${m.modType === "cosmetic" ? esc(d.labels.cosmeticBadge) : esc(d.labels.logicBadge)}
                  </span>
                </div>
                <p class="muted">${esc(summary)}</p>
                <div class="hash-val mono muted">BLAKE3 ${esc(m.blake3LogicHash.slice(0, 20))}...</div>
                ${isBusy ? `<div class="progress-track"><div class="progress-bar-indeterminate"></div></div>` : ""}
                <div class="row">
                  <button
                    class="btn ${isInstalled ? "" : "btn-primary"}"
                    data-install-mod="${esc(m.id)}"
                    data-install-url="${esc(m.downloadUrl)}"
                    data-install-hash="${esc(m.blake3LogicHash)}"
                    ${isBusy ? "disabled" : ""}
                  >
                    ${isBusy ? esc(d.actions.installing) : isInstalled ? esc(d.actions.installed) : esc(d.actions.install)}
                  </button>
                </div>
              </article>`;
            })
            .join("")}
        </div>
      </div>
    </div>
  `;
}

function renderImportTab(): string {
  const d = getDict(state.locale);
  return `
    <div class="panel">
      <div class="panel-head">
        <span class="panel-title">${esc(d.labels.importTitle)}</span>
      </div>
      <div class="panel-body">
        <p class="muted">${esc(d.labels.importHint)}</p>
        <div class="form-grid">
          <label class="panel-title" for="import-glb">${esc(d.labels.glbPath)}</label>
          <input id="import-glb" class="input mono" value="${esc(state.importGlbPath)}" />

          <label class="panel-title" for="import-id">${esc(d.labels.fighterId)}</label>
          <input id="import-id" class="input mono" value="${esc(state.importFighterId)}" />

          <label class="panel-title" for="import-out">${esc(d.labels.outputDir)}</label>
          <input id="import-out" class="input mono" value="${esc(state.importOutputDir)}" />
        </div>
        <div class="row">
          <button id="btn-run-import" class="btn btn-primary">${esc(d.actions.runImport)}</button>
        </div>
      </div>
    </div>
  `;
}

function renderProtocolTab(): string {
  const d = getDict(state.locale);
  return `
    <div class="panel">
      <div class="panel-head">
        <span class="panel-title">${esc(d.labels.uriTitle)}</span>
      </div>
      <div class="panel-body">
        <p class="muted">${esc(d.labels.uriHint)}</p>
        <div class="row">
          <label class="panel-title" for="uri-input">${esc(d.labels.uriInput)}</label>
          <input id="uri-input" class="input grow mono" value="${esc(state.uriInput)}" />
          <button id="btn-dispatch-uri" class="btn btn-primary">${esc(d.actions.executeUri)}</button>
        </div>
      </div>
    </div>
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

  document.getElementById("btn-check-updates")?.addEventListener("click", async () => {
    state.updateStatus = await checkUpdates("https://kairos.gg/releases/latest.json");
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
