(() => {
  const bundleEl = document.getElementById("kairos-bundle");
  if (!bundleEl) return;

  const bundle = JSON.parse(bundleEl.textContent);
  const assetPrefix = document.body.dataset.assetPrefix || ".";
  const storageKey = "kairos.site.locale";

  function normalizeLocale(tag) {
    if (!tag || typeof tag !== "string") return "en";
    const lower = tag.trim().toLowerCase();
    if (lower.startsWith("pt")) return "pt-BR";
    if (lower.startsWith("es")) return "es";
    return "en";
  }

  function detectInitialLocale() {
    const params = new URLSearchParams(window.location.search);
    if (params.has("lang")) {
      return normalizeLocale(params.get("lang"));
    }
    const path = window.location.pathname;
    if (path.includes("/pt-BR")) return "pt-BR";
    if (path.includes("/es")) return "es";
    if (path.includes("/en")) return "en";

    const saved = window.localStorage.getItem(storageKey);
    if (saved) return normalizeLocale(saved);

    const navLangs = navigator.languages && navigator.languages.length
      ? navigator.languages
      : [navigator.language || "en"];
    for (const candidate of navLangs) {
      const norm = normalizeLocale(candidate);
      if (norm !== "en" || candidate.toLowerCase().startsWith("en")) {
        return norm;
      }
    }
    return document.body.dataset.locale || "en";
  }

  function lookup(obj, path) {
    return path.split(".").reduce((acc, part) => (acc && acc[part] !== undefined ? acc[part] : undefined), obj);
  }

  function escapeHtml(str) {
    return String(str)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function resolveMediaUrl(src) {
    if (!src) return "";
    if (/^https?:\/\//i.test(src) || src.startsWith("/")) return src;
    return `${assetPrefix}/${src.replace(/^\.\//, "")}`;
  }

  function renderMediaElement(src, alt) {
    const url = resolveMediaUrl(src);
    if (/\.(mp4|webm)$/i.test(src)) {
      return `<figure class="devlog-media"><video autoplay loop muted playsinline controls src="${escapeHtml(url)}"></video></figure>`;
    }
    return `<figure class="devlog-media"><img src="${escapeHtml(url)}" alt="${escapeHtml(alt || "")}" loading="lazy"></figure>`;
  }

  function renderQrPlaceholderSvg() {
    return [
      '<svg class="pix-qr" viewBox="0 0 29 29" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">',
      '<rect width="29" height="29" fill="#e7e5df"/>',
      '<g fill="#0b0c0e">',
      '<path d="M2,2h7v7h-7zM3,3v5h5v-5zM4,4h3v3h-3z"/>',
      '<path d="M20,2h7v7h-7zM21,3v5h5v-5zM22,4h3v3h-3z"/>',
      '<path d="M2,20h7v7h-7zM3,21v5h5v-5zM4,22h3v3h-3z"/>',
      '<rect x="11" y="2" width="2" height="2"/><rect x="15" y="2" width="3" height="2"/>',
      '<rect x="11" y="6" width="4" height="2"/><rect x="17" y="6" width="1" height="3"/>',
      '<rect x="2" y="11" width="3" height="2"/><rect x="7" y="11" width="4" height="2"/>',
      '<rect x="13" y="11" width="3" height="3"/><rect x="18" y="11" width="4" height="2"/>',
      '<rect x="24" y="11" width="3" height="3"/><rect x="2" y="15" width="2" height="3"/>',
      '<rect x="6" y="15" width="5" height="2"/><rect x="15" y="16" width="3" height="2"/>',
      '<rect x="20" y="15" width="3" height="4"/><rect x="25" y="16" width="2" height="2"/>',
      '<rect x="11" y="20" width="3" height="3"/><rect x="16" y="20" width="4" height="2"/>',
      '<rect x="22" y="21" width="5" height="2"/><rect x="11" y="25" width="6" height="2"/>',
      '<rect x="19" y="24" width="3" height="3"/><rect x="24" y="25" width="3" height="2"/>',
      '</g></svg>'
    ].join("");
  }

  function renderFundingCards(locale, t) {
    const order = locale === "pt-BR"
      ? ["pix", "apoiase", "githubSponsors", "kofi"]
      : ["githubSponsors", "kofi", "pix", "apoiase"];
    const d = bundle.config.donations;

    return order.map((id, idx) => {
      const featured = idx < 2;
      const badge = featured ? t.funding.primaryBadge : t.funding.secondaryBadge;
      const card = t.funding.cards[id];

      let actionHtml = "";
      if (id === "pix") {
        actionHtml = `
          <div class="pix-box">
            ${renderQrPlaceholderSvg()}
            <div class="pix-meta">
              <div class="pix-caption">${escapeHtml(t.funding.qrCaption)}</div>
              <div class="pix-key" id="pix-key-value">${escapeHtml(d.pix.key)}</div>
              <button type="button" class="btn btn-primary" id="copy-pix-btn">${escapeHtml(t.funding.copyBtn)}</button>
            </div>
          </div>`;
      } else {
        const channel = d[id];
        const btnClass = featured ? "btn btn-primary" : "btn";
        actionHtml = `<a class="${btnClass}" href="${escapeHtml(channel.url)}" target="_blank" rel="noopener noreferrer">${escapeHtml(t.funding.openLink)} // ${escapeHtml(channel.handle)}</a>`;
      }

      return `
        <article class="funding-card${featured ? " is-featured" : ""}">
          <div>
            <span class="card-badge">${escapeHtml(badge)}</span>
            <h3>${escapeHtml(card.title)}</h3>
            <p>${escapeHtml(card.description)}</p>
          </div>
          ${actionHtml}
        </article>`;
    }).join("");
  }

  function renderDevlogs(locale, t) {
    const posts = bundle.devlogsByLocale[locale] || bundle.devlogsByLocale.en || [];
    return posts.map((post) => {
      const fallbackBanner = post.isFallback
        ? `<div class="devlog-fallback">${escapeHtml(t.devlog.fallbackNotice)}</div>`
        : "";
      const mediaHtml = post.media ? renderMediaElement(post.media, post.mediaAlt) : "";
      const bodyHtml = post.html.replace(/MEDIA_PREFIX\//g, `${assetPrefix}/`);
      return `
        <article class="devlog-entry">
          <div class="devlog-meta">
            <span class="devlog-phase">${escapeHtml(post.phase)}</span>
            <span>${escapeHtml(post.date)}</span>
          </div>
          <div class="devlog-body">
            ${fallbackBanner}
            <h3>${escapeHtml(post.title)}</h3>
            <p class="devlog-summary">${escapeHtml(post.summary)}</p>
            ${mediaHtml}
            <div class="devlog-content">${bodyHtml}</div>
          </div>
        </article>`;
    }).join("");
  }

  function applyLocale(locale) {
    const t = bundle.locales[locale] || bundle.locales.en;
    document.documentElement.lang = locale;
    document.body.dataset.locale = locale;
    document.title = t.meta.title;

    const metaDesc = document.querySelector('meta[name="description"]');
    if (metaDesc) metaDesc.setAttribute("content", t.meta.description);

    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const val = lookup(t, el.dataset.i18n);
      if (typeof val === "string") el.textContent = val;
    });

    const manifestoGrid = document.getElementById("manifesto-grid");
    if (manifestoGrid) {
      manifestoGrid.innerHTML = t.manifesto.pillars.map((p) => `
        <article class="pillar-card">
          <div class="pillar-tag">${escapeHtml(p.tag)}</div>
          <h3>${escapeHtml(p.heading)}</h3>
          <p>${escapeHtml(p.body)}</p>
        </article>`).join("");
    }

    const specsBody = document.getElementById("specs-body");
    if (specsBody) {
      specsBody.innerHTML = t.specs.rows.map((r, i) => `
        <tr class="${i === t.specs.rows.length - 1 ? "phase-next" : ""}">
          <td class="crate-name">${escapeHtml(r.crate)}</td>
          <td>${escapeHtml(r.role)}</td>
          <td>${escapeHtml(r.status)}</td>
        </tr>`).join("");
    }

    const devlogList = document.getElementById("devlog-list");
    if (devlogList) devlogList.innerHTML = renderDevlogs(locale, t);

    const goal = bundle.config.donations.infraGoal;
    const goalNumbers = document.getElementById("goal-numbers");
    const goalBar = document.getElementById("goal-bar-fill");
    const pct = locale === "pt-BR"
      ? Math.min(100, Math.round((goal.currentBrl / Math.max(1, goal.targetBrl)) * 100))
      : Math.min(100, Math.round((goal.currentUsd / Math.max(1, goal.targetUsd)) * 100));
    if (goalNumbers) {
      goalNumbers.textContent = locale === "pt-BR"
        ? `R$ ${goal.currentBrl} / R$ ${goal.targetBrl} BRL (${pct}%)`
        : `$${goal.currentUsd} / $${goal.targetUsd} USD (${pct}%)`;
    }
    if (goalBar) goalBar.style.width = `${pct}%`;

    const fundingGrid = document.getElementById("funding-grid");
    if (fundingGrid) fundingGrid.innerHTML = renderFundingCards(locale, t);

    document.querySelectorAll(".lang-btn").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.lang === locale);
    });

    const copyBtn = document.getElementById("copy-pix-btn");
    if (copyBtn) {
      copyBtn.addEventListener("click", async () => {
        const key = bundle.config.donations.pix.key;
        try {
          if (navigator.clipboard) await navigator.clipboard.writeText(key);
        } catch (_) {
          // Ignore clipboard permission errors in restricted contexts
        }
        copyBtn.textContent = t.funding.copiedBtn;
        window.setTimeout(() => {
          copyBtn.textContent = t.funding.copyBtn;
        }, 2000);
      });
    }
  }

  document.querySelectorAll(".lang-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const next = normalizeLocale(btn.dataset.lang);
      try {
        window.localStorage.setItem(storageKey, next);
      } catch (_) {}
      applyLocale(next);
    });
  });

  const initial = detectInitialLocale();
  applyLocale(initial);
})();
