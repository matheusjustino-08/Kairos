"use client";

import { useEffect, useMemo, useState } from "react";
import {
  githubApiReleasesUrl,
  isExternalUrlConfigured,
  siteConfig,
} from "@/lib/siteConfig";
import { withBasePath } from "@/lib/basePath";
import { trackSiteEvent } from "@/lib/insights";
import { getDictionary } from "@/locales";
import type { SiteLocale } from "@/locales/types";
import { SiteHeader } from "./SiteHeader";
import { SiteFooter } from "./SiteFooter";

interface GithubReleaseAsset {
  name?: string;
  browser_download_url?: string;
}

interface LiveReleaseState {
  checked: boolean;
  tag: string | null;
  winZipUrl: string | null;
  winInstallerUrl: string | null;
  linuxTarUrl: string | null;
}

interface DownloadClientProps {
  initialLocale: SiteLocale;
  localizedRoutePrefix?: boolean;
}

export function DownloadClient({
  initialLocale,
  localizedRoutePrefix = false,
}: DownloadClientProps) {
  const [locale, setLocale] = useState<SiteLocale>(initialLocale);
  const [detectedOs, setDetectedOs] = useState<"windows" | "linux">("windows");
  const [release, setRelease] = useState<LiveReleaseState>({
    checked: false,
    tag: null,
    winZipUrl: null,
    winInstallerUrl: null,
    linuxTarUrl: null,
  });

  useEffect(() => {
    const ua = navigator.userAgent.toLowerCase();
    if (ua.includes("linux") && !ua.includes("android")) {
      setDetectedOs("linux");
    } else {
      setDetectedOs("windows");
    }
  }, []);

  useEffect(() => {
    let active = true;
    const signalBase = siteConfig.signalingHttpUrl.replace(/\/+$/, "");
    if (signalBase) {
      fetch(`${signalBase}/healthz`).catch(() => {});
    }

    fetch(githubApiReleasesUrl(), {
      headers: { Accept: "application/vnd.github+json" },
    })
      .then(async (res) => {
        if (!res.ok) return null;
        return res.json();
      })
      .then((data) => {
        if (!active || !data || !Array.isArray(data.assets)) {
          if (active) {
            setRelease((prev) => ({ ...prev, checked: true }));
          }
          return;
        }
        const assets = data.assets as GithubReleaseAsset[];
        const findAsset = (pred: (name: string) => boolean) =>
          assets.find((a) => typeof a.name === "string" && pred(a.name.toLowerCase()))
            ?.browser_download_url ?? null;

        setRelease({
          checked: true,
          tag: typeof data.tag_name === "string" ? data.tag_name : null,
          winZipUrl: findAsset((n) => n.endsWith(".zip") && n.includes("win")),
          winInstallerUrl:
            findAsset((n) => n.endsWith(".msi")) ??
            findAsset((n) => n.endsWith(".exe") && (n.includes("setup") || n.includes("kairos"))),
          linuxTarUrl: findAsset((n) => n.endsWith(".tar.gz") && n.includes("linux")),
        });
      })
      .catch(() => {
        if (active) setRelease((prev) => ({ ...prev, checked: true }));
      });

    return () => {
      active = false;
    };
  }, []);

  const dict = useMemo(() => getDictionary(locale), [locale]);
  const dl = dict.downloadPage;
  const homeHref = withBasePath(locale === "en" ? "/" : `/${locale}/`);

  const winDownloadHref = release.winZipUrl ?? siteConfig.releasesUrl;
  const linuxDownloadHref = release.linuxTarUrl ?? siteConfig.releasesUrl;
  const launcherPrimaryHref =
    detectedOs === "linux"
      ? linuxDownloadHref
      : release.winInstallerUrl ?? winDownloadHref;
  const portablePrimaryHref =
    detectedOs === "linux" ? linuxDownloadHref : winDownloadHref;
  const hasAnyLiveBinary = Boolean(
    release.winZipUrl || release.winInstallerUrl || release.linuxTarUrl
  );
  const itchConfigured = isExternalUrlConfigured(siteConfig.itchUrl);

  return (
    <div className="min-h-screen bg-[#090A0C] text-[#F4F3EF]">
      <SiteHeader
        dict={dict}
        locale={locale}
        onLocaleChange={setLocale}
        localizedPrefix={localizedRoutePrefix}
        rightBadge={dl.badge}
      />

      <main className="mx-auto max-w-[1440px] border-x border-[#242832]">
        <section className="border-b border-[#242832] bg-[#111318] px-5 sm:px-10 py-14">
          <div className="flex flex-wrap items-center justify-between gap-4 mb-5">
            <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17]">
              {dl.badge}
            </p>
            <div className="inline-flex items-center gap-2 border border-[#242832] bg-[#090A0C] px-3 py-1.5 font-mono text-[11px] uppercase tracking-[0.14em]">
              <span className="text-[#8A919E]">{dl.detectedOsLabel}:</span>
              <button
                type="button"
                onClick={() => setDetectedOs("windows")}
                className={`px-2 py-0.5 cursor-pointer ${
                  detectedOs === "windows"
                    ? "bg-[#FF4F17] font-bold text-[#090A0C]"
                    : "text-[#8A919E] hover:text-[#F4F3EF]"
                }`}
              >
                {dl.windowsLabel}
              </button>
              <button
                type="button"
                onClick={() => setDetectedOs("linux")}
                className={`px-2 py-0.5 cursor-pointer ${
                  detectedOs === "linux"
                    ? "bg-[#FF4F17] font-bold text-[#090A0C]"
                    : "text-[#8A919E] hover:text-[#F4F3EF]"
                }`}
              >
                {dl.linuxLabel}
              </button>
            </div>
          </div>

          <h1 className="font-display text-[clamp(2.2rem,5vw,4.5rem)] uppercase leading-[0.94] text-[#F4F3EF] max-w-4xl">
            {dl.heading}
          </h1>
          <p className="mt-4 max-w-2xl text-sm sm:text-base text-[#8A919E]">{dl.sub}</p>

          {release.checked && (
            <div
              className={`mt-5 border px-4 py-3 font-mono text-xs ${
                hasAnyLiveBinary
                  ? "border-[#18D26E]/60 bg-[#18D26E]/10 text-[#18D26E]"
                  : "border-[#F59E0B]/50 bg-[#F59E0B]/10 text-[#F4F3EF]"
              }`}
            >
              {hasAnyLiveBinary
                ? `${dl.releaseReadyNote} ${release.tag ?? "v1.0.0"}`
                : dl.releasePendingNote}
            </div>
          )}

          <div className="mt-8 grid gap-6 lg:grid-cols-12">
            {/* Primary: KAIROS Launcher */}
            <div className="min-w-0 lg:col-span-7 border border-[#FF4F17] bg-[#090A0C] p-6 sm:p-8 flex flex-col justify-between">
              <div>
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <span className="border border-[#FF4F17] bg-[#FF4F17]/15 px-2.5 py-0.5 font-mono text-[10px] uppercase tracking-[0.18em] text-[#FF4F17]">
                    {dl.recommendedBadge}
                  </span>
                  <span className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#18D26E]">
                    WINDOWS · LINUX
                  </span>
                </div>
                <h2 className="mt-4 font-display text-3xl sm:text-4xl uppercase text-[#F4F3EF]">
                  {dl.launcherTitle}
                </h2>
                <p className="mt-3 text-sm leading-relaxed text-[#8A919E]">{dl.launcherBody}</p>
              </div>

              <div className="mt-6 flex flex-wrap gap-3">
                <a
                  href={launcherPrimaryHref}
                  target="_blank"
                  rel="noreferrer"
                  onClick={() =>
                    trackSiteEvent(
                      "download_click",
                      {
                        asset:
                          detectedOs === "linux"
                            ? "linux_tar"
                            : release.winInstallerUrl
                              ? "windows_installer"
                              : "windows_zip",
                        tag: release.tag || "latest",
                      },
                      locale,
                    )
                  }
                  className="kairos-wipe-btn kairos-chamfer border border-[#FF4F17] bg-[#FF4F17] px-6 py-3.5 font-mono text-xs font-bold uppercase tracking-[0.16em] text-[#090A0C] hover:text-[#090A0C]"
                  style={{ "--wipe-bg": "#F4F3EF" } as React.CSSProperties}
                >
                  {detectedOs === "linux"
                    ? dl.launcherCtaLinux
                    : release.winInstallerUrl
                      ? dl.installerCtaWin
                      : dl.launcherCtaWin}
                </a>
                {release.winInstallerUrl && release.winZipUrl && detectedOs === "windows" && (
                  <a
                    href={release.winZipUrl}
                    target="_blank"
                    rel="noreferrer"
                    onClick={() =>
                      trackSiteEvent(
                        "download_click",
                        { asset: "windows_zip", tag: release.tag || "latest" },
                        locale,
                      )
                    }
                    className="border border-[#242832] bg-[#111318] px-4 py-3.5 font-mono text-xs uppercase tracking-[0.14em] text-[#F4F3EF] hover:border-[#FF4F17]"
                  >
                    {dl.portableCtaWin}
                  </a>
                )}
                <a
                  href={detectedOs === "linux" ? winDownloadHref : linuxDownloadHref}
                  target="_blank"
                  rel="noreferrer"
                  onClick={() =>
                    trackSiteEvent(
                      "download_click",
                      {
                        asset: detectedOs === "linux" ? "windows_installer" : "linux_tar",
                        tag: release.tag || "latest",
                      },
                      locale,
                    )
                  }
                  className="border border-[#242832] bg-[#111318] px-4 py-3.5 font-mono text-xs uppercase tracking-[0.14em] text-[#F4F3EF] hover:border-[#FF4F17]"
                >
                  {detectedOs === "linux" ? dl.launcherCtaWin : dl.launcherCtaLinux}
                </a>
              </div>
            </div>

            {/* Secondary: Portable + GitHub Releases */}
            <div className="min-w-0 lg:col-span-5 border border-[#242832] bg-[#090A0C] p-6 sm:p-8 flex flex-col justify-between">
              <div>
                <p className="font-mono text-[10px] uppercase tracking-[0.18em] text-[#8A919E]">
                  {itchConfigured ? "GITHUB RELEASES + ITCH.IO MIRROR" : "GITHUB RELEASES"}
                </p>
                <h2 className="mt-3 font-display text-2xl sm:text-3xl uppercase text-[#F4F3EF]">
                  {dl.portableTitle}
                </h2>
                <p className="mt-3 text-sm leading-relaxed text-[#8A919E]">{dl.portableBody}</p>
              </div>

              <div className="mt-6 space-y-2.5">
                <a
                  href={portablePrimaryHref}
                  target="_blank"
                  rel="noreferrer"
                  onClick={() =>
                    trackSiteEvent(
                      "download_click",
                      {
                        asset: detectedOs === "linux" ? "linux_tar" : "windows_zip",
                        tag: release.tag || "latest",
                      },
                      locale,
                    )
                  }
                  className="block w-full border border-[#242832] bg-[#111318] px-4 py-3 text-center font-mono text-xs uppercase tracking-[0.14em] text-[#F4F3EF] hover:border-[#FF4F17] hover:text-[#FF4F17]"
                >
                  {detectedOs === "linux" ? dl.portableCtaLinux : dl.portableCtaWin}
                </a>
                <div className={itchConfigured ? "grid grid-cols-2 gap-2.5" : "grid grid-cols-1"}>
                  {itchConfigured && (
                    <a
                      href={siteConfig.itchUrl}
                      target="_blank"
                      rel="noreferrer"
                      className="border border-[#242832] bg-[#111318] px-3 py-2.5 text-center font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E] hover:border-[#FF4F17] hover:text-[#F4F3EF]"
                    >
                      {dl.itchCta}
                    </a>
                  )}
                  <a
                    href={siteConfig.releasesUrl}
                    target="_blank"
                    rel="noreferrer"
                    className="border border-[#242832] bg-[#111318] px-3 py-2.5 text-center font-mono text-[11px] uppercase tracking-[0.14em] text-[#8A919E] hover:border-[#FF4F17] hover:text-[#F4F3EF]"
                  >
                    {dl.releasesCta}
                  </a>
                </div>
              </div>
            </div>
          </div>

          <div className="mt-8 border border-[#242832] bg-[#090A0C] p-4 sm:p-5">
            <div className="flex flex-wrap items-center justify-between gap-2 pb-3 mb-4 border-b border-[#242832]">
              <span className="font-mono text-[11px] uppercase tracking-[0.18em] text-[#FF4F17]">
                {dict.mediaShowcase.downloadPreviewTag}
              </span>
              <span className="font-mono text-[10px] uppercase tracking-[0.16em] text-[#8A919E]">
                {dict.mediaShowcase.reelBadge}
              </span>
            </div>
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <div className="border border-[#242832] bg-[#111318] overflow-hidden">
                <div className="aspect-video w-full overflow-hidden">
                  <img
                    src={withBasePath("/media/gameplay-reel.webp")}
                    alt={dict.mediaShowcase.reelTitle}
                    className="h-full w-full object-cover"
                  />
                </div>
              </div>
              {dict.mediaShowcase.gallery
                .filter((g) => g.id === "sky-platform" || g.id === "character-select")
                .map((shot) => (
                  <div key={shot.id} className="border border-[#242832] bg-[#111318] overflow-hidden">
                    <div className="aspect-video w-full overflow-hidden">
                      <img
                        src={withBasePath(shot.src)}
                        alt={shot.alt}
                        loading="lazy"
                        className="h-full w-full object-cover"
                      />
                    </div>
                  </div>
                ))}
            </div>
          </div>
        </section>

        {/* 3-Step Guide */}
        <section className="border-b border-[#242832] px-5 sm:px-10 py-12">
          <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17] mb-6">
            {dl.stepsTitle}
          </p>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
            {dl.steps.map((s) => (
              <div key={s.num} className="min-w-0 border border-[#242832] bg-[#111318] p-6">
                <span className="font-mono text-xs font-bold tracking-[0.2em] text-[#FF4F17]">
                  {s.num}
                </span>
                <h3 className="mt-2 font-display text-2xl uppercase text-[#F4F3EF]">{s.title}</h3>
                <p className="mt-2 text-sm leading-relaxed text-[#8A919E]">{s.body}</p>
              </div>
            ))}
          </div>
        </section>

        {/* Minimum Specs + Windows SmartScreen Notice */}
        <section className="grid lg:grid-cols-12 border-b border-[#242832]">
          <div className="lg:col-span-6 border-b lg:border-b-0 lg:border-r border-[#242832] px-5 sm:px-10 py-10">
            <p className="font-mono text-[11px] uppercase tracking-[0.2em] text-[#FF4F17] mb-5">
              {dl.specsTitle}
            </p>
            <div className="border border-[#242832] bg-[#111318] divide-y divide-[#242832]">
              {dl.specs.map((sp) => (
                <div key={sp.label} className="flex flex-col sm:flex-row sm:justify-between gap-1 px-4 py-3 font-mono text-xs">
                  <span className="text-[#8A919E] uppercase">{sp.label}</span>
                  <span className="text-[#F4F3EF]">{sp.value}</span>
                </div>
              ))}
            </div>
          </div>

          <div className="lg:col-span-6 px-5 sm:px-10 py-10 bg-[#111318]">
            <div className="flex items-center gap-2 font-mono text-[11px] uppercase tracking-[0.18em] text-[#F59E0B]">
              <span className="inline-block h-2 w-2 bg-[#F59E0B]" />
              <span>WINDOWS DEFENDER SMARTSCREEN</span>
            </div>
            <h3 className="mt-3 font-display text-2xl sm:text-3xl uppercase text-[#F4F3EF]">
              {dl.smartScreenTitle}
            </h3>
            <p className="mt-3 text-sm leading-relaxed text-[#8A919E]">{dl.smartScreenBody}</p>
            <div className="mt-6">
              <a
                href={homeHref}
                className="font-mono text-xs uppercase tracking-[0.16em] text-[#FF4F17] hover:text-[#F4F3EF]"
              >
                ← {dl.backHome}
              </a>
            </div>
          </div>
        </section>
      </main>

      <SiteFooter dict={dict} locale={locale} localizedPrefix={localizedRoutePrefix} />
    </div>
  );
}
