"use client";

import { useEffect, useRef } from "react";
import { usePathname } from "next/navigation";
import { inferLocaleFromPath, trackSiteEvent } from "@/lib/insights";

export function InsightsTracker() {
  const pathname = usePathname();
  const lastTrackedPath = useRef<string | null>(null);

  useEffect(() => {
    const cleanPath = (pathname || "/").trim() || "/";
    if (lastTrackedPath.current === cleanPath) return;
    lastTrackedPath.current = cleanPath;

    // Avoid counting internal inspection loops on the insights dashboard as extra traffic unless initial load
    trackSiteEvent(
      "page_view",
      {
        path: cleanPath,
        referrer_host:
          typeof document !== "undefined" && document.referrer
            ? (() => {
                try {
                  return new URL(document.referrer).hostname;
                } catch {
                  return "";
                }
              })()
            : "",
      },
      inferLocaleFromPath(cleanPath),
    );
  }, [pathname]);

  return null;
}
