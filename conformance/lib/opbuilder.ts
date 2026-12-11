// Builds runnable op code from the cables git checkout, in the same shape the cables build
// produces for exports (cables_dev/shared/builder/src/build_util.js, getOpFullCode).
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";

export type OpMeta = { id?: string; dependencies?: { type: string; src: string }[]; coreLibs?: string[] };

export class OpSource {
  readonly cablesSrc: string;
  #dirs = new Map<string, string>();
  /** Old op versions that are no longer in the checkout: conformance/legacy-ops/<name>.js */
  #legacy = new Map<string, string>();

  constructor(cablesSrc: string) {
    this.cablesSrc = cablesSrc;
    const roots = [join(cablesSrc, "ops", "base")];
    const ext = join(cablesSrc, "ops", "extensions");
    for (const e of readdirSync(ext)) roots.push(join(ext, e));
    for (const root of roots) {
      for (const name of readdirSync(root)) if (name.startsWith("Ops.")) this.#dirs.set(name, join(root, name));
    }
    // ops that public exports still use under names cables no longer has (renamed/removed since),
    // with the code those exports bundle; the cables checkout wins where a name exists in both.
    // Two layouts: a folder per op (legacy-ops/<name>/<name>.js, attachments possible) or a single <name>.js.
    const legacy = join(import.meta.dirname, "..", "legacy-ops");
    if (existsSync(legacy)) {
      for (const name of readdirSync(legacy)) {
        if (!name.startsWith("Ops.")) continue;
        if (name.endsWith(".js")) {
          if (!this.#dirs.has(name.slice(0, -3))) this.#legacy.set(name.slice(0, -3), join(legacy, name));
        } else if (!this.#dirs.has(name)) this.#dirs.set(name, join(legacy, name));
      }
    }
  }

  has(name: string) {
    return this.#dirs.has(name) || this.#legacy.has(name);
  }

  dir(name: string): string {
    const d = this.#dirs.get(name);
    if (!d) throw new Error(`op not found in cables checkout: ${name}`);
    return d;
  }

  meta(name: string): OpMeta {
    const legacy = this.#legacy.get(name);
    if (legacy) return { id: /^\/\/ id: (\S+)$/m.exec(readFileSync(legacy, "utf8"))?.[1] };
    const f = join(this.dir(name), name + ".json");
    return existsSync(f) ? JSON.parse(readFileSync(f, "utf8")) : {};
  }

  /** URLs (under the /cables mount) of the corelibs these ops depend on, e.g. cgl_copytexture. */
  corelibUrls(names: string[]): string[] {
    const libs = new Set<string>();
    for (const n of names) {
      const meta = this.meta(n);
      for (const d of meta.dependencies ?? []) if (d.type === "corelib") libs.add(d.src);
      // current op metas list them as coreLibs; "cgl" is loaded by the runtime page itself
      for (const lib of meta.coreLibs ?? []) if (lib !== "cgl") libs.add(lib);
    }
    const urls: string[] = [];
    for (const lib of libs) {
      const entry = ["index.js", lib + ".js"].find((e) => existsSync(join(this.cablesSrc, "corelibs", lib, e)));
      if (entry) urls.push(`/cables/corelibs/${lib}/${entry}`);
    }
    return urls;
  }

  /** One op wrapped as `Ops.X.Y = class extends CABLES.Op {...}` plus its CABLES.OPS entry. */
  opCode(name: string): string {
    const legacy = this.#legacy.get(name);
    if (legacy) return this.#legacyOpCode(name, readFileSync(legacy, "utf8"));
    const dir = this.dir(name);
    const meta = this.meta(name);
    const attachments: string[] = [];
    const binaries: string[] = [];
    let includes = "";
    for (const file of readdirSync(dir).sort()) {
      if (!file.startsWith("att_")) continue;
      const path = join(dir, file);
      if (file.startsWith("att_bin_")) {
        binaries.push(`${JSON.stringify(file.slice(8).replaceAll(".", "_"))}:${JSON.stringify(readFileSync(path).toString("base64"))}`);
        continue;
      }
      const text = readFileSync(path, "utf8");
      if (file.startsWith("att_inc_")) includes += text;
      attachments.push(`${JSON.stringify(file.slice(4).replaceAll(".", "_"))}:${JSON.stringify(text)}`);
    }
    let libs = "";
    for (const d of meta.dependencies ?? []) {
      const lib = d.src?.startsWith("./") ? join(dir, d.src.slice(2)) : "";
      if (d.type === "commonjs" && lib && existsSync(lib)) libs += readFileSync(lib, "utf8") + "\n";
    }
    const parts = name.split(".");
    let ns = "";
    for (let i = 2; i < parts.length; i++) {
      const p = parts.slice(0, i).join(".");
      ns += `${p}=${p}||{};\n`;
    }
    const body = readFileSync(join(dir, basename(dir) + ".js"), "utf8");
    return [
      libs, ns,
      `${name}=class extends CABLES.Op{`,
      binaries.length ? `static staticAttachments={${binaries.join(",")}};` : "",
      "constructor(){super(...arguments);const op=this;",
      binaries.length ? "const staticAttachments=this.constructor.staticAttachments;" : "",
      attachments.length ? `const attachments=op.attachments={${attachments.join(",")}};` : "",
      includes, body,
      "}};",
      meta.id ? `CABLES.OPS[${JSON.stringify(meta.id)}]={f:${name},objName:${JSON.stringify(name)}};` : "",
    ].join("\n");
  }

  /** An old function-style op (`function(){CABLES.Op.apply(this,arguments); <body>}`) as a class op. */
  #legacyOpCode(name: string, body: string): string {
    const parts = name.split(".");
    let ns = "";
    for (let i = 2; i < parts.length; i++) {
      const p = parts.slice(0, i).join(".");
      ns += `${p}=${p}||{};\n`;
    }
    const id = this.meta(name).id;
    return [
      ns,
      `${name}=class extends CABLES.Op{constructor(){super(...arguments);`, body, "}};",
      id ? `CABLES.OPS[${JSON.stringify(id)}]={f:${name},objName:${JSON.stringify(name)}};` : "",
    ].join("\n");
  }

  /** `extra`: code for ops the checkout lacks (a project's patch ops from its projectops.js), used as is. */
  bundle(names: string[], extra: Record<string, string> = {}): string {
    const unique = [...new Set(names)].sort();
    const code = (n: string) => (extra[n] ? namespaces(n) + extra[n] : this.opCode(n));
    return "window.Ops=window.Ops||{};var Ops=window.Ops;CABLES.OPS=CABLES.OPS||{};\n" + unique.map(code).join("\n");
  }
}

/** `Ops.A=Ops.A||{};` ... for every namespace above an op name */
function namespaces(name: string): string {
  const parts = name.split(".");
  let ns = "";
  for (let i = 2; i < parts.length; i++) {
    const p = parts.slice(0, i).join(".");
    ns += `${p}=${p}||{};\n`;
  }
  return ns;
}
