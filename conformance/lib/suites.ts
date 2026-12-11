// The two test suites, resolved to runnable cases.
//   corpus  public cables exports (corpus/exports.json), fetched into .corpus by `mise run corpus:fetch`
//   ops     generated op test cases (conformance/cases)
//   challenges  cables.gl monthly challenge patches (corpus/challenges.json), fetched by `mise run challenges:fetch`
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { cases } from "../cases/index.ts";
import { paths } from "./config.ts";
import { challengeEntries, challengesDir } from "./challenges.ts";
import type { ExportCase, SourceCase } from "./reference.ts";

export type CorpusEntry = { id: string; repo: string; commit: string; path: string; entry: string; extra_mounts?: Record<string, string>; note?: string };

export const repoDirName = (url: string) => url.replace(/\/$/, "").split("github.com/")[1].replace("/", "_");

export function corpusEntries(): CorpusEntry[] {
  return JSON.parse(readFileSync(paths.corpusManifest, "utf8"));
}

export function corpusCases(): ExportCase[] {
  return corpusEntries().map((e) => {
    const dir = join(paths.corpusDir, repoDirName(e.repo), e.path);
    if (!existsSync(dir)) throw new Error(`corpus not fetched: ${dir} (run: mise run corpus:fetch)`);
    return { kind: "export", id: e.id, dir, entry: e.entry, extraMounts: e.extra_mounts };
  });
}

export function opCases(): SourceCase[] {
  return cases.map((c) => {
    const patch = c.patch() as { ops: { objName: string }[] };
    return { kind: "source", id: c.id, patch, ops: patch.ops.map((o) => o.objName), assetsDir: join(paths.cases, "assets"), frames: c.frames };
  });
}

export function challengeCases(): SourceCase[] {
  const out: SourceCase[] = [];
  for (const e of challengeEntries()) {
    const dir = join(challengesDir, e.id);
    if (!existsSync(join(dir, "patch.json"))) continue; // not fetched yet: mise run challenges:fetch
    const { extraOps, libs: _libs, ...patch } = JSON.parse(readFileSync(join(dir, "patch.json"), "utf8")) as { ops: { objName: string }[]; extraOps?: Record<string, string>; libs?: boolean };
    // assetPath "": exports default to "assets/", which AssetPathURL would put under the "/assets/" prefix twice
    out.push({ kind: "source", id: e.id, patch, ops: patch.ops.map((o) => o.objName), assetsDir: join(dir, "assets"), extraOps, assetPath: "" });
  }
  return out;
}

export const SUITES = ["ops", "corpus", "challenges"] as const;
export type Suite = (typeof SUITES)[number];

export function suiteCases(suite: Suite): (ExportCase | SourceCase)[] {
  return suite === "ops" ? opCases() : suite === "challenges" ? challengeCases() : corpusCases();
}
