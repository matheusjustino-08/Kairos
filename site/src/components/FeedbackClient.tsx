"use client";

import { useEffect, useMemo, useState } from "react";
import { withBasePath } from "@/lib/basePath";
import { trackSiteEvent } from "@/lib/insights";
import { siteConfig } from "@/lib/siteConfig";
import {
  createSuggestion,
  fetchSuggestions,
  getVotedSuggestionIds,
  upvoteSuggestion,
  type SuggestionCategory,
  type SuggestionItem,
  type SuggestionStatus,
} from "@/lib/supabaseAuth";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { SiteFooter } from "./SiteFooter";
import { SiteHeader } from "./SiteHeader";

interface FeedbackClientProps {
  initialLocale: SiteLocale;
  localizedRoutePrefix?: boolean;
}

const CATEGORIES: readonly SuggestionCategory[] = [
  "gameplay",
  "fighter",
  "modding",
  "ui",
  "bug",
  "other",
] as const;

export function FeedbackClient({
  initialLocale,
  localizedRoutePrefix = false,
}: FeedbackClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const [category, setCategory] = useState<SuggestionCategory>("gameplay");
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [authorName, setAuthorName] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [submitNote, setSubmitNote] = useState<string | null>(null);
  const [issueFallbackUrl, setIssueFallbackUrl] = useState<string | null>(null);

  const [items, setItems] = useState<SuggestionItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [catFilter, setCatFilter] = useState<"all" | SuggestionCategory>("all");
  const [statusFilter, setStatusFilter] = useState<"all" | SuggestionStatus>("all");
  const [votedIds, setVotedIds] = useState<string[]>([]);

  const dict = useMemo(() => getDictionary(locale), [locale]);
  const fb = dict.feedbackPage;
  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);

  useEffect(() => {
    setVotedIds(getVotedSuggestionIds());
    let active = true;
    fetchSuggestions()
      .then((res) => {
        if (active) setItems(res.items);
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  const buildIssueHref = (cat: SuggestionCategory, t: string, desc: string, author: string) => {
    const base = siteConfig.issuesUrl.replace(/\/+$/, "");
    const label = cat === "bug" ? "bug" : "suggestion";
    const body = [
      `### ${fb.formTitle}`,
      `- **Category:** ${cat}`,
      `- **Author:** ${author || fb.anonymousAuthor}`,
      ``,
      desc,
    ].join("\n");
    const params = new URLSearchParams({
      title: `[${cat}] ${t}`,
      labels: label,
      body,
    });
    return `${base}/new?${params.toString()}`;
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || !description.trim()) return;
    setSubmitting(true);
    setSubmitNote(null);
    const issueHref = buildIssueHref(category, title.trim(), description.trim(), authorName.trim());
    setIssueFallbackUrl(issueHref);

    try {
      const res = await createSuggestion({
        category,
        title: title.trim(),
        description: description.trim(),
        author_name: authorName.trim(),
      });
      setItems((prev) => [res.item, ...prev]);
      setTitle("");
      setDescription("");
      trackSiteEvent("feedback_submit", { category, mode: res.mode }, locale);
      if (res.mode === "supabase") {
        setSubmitNote(fb.submittedCloudNote);
      } else {
        window.open(issueHref, "_blank", "noopener,noreferrer");
        setSubmitNote(fb.submittedIssueNote);
      }
    } catch {
      window.open(issueHref, "_blank", "noopener,noreferrer");
      setSubmitNote(fb.submittedIssueNote);
    } finally {
      setSubmitting(false);
    }
  };

  const handleUpvote = async (id: string) => {
    if (votedIds.includes(id)) return;
    const nextVotes = await upvoteSuggestion(id);
    setVotedIds(getVotedSuggestionIds());
    if (nextVotes !== null) {
      setItems((prev) => prev.map((it) => (it.id === id ? { ...it, votes: nextVotes } : it)));
    }
  };

  const filtered = useMemo(
    () =>
      items.filter((it) => {
        if (catFilter !== "all" && it.category !== catFilter) return false;
        if (statusFilter !== "all" && it.status !== statusFilter) return false;
        return true;
      }),
    [items, catFilter, statusFilter]
  );

  return (
    <div className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      <SiteHeader
        dict={dict}
        locale={locale}
        onLocaleChange={setLocale}
        localizedPrefix={localizedRoutePrefix}
      />

      <main className="mx-auto max-w-[1440px] border-x border-[#242832]">
        <section className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-12">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <span className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
              {fb.badge}
            </span>
            <a
              href={homeHref}
              className="font-mono text-xs uppercase tracking-[0.14em] text-[#8A919E] hover:text-[#FF4F17]"
            >
              ← {fb.backHome}
            </a>
          </div>
          <h1 className="mt-3 font-display text-[clamp(2.2rem,5vw,4.5rem)] uppercase leading-[0.92] text-[#F4F3EF]">
            {fb.heading}
          </h1>
          <p className="mt-3 max-w-2xl text-sm sm:text-base text-[#A8AFBC]">{fb.sub}</p>
        </section>

        <section className="grid grid-cols-1 lg:grid-cols-12">
          {/* Submission Form */}
          <div className="min-w-0 lg:col-span-5 border-b lg:border-b-0 lg:border-r border-[#242832] p-5 sm:p-8 bg-[#090A0C]">
            <h2 className="font-display text-2xl sm:text-3xl uppercase text-[#F4F3EF] mb-5">
              {fb.formTitle}
            </h2>
            <form onSubmit={handleSubmit} className="space-y-4">
              <div>
                <label
                  htmlFor="fb-category"
                  className="mb-1 block font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E]"
                >
                  {fb.categoryLabel}
                </label>
                <select
                  id="fb-category"
                  value={category}
                  onChange={(e) => setCategory(e.target.value as SuggestionCategory)}
                  className="w-full border border-[#242832] bg-[#111318] px-3 py-2 text-sm text-[#F4F3EF]"
                >
                  {CATEGORIES.map((cat) => (
                    <option key={cat} value={cat}>
                      {fb.categories[cat]}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label
                  htmlFor="fb-title"
                  className="mb-1 block font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E]"
                >
                  {fb.titleLabel}
                </label>
                <input
                  id="fb-title"
                  type="text"
                  required
                  minLength={3}
                  maxLength={120}
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  placeholder={fb.titlePlaceholder}
                  className="w-full border border-[#242832] bg-[#111318] px-3 py-2 text-sm text-[#F4F3EF]"
                />
              </div>

              <div>
                <label
                  htmlFor="fb-desc"
                  className="mb-1 block font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E]"
                >
                  {fb.descriptionLabel}
                </label>
                <textarea
                  id="fb-desc"
                  required
                  minLength={5}
                  maxLength={2000}
                  rows={4}
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder={fb.descriptionPlaceholder}
                  className="w-full border border-[#242832] bg-[#111318] px-3 py-2 text-sm text-[#F4F3EF]"
                />
              </div>

              <div>
                <label
                  htmlFor="fb-author"
                  className="mb-1 block font-mono text-[10px] uppercase tracking-[0.14em] text-[#8A919E]"
                >
                  {fb.authorLabel}
                </label>
                <input
                  id="fb-author"
                  type="text"
                  maxLength={40}
                  value={authorName}
                  onChange={(e) => setAuthorName(e.target.value)}
                  placeholder={fb.authorPlaceholder}
                  className="w-full border border-[#242832] bg-[#111318] px-3 py-2 text-sm text-[#F4F3EF]"
                />
              </div>

              {submitNote && (
                <div className="space-y-2 border border-[#18D26E] bg-[#18D26E]/10 px-3 py-2.5 text-xs text-[#18D26E]">
                  <p>{submitNote}</p>
                  {issueFallbackUrl && (
                    <a
                      href={issueFallbackUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-block border border-[#18D26E] px-2.5 py-1 font-mono text-[10px] uppercase text-[#F4F3EF] hover:bg-[#18D26E] hover:text-[#090A0C]"
                    >
                      {fb.openIssueBtn}
                    </a>
                  )}
                </div>
              )}

              <button
                type="submit"
                disabled={submitting}
                className="w-full border border-[#FF4F17] bg-[#FF4F17] py-3 font-mono text-xs font-bold uppercase tracking-[0.14em] text-[#090A0C] hover:bg-[#F4F3EF] transition-colors cursor-pointer disabled:opacity-60"
              >
                {submitting ? fb.submittingBtn : fb.submitBtn}
              </button>
            </form>
          </div>

          {/* Community Board */}
          <div className="min-w-0 lg:col-span-7 p-5 sm:p-8 bg-[#0B0C0F] space-y-5">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <h2 className="font-display text-2xl sm:text-3xl uppercase text-[#F4F3EF]">
                {fb.boardTitle}
              </h2>
              <div className="flex flex-wrap gap-2">
                <select
                  aria-label={fb.categoryLabel}
                  value={catFilter}
                  onChange={(e) => setCatFilter(e.target.value as "all" | SuggestionCategory)}
                  className="border border-[#242832] bg-[#111318] px-3 py-1.5 font-mono text-xs text-[#F4F3EF]"
                >
                  <option value="all">{fb.filterAll}</option>
                  {CATEGORIES.map((cat) => (
                    <option key={cat} value={cat}>
                      {fb.categories[cat]}
                    </option>
                  ))}
                </select>
                <select
                  aria-label={fb.statusFilterAll}
                  value={statusFilter}
                  onChange={(e) => setStatusFilter(e.target.value as "all" | SuggestionStatus)}
                  className="border border-[#242832] bg-[#111318] px-3 py-1.5 font-mono text-xs text-[#F4F3EF]"
                >
                  <option value="all">{fb.statusFilterAll}</option>
                  {(["open", "planned", "done"] as const).map((st) => (
                    <option key={st} value={st}>
                      {fb.statuses[st]}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            {loading ? (
              <div className="border border-[#242832] bg-[#111318] p-8 text-center text-xs text-[#8A919E]">
                {fb.loadingBoard}
              </div>
            ) : filtered.length === 0 ? (
              <div className="border border-[#242832] bg-[#111318] p-8 text-center text-xs text-[#8A919E]">
                {fb.emptyBoard}
              </div>
            ) : (
              <div className="space-y-3">
                {filtered.map((item) => {
                  const voted = votedIds.includes(item.id);
                  return (
                    <article
                      key={item.id}
                      className="min-w-0 border border-[#242832] bg-[#111318] p-5 flex flex-col sm:flex-row sm:items-start justify-between gap-4"
                    >
                      <div className="min-w-0 space-y-2">
                        <div className="flex flex-wrap items-center gap-2 font-mono text-[10px] uppercase tracking-[0.12em]">
                          <span className="border border-[#FF4F17] bg-[#FF4F17]/10 px-2 py-0.5 text-[#FF4F17]">
                            {fb.categories[item.category] ?? item.category}
                          </span>
                          <span className="border border-[#242832] bg-[#090A0C] px-2 py-0.5 text-[#18D26E]">
                            {fb.statuses[item.status] ?? item.status}
                          </span>
                          <span className="text-[#8A919E] truncate">
                            {item.author_name || fb.anonymousAuthor}
                          </span>
                        </div>
                        <h3 className="font-display text-2xl uppercase text-[#F4F3EF]">
                          {item.title}
                        </h3>
                        <p className="text-sm leading-relaxed text-[#A8AFBC] break-words">
                          {item.description}
                        </p>
                      </div>

                      <button
                        type="button"
                        disabled={voted}
                        onClick={() => handleUpvote(item.id)}
                        className={`shrink-0 border px-4 py-2 font-mono text-xs uppercase tracking-[0.12em] transition-colors ${
                          voted
                            ? "border-[#18D26E] bg-[#18D26E]/15 text-[#18D26E]"
                            : "border-[#242832] bg-[#090A0C] text-[#F4F3EF] hover:border-[#FF4F17] hover:text-[#FF4F17] cursor-pointer"
                        }`}
                      >
                        ▲ {item.votes} · {voted ? fb.votedLabel : fb.upvoteBtn}
                      </button>
                    </article>
                  );
                })}
              </div>
            )}
          </div>
        </section>
      </main>

      <SiteFooter dict={dict} locale={locale} localizedPrefix={localizedRoutePrefix} />
    </div>
  );
}
