import rawConfig from "../../site.config.json";

export interface SiteConfigData {
  project: string;
  githubUrl: string;
  donations: {
    infraGoal: {
      currentUsd: number;
      targetUsd: number;
      currentBrl: number;
      targetBrl: number;
    };
    pix: {
      key: string;
      beneficiary: string;
    };
    apoiase: {
      url: string;
      handle: string;
    };
    kofi: {
      url: string;
      handle: string;
    };
    githubSponsors: {
      url: string;
      handle: string;
    };
  };
}

export const siteConfig: SiteConfigData = rawConfig;
