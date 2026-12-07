import rawConfig from "../../site.config.json";

export interface SiteConfigData {
  project: string;
  githubUrl: string;
  releasesUrl: string;
  windowsDownloadUrl: string;
  linuxDownloadUrl: string;
  launcherWindowsUrl: string;
  launcherLinuxUrl: string;
  itchUrl: string;
  kofiUrl: string;
  githubSponsorsUrl: string;
  discordUrl: string;
  signalingHttpUrl: string;
  issuesUrl: string;
  deployGuideUrl: string;
}

export const siteConfig: SiteConfigData = {
  ...rawConfig,
  discordUrl: process.env.NEXT_PUBLIC_KAIROS_DISCORD_URL || rawConfig.discordUrl,
  itchUrl: process.env.NEXT_PUBLIC_KAIROS_ITCH_URL || rawConfig.itchUrl,
  kofiUrl: process.env.NEXT_PUBLIC_KAIROS_KOFI_URL || rawConfig.kofiUrl,
  githubSponsorsUrl:
    process.env.NEXT_PUBLIC_KAIROS_SPONSORS_URL || rawConfig.githubSponsorsUrl,
  signalingHttpUrl:
    process.env.NEXT_PUBLIC_SIGNALING_HTTP_URL || rawConfig.signalingHttpUrl,
};

export function isExternalUrlConfigured(url: string | undefined | null): boolean {
  const trimmed = (url || "").trim();
  return /^https?:\/\/.+/i.test(trimmed);
}

export function getSiteBaseUrl(): string {
  const raw = (process.env.NEXT_PUBLIC_SITE_URL || "https://matheusjustino-08.github.io")
    .trim()
    .replace(/\/+$/, "");
  return /^https?:\/\//i.test(raw) ? raw : `https://${raw}`;
}

export function githubApiReleasesUrl(): string {
  const match = siteConfig.githubUrl
    .trim()
    .match(/^https?:\/\/github\.com\/([^/]+)\/([^/#?]+)/i);
  if (match && match[1] && match[2]) {
    const owner = match[1];
    const repo = match[2].replace(/\.git$/i, "");
    return `https://api.github.com/repos/${owner}/${repo}/releases/latest`;
  }
  return "https://api.github.com/repos/matheusjustino-08/Kairos/releases/latest";
}
