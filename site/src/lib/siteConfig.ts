import rawConfig from "../../site.config.json";

export interface SiteConfigData {
  project: string;
  githubUrl: string;
  releasesUrl: string;
  issuesUrl: string;
  deployGuideUrl: string;
}

export const siteConfig: SiteConfigData = rawConfig;
