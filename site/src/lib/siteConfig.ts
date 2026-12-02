import rawConfig from "../../site.config.json";

export interface SiteConfigData {
  project: string;
  githubUrl: string;
  releasesUrl: string;
  windowsDownloadUrl: string;
  linuxDownloadUrl: string;
  issuesUrl: string;
  deployGuideUrl: string;
}

export const siteConfig: SiteConfigData = rawConfig;
