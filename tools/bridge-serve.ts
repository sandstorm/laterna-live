// Serves an exported cables patch (a folder with index.html) with bridge/native-bridge.js injected, so its
// sidebar / variables drive a running `cables-native play --control`.
//
//   node tools/bridge-serve.ts <export dir> [--port 8090] [--native ws://127.0.0.1:9123] [--mode sidebar|vars|all] [--pause]
//
// --pause stops the page's own rendering after load (the native player renders; the page is only the UI).
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";
import { parseArgs } from "node:util";

const { values: args, positionals } = parseArgs({
  allowPositionals: true,
  options: { port: { type: "string", default: "8090" }, native: { type: "string" }, mode: { type: "string" }, pause: { type: "boolean", default: false } },
});
const root = resolve(positionals[0] ?? "");
if (!positionals[0] || !(await stat(join(root, "index.html")).catch(() => null))) {
  console.error("usage: node tools/bridge-serve.ts <export dir with index.html> [--port 8090] [--native ws://127.0.0.1:9123] [--mode sidebar|vars|all] [--pause]");
  process.exit(1);
}
const bridgeJs = join(import.meta.dirname, "..", "bridge", "native-bridge.js");
const MIME: Record<string, string> = {
  ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json", ".css": "text/css",
  ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".webp": "image/webp", ".svg": "image/svg+xml",
  ".glb": "model/gltf-binary", ".wasm": "application/wasm", ".mp3": "audio/mpeg", ".mp4": "video/mp4",
  ".ttf": "font/ttf", ".otf": "font/otf", ".woff": "font/woff", ".woff2": "font/woff2",
};

const query = new URLSearchParams();
if (args.native) query.set("nativeBridge", args.native);
if (args.mode) query.set("nativeBridgeMode", args.mode);
if (args.pause) query.set("nativeBridgePause", "");

createServer(async (req, res) => {
  const path = decodeURIComponent(new URL(req.url ?? "/", "http://x").pathname);
  const headers = { "Cache-Control": "no-store" };
  if (path === "/__native-bridge.js") {
    res.writeHead(200, { ...headers, "Content-Type": "text/javascript" }).end(await readFile(bridgeJs));
    return;
  }
  const file = normalize(join(root, path === "/" ? "index.html" : path));
  if (!file.startsWith(root) || !(await stat(file).catch(() => null))?.isFile()) {
    res.writeHead(404).end("not found");
    return;
  }
  let body: Buffer | string = await readFile(file);
  if (file === join(root, "index.html")) {
    // after the page's own scripts, so CABLES.Port exists when the bridge loads
    const tag = `<script src="/__native-bridge.js"></script>`;
    const html = body.toString("utf8");
    body = html.includes("</body>") ? html.replace("</body>", `${tag}\n</body>`) : html + tag;
  }
  res.writeHead(200, { ...headers, "Content-Type": MIME[extname(file).toLowerCase()] ?? "application/octet-stream" }).end(body);
}).listen(Number(args.port), "127.0.0.1", () => {
  const q = query.toString();
  console.log(`control page: http://127.0.0.1:${args.port}/${q ? "?" + q : ""}`);
  console.log(`start the player with: mise r player:play -- --patch <patch.json> --control`);
});
