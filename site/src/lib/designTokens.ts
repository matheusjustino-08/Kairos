import rawTokens from "../../../design/tokens.json";

export const designTokens = rawTokens;

export function applyDesignTokenVars(root: HTMLElement): void {
  const { palette, geometry, motion } = designTokens;
  root.style.setProperty("--kairos-bg", palette.bgVoid.hex);
  root.style.setProperty("--kairos-surface", palette.bgPanel.hex);
  root.style.setProperty("--kairos-elevated", palette.bgElevated.hex);
  root.style.setProperty("--kairos-hairline", palette.hairline.hex);
  root.style.setProperty("--kairos-bone", palette.textPrimary.hex);
  root.style.setProperty("--kairos-muted", palette.textMuted.hex);
  root.style.setProperty("--kairos-accent", palette.signalAccent.hex);
  root.style.setProperty("--kairos-ok", palette.statusOk.hex);
  root.style.setProperty("--kairos-warn", palette.statusWarn.hex);
  root.style.setProperty("--kairos-danger", palette.statusDanger.hex);
  root.style.setProperty("--kairos-ease", motion.easeCss);
  root.style.setProperty("--kairos-chamfer-md", `${geometry.chamferMdPx}px`);
  root.style.setProperty("--kairos-chamfer-lg", `${geometry.chamferLgPx}px`);
}
