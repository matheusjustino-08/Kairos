import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const distDir = path.resolve(__dirname, "..", "dist");
const port = Number(process.env.PORT || 4173);

const MIME_TYPES = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".svg": "image/svg+xml",
  ".json": "application/json; charset=utf-8",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".webp": "image/webp",
  ".gif": "image/gif",
  ".webm": "video/webm",
  ".mp4": "video/mp4",
  ".txt": "text/plain; charset=utf-8",
};

function sendError(res, statusCode, message) {
  res.writeHead(statusCode, { "Content-Type": "text/plain; charset=utf-8" });
  res.end(message);
}

const server = http.createServer((req, res) => {
  const reqUrl = new URL(req.url || "/", `http://localhost:${port}`);
  let decodedPath;
  try {
    decodedPath = decodeURIComponent(reqUrl.pathname);
  } catch {
    sendError(res, 400, "Bad Request");
    return;
  }

  const relativePath = decodedPath.replace(/^\/+/, "");
  const resolvedPath = path.resolve(distDir, relativePath);

  if (resolvedPath !== distDir && !resolvedPath.startsWith(distDir + path.sep)) {
    sendError(res, 403, "Forbidden");
    return;
  }

  let targetPath = resolvedPath;
  if (fs.existsSync(targetPath) && fs.statSync(targetPath).isDirectory()) {
    if (!reqUrl.pathname.endsWith("/")) {
      res.writeHead(301, { Location: `${reqUrl.pathname}/${reqUrl.search}` });
      res.end();
      return;
    }
    targetPath = path.join(targetPath, "index.html");
  }

  if (!fs.existsSync(targetPath) || !fs.statSync(targetPath).isFile()) {
    sendError(res, 404, "Not Found");
    return;
  }

  const ext = path.extname(targetPath).toLowerCase();
  const contentType = MIME_TYPES[ext] || "application/octet-stream";

  res.writeHead(200, { "Content-Type": contentType });
  fs.createReadStream(targetPath).pipe(res);
});

server.listen(port, () => {
  console.log(`KAIROS static site serving ${distDir} at http://localhost:${port}/`);
});
