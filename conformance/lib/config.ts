// Paths, overridable through environment variables (mise.toml sets the defaults).
import { resolve } from "node:path";

const root = resolve(import.meta.dirname, "..", "..");
const env = (k: string, d: string) => resolve(root, process.env[k] ?? d);

export const paths = {
  root,
  /** cables repo, `src` folder: core, corelibs and ops */
  cablesSrc: env("CABLES_SRC", ".deps/cables/src"),
  /** cables_dev repo, `shared` folder: cables-shared-client */
  cablesShared: env("CABLES_SHARED", ".deps/cables_dev/shared"),
  /** gl-matrix repo, `src` folder */
  glMatrixSrc: env("GLMATRIX_SRC", ".deps/gl-matrix/src"),
  corpusManifest: env("CORPUS_MANIFEST", "corpus/exports.json"),
  corpusDir: env("CORPUS_DIR", ".corpus"),
  cases: resolve(root, "conformance", "cases"),
  static: resolve(root, "conformance", "static"),
  /** the "shaders" suite: one folder per case (an ISF .fs or Shadertoy image.glsl, pictures, case.json) */
  shaderCases: resolve(root, "conformance", "shaders"),
  /** its reference page (WebGL2), kept out of static/ so it does not touch the other references' keys */
  shaderRef: resolve(root, "conformance", "shader-ref"),
  out: env("CONFORMANCE_OUT", "out"),
  /** laterna-render: render, bench, list-ops (docs/protocol.md) */
  player: env("PLAYER", "player/target/release/laterna-render"),
  /** the laterna binary: the switcher, play */
  laterna: env("LATERNA", "player/target/release/laterna"),
};
