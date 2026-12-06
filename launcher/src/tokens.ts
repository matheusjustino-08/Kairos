import rawTokens from "../../design/tokens.json";

export const designTokens = rawTokens;

export function applyLauncherDesignTokens(): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  const { palette, typography, geometry, motion } = designTokens;
  root.style.setProperty("--bg", palette.bgVoid.hex);
  root.style.setProperty("--panel", palette.bgPanel.hex);
  root.style.setProperty("--elevated", palette.bgElevated.hex);
  root.style.setProperty("--hairline", palette.hairline.hex);
  root.style.setProperty("--bone", palette.textPrimary.hex);
  root.style.setProperty("--muted", palette.textMuted.hex);
  root.style.setProperty("--accent", palette.signalAccent.hex);
  root.style.setProperty("--ok", palette.statusOk.hex);
  root.style.setProperty("--warn", palette.statusWarn.hex);
  root.style.setProperty("--danger", palette.statusDanger.hex);
  root.style.setProperty("--ease", motion.easeCss);
  root.style.setProperty("--rail-width", `${geometry.railWidthPx}px`);
  root.style.setProperty("--font-display", `"${typography.display}", ui-sans-serif, sans-serif`);
  root.style.setProperty("--font-sans", `"${typography.body}", ui-sans-serif, system-ui, sans-serif`);
  root.style.setProperty("--font-mono", `"${typography.mono}", ui-monospace, monospace`);
}
