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
