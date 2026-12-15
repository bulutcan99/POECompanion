// Projeyi http://localhost:5174 adresinde statik servis eder (yalnizca onizleme icin).
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(fileURLToPath(new URL("../..", import.meta.url)));
const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".mjs": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".json": "application/json", ".png": "image/png", ".svg": "image/svg+xml" };
createServer(async (req, res) => {
  let p = decodeURIComponent(new URL(req.url, "http://x").pathname);
  if (p === "/") return res.writeHead(302, { location: "/tools/ui-preview/index.html" + new URL(req.url, "http://x").search }).end();
  if (p === "/tools/ui-preview/index.html") {
    // the real page with the mock backend in front of the app scripts, so there is no copy to keep in sync
    const html = (await readFile(join(root, "ui/index.html"), "utf8"))
      .replace('href="style.css"', 'href="/ui/style.css"')
      .replace('<script src="i18n.js"></script>', '<script src="fixture.js"></script>\n  <script src="mock.js"></script>\n  <script src="/ui/i18n.js"></script>')
      .replace('<script src="app.js"></script>', '<script src="/ui/app.js"></script>');
    return res.writeHead(200, { "content-type": types[".html"], "cache-control": "no-store" }).end(html);
  }
  const file = normalize(join(root, p));
  if (!file.startsWith(root + sep)) return res.writeHead(403).end();
  try {
    const body = await readFile(file);
    res.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream", "cache-control": "no-store" }).end(body);
  } catch {
    res.writeHead(404).end("not found");
  }
}).listen(5174, "127.0.0.1", () => console.log("http://localhost:5174"));
