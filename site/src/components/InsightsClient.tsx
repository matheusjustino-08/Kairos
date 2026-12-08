"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import { withBasePath } from "@/lib/basePath";
import {
  fetchGithubReleasesInsights,
  fetchSignalInsights,
  fetchSupabaseInsights,
  type GithubReleasesInsightsResult,
  type SignalInsightsData,
  type SupabaseInsightsData,
} from "@/lib/insights";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { SiteFooter } from "./SiteFooter";
import { SiteHeader } from "./SiteHeader";

interface InsightsClientProps {
  initialLocale: SiteLocale;
  localizedRoutePrefix?: boolean;
}

type WindowDays = 7 | 30 | 90;

function formatUptime(secs: number): string {
  if (!secs || secs <= 0) return "0m";
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (d > 0) return `${d}d ${h}h`;
  if (h > 0) return `${h}h ${m}m`;
  return `${Math.max(1, m)}m`;
}

function formatShortDate(iso: string): string {
  if (!iso) return "--";
  return iso.slice(0, 10);
}

interface BarCardRow {
  label: string;
  count: number;
}

function RankedBarCard({
  title,
  rows,
  emptyText,
  accentHex = "#FF4F17",
}: {
  title: string;
  rows: BarCardRow[];
  emptyText: string;
  accentHex?: string;
}) {
  const maxVal = rows.reduce((m, r) => Math.max(m, r.count), 1);

  return (
    <div className="min-w-0 border border-[#242832] bg-[#111318] p-5">
      <div className="flex items-center justify-between gap-2 border-b border-[#242832] pb-3 mb-4">
        <span className="font-mono text-[11px] uppercase tracking-[0.18em] text-[#F4F3EF]">
          {title}
        </span>
        <span className="font-mono text-[10px] text-[#8A919E]">TOP {rows.length}</span>
      </div>
      {rows.length === 0 ? (
        <p className="font-mono text-xs text-[#8A919E]">{emptyText}</p>
      ) : (
        <div className="space-y-3">
          {rows.map((r) => {
            const pct = Math.max(4, Math.round((r.count / maxVal) * 100));
            return (
              <div key={r.label} className="space-y-1">
                <div className="flex items-center justify-between gap-3 font-mono text-xs">
                  <span className="truncate text-[#F4F3EF]" title={r.label}>
                    {r.label}
                  </span>
                  <span className="shrink-0 font-bold text-[#F4F3EF] tabular-nums">
                    {r.count.toLocaleString()}
                  </span>
                </div>
                <div className="h-1.5 w-full bg-[#090A0C] border border-[#242832]">
                  <div
                    className="h-full transition-all duration-300"
                    style={{ width: `${pct}%`, backgroundColor: accentHex }}
                  />
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

export function InsightsClient({
  initialLocale,
  localizedRoutePrefix = false,
}: InsightsClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const [windowDays, setWindowDays] = useState<WindowDays>(30);
  const [loading, setLoading] = useState<boolean>(true);
  const [github, setGithub] = useState<GithubReleasesInsightsResult | null>(null);
  const [signal, setSignal] = useState<SignalInsightsData | null>(null);
  const [supa, setSupa] = useState<SupabaseInsightsData | null>(null);

  const dict = useMemo(() => getDictionary(locale), [locale]);
  const ip = dict.insightsPage;
  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);

  const loadAll = useCallback(async (days: WindowDays) => {
    setLoading(true);
    const [ghRes, sigRes, sbRes] = await Promise.all([
      fetchGithubReleasesInsights(),
      fetchSignalInsights(),
      fetchSupabaseInsights(days),
    ]);
    setGithub(ghRes);
    setSignal(sigRes);
    setSupa(sbRes);
    setLoading(false);
  }, []);

  useEffect(() => {
    void loadAll(windowDays);
  }, [loadAll, windowDays]);

  // Combine Supabase historical counts with Signaling fallback counters when Supabase RPC is pending
  const sigEventCounts = signal?.eventCounts ?? {};
  const t = supa?.status === "ok" ? supa.totals : null;
  const siteViews = t ? t.siteViews : Number(sigEventCounts["site:page_view"] || 0);
  const downloadClicks = t
    ? t.downloadClicks
    : Number(sigEventCounts["site:download_click"] || 0);
  const launcherOpens = t
    ? t.launcherOpens
    : Number(sigEventCounts["launcher:launcher_open"] || 0);
  const gameLaunches = t
    ? t.gameLaunches
    : Number(sigEventCounts["launcher:game_launch"] || 0);
  const trainingLaunches = t
    ? t.trainingLaunches
    : Number(sigEventCounts["launcher:training_launch"] || 0);
  const gameStarts = t ? t.gameStarts : Number(sigEventCounts["game:game_start"] || 0);
  const matchesCompleted = t
    ? t.matchesCompleted
    : (signal?.totalMatchesReported ?? 0) +
      Number(sigEventCounts["game:match_complete"] || 0);
  const modInstalls = t
    ? t.modInstalls
    : Number(sigEventCounts["launcher:mod_install"] || 0) +
      Number(sigEventCounts["site:mod_download_click"] || 0);
  const studioExports = t
    ? t.studioExports
    : Number(sigEventCounts["launcher:studio_export"] || 0);

  const totalProfiles = supa?.accounts.totalProfiles ?? signal?.leaderboardPlayers ?? 0;
  const communityItems =
    (supa?.accounts.totalSuggestions ?? 0) + (supa?.accounts.totalModSubmissions ?? 0);

  const daySeries = supa?.byDay ?? [];
  const maxDayBar = daySeries.reduce(
    (m, d) => Math.max(m, d.events, d.sessions, d.launches, d.matches),
    1,
  );

  const funnelSteps = [
    { label: ip.funnelVisits, value: siteViews, color: "#8A919E" },
    { label: ip.funnelDownloads, value: downloadClicks, color: "#F59E0B" },
    { label: ip.funnelLauncher, value: launcherOpens, color: "#FF4F17" },
    { label: ip.funnelGame, value: Math.max(gameLaunches, gameStarts), color: "#FF4F17" },
    { label: ip.funnelMatches, value: matchesCompleted, color: "#18D26E" },
  ];
  const funnelMax = funnelSteps.reduce((m, s) => Math.max(m, s.value), 1);

  const signalBadge = signal?.ok ? ip.statusOnline : ip.statusOffline;
  const githubBadge = github?.ok ? ip.statusOnline : ip.statusOffline;
  const supaBadge =
    supa?.status === "ok"
      ? ip.statusOnline
      : supa?.status === "schema_pending"
        ? ip.statusSchemaPending
        : supa?.status === "unconfigured"
          ? ip.statusUnconfigured
          : ip.statusOffline;

  return (
    <div className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      <SiteHeader
        dict={dict}
        locale={locale}
        onLocaleChange={setLocale}
        localizedPrefix={localizedRoutePrefix}
        rightBadge={ip.badge}
      />

      <main className="mx-auto max-w-[1440px] border-x border-[#242832]">
        {/* Header & Live Feed Status Strip */}
        <section className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-12">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
              {ip.badge}
            </p>
            <div className="flex flex-wrap items-center gap-2">
              {([7, 30, 90] as const).map((w) => (
                <button
                  key={w}
                  type="button"
                  onClick={() => setWindowDays(w)}
                  className={`border px-3 py-1.5 font-mono text-[11px] uppercase tracking-[0.14em] cursor-pointer ${
                    windowDays === w
                      ? "border-[#FF4F17] bg-[#FF4F17] font-bold text-[#090A0C]"
                      : "border-[#242832] bg-[#090A0C] text-[#8A919E] hover:text-[#F4F3EF]"
                  }`}
                >
                  {w === 7 ? ip.window7 : w === 30 ? ip.window30 : ip.window90}
                </button>
              ))}
              <button
                type="button"
                disabled={loading}
                onClick={() => void loadAll(windowDays)}
                className="border border-[#242832] bg-[#090A0C] px-3.5 py-1.5 font-mono text-[11px] uppercase tracking-[0.14em] text-[#F4F3EF] hover:border-[#FF4F17] disabled:opacity-50 cursor-pointer"
              >
                {loading ? ip.refreshingBtn : ip.refreshBtn}
              </button>
              <a
                href={homeHref}
                className="border border-[#242832] px-3 py-1.5 font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E] hover:text-[#FF4F17]"
              >
                ← {ip.backHome}
              </a>
            </div>
          </div>

          <h1 className="mt-4 font-display text-[clamp(2.2rem,5vw,4.4rem)] uppercase leading-[0.94] text-[#F4F3EF]">
            {ip.heading}
          </h1>
          <p className="mt-3 max-w-3xl text-sm sm:text-base text-[#8A919E]">{ip.sub}</p>

          <div className="mt-6 grid gap-3 sm:grid-cols-3">
            {[
              { name: ip.feedGithub, state: githubBadge, ok: Boolean(github?.ok) },
              {
                name: ip.feedSignal,
                state:
                  signal?.ok && signal.pingMs !== null
                    ? `${signalBadge} · ${signal.pingMs}ms`
                    : signalBadge,
                ok: Boolean(signal?.ok),
              },
              {
                name: ip.feedSupabase,
                state: supaBadge,
                ok: supa?.status === "ok",
              },
            ].map((feed) => (
              <div
                key={feed.name}
                className="flex items-center justify-between border border-[#242832] bg-[#090A0C] px-4 py-2.5 font-mono text-xs"
              >
                <span className="text-[#8A919E] uppercase tracking-[0.12em]">{feed.name}</span>
                <span
                  className={`inline-flex items-center gap-2 font-bold ${
                    feed.ok ? "text-[#18D26E]" : "text-[#F59E0B]"
                  }`}
                >
                  <span
                    className={`h-2 w-2 rounded-full ${
                      feed.ok ? "bg-[#18D26E]" : "bg-[#F59E0B]"
                    }`}
                  />
                  {feed.state}
                </span>
              </div>
            ))}
          </div>

          {supa?.status === "schema_pending" && (
            <div className="mt-4 border border-[#F59E0B]/50 bg-[#F59E0B]/10 px-4 py-3 font-mono text-xs text-[#F4F3EF]">
              {ip.schemaPendingBanner}
            </div>
          )}
        </section>

        {/* Section 1: Live Signaling + GitHub Releases */}
        <section className="border-b border-[#242832] px-5 sm:px-10 py-10">
          <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17] mb-5">
            {ip.liveSectionTitle}
          </p>

          <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-3 mb-8">
            {[
              {
                label: ip.signalPingLabel,
                value: signal?.pingMs ? `${signal.pingMs} ms` : "--",
                accent: signal?.ok ? "#18D26E" : "#8A919E",
              },
              {
                label: ip.signalUptimeLabel,
                value: signal?.ok ? formatUptime(signal.uptimeSecs) : "--",
                accent: "#F4F3EF",
              },
              {
                label: ip.signalRoomsLabel,
                value: String(signal?.activeRooms ?? 0),
                accent: "#F4F3EF",
              },
              {
                label: ip.signalLobbiesLabel,
                value: String(signal?.activeLobbies ?? 0),
                accent: "#F4F3EF",
              },
              {
                label: ip.signalPlayersLabel,
                value: String(signal?.activeLobbyPlayers ?? 0),
                accent: "#18D26E",
              },
              {
                label: ip.signalQuickplayLabel,
                value: String(signal?.quickplayQueueLen ?? 0),
                accent: "#FF4F17",
              },
            ].map((item) => (
              <div key={item.label} className="border border-[#242832] bg-[#111318] p-4">
                <p className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#8A919E]">
                  {item.label}
                </p>
                <p
                  className="mt-2 font-display text-3xl uppercase tabular-nums"
                  style={{ color: item.accent }}
                >
                  {item.value}
                </p>
              </div>
            ))}
          </div>

          <div className="border border-[#242832] bg-[#111318] p-5">
            <div className="flex flex-wrap items-center justify-between gap-4 pb-4 border-b border-[#242832]">
              <h2 className="font-display text-2xl uppercase text-[#F4F3EF]">
                {ip.githubTitle}
              </h2>
              <div className="grid grid-cols-2 sm:flex sm:flex-wrap gap-3 font-mono text-xs">
                <div className="border border-[#FF4F17]/50 bg-[#090A0C] px-3 py-1.5">
                  <span className="text-[#8A919E] mr-2">{ip.githubTotalLabel}:</span>
                  <strong className="text-[#FF4F17] tabular-nums">
                    {(github?.totalDownloads ?? 0).toLocaleString()}
                  </strong>
                </div>
                <div className="border border-[#242832] bg-[#090A0C] px-3 py-1.5">
                  <span className="text-[#8A919E] mr-2">{ip.githubInstallerLabel}:</span>
                  <strong className="text-[#F4F3EF] tabular-nums">
                    {(github?.windowsInstallerDownloads ?? 0).toLocaleString()}
                  </strong>
                </div>
                <div className="border border-[#242832] bg-[#090A0C] px-3 py-1.5">
                  <span className="text-[#8A919E] mr-2">{ip.githubZipLabel}:</span>
                  <strong className="text-[#F4F3EF] tabular-nums">
                    {(github?.windowsZipDownloads ?? 0).toLocaleString()}
                  </strong>
                </div>
                <div className="border border-[#242832] bg-[#090A0C] px-3 py-1.5">
                  <span className="text-[#8A919E] mr-2">{ip.githubLinuxLabel}:</span>
                  <strong className="text-[#F4F3EF] tabular-nums">
                    {(github?.linuxTarDownloads ?? 0).toLocaleString()}
                  </strong>
                </div>
              </div>
            </div>

            {!github || github.releases.length === 0 ? (
              <p className="mt-4 font-mono text-xs text-[#8A919E]">{ip.githubEmpty}</p>
            ) : (
              <div className="mt-4 overflow-x-auto">
                <table className="w-full text-left font-mono text-xs">
                  <thead>
                    <tr className="border-b border-[#242832] text-[#8A919E] uppercase">
                      <th className="py-2 pr-4">{ip.githubReleaseCol}</th>
                      <th className="py-2 pr-4">{ip.githubDateCol}</th>
                      <th className="py-2 pr-4">{ip.githubAssetsCol}</th>
                      <th className="py-2 text-right">{ip.githubDownloadsCol}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[#242832]">
                    {github.releases.slice(0, 8).map((rel) => (
                      <tr key={rel.tag}>
                        <td className="py-2.5 pr-4 font-bold text-[#F4F3EF]">{rel.tag}</td>
                        <td className="py-2.5 pr-4 text-[#8A919E]">
                          {formatShortDate(rel.publishedAt)}
                        </td>
                        <td className="py-2.5 pr-4 text-[#8A919E]">
                          {rel.assets
                            .filter((a) => !a.name.endsWith(".json") && !a.name.endsWith(".txt"))
                            .map((a) => `${a.name} (${a.downloadCount})`)
                            .join(" · ") || "--"}
                        </td>
                        <td className="py-2.5 text-right font-bold text-[#18D26E] tabular-nums">
                          {rel.totalDownloads.toLocaleString()}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </section>

        {/* Section 2: Aggregated Ecosystem KPI Grid */}
        <section className="border-b border-[#242832] px-5 sm:px-10 py-10">
          <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17] mb-5">
            {ip.kpisTitle}
          </p>
          <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
            {[
              {
                label: ip.kpiSiteVisits,
                value: siteViews,
                sub: `${supa?.totals.uniqueSessions ?? 0} ${ip.kpiSessionsSub}`,
                color: "#F4F3EF",
              },
              {
                label: ip.kpiDownloadClicks,
                value: downloadClicks,
                sub: `${github?.totalDownloads ?? 0} GitHub total`,
                color: "#F59E0B",
              },
              {
                label: ip.kpiLauncherOpens,
                value: launcherOpens,
                sub: "Tauri v2 Desktop",
                color: "#FF4F17",
              },
              {
                label: ip.kpiGameLaunches,
                value: Math.max(gameLaunches, gameStarts),
                sub: `${trainingLaunches} ${ip.kpiTrainingSub}`,
                color: "#FF4F17",
              },
              {
                label: ip.kpiMatches,
                value: matchesCompleted,
                sub: `${supa?.accounts.totalMatchesRecorded ?? 0} DB history`,
                color: "#18D26E",
              },
              {
                label: ip.kpiAccounts,
                value: totalProfiles,
                sub: `${supa?.accounts.totalCloudModpacks ?? 0} cloud modpacks`,
                color: "#F4F3EF",
              },
              {
                label: ip.kpiModsActivity,
                value: modInstalls,
                sub: `${studioExports} ${ip.kpiStudioSub}`,
                color: "#F4F3EF",
              },
              {
                label: ip.kpiCommunity,
                value: communityItems,
                sub: "Feedback + Hub",
                color: "#8A919E",
              },
            ].map((kpi) => (
              <div key={kpi.label} className="border border-[#242832] bg-[#111318] p-5">
                <p className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#8A919E]">
                  {kpi.label}
                </p>
                <p
                  className="mt-2 font-display text-4xl uppercase tabular-nums"
                  style={{ color: kpi.color }}
                >
                  {kpi.value.toLocaleString()}
                </p>
                <p className="mt-1 font-mono text-[11px] text-[#8A919E]">{kpi.sub}</p>
              </div>
            ))}
          </div>
        </section>

        {/* Section 3: Daily Activity Chart + Conversion Funnel */}
        <section className="grid lg:grid-cols-12 border-b border-[#242832]">
          <div className="lg:col-span-8 border-b lg:border-b-0 lg:border-r border-[#242832] px-5 sm:px-10 py-10">
            <div className="flex flex-wrap items-center justify-between gap-3 mb-5">
              <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
                {ip.dailyChartTitle}
              </p>
              <div className="flex flex-wrap gap-4 font-mono text-[10px] uppercase tracking-[0.12em] text-[#8A919E]">
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 bg-[#F4F3EF]" />
                  {ip.dailyLegendVisits}
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 bg-[#FF4F17]" />
                  {ip.dailyLegendLaunches}
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 bg-[#18D26E]" />
                  {ip.dailyLegendMatches}
                </span>
              </div>
            </div>

            {daySeries.length === 0 ? (
              <div className="border border-[#242832] bg-[#111318] p-6 font-mono text-xs text-[#8A919E]">
                {ip.emptyMetric}
              </div>
            ) : (
              <div className="border border-[#242832] bg-[#111318] p-5">
                <div className="flex items-end gap-1.5 h-52">
                  {daySeries.map((day) => {
                    const evH = Math.max(4, Math.round((day.events / maxDayBar) * 100));
                    const lnH = day.launches > 0 ? Math.max(6, Math.round((day.launches / maxDayBar) * 100)) : 0;
                    const mtH = day.matches > 0 ? Math.max(6, Math.round((day.matches / maxDayBar) * 100)) : 0;
                    return (
                      <div
                        key={day.day}
                        className="group relative flex-1 h-full flex items-end justify-center gap-0.5"
                        title={`${day.day} · ${ip.dailyLegendVisits}: ${day.events} · ${ip.dailyLegendLaunches}: ${day.launches} · ${ip.dailyLegendMatches}: ${day.matches}`}
                      >
                        <div
                          className="w-full max-w-[10px] bg-[#2C3240] group-hover:bg-[#F4F3EF] transition-colors"
                          style={{ height: `${evH}%` }}
                        />
                        {lnH > 0 && (
                          <div
                            className="w-full max-w-[8px] bg-[#FF4F17]"
                            style={{ height: `${lnH}%` }}
                          />
                        )}
                        {mtH > 0 && (
                          <div
                            className="w-full max-w-[8px] bg-[#18D26E]"
                            style={{ height: `${mtH}%` }}
                          />
                        )}
                      </div>
                    );
                  })}
                </div>
                <div className="mt-3 flex justify-between font-mono text-[10px] text-[#8A919E]">
                  <span>{daySeries[0]?.day ?? ""}</span>
                  <span>{daySeries[daySeries.length - 1]?.day ?? ""}</span>
                </div>
              </div>
            )}
          </div>

          <div className="lg:col-span-4 px-5 sm:px-8 py-10 bg-[#111318]">
            <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17] mb-5">
              {ip.funnelTitle}
            </p>
            <div className="space-y-4">
              {funnelSteps.map((step, idx) => {
                const pct = Math.max(3, Math.round((step.value / funnelMax) * 100));
                return (
                  <div key={step.label}>
                    <div className="flex items-center justify-between font-mono text-xs mb-1">
                      <span className="text-[#8A919E]">
                        0{idx + 1}. {step.label}
                      </span>
                      <span className="font-bold text-[#F4F3EF] tabular-nums">
                        {step.value.toLocaleString()}
                      </span>
                    </div>
                    <div className="h-2.5 w-full bg-[#090A0C] border border-[#242832]">
                      <div
                        className="h-full transition-all duration-300"
                        style={{ width: `${pct}%`, backgroundColor: step.color }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </section>

        {/* Section 4: Breakdowns (Fighters, Arenas, OS, Locales, Pages, Mods) */}
        <section className="px-5 sm:px-10 py-10">
          <div className="grid gap-5 md:grid-cols-2 lg:grid-cols-3">
            <RankedBarCard
              title={ip.fightersTitle}
              rows={(supa?.topFighters ?? []).map((f) => ({
                label: f.fighter.toUpperCase(),
                count: f.count,
              }))}
              emptyText={ip.emptyMetric}
              accentHex="#FF4F17"
            />
            <RankedBarCard
              title={ip.arenasTitle}
              rows={(supa?.topArenas ?? []).map((a) => ({ label: a.arena, count: a.count }))}
              emptyText={ip.emptyMetric}
              accentHex="#18D26E"
            />
            <RankedBarCard
              title={ip.modsTitle}
              rows={(supa?.topMods ?? []).map((m) => ({ label: m.mod_id, count: m.count }))}
              emptyText={ip.emptyMetric}
              accentHex="#F59E0B"
            />
            <RankedBarCard
              title={ip.platformsTitle}
              rows={(supa?.byOs ?? []).map((o) => ({
                label: o.os.toUpperCase(),
                count: o.count,
              }))}
              emptyText={ip.emptyMetric}
              accentHex="#F4F3EF"
            />
            <RankedBarCard
              title={ip.localesTitle}
              rows={(supa?.byLocale ?? []).map((l) => ({ label: l.locale, count: l.count }))}
              emptyText={ip.emptyMetric}
              accentHex="#FF4F17"
            />
            <RankedBarCard
              title={ip.pagesTitle}
              rows={(supa?.topPages ?? []).map((p) => ({ label: p.path, count: p.count }))}
              emptyText={ip.emptyMetric}
              accentHex="#18D26E"
            />
          </div>

          <p className="mt-8 border-t border-[#242832] pt-5 font-mono text-xs text-[#8A919E]">
            {ip.privacyNote}
          </p>
        </section>
      </main>

      <SiteFooter dict={dict} locale={locale} localizedPrefix={localizedRoutePrefix} />
    </div>
  );
}
