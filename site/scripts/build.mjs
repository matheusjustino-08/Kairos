import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const siteRoot = path.resolve(__dirname, "..");
const distDir = path.join(siteRoot, "dist");
const localesDir = path.join(siteRoot, "locales");
const devlogDir = path.join(siteRoot, "content", "devlog");
const srcDir = path.join(siteRoot, "src");

const SUPPORTED_LOCALES = ["en", "pt-BR", "es"];
const checkMode = process.argv.includes("--check");

function readJson(filePath) {
  return JSON.parse(fs.readFileSync(filePath, "utf8"));
}

function collectKeyPaths(obj, prefix = "") {
  const keys = [];
  for (const [k, v] of Object.entries(obj)) {
    const full = prefix ? `${prefix}.${k}` : k;
    if (Array.isArray(v)) {
      keys.push(`${full}[len=${v.length}]`);
    } else if (v && typeof v === "object") {
      keys.push(...collectKeyPaths(v, full));
    } else {
      keys.push(full);
    }
  }
  return keys.sort();
}

function escapeHtml(str) {
  return String(str)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function parseFrontmatter(raw) {
  const normalized = raw.replace(/\r\n/g, "\n");
  if (!normalized.startsWith("---\n")) {
    return { meta: {}, body: normalized };
  }
  const end = normalized.indexOf("\n---\n", 4);
  if (end === -1) {
    return { meta: {}, body: normalized };
  }
  const header = normalized.slice(4, end);
  const body = normalized.slice(end + 5);
  const meta = {};
  for (const line of header.split("\n")) {
    const idx = line.indexOf(":");
    if (idx === -1) continue;
    const key = line.slice(0, idx).trim();
    const val = line.slice(idx + 1).trim();
    meta[key] = val;
  }
  return { meta, body };
}

function formatInlineMarkdown(text) {
  let out = escapeHtml(text);
  out = out.replace(/`([^`]+)`/g, "<code>$1</code>");
  out = out.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
  out = out.replace(/\*([^*]+)\*/g, "<em>$1</em>");
  out = out.replace(
    /\[([^\]]+)\]\((https?:\/\/[^)]+)\)/g,
    '<a href="$2" target="_blank" rel="noopener noreferrer">$1</a>',
  );
  return out;
}

function markdownToHtml(md) {
  const lines = md.replace(/\r\n/g, "\n").split("\n");
  const out = [];
  let inCode = false;
  let codeLines = [];
  let inList = false;
  let paraLines = [];

  const flushPara = () => {
    if (paraLines.length > 0) {
      out.push(`<p>${formatInlineMarkdown(paraLines.join(" "))}</p>`);
      paraLines = [];
    }
  };
  const flushList = () => {
    if (inList) {
      out.push("</ul>");
      inList = false;
    }
  };

  for (const line of lines) {
    if (line.startsWith("```")) {
      flushPara();
      flushList();
      if (!inCode) {
        inCode = true;
        codeLines = [];
      } else {
        out.push(`<pre><code>${escapeHtml(codeLines.join("\n"))}</code></pre>`);
        inCode = false;
      }
      continue;
    }
    if (inCode) {
      codeLines.push(line);
      continue;
    }

    const trimmed = line.trim();
    if (!trimmed) {
      flushPara();
      flushList();
      continue;
    }

    const imgMatch = trimmed.match(/^!\[([^\]]*)\]\(([^)]+)\)$/);
    if (imgMatch) {
      flushPara();
      flushList();
      const alt = escapeHtml(imgMatch[1]);
      const rawSrc = imgMatch[2].replace(/^\.\//, "");
      const src = /^https?:\/\//i.test(rawSrc) ? rawSrc : `MEDIA_PREFIX/${rawSrc}`;
      if (/\.(mp4|webm)$/i.test(rawSrc)) {
        out.push(`<figure class="devlog-media"><video autoplay loop muted playsinline controls src="${escapeHtml(src)}"></video></figure>`);
      } else {
        out.push(`<figure class="devlog-media"><img src="${escapeHtml(src)}" alt="${alt}" loading="lazy"></figure>`);
      }
      continue;
    }

    if (trimmed.startsWith("### ")) {
      flushPara();
      flushList();
      out.push(`<h3>${formatInlineMarkdown(trimmed.slice(4))}</h3>`);
      continue;
    }
    if (trimmed.startsWith("## ")) {
      flushPara();
      flushList();
      out.push(`<h3>${formatInlineMarkdown(trimmed.slice(3))}</h3>`);
      continue;
    }
    if (trimmed.startsWith("- ")) {
      flushPara();
      if (!inList) {
        out.push("<ul>");
        inList = true;
      }
      out.push(`<li>${formatInlineMarkdown(trimmed.slice(2))}</li>`);
      continue;
    }

    flushList();
    paraLines.push(trimmed);
  }

  flushPara();
  flushList();
  return out.join("\n");
}

function loadLocales() {
  const locales = {};
  for (const loc of SUPPORTED_LOCALES) {
    locales[loc] = readJson(path.join(localesDir, `${loc}.json`));
  }

  const baseKeys = collectKeyPaths(locales.en);
  for (const loc of SUPPORTED_LOCALES) {
    const keys = collectKeyPaths(locales[loc]);
    if (JSON.stringify(keys) !== JSON.stringify(baseKeys)) {
      throw new Error(`Locale ${loc}.json keys do not match en.json`);
    }
  }
  return locales;
}

function loadDevlogs() {
  const files = fs.readdirSync(devlogDir).filter((f) => f.endsWith(".md") && f !== "README.md");
  const slugs = new Map();

  for (const file of files) {
    const match = file.match(/^(.+)\.(en|pt-BR|es)\.md$/);
    if (!match) continue;
    const [, slug, locale] = match;
    if (!slugs.has(slug)) slugs.set(slug, {});
    const raw = fs.readFileSync(path.join(devlogDir, file), "utf8");
    const { meta, body } = parseFrontmatter(raw);
    slugs.get(slug)[locale] = {
      slug,
      title: meta.title || slug,
      date: meta.date || "",
      phase: meta.phase || "PHASE 1",
      media: meta.media || "",
      mediaAlt: meta.media_alt || "",
      summary: meta.summary || "",
      html: markdownToHtml(body),
      isFallback: false,
    };
  }

  const sortedSlugs = [...slugs.keys()].sort().reverse();
  const byLocale = {};
  for (const loc of SUPPORTED_LOCALES) {
    byLocale[loc] = sortedSlugs
      .map((slug) => {
        const variants = slugs.get(slug);
        if (variants[loc]) return variants[loc];
        if (variants.en) return { ...variants.en, isFallback: true };
        return null;
      })
      .filter(Boolean);
  }
  return byLocale;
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
    "</g></svg>",
  ].join("");
}

function renderHtmlPage({ template, locale, assetPrefix, locales, devlogsByLocale, config, bundleJson }) {
  const t = locales[locale];
  const pillarsHtml = t.manifesto.pillars
    .map(
      (p) => `
        <article class="pillar-card">
          <div class="pillar-tag">${escapeHtml(p.tag)}</div>
          <h3>${escapeHtml(p.heading)}</h3>
          <p>${escapeHtml(p.body)}</p>
        </article>`,
    )
    .join("");

  const specsRowsHtml = t.specs.rows
    .map(
      (r, i) => `
        <tr class="${i === t.specs.rows.length - 1 ? "phase-next" : ""}">
          <td class="crate-name">${escapeHtml(r.crate)}</td>
          <td>${escapeHtml(r.role)}</td>
          <td>${escapeHtml(r.status)}</td>
        </tr>`,
    )
    .join("");

  const devlogHtml = devlogsByLocale[locale]
    .map((post) => {
      const fallbackBanner = post.isFallback
        ? `<div class="devlog-fallback">${escapeHtml(t.devlog.fallbackNotice)}</div>`
        : "";
      const mediaSrc = post.media
        ? /^https?:\/\//i.test(post.media)
          ? post.media
          : `${assetPrefix}/${post.media.replace(/^\.\//, "")}`
        : "";
      const mediaHtml = mediaSrc
        ? /\.(mp4|webm)$/i.test(mediaSrc)
          ? `<figure class="devlog-media"><video autoplay loop muted playsinline controls src="${escapeHtml(mediaSrc)}"></video></figure>`
          : `<figure class="devlog-media"><img src="${escapeHtml(mediaSrc)}" alt="${escapeHtml(post.mediaAlt)}" loading="lazy"></figure>`
        : "";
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
    })
    .join("");

  const order = locale === "pt-BR"
    ? ["pix", "apoiase", "githubSponsors", "kofi"]
    : ["githubSponsors", "kofi", "pix", "apoiase"];
  const d = config.donations;

  const fundingCardsHtml = order
    .map((id, idx) => {
      const featured = idx < 2;
      const badge = featured ? t.funding.primaryBadge : t.funding.secondaryBadge;
      const card = t.funding.cards[id];
      const actionHtml =
        id === "pix"
          ? `
          <div class="pix-box">
            ${renderQrPlaceholderSvg()}
            <div class="pix-meta">
              <div class="pix-caption">${escapeHtml(t.funding.qrCaption)}</div>
              <div class="pix-key" id="pix-key-value">${escapeHtml(d.pix.key)}</div>
              <button type="button" class="btn btn-primary" id="copy-pix-btn">${escapeHtml(t.funding.copyBtn)}</button>
            </div>
          </div>`
          : `<a class="${featured ? "btn btn-primary" : "btn"}" href="${escapeHtml(d[id].url)}" target="_blank" rel="noopener noreferrer">${escapeHtml(t.funding.openLink)} // ${escapeHtml(d[id].handle)}</a>`;

      return `
        <article class="funding-card${featured ? " is-featured" : ""}">
          <div>
            <span class="card-badge">${escapeHtml(badge)}</span>
            <h3>${escapeHtml(card.title)}</h3>
            <p>${escapeHtml(card.description)}</p>
          </div>
          ${actionHtml}
        </article>`;
    })
    .join("");

  const goal = d.infraGoal;
  const pct =
    locale === "pt-BR"
      ? Math.min(100, Math.round((goal.currentBrl / Math.max(1, goal.targetBrl)) * 100))
      : Math.min(100, Math.round((goal.currentUsd / Math.max(1, goal.targetUsd)) * 100));
  const goalNumbers =
    locale === "pt-BR"
      ? `R$ ${goal.currentBrl} / R$ ${goal.targetBrl} BRL (${pct}%)`
      : `$${goal.currentUsd} / $${goal.targetUsd} USD (${pct}%)`;

  const replacements = {
    LANG: locale,
    ASSET_PREFIX: assetPrefix,
    META_TITLE: escapeHtml(t.meta.title),
    META_DESCRIPTION: escapeHtml(t.meta.description),
    GITHUB_URL: escapeHtml(config.githubUrl),
    NAV_MANIFESTO: escapeHtml(t.nav.manifesto),
    NAV_SPECS: escapeHtml(t.nav.specs),
    NAV_DEVLOG: escapeHtml(t.nav.devlog),
    NAV_FUNDING: escapeHtml(t.nav.funding),
    NAV_GITHUB: escapeHtml(t.nav.github),
    HERO_KICKER: escapeHtml(t.hero.kicker),
    HERO_HEADLINE: escapeHtml(t.hero.headline),
    HERO_LEAD: escapeHtml(t.hero.lead),
    HERO_CTA_REPO: escapeHtml(t.hero.ctaRepo),
    HERO_CTA_FUNDING: escapeHtml(t.hero.ctaFunding),
    HERO_STAT_SIM: escapeHtml(t.hero.statSim),
    HERO_STAT_ROLLBACK: escapeHtml(t.hero.statRollback),
    HERO_STAT_LICENSE: escapeHtml(t.hero.statLicense),
    MANIFESTO_INDEX: escapeHtml(t.manifesto.sectionIndex),
    MANIFESTO_TITLE: escapeHtml(t.manifesto.title),
    MANIFESTO_PILLARS_HTML: pillarsHtml,
    SPECS_INDEX: escapeHtml(t.specs.sectionIndex),
    SPECS_TITLE: escapeHtml(t.specs.title),
    SPECS_ROWS_HTML: specsRowsHtml,
    DEVLOG_INDEX: escapeHtml(t.devlog.sectionIndex),
    DEVLOG_TITLE: escapeHtml(t.devlog.title),
    DEVLOG_SUBTITLE: escapeHtml(t.devlog.subtitle),
    DEVLOG_HTML: devlogHtml,
    FUNDING_INDEX: escapeHtml(t.funding.sectionIndex),
    FUNDING_TITLE: escapeHtml(t.funding.title),
    FUNDING_SUBTITLE: escapeHtml(t.funding.subtitle),
    FUNDING_GOAL_LABEL: escapeHtml(t.funding.goalLabel),
    FUNDING_GOAL_BREAKDOWN: escapeHtml(t.funding.goalBreakdown),
    GOAL_NUMBERS: escapeHtml(goalNumbers),
    GOAL_PERCENT: String(pct),
    FUNDING_CARDS_HTML: fundingCardsHtml,
    FOOTER_LEFT: escapeHtml(t.footer.left),
    FOOTER_RIGHT: escapeHtml(t.footer.right),
    BUNDLE_JSON: bundleJson,
  };

  let html = template;
  for (const [k, v] of Object.entries(replacements)) {
    html = html.replaceAll(`{{${k}}}`, v);
  }
  return html;
}

function copyDirRecursive(src, dst) {
  fs.mkdirSync(dst, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    const s = path.join(src, entry.name);
    const d = path.join(dst, entry.name);
    if (entry.isDirectory()) {
      copyDirRecursive(s, d);
    } else {
      fs.copyFileSync(s, d);
    }
  }
}

function main() {
  const config = readJson(path.join(siteRoot, "site.config.json"));
  const locales = loadLocales();
  const devlogsByLocale = loadDevlogs();
  const template = fs.readFileSync(path.join(srcDir, "template.html"), "utf8");

  const bundleJson = JSON.stringify({
    config,
    locales,
    devlogsByLocale,
  }).replace(/</g, "\\u003c");

  fs.rmSync(distDir, { recursive: true, force: true });
  fs.mkdirSync(distDir, { recursive: true });

  fs.copyFileSync(path.join(srcDir, "styles.css"), path.join(distDir, "styles.css"));
  fs.copyFileSync(path.join(srcDir, "app.js"), path.join(distDir, "app.js"));
  copyDirRecursive(path.join(srcDir, "media"), path.join(distDir, "media"));

  // Root entry defaults to `en` (and auto-detects browser language in app.js)
  const rootHtml = renderHtmlPage({
    template,
    locale: "en",
    assetPrefix: ".",
    locales,
    devlogsByLocale,
    config,
    bundleJson,
  });
  fs.writeFileSync(path.join(distDir, "index.html"), rootHtml, "utf8");

  // Localized static routes (/en/, /pt-BR/, /es/)
  for (const locale of SUPPORTED_LOCALES) {
    const dir = path.join(distDir, locale);
    fs.mkdirSync(dir, { recursive: true });
    const html = renderHtmlPage({
      template,
      locale,
      assetPrefix: "..",
      locales,
      devlogsByLocale,
      config,
      bundleJson,
    });
    fs.writeFileSync(path.join(dir, "index.html"), html, "utf8");
  }

  if (checkMode) {
    const requiredFiles = [
      "index.html",
      "styles.css",
      "app.js",
      "media/phase1-wireframe.svg",
      "en/index.html",
      "pt-BR/index.html",
      "es/index.html",
    ];
    for (const rel of requiredFiles) {
      const p = path.join(distDir, rel);
      if (!fs.existsSync(p) || fs.statSync(p).size === 0) {
        throw new Error(`Missing or empty generated artifact: ${rel}`);
      }
    }
    console.log(
      `KAIROS site check OK: locales=${SUPPORTED_LOCALES.join(",")}, devlogs=${devlogsByLocale.en.length}, outputs=${requiredFiles.length}`,
    );
  } else {
    console.log(`Built KAIROS static site into ${distDir}`);
  }
}

main();
