import type { Metadata } from "next";
import { Suspense } from "react";
import localFont from "next/font/local";
import { InsightsTracker } from "@/components/InsightsTracker";
import { SmoothScrollProvider } from "@/components/SmoothScrollProvider";
import { withBasePath } from "@/lib/basePath";
import { getSiteBaseUrl } from "@/lib/siteConfig";
import { en } from "@/locales/en";
import "./globals.css";

const displayFont = localFont({
  src: [
    { path: "../../public/fonts/BigShouldersDisplay-ExtraBold.ttf", weight: "800", style: "normal" },
    { path: "../../public/fonts/BigShouldersDisplay-Black.ttf", weight: "900", style: "normal" },
  ],
  variable: "--font-display",
  display: "swap",
});

const sansFont = localFont({
  src: [
    { path: "../../public/fonts/ChakraPetch-Medium.ttf", weight: "500", style: "normal" },
    { path: "../../public/fonts/ChakraPetch-SemiBold.ttf", weight: "600", style: "normal" },
  ],
  variable: "--font-sans",
  display: "swap",
});

const monoFont = localFont({
  src: [
    { path: "../../public/fonts/JetBrainsMono-Medium.ttf", weight: "500", style: "normal" },
    { path: "../../public/fonts/JetBrainsMono-Bold.ttf", weight: "700", style: "normal" },
  ],
  variable: "--font-mono",
  display: "swap",
});

const siteBaseUrl = getSiteBaseUrl();
const ogCoverPath = withBasePath("/og-cover.png");
const ogCoverUrl = `${siteBaseUrl}${ogCoverPath}`;

export const metadata: Metadata = {
  metadataBase: new URL(siteBaseUrl),
  title: en.meta.title,
  description: en.meta.description,
  alternates: {
    canonical: withBasePath("/"),
  },
  icons: {
    icon: [
      { url: withBasePath("/favicon.svg"), type: "image/svg+xml" },
      { url: withBasePath("/favicon.ico"), sizes: "48x48" },
      { url: withBasePath("/icon-192.png"), sizes: "192x192", type: "image/png" },
    ],
    apple: [{ url: withBasePath("/apple-touch-icon.png"), sizes: "180x180", type: "image/png" }],
  },
  manifest: withBasePath("/site.webmanifest"),
  openGraph: {
    type: "website",
    siteName: "KAIROS",
    title: en.meta.title,
    description: en.meta.description,
    url: `${siteBaseUrl}${withBasePath("/")}`,
    images: [
      {
        url: ogCoverUrl,
        width: 1200,
        height: 630,
        alt: "KAIROS — Open 3D Fighting Arena",
      },
    ],
  },
  twitter: {
    card: "summary_large_image",
    title: en.meta.title,
    description: en.meta.description,
    images: [ogCoverUrl],
  },
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html
      lang="en"
      className={`dark ${displayFont.variable} ${sansFont.variable} ${monoFont.variable}`}
    >
      <body className="min-h-screen bg-[#090A0C] text-[#F4F3EF] font-sans antialiased">
        <Suspense fallback={null}>
          <InsightsTracker />
        </Suspense>
        <SmoothScrollProvider>{children}</SmoothScrollProvider>
      </body>
    </html>
  );
}
