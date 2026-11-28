# KAIROS Devlog Authoring Guide

To publish a new devlog entry:

1. Create `<YYYY-MM-DD>-<slug>.en.md` in `site/content/devlog/`.
2. Optionally create localized variants `<YYYY-MM-DD>-<slug>.pt-BR.md` and `<YYYY-MM-DD>-<slug>.es.md`.
   - If a translation is omitted, the static builder falls back to the `.en.md` post automatically.
3. Put GIFs, `.webm`/`.mp4` clips, or diagrams inside `site/src/media/` and reference them in frontmatter (`media: media/clip.mp4`) or inline Markdown (`![alt](media/demo.gif)`).
4. Run `npm run check` inside `site/` to verify all locales and rebuild `site/dist/`.

Frontmatter example:

```yaml
---
title: Phase 1 — Vertical Slice & 4-Frame Rollback SyncTest
date: 2026-11-28
phase: PHASE 1
media: media/phase1-wireframe.svg
media_alt: Wireframe 3D fighter capsules and orbital sidestep axis
summary: Fixed-point I48F16 math, TOML base mod loading, 60Hz sidestep combat, and 1,200-frame GGRS verification.
---
```
