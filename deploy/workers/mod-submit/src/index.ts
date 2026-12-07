export interface Env {
  MODS_BUCKET: R2Bucket;
  ALLOWED_ORIGIN?: string;
}

interface ModSubmitBody {
  id?: string;
  name?: string;
  category?: string;
  version?: string;
  blake3?: string;
  url?: string;
  notes?: string;
}

interface ReportBody {
  modId?: string;
  reason?: string;
  contact?: string;
}

const BLAKE3_RE = /^[a-fA-F0-9]{64}$/;
const SEMVER_RE = /^\d+\.\d+\.\d+$/;
const ALLOWED_CATEGORIES = new Set([
  "fighter",
  "arena",
  "visual",
  "bgm",
  "sfx_vfx",
  "logic",
  "modpack",
]);

function corsHeaders(env: Env): Record<string, string> {
  return {
    "Access-Control-Allow-Origin": env.ALLOWED_ORIGIN || "*",
    "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
    "Access-Control-Allow-Headers": "Content-Type",
    "Content-Type": "application/json; charset=utf-8",
  };
}

function jsonResponse(env: Env, body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: corsHeaders(env),
  });
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    if (request.method === "OPTIONS") {
      return new Response(null, { status: 204, headers: corsHeaders(env) });
    }

    const url = new URL(request.url);

    if (request.method === "GET" && (url.pathname === "/" || url.pathname === "/health")) {
      return jsonResponse(env, { ok: true, service: "kairos-mod-submit" });
    }

    if (request.method === "POST" && url.pathname === "/report") {
      let body: ReportBody;
      try {
        body = (await request.json()) as ReportBody;
      } catch {
        return jsonResponse(env, { error: "invalid JSON body" }, 400);
      }

      const modId = (body.modId || "").trim().slice(0, 64);
      const reason = (body.reason || "").trim().slice(0, 2000);
      const contact = (body.contact || "").trim().slice(0, 200);
      if (!modId || !reason || !contact) {
        return jsonResponse(env, { error: "modId, reason, and contact are required" }, 400);
      }

      const safeModId = modId.replace(/[^a-zA-Z0-9_-]/g, "_");
      const key = `reports/${safeModId}-${Date.now()}.json`;
      await env.MODS_BUCKET.put(
        key,
        JSON.stringify({ modId, reason, contact, createdAt: new Date().toISOString() }, null, 2),
        { httpMetadata: { contentType: "application/json" } }
      );
      return jsonResponse(env, { ok: true, reportKey: key }, 201);
    }

    if (request.method === "POST" && (url.pathname === "/" || url.pathname === "/submit")) {
      let body: ModSubmitBody;
      try {
        body = (await request.json()) as ModSubmitBody;
      } catch {
        return jsonResponse(env, { error: "invalid JSON body" }, 400);
      }

      const name = (body.name || "").trim();
      const category = (body.category || "").trim();
      const version = (body.version || "").trim();
      const blake3 = (body.blake3 || "").trim().toLowerCase();
      const pkgUrl = (body.url || "").trim();
      const notes = (body.notes || "").trim().slice(0, 2000);

      if (!name || name.length > 64) {
        return jsonResponse(env, { error: "invalid mod name" }, 400);
      }
      if (!ALLOWED_CATEGORIES.has(category)) {
        return jsonResponse(env, { error: "invalid mod category" }, 400);
      }
      if (!SEMVER_RE.test(version)) {
        return jsonResponse(env, { error: "version must follow X.Y.Z semver" }, 400);
      }
      if (!BLAKE3_RE.test(blake3)) {
        return jsonResponse(env, { error: "blake3 must be a 64-char hex digest" }, 400);
      }
      if (!pkgUrl.startsWith("https://")) {
        return jsonResponse(env, { error: "package url must use https://" }, 400);
      }

      const slug = (body.id || name)
        .toLowerCase()
        .replace(/[^a-z0-9_-]/g, "_")
        .slice(0, 48);
      const r2Key = `submissions/${slug}-${version}-${Date.now()}.json`;

      await env.MODS_BUCKET.put(
        r2Key,
        JSON.stringify(
          {
            id: slug,
            name,
            category,
            version,
            blake3,
            url: pkgUrl,
            notes,
            status: "pending_review",
            createdAt: new Date().toISOString(),
          },
          null,
          2
        ),
        { httpMetadata: { contentType: "application/json" } }
      );

      return jsonResponse(env, { ok: true, id: slug, r2Key }, 201);
    }

    return jsonResponse(env, { error: "not found" }, 404);
  },
};
