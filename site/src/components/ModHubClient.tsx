"use client";

import { useMemo, useState } from "react";
import type { ModCatalogEntry, ModCategory } from "@/lib/modsCatalog";
import { siteConfig } from "@/lib/siteConfig";
import { getSupabaseConfig } from "@/lib/supabaseAuth";
import { withBasePath } from "@/lib/basePath";
import { trackSiteEvent } from "@/lib/insights";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { ScrambleButton } from "./ScrambleButton";
import { SiteHeader } from "./SiteHeader";
import { SiteFooter } from "./SiteFooter";

interface ModHubClientProps {
  initialLocale: SiteLocale;
  mods: ModCatalogEntry[];
  localizedRoutePrefix?: boolean;
}

type CategoryFilter = "all" | ModCategory;

interface LocalSubmissionRecord {
  id: string;
  name: string;
  category: string;
  version: string;
  blake3: string;
  url: string;
  notes: string;
  createdAt: string;
}

export function ModHubClient({
  initialLocale,
  mods,
  localizedRoutePrefix = false,
}: ModHubClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const [query, setQuery] = useState<string>("");
  const [category, setCategory] = useState<CategoryFilter>("all");
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const [submitOpen, setSubmitOpen] = useState(false);
  const [subName, setSubName] = useState("");
  const [subCat, setSubCat] = useState<ModCategory>("fighter");
  const [subVersion, setSubVersion] = useState("1.0.0");
  const [subBlake3, setSubBlake3] = useState("");
  const [subUrl, setSubUrl] = useState("");
  const [subFile, setSubFile] = useState<File | null>(null);
  const [subUploading, setSubUploading] = useState(false);
  const [subNotes, setSubNotes] = useState("");
  const [subStatus, setSubStatus] = useState<string | null>(null);
  const [subIssueUrl, setSubIssueUrl] = useState<string | null>(null);

  const [reportTarget, setReportTarget] = useState<ModCatalogEntry | null>(null);
  const [reportReason, setReportReason] = useState("");
  const [reportEmail, setReportEmail] = useState("");
  const [reportStatus, setReportStatus] = useState<string | null>(null);
  const [reportIssueUrl, setReportIssueUrl] = useState<string | null>(null);

  const dict = useMemo(() => getDictionary(locale), [locale]);
  const hub = dict.modHub;

  const detailHref = (slug: string) =>
    withBasePath(
      localizedRoutePrefix || locale !== "en" ? `/${locale}/mods/${slug}/` : `/mods/${slug}/`
    );

  const categories: { id: CategoryFilter; label: string }[] = [
    { id: "all", label: hub.filterAll },
    { id: "fighter", label: hub.filterFighter },
    { id: "arena", label: hub.filterArena },
    { id: "visual", label: hub.filterVisual },
    { id: "bgm", label: hub.filterBgm },
    { id: "sfx_vfx", label: hub.filterSfxVfx },
    { id: "logic", label: hub.filterLogic },
    { id: "modpack", label: hub.filterModpack },
  ];

  const filteredMods = useMemo(() => {
    const q = query.trim().toLowerCase();
    return mods.filter((entry) => {
      if (category !== "all" && entry.category !== category) return false;
      if (!q) return true;
      const summary = (entry.summary[locale] ?? entry.summary.en ?? "").toLowerCase();
      const deps = (entry.dependencies ?? []).join(" ").toLowerCase();
      return (
        entry.name.toLowerCase().includes(q) ||
        entry.id.toLowerCase().includes(q) ||
        entry.author.toLowerCase().includes(q) ||
        deps.includes(q) ||
        entry.tags.some((t) => t.toLowerCase().includes(q)) ||
        summary.includes(q)
      );
    });
  }, [mods, category, query, locale]);

  const handleCopyHash = async (entry: ModCatalogEntry) => {
    try {
      await navigator.clipboard.writeText(entry.blake3LogicHash);
      setCopiedId(entry.id);
      window.setTimeout(() => setCopiedId((cur) => (cur === entry.id ? null : cur)), 1600);
    } catch {
      setCopiedId(null);
    }
  };

  const buildGithubIssueUrl = (title: string, labels: string, body: string) => {
    const base = siteConfig.issuesUrl.replace(/\/+$/, "");
    const params = new URLSearchParams({ title, labels, body });
    return `${base}/new?${params.toString()}`;
  };

  const handleSubmitMod = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!subUrl.trim() && !subFile) {
      setSubStatus(hub.submitModMissingSource);
      return;
    }

    const modId =
      subName.toLowerCase().replace(/[^a-z0-9_-]/g, "_").slice(0, 32) || "custom_mod";
    let finalUrl = subUrl.trim();

    const makeIssueUrl = (downloadUrl: string) =>
      buildGithubIssueUrl(
        `[Mod Submission] ${subName.trim()} v${subVersion.trim()} (${subCat})`,
        "mod-submission",
        [
          `### KAIROS Mod Hub Submission`,
          `- **ID:** \`${modId}\``,
          `- **Name:** ${subName.trim()}`,
          `- **Category:** ${subCat}`,
          `- **Version:** ${subVersion.trim()}`,
          `- **BLAKE3:** \`${subBlake3.trim()}\``,
          `- **Download URL:** ${downloadUrl || "_Upload pending_"}`,
          ``,
          `#### Notes / Dependencies`,
          subNotes.trim() || "_None provided_",
        ].join("\n")
      );

    setSubUploading(true);
    try {
      const api = (process.env.NEXT_PUBLIC_MOD_SUBMIT_API || "").trim().replace(/\/+$/, "");
      const sb = getSupabaseConfig();

      if (!api && sb.configured && subFile) {
        const safeFile =
          subFile.name.replace(/[^a-zA-Z0-9._-]/g, "_") || `${modId}.kpack`;
        const objectKey = `submissions/${modId}/${subVersion.trim()}/${Date.now()}-${safeFile}`;
        const contentType = safeFile.toLowerCase().endsWith(".zip")
          ? "application/zip"
          : "application/octet-stream";
        const upRes = await fetch(`${sb.url}/storage/v1/object/kairos-mods/${objectKey}`, {
          method: "POST",
          headers: {
            apikey: sb.anonKey,
            Authorization: `Bearer ${sb.anonKey}`,
            "Content-Type": contentType,
          },
          body: subFile,
        });
        if (!upRes.ok) throw new Error(`Storage HTTP ${upRes.status}`);
        finalUrl = `${sb.url}/storage/v1/object/public/kairos-mods/${objectKey}`;
        setSubUrl(finalUrl);
      }

      const record: LocalSubmissionRecord = {
        id: modId,
        name: subName.trim(),
        category: subCat,
        version: subVersion.trim(),
        blake3: subBlake3.trim(),
        url: finalUrl,
        notes: subNotes.trim(),
        createdAt: new Date().toISOString(),
      };

      const issueUrl = makeIssueUrl(finalUrl);
      setSubIssueUrl(issueUrl);

      if (api) {
        const res = await fetch(`${api}/submit`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(record),
        });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        setSubStatus(hub.submitModSuccess);
      } else if (sb.configured) {
        const insRes = await fetch(`${sb.url}/rest/v1/mod_submissions`, {
          method: "POST",
          headers: {
            apikey: sb.anonKey,
            Authorization: `Bearer ${sb.anonKey}`,
            "Content-Type": "application/json",
            Prefer: "return=minimal",
          },
          body: JSON.stringify({
            mod_id: record.id,
            name: record.name,
            category: record.category,
            version: record.version,
            blake3: record.blake3,
            download_url: record.url,
            notes: record.notes,
          }),
        });
        if (!insRes.ok) throw new Error(`Postgres HTTP ${insRes.status}`);
        const existing = JSON.parse(
          window.localStorage.getItem("kairos_mod_submissions_v1") || "[]"
        ) as LocalSubmissionRecord[];
        window.localStorage.setItem(
          "kairos_mod_submissions_v1",
          JSON.stringify([record, ...existing].slice(0, 20))
        );
        setSubStatus(hub.submitModCloudSuccess);
      } else {
        const existing = JSON.parse(
          window.localStorage.getItem("kairos_mod_submissions_v1") || "[]"
        ) as LocalSubmissionRecord[];
        window.localStorage.setItem(
          "kairos_mod_submissions_v1",
          JSON.stringify([record, ...existing].slice(0, 20))
        );
        window.open(issueUrl, "_blank", "noopener,noreferrer");
        setSubStatus(hub.submitModSuccess);
      }
    } catch {
      const fallbackUrl = makeIssueUrl(finalUrl);
      setSubIssueUrl(fallbackUrl);
      window.open(fallbackUrl, "_blank", "noopener,noreferrer");
      setSubStatus(subFile ? hub.submitModUploadError : hub.submitModSuccess);
    } finally {
      setSubUploading(false);
    }
  };

  const handleReportSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!reportTarget) return;
    const issueUrl = buildGithubIssueUrl(
      `[Mod Report / DMCA] ${reportTarget.id}`,
      "mod-report",
      [
        `### KAIROS Mod Hub Report / DMCA`,
        `- **Mod ID:** \`${reportTarget.id}\``,
        `- **Author:** ${reportTarget.author}`,
        `- **Contact:** ${reportEmail.trim()}`,
        ``,
        `#### Details`,
        reportReason.trim(),
      ].join("\n")
    );
    setReportIssueUrl(issueUrl);
    try {
      const existing = JSON.parse(
        window.localStorage.getItem("kairos_mod_reports_v1") || "[]"
      ) as unknown[];
      window.localStorage.setItem(
        "kairos_mod_reports_v1",
        JSON.stringify([
          {
            modId: reportTarget.id,
            reason: reportReason.trim(),
            contact: reportEmail.trim(),
            createdAt: new Date().toISOString(),
          },
          ...existing,
        ])
      );
    } catch {
      // ignore storage errors
    }
    try {
      const api = (process.env.NEXT_PUBLIC_MOD_SUBMIT_API || "").trim().replace(/\/+$/, "");
      const sb = getSupabaseConfig();
      if (api) {
        const res = await fetch(`${api}/report`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            modId: reportTarget.id,
            reason: reportReason.trim(),
            contact: reportEmail.trim(),
            createdAt: new Date().toISOString(),
          }),
        });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
      } else if (sb.configured) {
        const res = await fetch(`${sb.url}/rest/v1/mod_reports`, {
          method: "POST",
          headers: {
            apikey: sb.anonKey,
            Authorization: `Bearer ${sb.anonKey}`,
            "Content-Type": "application/json",
            Prefer: "return=minimal",
          },
          body: JSON.stringify({
            mod_id: reportTarget.id,
            contact: reportEmail.trim(),
            reason: reportReason.trim(),
          }),
        });
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
      } else {
        window.open(issueUrl, "_blank", "noopener,noreferrer");
      }
    } catch {
      window.open(issueUrl, "_blank", "noopener,noreferrer");
    }
    setReportStatus(hub.reportSuccess);
  };

  return (
    <div className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      <SiteHeader
        dict={dict}
        locale={locale}
        onLocaleChange={setLocale}
        localizedPrefix={localizedRoutePrefix}
        rightBadge={hub.badge}
      />

      <main className="mx-auto max-w-[1440px] border-x border-[#242832]">
        {/* Editorial Masthead */}
        <section className="relative overflow-hidden border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-12">
          <div
            className="pointer-events-none select-none absolute right-6 top-2 font-display text-[clamp(4rem,10vw,8rem)] leading-none text-[#171A21]"
            aria-hidden="true"
          >
            MODS
          </div>
          <div className="relative z-10 grid lg:grid-cols-12 gap-6 items-end">
            <div className="min-w-0 lg:col-span-8">
              <div className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {hub.badge} · {mods.length} {hub.packagesLabel}
              </div>
              <h1 className="mt-2 font-display text-[clamp(2.4rem,5.4vw,4.8rem)] uppercase leading-[0.9] text-[#F4F3EF]">
                {hub.heading}
              </h1>
              <p className="mt-4 max-w-2xl text-sm sm:text-base text-[#A8AFBC]">{hub.sub}</p>
            </div>
            <div className="min-w-0 lg:col-span-4 space-y-3">
              <div className="border border-[#242832] bg-[#090A0C] p-4 text-xs text-[#8A919E]">
                <div className="font-mono text-[11px] text-[#FF4F17] uppercase tracking-[0.14em] font-bold">
                  {hub.uploadBoxTitle}
                </div>
                <div className="mt-1.5 leading-relaxed">{hub.r2StatusNote}</div>
              </div>
              <button
                id="submit"
                type="button"
                onClick={() => {
                  setSubStatus(null);
                  setSubmitOpen(true);
                }}
                className="w-full kairos-wipe-btn kairos-chamfer border border-[#FF4F17] bg-[#FF4F17] px-4 py-3 font-mono text-xs font-bold uppercase tracking-[0.16em] text-[#090A0C] cursor-pointer"
                style={{ "--wipe-bg": "#F4F3EF" } as React.CSSProperties}
              >
                + {hub.submitModBtn}
              </button>
            </div>
          </div>
        </section>

        {/* Search + Filter Switchboard */}
        <section className="border-b border-[#242832] bg-[#090A0C] px-5 sm:px-10 py-6 space-y-4">
          <div className="flex flex-col md:flex-row gap-4 items-stretch md:items-center justify-between">
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={hub.searchPlaceholder}
              className="w-full md:max-w-md border border-[#242832] bg-[#111318] px-4 py-2.5 font-mono text-xs text-[#F4F3EF] placeholder:text-[#8A919E] focus:border-[#FF4F17] focus:outline-none"
            />
            <div className="font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E]">
              {filteredMods.length} / {mods.length} {hub.packagesLabel}
            </div>
          </div>

          <div className="flex flex-wrap gap-1.5">
            {categories.map((cat) => {
              const active = category === cat.id;
              return (
                <button
                  key={cat.id}
                  type="button"
                  onClick={() => setCategory(cat.id)}
                  className={`border px-3 py-1.5 font-mono text-[10px] uppercase tracking-[0.14em] cursor-pointer transition-colors ${
                    active
                      ? "border-[#FF4F17] bg-[#FF4F17] font-bold text-[#090A0C]"
                      : "border-[#242832] bg-[#111318] text-[#8A919E] hover:border-[#3A4152] hover:text-[#F4F3EF]"
                  }`}
                >
                  {cat.label}
                </button>
              );
            })}
          </div>
        </section>

        {/* Catalog Grid */}
        <section className="px-5 sm:px-10 py-10">
          {filteredMods.length === 0 ? (
            <div className="border border-[#242832] bg-[#111318] p-10 text-center font-mono text-xs text-[#8A919E]">
              {hub.emptyResult}
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-5">
              {filteredMods.map((entry) => {
                const isLogic = entry.modType === "logic";
                const copied = copiedId === entry.id;
                return (
                  <article
                    key={entry.id}
                    className="min-w-0 border border-[#242832] bg-[#111318] p-6 flex flex-col justify-between gap-6 hover:border-[#3A4152] transition-colors"
                  >
                    <div>
                      <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-[10px] uppercase tracking-[0.14em]">
                        <span className="text-[#8A919E]">
                          {entry.category} ·{" "}
                          {entry.previousVersion
                            ? `v${entry.previousVersion} → v${entry.version}`
                            : `v${entry.version}`}
                        </span>
                        <span
                          className={`border px-2 py-0.5 ${
                            isLogic
                              ? "border-[#FF4F17] bg-[#FF4F17]/12 text-[#FF4F17]"
                              : "border-[#18D26E] bg-[#18D26E]/10 text-[#18D26E]"
                          }`}
                        >
                          {isLogic ? hub.logicTag : hub.cosmeticTag}
                        </span>
                      </div>

                      <div className="mt-4 flex items-baseline justify-between gap-3">
                        <h2 className="font-display text-4xl uppercase leading-[0.9] text-[#F4F3EF]">
                          {entry.name}
                        </h2>
                        <span className="font-mono text-[11px] text-[#8A919E]">
                          {entry.sizeLabel}
                        </span>
                      </div>

                      <p className="mt-3 text-sm leading-relaxed text-[#A8AFBC]">
                        {entry.summary[locale] ?? entry.summary.en}
                      </p>

                      {entry.changelog && (
                        <div className="mt-3 border-l-2 border-[#FF4F17] bg-[#090A0C] px-3 py-1.5 font-mono text-[11px] text-[#A8AFBC]">
                          v{entry.version}: {entry.changelog}
                        </div>
                      )}

                      <div className="mt-4 flex flex-wrap gap-1.5">
                        {(entry.dependencies && entry.dependencies.length > 0
                          ? entry.dependencies
                          : [hub.noDependencies]
                        ).map((dep) => (
                          <span
                            key={dep}
                            className="border border-[#242832] bg-[#090A0C] px-2 py-0.5 font-mono text-[10px] uppercase text-[#18D26E]"
                          >
                            {hub.dependenciesLabel}: {dep}
                          </span>
                        ))}
                      </div>

                      <div className="mt-2.5 flex flex-wrap gap-1.5">
                        {entry.tags.map((tag) => (
                          <span
                            key={tag}
                            className="border border-[#242832] bg-[#090A0C] px-2 py-0.5 font-mono text-[10px] uppercase text-[#8A919E]"
                          >
                            #{tag}
                          </span>
                        ))}
                      </div>
                    </div>

                    <div className="space-y-4">
                      <div className="grid grid-cols-3 gap-2 border-t border-[#242832] pt-4 font-mono text-[10px]">
                        <div>
                          <div className="text-[#8A919E] uppercase">{hub.authorLabel}</div>
                          <div className="text-[#F4F3EF] truncate">{entry.author}</div>
                        </div>
                        <div>
                          <div className="text-[#8A919E] uppercase">{hub.apiLabel}</div>
                          <div className="text-[#F4F3EF]">API {entry.modApi}</div>
                        </div>
                        <div>
                          <div className="text-[#8A919E] uppercase">{hub.trisLabel}</div>
                          <div className="text-[#F4F3EF] tabular-nums">{entry.maxGlbTriangles}</div>
                        </div>
                      </div>

                      <details className="border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-[10px]">
                        <summary className="cursor-pointer select-none uppercase tracking-[0.12em] text-[#8A919E] hover:text-[#F4F3EF]">
                          {hub.techDetailsLabel}
                        </summary>
                        <div className="mt-2 flex items-center justify-between gap-2 border-t border-[#242832] pt-2">
                          <span className="text-[#8A919E] truncate">
                            {hub.logicHashLabel}:{" "}
                            <strong className="text-[#F4F3EF]">
                              {entry.blake3LogicHash.slice(0, 18)}…
                            </strong>
                          </span>
                          <button
                            type="button"
                            onClick={() => handleCopyHash(entry)}
                            className={`shrink-0 border px-2 py-0.5 uppercase cursor-pointer transition-colors ${
                              copied
                                ? "border-[#18D26E] text-[#18D26E]"
                                : "border-[#242832] text-[#8A919E] hover:text-[#F4F3EF]"
                            }`}
                          >
                            {copied ? hub.copiedHash : hub.copyHash}
                          </button>
                        </div>
                      </details>

                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex flex-wrap gap-2">
                          <ScrambleButton
                            label={entry.id === "base" ? hub.viewSourceRepo : hub.downloadKpack}
                            href={withBasePath(entry.downloadUrl)}
                            target={entry.downloadUrl.startsWith("http") ? "_blank" : undefined}
                            rel={entry.downloadUrl.startsWith("http") ? "noreferrer" : undefined}
                            onClick={() =>
                              trackSiteEvent("mod_download_click", { mod_id: entry.id }, locale)
                            }
                            variant="primary"
                          />
                          <ScrambleButton
                            label={hub.openInLauncher}
                            href={entry.launcherUri}
                          />
                          <ScrambleButton
                            label={hub.inspectMod}
                            href={detailHref(entry.slug)}
                          />
                        </div>

                        <button
                          type="button"
                          onClick={() => {
                            setReportStatus(null);
                            setReportReason("");
                            setReportTarget(entry);
                          }}
                          className="border border-[#242832] px-2.5 py-2 font-mono text-[10px] uppercase tracking-[0.12em] text-[#8A919E] hover:border-[#E63946] hover:text-[#E63946] cursor-pointer"
                        >
                          {hub.reportDmcaBtn}
                        </button>
                      </div>
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </section>
      </main>

      {/* Submit / Publish Mod Modal */}
      {submitOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 px-4 py-8 backdrop-blur-sm">
          <div className="w-full max-w-[540px] border border-[#242832] bg-[#111318] p-6 space-y-4">
            <div className="flex items-center justify-between border-b border-[#242832] pb-3">
              <h2 className="font-mono text-xs uppercase tracking-[0.16em] text-[#FF4F17]">
                {hub.submitModalTitle}
              </h2>
              <button
                type="button"
                onClick={() => setSubmitOpen(false)}
                className="border border-[#242832] px-2.5 py-1 font-mono text-[10px] uppercase text-[#8A919E] hover:text-[#F4F3EF] cursor-pointer"
              >
                {hub.closeModal}
              </button>
            </div>
            <form onSubmit={handleSubmitMod} className="space-y-3">
              <div>
                <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                  {hub.submitModName}
                </label>
                <input
                  type="text"
                  required
                  value={subName}
                  onChange={(e) => setSubName(e.target.value)}
                  placeholder="shadow_monk"
                  className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF]"
                />
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                    {hub.submitModCategory}
                  </label>
                  <select
                    value={subCat}
                    onChange={(e) => setSubCat(e.target.value as ModCategory)}
                    className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF]"
                  >
                    <option value="fighter">{hub.filterFighter}</option>
                    <option value="arena">{hub.filterArena}</option>
                    <option value="logic">{hub.filterLogic}</option>
                    <option value="bgm">{hub.filterBgm}</option>
                    <option value="sfx_vfx">{hub.filterSfxVfx}</option>
                    <option value="modpack">{hub.filterModpack}</option>
                  </select>
                </div>
                <div>
                  <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                    {hub.submitModVersion}
                  </label>
                  <input
                    type="text"
                    required
                    pattern="^\d+\.\d+\.\d+$"
                    value={subVersion}
                    onChange={(e) => setSubVersion(e.target.value)}
                    placeholder="1.0.0"
                    className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF]"
                  />
                </div>
              </div>
              <div>
                <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                  {hub.submitModBlake3}
                </label>
                <input
                  type="text"
                  required
                  pattern="^[a-fA-F0-9]{64}$"
                  value={subBlake3}
                  onChange={(e) => setSubBlake3(e.target.value)}
                  placeholder="64-char BLAKE3 hex digest"
                  className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF]"
                />
              </div>
              <div>
                <label
                  htmlFor="sub-mod-file"
                  className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]"
                >
                  {hub.submitModFileLabel}
                </label>
                <input
                  id="sub-mod-file"
                  type="file"
                  accept=".kpack,.zip"
                  onChange={(e) => setSubFile(e.target.files?.[0] ?? null)}
                  className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF] file:mr-3 file:border-0 file:bg-[#1E232D] file:px-2.5 file:py-1 file:font-mono file:text-[10px] file:uppercase file:text-[#F4F3EF] cursor-pointer"
                />
                {subFile && (
                  <p className="mt-1 font-mono text-[10px] text-[#18D26E]">
                    {subFile.name} ({(subFile.size / (1024 * 1024)).toFixed(2)} MB)
                  </p>
                )}
              </div>
              <div>
                <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                  {hub.submitModUrl}
                </label>
                <input
                  type="url"
                  required={!subFile}
                  value={subUrl}
                  onChange={(e) => setSubUrl(e.target.value)}
                  placeholder="https://..."
                  className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF]"
                />
              </div>
              <div>
                <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                  {hub.submitModNotes}
                </label>
                <textarea
                  rows={2}
                  value={subNotes}
                  onChange={(e) => setSubNotes(e.target.value)}
                  className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF]"
                />
              </div>
              {subStatus && (
                <div className="space-y-2 border border-[#18D26E] bg-[#18D26E]/10 px-3 py-2 font-mono text-[11px] text-[#18D26E]">
                  <p>{subStatus}</p>
                  {subIssueUrl && (
                    <a
                      href={subIssueUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-block border border-[#18D26E] px-2.5 py-1 text-[10px] uppercase tracking-[0.12em] text-[#F4F3EF] hover:bg-[#18D26E] hover:text-[#090A0C]"
                    >
                      {hub.openGithubIssueBtn}
                    </a>
                  )}
                </div>
              )}
              <button
                type="submit"
                disabled={subUploading}
                className="w-full border border-[#FF4F17] bg-[#FF4F17] py-2.5 font-mono text-xs font-bold uppercase tracking-[0.14em] text-[#090A0C] cursor-pointer disabled:opacity-60"
              >
                {subUploading ? hub.submitModUploading : hub.submitModConfirm}
              </button>
            </form>
          </div>
        </div>
      )}

      {/* Report / DMCA Modal */}
      {reportTarget && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 px-4 py-8 backdrop-blur-sm">
          <div className="w-full max-w-[460px] border border-[#242832] bg-[#111318] p-6 space-y-4">
            <div className="flex items-center justify-between border-b border-[#242832] pb-3">
              <h2 className="font-mono text-xs uppercase tracking-[0.16em] text-[#E63946]">
                {hub.reportModalTitle} // {reportTarget.id}
              </h2>
              <button
                type="button"
                onClick={() => setReportTarget(null)}
                className="border border-[#242832] px-2.5 py-1 font-mono text-[10px] uppercase text-[#8A919E] hover:text-[#F4F3EF] cursor-pointer"
              >
                {hub.closeModal}
              </button>
            </div>
            <form onSubmit={handleReportSubmit} className="space-y-3">
              <div>
                <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                  {hub.reportContactLabel}
                </label>
                <input
                  type="email"
                  required
                  value={reportEmail}
                  onChange={(e) => setReportEmail(e.target.value)}
                  className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF]"
                />
              </div>
              <div>
                <label className="mb-1 block font-mono text-[10px] uppercase text-[#8A919E]">
                  {hub.reportReasonLabel}
                </label>
                <textarea
                  rows={3}
                  required
                  value={reportReason}
                  onChange={(e) => setReportReason(e.target.value)}
                  className="w-full border border-[#242832] bg-[#090A0C] px-3 py-2 font-mono text-xs text-[#F4F3EF]"
                />
              </div>
              {reportStatus && (
                <div className="space-y-2 border border-[#18D26E] bg-[#18D26E]/10 px-3 py-2 font-mono text-[11px] text-[#18D26E]">
                  <p>{reportStatus}</p>
                  {reportIssueUrl && (
                    <a
                      href={reportIssueUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-block border border-[#18D26E] px-2.5 py-1 text-[10px] uppercase tracking-[0.12em] text-[#F4F3EF] hover:bg-[#18D26E] hover:text-[#090A0C]"
                    >
                      {hub.openGithubIssueBtn}
                    </a>
                  )}
                </div>
              )}
              <button
                type="submit"
                className="w-full border border-[#E63946] bg-[#E63946] py-2.5 font-mono text-xs font-bold uppercase tracking-[0.14em] text-[#F4F3EF] cursor-pointer"
              >
                {hub.reportSubmit}
              </button>
            </form>
          </div>
        </div>
      )}

      <SiteFooter dict={dict} locale={locale} localizedPrefix={localizedRoutePrefix} />
    </div>
  );
}
