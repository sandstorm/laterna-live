// What the Web UI's code keeps to (docs/agent-notes/web-ui-architecture-2026-12-21.md). The limits here are the only place
// that says them. Formatting is not linted. The rules in eslint-rules/ are from typst-experiment.
import { fileURLToPath } from "node:url";
import sonarjs from "eslint-plugin-sonarjs";
import tseslint from "typescript-eslint";
import dependencies from "./eslint-rules/dependencies.js";
import entryImports from "./eslint-rules/entry-imports.js";
import noReExports from "./eslint-rules/no-re-exports.js";

const limits = { cognitive: 12, cyclomatic: 10, depth: 3, linesPerFunction: 60, params: 4 };

/** Who may not import what (regular expressions over paths from here; `$1`: what `importers` captured). */
const layers = [
  { importers: "^src/core/", forbidden: "^src/(?!core/|generated/|testing/)", message: "core/ imports only core/ and generated/." },
  { importers: "^src/hosts/", forbidden: "^src/extensions/", message: "hosts/ know no extension." },
  { importers: "^src/extensions/([^/]+)/", forbidden: "^src/extensions/(?!$1/)", message: "Extensions never import each other: they meet through core/, an action or a place in the window." },
  { importers: "^src/extensions/([^/]+)/model/", forbidden: "^src/(hosts/|extensions/$1/(?!model/))", message: "model/ builds on core/ only; the views import it, not the other way." },
  { importers: "^(?!src/testing/)(?!.*\\.test\\.ts$)", forbidden: "^src/testing/", message: "Only tests import testing/." },
];

/** What the browser has and a model does not use. */
const DOM = [
  "window", "document", "navigator", "location", "history", "localStorage", "sessionStorage", "requestAnimationFrame", "getComputedStyle", "matchMedia",
  "Node", "Element", "HTMLElement", "SVGElement", "Document", "DocumentFragment", "ResizeObserver", "MouseEvent", "KeyboardEvent", "PointerEvent", "File",
];
const noDom = DOM.map((name) => ({ name, message: "A model has no DOM: the views draw it." }));

export default tseslint.config(
  { ignores: ["dist/**", "node_modules/**", "src/generated/**"] },
  {
    files: ["**/*.ts"],
    languageOptions: { parser: tseslint.parser },
    plugins: { sonarjs, "@typescript-eslint": tseslint.plugin, local: { rules: { dependencies, "entry-imports": entryImports, "no-re-exports": noReExports } } },
    rules: {
      "sonarjs/cognitive-complexity": ["error", limits.cognitive],
      complexity: ["error", limits.cyclomatic],
      "max-depth": ["error", limits.depth],
      "max-lines-per-function": ["error", { max: limits.linesPerFunction, skipBlankLines: true, skipComments: true }],
      "max-params": ["error", limits.params],
      "local/dependencies": ["error", { rules: layers }],
      "local/entry-imports": ["error", { srcRoot: fileURLToPath(new URL("src", import.meta.url)), groupingFolders: ["core", "extensions", "hosts"], exceptions: [{ target: "generated/index.ts", importers: ".*", why: "ts-rs writes this folder" }] }],
      "local/no-re-exports": "error",
    },
  },
  {
    files: ["src/core/**/*.ts", "src/extensions/*/model/**/*.ts"],
    rules: { "no-restricted-globals": ["error", ...noDom], "@typescript-eslint/no-restricted-types": ["error", { types: Object.fromEntries(noDom.map(({ name, message }) => [name, message])) }] },
  },
  {
    // a test's body is long by nature
    files: ["**/*.test.ts", "src/testing/**/*.ts"],
    rules: { "max-lines-per-function": "off" },
  },
);
