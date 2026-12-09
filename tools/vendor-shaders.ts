// Copies shader attachments of ported ops from the pinned cables checkout into
// player/shaders/ops/<op>/ and regenerates the CGL shader library snippets
// (player/shaders/lib/*.glsl). Run after bumping .deps/cables or porting a new op.
//   node tools/vendor-shaders.ts
import { copyFileSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { paths } from "../conformance/lib/config.ts";
import { OpSource } from "../conformance/lib/opbuilder.ts";

/** Ops whose shader attachments the native player embeds. */
export const VENDORED_OPS = [
  "Ops.Gl.ImageCompose.ImageCompose_v4", "Ops.Gl.ImageCompose.Invert_v2", "Ops.Gl.ImageCompose.Color_v2",
  "Ops.Gl.ImageCompose.BrightnessContrast", "Ops.Gl.ImageCompose.Levels_v2", "Ops.Gl.ImageCompose.Pixelate_v2",
  "Ops.Gl.ImageCompose.BarrelDistortion_v3", "Ops.Gl.ImageCompose.Vignette_v3", "Ops.Gl.ImageCompose.RgbMultiply",
  "Ops.Gl.ImageCompose.Twirl_v2", "Ops.Gl.ImageCompose.Posterize_v2", "Ops.Gl.ImageCompose.Kaleidoscope_v2",
  "Ops.Gl.ImageCompose.WaveformGradient_v4", "Ops.Gl.ImageCompose.Noise.FBMNoise_v2", "Ops.Gl.ImageCompose.EdgeDetection_v4",
  "Ops.Gl.ImageCompose.Wobble_v2", "Ops.Gl.ImageCompose.ZoomBlur_v2", "Ops.Gl.ImageCompose.DrawImage_v3",
  "Ops.Gl.Meshes.FullscreenRectangle_v2", "Ops.Gl.Meshes.TextMesh_v2", "Ops.Gl.Textures.TextTexture_v6",
  "Ops.Gl.ImageCompose.FastBlur_v2", "Ops.Gl.ImageCompose.Blur", "Ops.Gl.ImageCompose.Hue", "Ops.Gl.ImageCompose.ClampTexture_v2",
  "Ops.Gl.ImageCompose.ColorMap_v2", "Ops.Gl.ImageCompose.Noise.PerlinNoise_v2", "Ops.Gl.ImageCompose.Noise.CellularNoise_v2",
];

const ops = new OpSource(paths.cablesSrc);
const out = join(paths.root, "player", "shaders");
rmSync(join(out, "ops"), { recursive: true, force: true });
for (const name of VENDORED_OPS) {
  const dir = ops.dir(name);
  mkdirSync(join(out, "ops", name), { recursive: true });
  for (const f of readdirSync(dir)) if (f.startsWith("att_") && /\.(frag|vert|glsl)$/.test(f)) copyFileSync(join(dir, f), join(out, "ops", name, f));
}

// CGL shader libs: evaluate the generator functions from the cables source.
const te = readFileSync(join(paths.cablesSrc, "corelibs", "cgl", "cgl_textureeffect.js"), "utf8");
const start = te.indexOf("TextureEffect.getBlendCode = function");
const end = te.indexOf("TextureEffect.onChangeBlendSelect");
(String.prototype as any).endl = function () { return this + "\n"; };
const TextureEffect: any = {};
new Function("TextureEffect", te.slice(start, end))(TextureEffect);
mkdirSync(join(out, "lib"), { recursive: true });
writeFileSync(join(out, "lib", "blendmodes.glsl"), TextureEffect.getBlendCode());
writeFileSync(join(out, "lib", "blendmodes3.glsl"), TextureEffect.getBlendCode(3));
writeFileSync(join(out, "lib", "luminance.glsl"), "\nfloat cgl_luminance(vec3 c)\n{\n    return dot(vec3(0.2126,0.7152,0.0722),c);\n}\n");
console.log(`vendored ${VENDORED_OPS.length} ops' shaders and 3 shader libs into ${out}`);
