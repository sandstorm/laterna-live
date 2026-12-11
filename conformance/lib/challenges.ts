// cables.gl monthly challenge patches (https://blog.cables.gl/monthly-challenge/): public patches made
// with the current cables, tagged "monthlychallenge". They form the "challenges" suite.
//
//   corpus/challenges.json             pinned list: cables.gl project shortId + its `updated` time
//   .corpus/challenges/<id>/patch.json the project, converted to a runnable patch (objName per op)
//   .corpus/challenges/<id>/assets/    its files, laid out as the runtime asks for them under /assets/
//
// Both runtimes load patch.json: the reference with prefixAssetPath "/assets/" mounted on assets/,
// the native player with --assets assets/.
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { paths } from "./config.ts";

export type ChallengeEntry = { id: string; project: string; updated: string; name: string; tags: string[] };

const API = "https://cables.gl/api";
const SITE = "https://cables.gl";
const ASSETS = "https://sandbox.cables.gl"; // asset files are served from the sandbox host
const TAG = "monthlychallenge";
const UA = { "user-agent": "cables-native-conformance" };

export const challengesManifest = join(paths.root, "corpus", "challenges.json");
export const challengesDir = join(paths.corpusDir, "challenges");

export function challengeEntries(): ChallengeEntry[] {
  return existsSync(challengesManifest) ? JSON.parse(readFileSync(challengesManifest, "utf8")) : [];
}

const slug = (s: string) => s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 40);

async function getJson(url: string): Promise<any> {
  const r = await fetch(url, { headers: UA });
  if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
  return r.json();
}

/** Re-reads the tag listing and pins every public challenge patch at its current `updated` time. */
export async function updateChallengeList() {
  const res = await getJson(`${API}/tag/${TAG}/projects`);
  const list: any[] = Array.isArray(res) ? res : res.projects ?? [];
  const old = new Map(challengeEntries().map((e) => [e.project, e]));
  const entries: ChallengeEntry[] = list.map((p) => ({
    id: old.get(p.shortId)?.id ?? `${slug(p.name || p.shortId)}-${p.shortId.toLowerCase()}`,
    project: p.shortId,
    updated: p.updated,
    name: p.name,
    tags: p.tags ?? [],
  }));
  entries.sort((a, b) => a.updated.localeCompare(b.updated));
  writeFileSync(challengesManifest, JSON.stringify(entries, null, 1) + "\n");
  console.log(`pinned ${entries.length} challenge patches in ${challengesManifest}`);
}

async function getText(url: string): Promise<string> {
  const r = await fetch(url, { headers: UA });
  if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
  return r.text();
}

/** projectops.js: one block per op, "// Ops.X.Y" header ... `CABLES.OPS["<id>"]={f:Ops.X.Y,objName:"Ops.X.Y"};`.
 *  Returns opId -> name and the block's code (class definition + CABLES.OPS entry). */
export function parseProjectOps(src: string): Map<string, { name: string; code: string }> {
  const out = new Map<string, { name: string; code: string }>();
  const re = /^(Ops\.[\w.]+)\s*=\s*class extends CABLES\.Op[\s\S]*?^CABLES\.OPS\["([^"]+)"\]=\{f:[\w.]+,objName:"([^"]+)"\};$/gm;
  for (const m of src.matchAll(re)) out.set(m[2], { name: m[3], code: m[0] });
  return out;
}

/** opId -> objName for every op in the pinned cables checkout. */
function opNames(): Map<string, string> {
  const map = new Map<string, string>();
  const opsRoot = join(paths.cablesSrc, "ops");
  for (const area of readdirSync(opsRoot)) {
    const dir = join(opsRoot, area);
    if (!statSync(dir).isDirectory()) continue;
    for (const name of readdirSync(dir)) {
      const f = join(dir, name, name + ".json");
      if (!existsSync(f)) continue;
      try {
        const id = JSON.parse(readFileSync(f, "utf8")).id;
        if (id) map.set(id, name);
      } catch {}
    }
  }
  return map;
}

const FILE_RE = /\.(png|jpe?g|webp|gif|svg|ply|glb|gltf|obj|hdr|exr|ttf|otf|woff2?|mp3|wav|ogg|m4a|mp4|webm|json|csv|txt|bin)(\?.*)?$/i;

/** Where a file value is fetched from on cables.gl, and where it goes under assets/. */
function assetSource(value: string, projectObjectId: string): { url: string; local: string } | null {
  if (!FILE_RE.test(value) || /^(https?:|data:|blob:)/.test(value)) return null;
  const clean = value.split("?")[0];
  if (clean.startsWith("/assets/")) return { url: ASSETS + clean, local: clean.slice("/assets/".length) };
  if (clean.startsWith("assets/")) return { url: `${ASSETS}/${clean}`, local: clean.slice("assets/".length) };
  if (clean.includes("/")) return null;
  // a bare file name: the project's own asset folder
  return { url: `${ASSETS}/assets/${projectObjectId}/${clean}`, local: clean };
}

/** Downloads the pinned projects (skips ones already fetched at the pinned time) and their assets. */
export async function fetchChallenges(only?: string) {
  for (const e of challengeEntries()) {
    if (only && e.id !== only) continue;
    const dir = join(challengesDir, e.id);
    const patchFile = join(dir, "patch.json");
    const old = existsSync(patchFile) ? JSON.parse(readFileSync(patchFile, "utf8")) : null;
    if (old && old.updated === e.updated && old.extraOps) {
      console.log(`up to date  ${e.id}`);
      continue;
    }
    try {
      const r = await fetchProject(e.project, dir);
      if (r.updated !== e.updated) console.log(`changed     ${e.id}: pinned ${e.updated}, cables.gl has ${r.updated} (node conformance/fetch.ts challenges --update re-pins)`);
      console.log(`fetched     ${e.id}: ${r.summary}`);
    } catch (err) {
      console.log(`FAIL        ${e.id}: ${(err as Error).message}`);
    }
  }
}

let names: Map<string, string> | null = null;

/** The `updated` time of a public cables.gl project. */
export async function projectUpdated(shortId: string): Promise<string> {
  return (await getJson(`${API}/project/${shortId}`)).updated;
}

/** Fetches one public cables.gl project into `dir`: patch.json (objName per op, code of ops not in the
 *  checkout in `extraOps`) and its files under assets/ (only missing files are downloaded). patch.json
 *  is written last, through a temporary file, so a watching player never reads half a file. */
export async function fetchProject(shortId: string, dir: string, log: (s: string) => void = console.log): Promise<{ updated: string; summary: string; patchOps: string[] }> {
  names ??= opNames();
  const project = await getJson(`${API}/project/${shortId}`);
  // the code of every op the project uses, as the cables.gl viewer loads it; it names ops that
  // are not in the checkout (patch ops, team ops, ops renamed since) and holds their code
  let projectOps = new Map<string, { name: string; code: string }>();
  try {
    projectOps = parseProjectOps(await getText(`${API}/project/${shortId}/projectops.js`));
  } catch (err) {
    log(`  no projectops.js: ${(err as Error).message}`);
  }
  const checkout = new Set(names.values());
  const unknown = new Set<string>();
  const extraOps: Record<string, string> = {};
  const ops = (project.ops ?? []).map((o: any) => {
    const objName = names!.get(o.opId) ?? projectOps.get(o.opId)?.name ?? o.objName ?? o.name ?? `Ops.Unknown.${o.opId}`;
    if (!checkout.has(objName)) {
      unknown.add(objName);
      const code = projectOps.get(o.opId)?.code;
      if (code) extraOps[objName] = code;
    }
    return { ...o, objName };
  });
  let fetched = 0, failed = 0;
  for (const o of ops) for (const p of o.portsIn ?? []) {
    if (typeof p.value !== "string") continue;
    const src = assetSource(p.value, project._id);
    if (!src) continue;
    const local = join(dir, "assets", src.local);
    if (existsSync(local)) continue;
    const r = await fetch(src.url, { headers: UA });
    if (!r.ok) { failed++; log(`  missing asset ${src.url} (HTTP ${r.status})`); continue; }
    mkdirSync(dirname(local), { recursive: true });
    writeFileSync(local, Buffer.from(await r.arrayBuffer()));
    fetched++;
  }
  mkdirSync(dir, { recursive: true });
  const patch = { ops, settings: project.settings ?? {}, updated: project.updated, source: `${SITE}/p/${shortId}`, patchOps: [...unknown], extraOps };
  const patchFile = join(dir, "patch.json");
  writeFileSync(patchFile + ".tmp", JSON.stringify(patch));
  renameSync(patchFile + ".tmp", patchFile);
  const summary = `${ops.length} ops, ${fetched} assets${failed ? `, ${failed} missing` : ""}${unknown.size ? `, patch ops: ${[...unknown].join(" ")}` : ""}${Object.keys(extraOps).length < unknown.size ? ` (no code for ${unknown.size - Object.keys(extraOps).length})` : ""}`;
  return { updated: project.updated, summary, patchOps: [...unknown] };
}
