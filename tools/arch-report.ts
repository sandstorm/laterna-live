// How deep and how cohesive are the modules of player/? One line per crate and per folder with a mod.rs, and how
// far the concepts are scattered (docs/ARCHITECTURE.md, section 9). A report, not a test: the numbers have no limits.
// Read roughly, from the `use` lines, the paths in the code and the `pub` words; tests are left out.
//
//   node tools/arch-report.ts                               every crate and folder
//   node tools/arch-report.ts laterna-core/show switcher    only those whose name contains one of these
//   node tools/arch-report.ts --concept Timeline            the scatter of these words (repeatable), in place of the usual ones
//
// inside:  of the names of our code a module's files use, the share that lies in the module itself
// surface: what a user outside can reach / all items (functions, types, constants, methods), and how many of the
//          reachable ones somebody outside names (methods by their name alone, so rather too many than too few)
// out, in: modules it uses, modules that use it (a crate's line counts crates, a folder's folders)
// files:   files side by side in the folder, without mod.rs, lib.rs, main.rs
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";

const PLAYER = resolve(import.meta.dirname, "../player");
const CONCEPTS = ["Timeline", "Music", "Route", "Surface", "Automix", "Dsk", "Preset", "Palette", "Beat", "Song"];

type Item = { name: string; visible: Visibility; type: string | null };
type Visibility = "private" | "folder" | "public";
type Use = { path: string[]; exported: boolean; as: string | null };
/** A Rust module that is a file. `folder`: of its mod.rs (or its crate's src), as `laterna-core/show/state`. */
type Module = {
  crate: string;
  path: string[];
  file: string;
  folder: string;
  code: string;
  words: Set<string>;
  children: Map<string, { module: Module; visible: Visibility }>;
  items: Item[];
  uses: Use[];
};
type Target = { module: Module; item: string | null };

// ---- reading Rust -----------------------------------------------------------------------------------------------

/** The code with comments, texts and characters blanked (line breaks stay). */
function blanked(source: string): string {
  const token = /\/\/[^\n]*|\/\*[\s\S]*?\*\/|\bb?r(#*)"[\s\S]*?"\1|b?"(?:\\[\s\S]|[^"\\])*"|b?'(?:\\(?:u\{[^}]*\}|x..|.)|[^'\\\n])'/g;
  return source.replace(token, (found) => (found.startsWith("/") ? found.replace(/[^\n]/g, " ") : '""'));
}

/** Where the block that opens at or after `from` ends (after its `}`), or the `;` before one opens. */
function blockEnd(code: string, from: number): number {
  let depth = 0;
  for (let at = from; at < code.length; at++) {
    if (code[at] === "{") depth++;
    else if (code[at] === "}" && --depth === 0) return at + 1;
    else if (code[at] === ";" && depth === 0) return at + 1;
  }
  return code.length;
}

/** The code without what is `#[cfg(test)]`. */
function withoutTests(code: string): string {
  const mark = /#\[cfg\(test\)\]/g;
  let kept = "";
  let from = 0;
  for (let found = mark.exec(code); found; found = mark.exec(code)) {
    kept += code.slice(from, found.index);
    from = blockEnd(code, mark.lastIndex);
    mark.lastIndex = from;
  }
  return kept + code.slice(from);
}

function visibility(word: string | undefined): Visibility {
  if (!word) return "private";
  return /super|self|in /.test(word) ? "folder" : "public";
}

const ITEM = /^\s*(?:#\[[^\]]*\]\s*)*(pub(?:\([^)]*\))?\s+)?(?:default\s+|const\s+|async\s+|unsafe\s+|extern\s+""\s+)*(fn|struct|enum|trait|type|const|static|union)\s+(?:mut\s+)?(\w+)/;

/** The items of a file at its top level, and the methods of its `impl` blocks (`type`: whose). */
function itemsOf(code: string): Item[] {
  const items: Item[] = [];
  const scan = (text: string, type: string | null) => {
    let at = 0;
    while (at < text.length) {
      const end = blockEnd(text, at);
      const statement = text.slice(at, end);
      const block = /^\s*(?:#\[[^\]]*\]\s*)*(?:unsafe\s+)?impl\b([^{]*)\{/.exec(statement);
      if (block && !type) {
        const head = block[1]!.replace(/\bwhere\b[\s\S]*/, "");
        const ofTrait = /\sfor\s/.test(head);
        const name = /(\w+)\s*(?:<[^{]*)?$/.exec((ofTrait ? head.split(/\sfor\s/)[1]! : head.replace(/^\s*<[^>]*>/, "")).trim());
        if (name && !ofTrait) scan(statement.slice(block[0].length, -1), name[1]!);
      } else {
        const item = ITEM.exec(statement);
        if (item) items.push({ name: item[3]!, visible: visibility(item[1]), type });
      }
      at = end;
    }
  };
  scan(code, null);
  return items;
}

/** `a::{b, c::{self, d as e}}` as its single paths. */
function expanded(tree: string): { path: string[]; as: string | null }[] {
  const text = tree.trim();
  const open = text.indexOf("{");
  if (open < 0) {
    const [path, as] = text.split(/\s+as\s+/);
    const parts = path!.split("::").map((part) => part.trim()).filter(Boolean);
    if (parts.length > 1 && parts.at(-1) === "self") parts.pop();
    return parts.length ? [{ path: parts, as: as?.trim() ?? null }] : [];
  }
  const before = text.slice(0, open).split("::").map((part) => part.trim()).filter(Boolean);
  const inner = text.slice(open + 1, text.lastIndexOf("}"));
  const parts: string[] = [];
  let depth = 0;
  let from = 0;
  for (let at = 0; at <= inner.length; at++) {
    if (inner[at] === "{") depth++;
    else if (inner[at] === "}") depth--;
    else if (at === inner.length || (inner[at] === "," && depth === 0)) {
      parts.push(inner.slice(from, at));
      from = at + 1;
    }
  }
  return parts.flatMap((part) =>
    expanded(part).map(({ path, as }) => ({ path: path[0] === "self" ? before : [...before, ...path], as })));
}

function usesOf(code: string): Use[] {
  const uses: Use[] = [];
  const rest = code.replace(/(\bpub(?:\([^)]*\))?\s+)?\buse\s+([^;]+);/g, (_, pub: string | undefined, tree: string) => {
    for (const { path, as } of expanded(tree)) uses.push({ path, as, exported: pub !== undefined });
    return " ";
  });
  for (const [path] of rest.matchAll(/\b(?:crate|super|self|laterna\w*)(?:::\w+)+/g)) {
    uses.push({ path: path.split("::"), as: null, exported: false });
  }
  return uses;
}

// ---- the modules -------------------------------------------------------------------------------------------------

const crates = new Map<string, Module>();
const modules: Module[] = [];

function readModule(crate: string, path: string[], file: string, folder: string): Module {
  const code = withoutTests(blanked(readFileSync(file, "utf8")));
  const words = new Set(code.match(/\w+/g) ?? []);
  const module: Module = { crate, path, file, folder, code, words, children: new Map(), items: itemsOf(code), uses: usesOf(code) };
  modules.push(module);
  const root = /^(?:lib|main|mod)\.rs$/.test(file.slice(dirname(file).length + 1));
  const inside = root ? dirname(file) : file.slice(0, -".rs".length);
  for (const [, pub, name] of code.matchAll(/(\bpub(?:\([^)]*\))?\s+)?\bmod\s+(\w+)\s*;/g)) {
    if (/^tests$|_tests$/.test(name!)) continue;
    const nested = join(inside, name!, "mod.rs");
    const plain = join(inside, `${name}.rs`);
    const isFolder = existsSync(nested);
    if (!isFolder && !existsSync(plain)) continue;
    const child = readModule(crate, [...path, name!], isFolder ? nested : plain, isFolder ? `${folder}/${name}` : folder);
    module.children.set(name!, { module: child, visible: visibility(pub) });
  }
  return module;
}

function readCrates(): void {
  const folders = readdirSync(join(PLAYER, "crates")).map((name) => join(PLAYER, "crates", name));
  folders.push(...readdirSync(join(PLAYER, "dev")).map((name) => join(PLAYER, "dev", name)), PLAYER);
  for (const folder of folders) {
    if (!statSync(folder).isDirectory()) continue;
    const root = ["lib.rs", "main.rs"].map((name) => join(folder, "src", name)).find(existsSync);
    if (!root) continue;
    const name = folder === PLAYER ? "laterna" : folder.slice(dirname(folder).length + 1);
    crates.set(name, readModule(name, [], root, name));
  }
}

function parentOf(module: Module): Module | undefined {
  let at = crates.get(module.crate)!;
  for (const part of module.path.slice(0, -1)) at = at.children.get(part)!.module;
  return module.path.length ? at : undefined;
}

/** Where a path written in `from` leads, through what other modules export; undefined: not our code. */
function resolved(from: Module, path: string[], depth = 0): Target | undefined {
  if (depth > 12) return undefined;
  let at: Module | undefined = from;
  let left = path;
  const crate = crates.get(path[0]!.replaceAll("_", "-"));
  if (path[0] === "crate") [at, left] = [crates.get(from.crate), path.slice(1)];
  else if (path[0] === "self") left = path.slice(1);
  else if (crate) [at, left] = [crate, path.slice(1)];
  else if (path[0] === "super") {
    while (left[0] === "super" && at) [at, left] = [parentOf(at), left.slice(1)];
  } else if (!from.children.has(path[0]!)) return undefined;
  while (at && left.length) {
    const [name, ...rest]: string[] = left;
    const child = at.children.get(name!);
    if (child) {
      [at, left] = [child.module, rest];
      continue;
    }
    if (name === "*" || at.items.some((item) => item.name === name && !item.type)) return { module: at, item: name! };
    for (const use of at.uses) {
      if (use.path.at(-1) !== "*" && (use.as ?? use.path.at(-1)) === name) {
        const target = resolved(at, [...use.path, ...rest], depth + 1);
        if (target) return target;
      }
      if (use.path.at(-1) === "*") {
        const target = resolved(at, [...use.path.slice(0, -1), ...left], depth + 1);
        if (target?.item && target.module.items.some((item) => item.name === target.item)) return target;
      }
    }
    return { module: at, item: name! };
  }
  return at && { module: at, item: null };
}

// ---- the numbers -------------------------------------------------------------------------------------------------

const isIn = (module: Module, folder: string) => module.folder === folder || module.folder.startsWith(`${folder}/`);
const key = (module: Module, item: string | null) => `${module.crate}::${[...module.path, item ?? ""].join("::")}`;

/** What somebody outside of `folder` can reach through its mod.rs: `key`s of items. */
function reachable(root: Module, asCrate: boolean): Set<string> {
  const found = new Set<string>();
  const seen = new Set<Module>();
  const sees = (visible: Visibility, module: Module) => visible === "public" || (visible === "folder" && !asCrate && module === root);
  const visit = (module: Module) => {
    if (seen.has(module)) return;
    seen.add(module);
    for (const item of module.items) if (!item.type && sees(item.visible, module)) found.add(key(module, item.name));
    for (const child of module.children.values()) if (sees(child.visible, module)) visit(child.module);
    for (const use of module.uses.filter((use) => use.exported)) {
      const target = resolved(module, use.path);
      if (!target || !isIn(target.module, root.folder)) continue;
      if (target.item && target.item !== "*") found.add(key(target.module, target.item));
      else visit(target.module);
    }
  };
  visit(root);
  return found;
}

type Line = { name: string; inside: string; surface: string; used: string; out: number; in: number; files: number };

function measured(root: Module, targets: Map<Module, Target[]>): Line {
  const asCrate = root.path.length === 0;
  const own = modules.filter((module) => isIn(module, root.folder));
  const unit = (module: Module) => (asCrate ? module.crate : module.folder);
  let inside = 0;
  let all = 0;
  const out = new Set<string>();
  const into = new Set<string>();
  const named = new Set<string>();
  const wordsOutside = new Set<string>();
  for (const [module, uses] of targets) {
    const isOwn = isIn(module, root.folder);
    if (!isOwn && (asCrate || module.crate === root.crate || targetsCrate(uses, root.crate))) {
      for (const word of module.words) wordsOutside.add(word);
    }
    for (const target of uses) {
      const toOwn = isIn(target.module, root.folder);
      if (isOwn) {
        all++;
        if (toOwn) inside++;
        else out.add(unit(target.module));
      } else if (toOwn) {
        into.add(unit(module));
        named.add(key(target.module, target.item));
      }
    }
  }
  const open = reachable(root, asCrate);
  let items = 0;
  let shown = 0;
  let needed = 0;
  for (const module of own) {
    for (const item of module.items) {
      items++;
      if (!open.has(key(module, item.type ?? item.name)) || (item.type && item.visible !== "public")) continue;
      shown++;
      if (item.type ? wordsOutside.has(item.name) : named.has(key(module, item.name)) || wordsOutside.has(item.name)) needed++;
    }
  }
  const beside = readdirSync(dirname(root.file)).filter((name) => /\.rs$/.test(name) && !/^(lib|main|mod|tests|\w+_tests)\.rs$/.test(name));
  const percent = (part: number, whole: number) => (whole ? `${Math.round((100 * part) / whole)}%` : "-");
  return { name: root.folder, inside: percent(inside, all), surface: `${shown}/${items}`, used: percent(needed, shown), out: out.size, in: into.size, files: beside.length };
}

function targetsCrate(uses: Target[], crate: string): boolean {
  return uses.some((target) => target.module.crate === crate);
}

/** What each module names of our code, each once; what a mod.rs only exports of its own folder does not count. */
function allTargets(): Map<Module, Target[]> {
  const all = new Map<Module, Target[]>();
  for (const module of modules) {
    const found = new Map<string, Target>();
    for (const use of module.uses) {
      const target = resolved(module, use.path);
      if (!target || target.module === module || (use.exported && isIn(target.module, module.folder))) continue;
      found.set(key(target.module, target.item), target);
    }
    all.set(module, [...found.values()]);
  }
  return all;
}

/** The folders that have a file or a type named after `concept` (as one of the words of its name, or its plural). */
function scatter(concept: string): string[] {
  const words = [concept.toLowerCase(), `${concept.toLowerCase()}s`];
  const isNamed = (parts: string[]) => parts.some((part) => words.includes(part.toLowerCase()));
  const folders = new Set<string>();
  for (const module of modules) {
    const types = module.items.filter((item) => !item.type && /^[A-Z][a-z]/.test(item.name));
    if (isNamed((module.path.at(-1) ?? "").split("_")) || types.some((item) => isNamed(item.name.match(/[A-Z][a-z0-9]*/g) ?? []))) {
      folders.add(module.folder);
    }
  }
  return [...folders].sort();
}

// ---- the report --------------------------------------------------------------------------------------------------

const { values: flags, positionals: filters } = parseArgs({
  allowPositionals: true,
  options: { concept: { type: "string", multiple: true } },
});
readCrates();
const targets = allTargets();
const lines = modules
  .filter((module) => /^(lib|main|mod)\.rs$/.test(module.file.slice(dirname(module.file).length + 1)))
  .filter((module) => filters.length === 0 || filters.some((filter) => module.folder.includes(filter)))
  .map((module) => measured(module, targets))
  .sort((a, b) => (a.name < b.name ? -1 : 1));
const width = Math.max(6, ...lines.map((line) => line.name.length));
const row = (cells: (string | number)[]) =>
  [String(cells[0]).padEnd(width), ...cells.slice(1).map((cell, at) => String(cell).padStart([6, 9, 5, 4, 4, 5][at]!))].join(" ");
console.log(row(["module", "inside", "surface", "used", "out", "in", "files"]));
for (const line of lines) console.log(row([line.name, line.inside, line.surface, line.used, line.out, line.in, line.files]));
if (filters.length === 0 || flags.concept) {
  console.log("\nscatter of a concept: the folders with a file or a type of its name");
  for (const concept of flags.concept ?? CONCEPTS) {
    const folders = scatter(concept);
    console.log(`${concept} ${folders.length}: ${folders.join(", ")}`);
  }
}
