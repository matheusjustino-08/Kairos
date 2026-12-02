import type { Metadata } from "next";
import localFont from "next/font/local";
import { SmoothScrollProvider } from "@/components/SmoothScrollProvider";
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

export const metadata: Metadata = {
  title: en.meta.title,
  description: en.meta.description,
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
        <SmoothScrollProvider>{children}</SmoothScrollProvider>
      </body>
    </html>
  );
}
