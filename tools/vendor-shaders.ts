// Copies shader sources from the pinned cables checkout into player/crates/laterna-content-cables/shaders: the CGL default
// vertex shader, op attachments into ops/<op>/, generated CGL shader libs into lib/*.glsl,
// and writes README.md with the source commit. Run after bumping .deps/cables or porting a new op.
//   node tools/vendor-shaders.ts
import { copyFileSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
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
  "Ops.Gl.ImageCompose.Wobble_v2", "Ops.Gl.ImageCompose.ZoomBlur_v2", "Ops.Gl.ImageCompose.DrawImage_v3", "Ops.Gl.ImageCompose.MultiDrawImage",
  "Ops.Gl.Shader.BasicMaterial_v3", "Ops.Gl.Shader.BasicMaterial_v2", "Ops.Gl.ImageCompose.Gradient_v2", "Ops.Gl.Meshes.FullscreenRectangle_v2", "Ops.Gl.Meshes.TextMesh_v2", "Ops.Gl.Textures.TextTexture_v6",
  "Ops.Gl.ImageCompose.FastBlur_v2", "Ops.Gl.ImageCompose.Blur", "Ops.Gl.ImageCompose.Hue", "Ops.Gl.ImageCompose.ClampTexture_v2",
  "Ops.Gl.ImageCompose.ColorMap_v2", "Ops.Gl.ImageCompose.Noise.PerlinNoise_v2", "Ops.Gl.ImageCompose.Noise.CellularNoise_v2",
  "Ops.Gl.Textures.CopyTexture_v3",
  "Ops.Gl.Pbr.PbrMaterial", "Ops.Gl.Pbr.PbrMaterial_v2", "Ops.Gl.Pbr.PbrMaterial_v3", "Ops.Gl.Pbr.PbrEnvironmentLight",
  "Ops.Gl.Shader.PointMaterial", "Ops.Gl.Shader.PointMaterial_v2", "Ops.Gl.Shader.PointMaterial_v3", "Ops.Gl.Shader.PointMaterial_v4", "Ops.Gl.Shader.PointMaterial_v6", "Ops.Gl.MeshInstancer_v4",
  "Ops.Gl.Phong.LambertMaterial", "Ops.Gl.Phong.LambertMaterial_v2", "Ops.Gl.Shader.MatCapMaterial", "Ops.Gl.Shader.MatCapMaterial_v3", "Ops.Gl.Shader.WireframeMaterial", "Ops.Gl.Shader.WireframeMaterial_v2", "Ops.Gl.ShaderEffects.VertexDisplacementMap_v5",
  "Ops.Gl.ImageCompose.Clarity", "Ops.Gl.ImageCompose.Fog_v4", "Ops.Gl.ImageCompose.ChromaticAberration_v2", "Ops.Gl.ImageCompose.Noise.GlitchNoise_v2", "Ops.Gl.ImageCompose.PixelDisplacement_v3", "Ops.Gl.ImageCompose.ScrollTexture",
  "Ops.Gl.Shader.BasicMaterial", "Ops.Gl.Meshes.FullscreenRectangle", "Ops.Gl.Textures.CopyTexture",
  "Ops.Gl.ImageCompose.ChromaticAberration", "Ops.Gl.ImageCompose.Noise.GlitchNoise", "Ops.Gl.ShaderEffects.ExplodeDividedMesh", "Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2", "Ops.Gl.ShaderEffects.ColorArea_v5", "Ops.Gl.ShaderEffects.FresnelGlow", "Ops.Gl.ShaderEffects.TransformTextureCoordinates",
  "Ops.Gl.Meshes.GeometryToTexture_v3", "Ops.Gl.Meshes.PointCloudFromTexture",
  "Ops.Gl.Phong.PhongMaterial_v7",
  "Ops.Gl.Textures.TextTexture_v3", "Ops.Gl.Textures.TextTexture_v4", "Ops.Gl.Textures.TextTexture_v5",
  "Ops.Gl.ImageCompose.Vibrance", "Ops.Gl.ImageCompose.LUTMap", "Ops.Gl.ImageCompose.GammaCorrection_v2", "Ops.Gl.ImageCompose.ColorBalance_v2", "Ops.Gl.ImageCompose.Desaturate", "Ops.Gl.ImageCompose.Alpha", "Ops.Gl.ImageCompose.PixelColor", "Ops.Gl.ImageCompose.RgbToHsvTexture", "Ops.Gl.ImageCompose.ColorChannel_v3", "Ops.Gl.ImageCompose.Math.ColorMapRange", "Ops.Gl.ImageCompose.Math.RgbTransform_v2", "Ops.Gl.ImageCompose.Math.RgbMath", "Ops.Gl.ImageCompose.Math.Normalize", "Ops.Gl.ImageCompose.Sharpen", "Ops.Gl.ImageCompose.Denoise", "Ops.Gl.ImageCompose.Emboss", "Ops.Gl.ImageCompose.ToNormalMap_v2", "Ops.Gl.ImageCompose.OnePassBlur", "Ops.Gl.ImageCompose.FXAA", "Ops.Gl.ImageCompose.GrowPixels_v2", "Ops.Gl.ImageCompose.Dither_v2", "Ops.Gl.ImageCompose.Vignette_v3", "Ops.Gl.ImageCompose.RoundCorners", "Ops.Gl.ImageCompose.Border_v2", "Ops.Gl.ImageCompose.PseudoLensFlares", "Ops.Gl.ImageCompose.LensScratches_v2", "Ops.Gl.ImageCompose.LensDirt_v2", "Ops.Gl.ImageCompose.CheckerBoard_v2", "Ops.Gl.ImageCompose.Stripes_v4", "Ops.Gl.ImageCompose.GridTexture_v2", "Ops.Gl.ImageCompose.CircleTexture_v4", "Ops.Gl.ImageCompose.RectangleTexture_v5", "Ops.Gl.ImageCompose.Shapes2d_v2", "Ops.Gl.ImageCompose.Waveform_v3", "Ops.Gl.ImageCompose.Plasma_v2", "Ops.Gl.ImageCompose.ChromaKeyAlpha", "Ops.Gl.ImageCompose.LumaKey_v3", "Ops.Gl.ImageCompose.AlphaMask_v2", "Ops.Gl.ImageCompose.Mix", "Ops.Gl.ImageCompose.TextureDifference_v2", "Ops.Gl.ImageCompose.PixelDifference", "Ops.Gl.ImageCompose.Math.Round", "Ops.Gl.ImageCompose.TexMathModulo", "Ops.Gl.ImageCompose.Math.TexMathCompare", "Ops.Gl.ImageCompose.Float32ToRgbeTexture", "Ops.Gl.ImageCompose.Math.RgbeToFloat32Texture", "Ops.Gl.ImageCompose.DepthTexture_v2", "Ops.Gl.ImageCompose.DepthTextureFocus_v2", "Ops.Gl.ImageCompose.Noise.TriangleNoise_v2", "Ops.Gl.ImageCompose.Noise.ValueNoise_v2", "Ops.Gl.ImageCompose.Noise.Grain", "Ops.Gl.ImageCompose.Noise.Noise_v2", "Ops.Gl.ImageCompose.Noise.PolkaDotNoise_v2", "Ops.Gl.ImageCompose.Noise.GaborNoise", "Ops.Gl.ImageCompose.Noise.HexagonNoise_v2", "Ops.Gl.ImageCompose.Noise.Shardnoise", "Ops.Gl.ImageCompose.Noise.Voronoise_v2", "Ops.Gl.ImageCompose.Noise.PixelNoise_v3", "Ops.Gl.ImageCompose.Noise.SimplexNoise_v2", "Ops.Gl.ImageCompose.Noise.LayerNoise_v3", "Ops.Gl.ImageCompose.Noise.WorleyNoise_v2", "Ops.Gl.ImageCompose.Flip", "Ops.Gl.ImageCompose.BulgePinch", "Ops.Gl.ImageCompose.PolarCoords", "Ops.Gl.ImageCompose.Twirl_v4", "Ops.Gl.ImageCompose.Mirror", "Ops.Gl.ImageCompose.RepeatTexture_v2", "Ops.Gl.ImageCompose.RotateTexture_v2", "Ops.Gl.ImageCompose.SkewStretchImage_v2", "Ops.Gl.ImageCompose.ScaleTexture_v3", "Ops.Gl.ImageCompose.PixelDisplacement_v4", "Ops.Gl.ImageCompose.RGBOffset_v2", "Ops.Gl.ImageCompose.PatternLookup_v2", "Ops.Gl.ImageCompose.Interlace", "Ops.Gl.ShaderEffects.VertexDisplacementMap_v4", "Ops.Gl.ShaderEffects.PerlinAreaDeform_v4", "Ops.Gl.Phong.PhongMaterial_v6",
  "Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.GLTF.GltfScene_v5",
];

const ops = new OpSource(paths.cablesSrc);
const out = join(paths.root, "player", "crates", "laterna-content-cables", "shaders");
copyFileSync(join(paths.cablesSrc, "corelibs", "cgl", "cgl_shader_default_glsl.vert"), join(out, "default.vert"));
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
const commit = execFileSync("git", ["-C", paths.cablesSrc, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
writeFileSync(join(out, "README.md"),
  `Generated by tools/vendor-shaders.ts — do not edit. Copied unchanged from cables (MIT,\n` +
  `https://github.com/cables-gl/cables) @ ${commit.slice(0, 10)}; lib/ is generated from cgl_textureeffect.js.\n`);
console.log(`vendored ${VENDORED_OPS.length} ops' shaders and 3 shader libs into ${out}`);
