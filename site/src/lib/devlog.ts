import fs from "node:fs";
import path from "node:path";
import type { DevlogPost, SiteLocale } from "@/locales/types";
import { SUPPORTED_LOCALES } from "@/locales/types";

const DEVLOG_DIR = path.join(process.cwd(), "content", "devlog");

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function renderInline(line: string): string {
  let out = escapeHtml(line);
  out = out.replace(/`([^`]+)`/g, '<code class="px-1.5 py-0.5 bg-[#161A22] border border-[#2A303C] text-[#F3F1EC] font-mono text-[0.88em]">$1</code>');
  out = out.replace(/\*\*([^*]+)\*\*/g, '<strong class="text-[#F3F1EC] font-semibold">$1</strong>');
  out = out.replace(/\*([^*]+)\*/g, '<em class="text-[#CBD2DF]">$1</em>');
  return out;
}

function renderMarkdown(md: string): { html: string; wordCount: number } {
  const lines = md.replace(/\r\n/g, "\n").split("\n");
  const blocks: string[] = [];
  let inList = false;
  let inCode = false;
  let codeLines: string[] = [];

  const closeList = () => {
    if (inList) {
      blocks.push("</ul>");
      inList = false;
    }
  };

  for (const raw of lines) {
    const line = raw;
    if (line.trim().startsWith("```")) {
      closeList();
      if (!inCode) {
        inCode = true;
        codeLines = [];
      } else {
        blocks.push(
          `<pre class="my-4 p-4 bg-[#07080B] border border-[#22262E] font-mono text-xs leading-relaxed text-[#D8DEE9] overflow-x-auto"><code>${escapeHtml(codeLines.join("\n"))}</code></pre>`,
        );
        inCode = false;
      }
      continue;
    }
    if (inCode) {
      codeLines.push(line);
      continue;
    }

    const trimmed = line.trim();
    if (!trimmed) {
      closeList();
      continue;
    }

    if (trimmed.startsWith("### ")) {
      closeList();
      blocks.push(
        `<h4 class="mt-6 mb-2 font-mono text-xs uppercase tracking-[0.14em] text-[#FF3B1D]">${renderInline(trimmed.slice(4))}</h4>`,
      );
    } else if (trimmed.startsWith("## ")) {
      closeList();
      blocks.push(
        `<h3 class="mt-6 mb-2 text-lg font-semibold text-[#F3F1EC]">${renderInline(trimmed.slice(3))}</h3>`,
      );
    } else if (trimmed.startsWith("- ")) {
      if (!inList) {
        blocks.push('<ul class="my-3 space-y-2 border-l border-[#22262E] pl-4">');
        inList = true;
      }
      blocks.push(
        `<li class="text-sm leading-relaxed text-[#AEB6C4]">${renderInline(trimmed.slice(2))}</li>`,
      );
    } else {
      closeList();
      blocks.push(`<p class="my-3 text-sm leading-relaxed text-[#AEB6C4]">${renderInline(trimmed)}</p>`);
    }
  }
  closeList();

  const words = md
    .trim()
    .split(/\s+/)
    .filter((w) => w.length > 0).length;

  return { html: blocks.join("\n"), wordCount: words };
}

function parseFrontmatter(raw: string): { meta: Record<string, string>; body: string } {
  const normalized = raw.replace(/\r\n/g, "\n");
  if (!normalized.startsWith("---\n")) {
    return { meta: {}, body: normalized };
  }
  const end = normalized.indexOf("\n---\n", 4);
  if (end === -1) {
    return { meta: {}, body: normalized };
  }
  const header = normalized.slice(4, end);
  const body = normalized.slice(end + 5);
  const meta: Record<string, string> = {};
  for (const line of header.split("\n")) {
    const colon = line.indexOf(":");
    if (colon === -1) continue;
    const key = line.slice(0, colon).trim();
    const val = line.slice(colon + 1).trim();
    meta[key] = val;
  }
  return { meta, body };
}

function inferLocaleFromFilename(filename: string): SiteLocale | null {
  for (const loc of SUPPORTED_LOCALES) {
    if (filename.endsWith(`.${loc}.md`)) {
      return loc;
    }
  }
  return null;
}

export function loadAllDevlogs(): Record<SiteLocale, DevlogPost[]> {
  const grouped: Record<SiteLocale, DevlogPost[]> = {
    en: [],
    "pt-BR": [],
    es: [],
  };

  if (!fs.existsSync(DEVLOG_DIR)) {
    return grouped;
  }

  const files = fs
    .readdirSync(DEVLOG_DIR)
    .filter((f) => f.endsWith(".md") && f.toLowerCase() !== "readme.md")
    .sort()
    .reverse();

  for (const file of files) {
    const raw = fs.readFileSync(path.join(DEVLOG_DIR, file), "utf8");
    const { meta, body } = parseFrontmatter(raw);
    const metaLocale = meta.locale as SiteLocale | undefined;
    const locale =
      metaLocale && SUPPORTED_LOCALES.includes(metaLocale)
        ? metaLocale
        : inferLocaleFromFilename(file);
    if (!locale) continue;

    const { html, wordCount } = renderMarkdown(body);
    grouped[locale].push({
      slug: file.replace(/\.md$/, ""),
      title: meta.title || file,
      date: meta.date || "2026-11-28",
      phase: meta.phase || "KAIROS",
      locale,
      summary: meta.summary || "",
      media: meta.media,
      mediaAlt: meta.mediaAlt || meta.media_alt,
      html,
      wordCount,
    });
  }

  return grouped;
}
