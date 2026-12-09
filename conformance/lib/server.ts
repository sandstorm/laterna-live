// Static file server with URL-prefix mounts.
//
// Shader sources (.frag/.vert/.glsl/.wgsl) requested by an ES module import are served as
// `export default "<source>"`, which is what webpack's raw-loader does in the real cables
// build. That is what lets the current cables runtime run straight from its git checkout.
import { createServer, type Server } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";

export type Mount = { prefix: string; dir: string };

const SHADER_EXT = new Set([".frag", ".vert", ".glsl", ".wgsl"]);
const MIME: Record<string, string> = {
  ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".json": "application/json",
  ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".svg": "image/svg+xml", ".glb": "model/gltf-binary",
  ".wasm": "application/wasm", ".mp3": "audio/mpeg", ".mp4": "video/mp4", ".css": "text/css",
};

export class StaticServer {
  #server: Server;
  readonly mounts: Mount[];
  port = 0;

  constructor(mounts: Mount[]) {
    // Longest prefix wins, so a more specific mount can override part of a broader one.
    this.mounts = [...mounts].sort((a, b) => b.prefix.length - a.prefix.length);
    this.#server = createServer(async (req, res) => {
      const path = decodeURIComponent(new URL(req.url ?? "/", "http://x").pathname);
      const file = this.#resolve(path);
      const isFile = file && (await stat(file).catch(() => null))?.isFile();
      if (!file || !isFile) {
        res.writeHead(404).end("not found");
        return;
      }
      const ext = extname(file);
      const headers = { "Cache-Control": "no-store", "Access-Control-Allow-Origin": "*" };
      if (SHADER_EXT.has(ext) && req.headers["sec-fetch-dest"] === "script") {
        const src = await readFile(file, "utf8");
        res.writeHead(200, { ...headers, "Content-Type": "text/javascript" }).end(`export default ${JSON.stringify(src)};\n`);
        return;
      }
      res.writeHead(200, { ...headers, "Content-Type": MIME[ext] ?? "application/octet-stream" }).end(await readFile(file));
    });
  }

  #resolve(path: string): string | null {
    for (const { prefix, dir } of this.mounts) {
      if (path === prefix || path.startsWith(prefix.endsWith("/") ? prefix : prefix + "/")) {
        const root = resolve(dir);
        const full = normalize(join(root, path.slice(prefix.length)));
        if (full.startsWith(root)) return full;
      }
    }
    return null;
  }

  async start(): Promise<string> {
    await new Promise<void>((ok) => this.#server.listen(0, "127.0.0.1", ok));
    this.port = (this.#server.address() as { port: number }).port;
    return this.base;
  }

  get base(): string {
    return `http://127.0.0.1:${this.port}`;
  }

  stop(): Promise<void> {
    this.#server.closeAllConnections();
    return new Promise((ok) => this.#server.close(() => ok()));
  }
}
