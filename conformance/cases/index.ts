// Generated op test cases. Each case is a small patch built around a few ops, rendered by the
// current cables runtime (from the git checkout) as reference and by the native player.
//
// Add a case: build a patch with PatchBuilder, list the ops it is meant to exercise in `covers`.
import { EASE, LOOP, PatchBuilder } from "../lib/patch.ts";

export type OpCase = { id: string; covers: string[]; patch: () => object; frames?: number[] };

const MAINLOOP = "Ops.Gl.MainLoop_v2";
const MATERIAL = "Ops.Gl.Shader.BasicMaterial_v3";
const RECT = "Ops.Graphics.Meshes.Rectangle_v4";
const CIRCLE = "Ops.Graphics.Meshes.Circle_v4";
const CUBE = "Ops.Graphics.Meshes.Cube_v2";
const TRANSFORM = "Ops.Graphics.Transform";

/** MainLoop -> ClearColor, the shared start of most cases. Returns the ClearColor op id. */
function stage(p: PatchBuilder, r = 0.1, g = 0.1, b = 0.1) {
  const loop = p.op(MAINLOOP);
  const clear = p.op("Ops.Gl.ClearColor", { r, g, b, a: 1 });
  p.link(loop, "trigger", clear, "render");
  return clear;
}

function material(p: PatchBuilder, r: number, g: number, b: number) {
  return p.op(MATERIAL, { r, g, b, a: 1 });
}

const IC = "Ops.Gl.ImageCompose.";
const COMPOSE = IC + "ImageCompose_v4";
const FULLSCREEN = "Ops.Gl.Meshes.FullscreenRectangle_v2";

/**
 * MainLoop -> Sequence -> [ImageCompose -> effect chain] then [FullscreenRectangle showing it].
 * `effects` are [op name, port values] in chain order.
 */
function composePatch(effects: [string, Record<string, any>][], compose: Record<string, any> = {}, fullscreen: Record<string, any> = {}, timer?: [number, string, number]) {
  const p = new PatchBuilder();
  const loop = p.op(MAINLOOP);
  const seq = p.op("Ops.Trigger.Sequence");
  const ic = p.op(COMPOSE, compose);
  const fs = p.op(FULLSCREEN, fullscreen);
  p.link(loop, "trigger", seq, "exe").link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", fs, "render");
  let prev = ic, prevOut = "Next";
  const ids: string[] = [];
  for (const [name, values] of effects) {
    const id = p.op(IC + name, values);
    const inPort = TRIGGER_IN[name] ?? "render";
    p.link(prev, prevOut, id, inPort);
    prev = id;
    prevOut = TRIGGER_OUT[name] ?? "trigger";
    ids.push(id);
  }
  p.link(ic, "texture_out", fs, "Texture");
  if (timer) {
    // [effect index, port, multiplier]: drive an effect port from a Timer
    const t = p.op("Ops.Anim.Timer_v2");
    const m = p.op("Ops.Math.Multiply", { number2: timer[2] });
    p.link(t, "Time", m, "number1").link(m, "result", ids[timer[0]], timer[1]);
  }
  return p.json();
}

const TRIGGER_IN: Record<string, string> = { "Levels_v2": "Render", "Vignette_v3": "Render", "Twirl_v2": "Render", "Posterize_v2": "Render", "Kaleidoscope_v2": "Render", "EdgeDetection_v4": "Render", "Wobble_v2": "Render" };
const TRIGGER_OUT: Record<string, string> = { "Levels_v2": "Next", "BarrelDistortion_v3": "Trigger", "Vignette_v3": "Trigger", "Twirl_v2": "Next", "Posterize_v2": "Trigger", "Kaleidoscope_v2": "Next", "EdgeDetection_v4": "Trigger", "Wobble_v2": "Trigger" };

const imageCase = (id: string, effects: [string, Record<string, any>][], extra: { compose?: Record<string, any>; fullscreen?: Record<string, any>; timer?: [number, string, number] } = {}): OpCase => ({
  id,
  covers: [COMPOSE, FULLSCREEN, ...effects.map(([n]) => IC + n)],
  patch: () => composePatch(effects, extra.compose, extra.fullscreen, extra.timer),
});

export const cases: OpCase[] = [
  {
    id: "clearcolor",
    covers: [MAINLOOP, "Ops.Gl.ClearColor"],
    patch: () => {
      const p = new PatchBuilder();
      stage(p, 0.2, 0.4, 0.6);
      return p.json();
    },
  },
  {
    id: "rectangle-basicmaterial",
    covers: [MATERIAL, RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const mat = material(p, 1, 0.5, 0);
      const rect = p.op(RECT, { width: 1, height: 0.6 });
      p.link(clear, "trigger", mat, "render").link(mat, "trigger", rect, "render");
      return p.json();
    },
  },
  {
    id: "transform-rectangle",
    covers: [TRANSFORM, MATERIAL, RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const tr = p.op(TRANSFORM, { posX: 0.5, posY: -0.2, rotZ: 30, scale: 0.5 });
      const mat = material(p, 0.2, 0.8, 0.4);
      const rect = p.op(RECT, { width: 1, height: 1 });
      p.link(clear, "trigger", tr, "render").link(tr, "trigger", mat, "render").link(mat, "trigger", rect, "render");
      return p.json();
    },
  },
  {
    id: "circle",
    covers: [CIRCLE, MATERIAL],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const mat = material(p, 0.9, 0.9, 0.2);
      const circle = p.op(CIRCLE, { radius: 0.6, segments: 40 });
      p.link(clear, "trigger", mat, "render").link(mat, "trigger", circle, "render");
      return p.json();
    },
  },
  {
    id: "circle-ring-percent",
    covers: [CIRCLE],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const mat = material(p, 0.3, 0.6, 1);
      const circle = p.op(CIRCLE, { radius: 0.7, innerRadius: 0.4, segments: 24, percent: 0.75 });
      p.link(clear, "trigger", mat, "render").link(mat, "trigger", circle, "render");
      return p.json();
    },
  },
  {
    id: "scale-matrix",
    covers: ["Ops.Gl.Matrix.Scale", RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const scale = p.op("Ops.Gl.Matrix.Scale", { scale: 0.5, x: 2, y: 1, z: 1 });
      const mat = material(p, 1, 0.2, 0.6);
      const rect = p.op(RECT, { width: 1, height: 1 });
      p.link(clear, "trigger", scale, "render").link(scale, "trigger", mat, "render").link(mat, "trigger", rect, "render");
      return p.json();
    },
  },
  {
    id: "sequence-two-shapes",
    covers: ["Ops.Trigger.Sequence", TRANSFORM, RECT, CIRCLE],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const left = p.op(TRANSFORM, { posX: -0.6 });
      const right = p.op(TRANSFORM, { posX: 0.6 });
      const red = material(p, 1, 0.1, 0.1);
      const blue = material(p, 0.1, 0.3, 1);
      const rect = p.op(RECT, { width: 0.8, height: 0.8 });
      const circle = p.op(CIRCLE, { radius: 0.4 });
      p.link(clear, "trigger", seq, "exe");
      p.link(seq, "trigger 0", left, "render").link(left, "trigger", red, "render").link(red, "trigger", rect, "render");
      p.link(seq, "trigger 1", right, "render").link(right, "trigger", blue, "render").link(blue, "trigger", circle, "render");
      return p.json();
    },
  },
  {
    id: "timer-rotation",
    covers: ["Ops.Anim.Timer_v2", "Ops.Math.Multiply", TRANSFORM, CUBE],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const timer = p.op("Ops.Anim.Timer_v2", { Speed: 1 });
      const mul = p.op("Ops.Math.Multiply", { number2: 90 });
      const tr = p.op(TRANSFORM, { rotX: 25 });
      const mat = material(p, 0.95, 0.6, 0.2);
      const cube = p.op(CUBE, { Width: 0.8, Height: 0.8, Length: 0.8 });
      p.link(timer, "Time", mul, "number1").link(mul, "result", tr, "rotY");
      p.link(clear, "trigger", tr, "render").link(tr, "trigger", mat, "render").link(mat, "trigger", cube, "Render");
      return p.json();
    },
  },
  {
    // Same as timer-rotation, but the Timer is created before the MainLoop. Ops run their
    // per-frame update in creation order, so here the cube uses this frame's time instead
    // of last frame's: the two cases render slightly different angles.
    id: "anim-order-timer-first",
    covers: ["Ops.Anim.Timer_v2", MAINLOOP],
    patch: () => {
      const p = new PatchBuilder();
      const timer = p.op("Ops.Anim.Timer_v2", { Speed: 1 });
      const clear = stage(p);
      const mul = p.op("Ops.Math.Multiply", { number2: 90 });
      const tr = p.op(TRANSFORM, { rotX: 25 });
      const mat = material(p, 0.95, 0.6, 0.2);
      const cube = p.op(CUBE, { Width: 0.8, Height: 0.8, Length: 0.8 });
      p.link(timer, "Time", mul, "number1").link(mul, "result", tr, "rotY");
      p.link(clear, "trigger", tr, "render").link(tr, "trigger", mat, "render").link(mat, "trigger", cube, "Render");
      return p.json();
    },
  },
  {
    id: "nested-transforms",
    covers: [TRANSFORM, "Ops.Gl.Matrix.Scale"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const outer = p.op(TRANSFORM, { posX: 0.4, rotZ: 45 });
      const inner = p.op(TRANSFORM, { posY: 0.3, rotZ: -20, scale: 0.7 });
      const sc = p.op("Ops.Gl.Matrix.Scale", { x: 1.5, y: 0.5 });
      const mat = material(p, 0.4, 0.9, 1);
      const rect = p.op(RECT);
      p.link(clear, "trigger", outer, "render").link(outer, "trigger", inner, "render").link(inner, "trigger", sc, "render");
      p.link(sc, "trigger", mat, "render").link(mat, "trigger", rect, "render");
      return p.json();
    },
  },
  {
    id: "depth-test",
    covers: [CUBE, RECT, MAINLOOP],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const cubeTr = p.op(TRANSFORM, { rotX: 30, rotY: 40 });
      const cubeMat = material(p, 0.9, 0.3, 0.3);
      const cube = p.op(CUBE, { Width: 0.9, Height: 0.9, Length: 0.9 });
      const rectTr = p.op(TRANSFORM, { posX: 0.3, posZ: 0.1 });
      const rectMat = material(p, 0.3, 0.9, 0.4);
      const rect = p.op(RECT, { width: 0.8, height: 0.4 });
      p.link(clear, "trigger", seq, "exe");
      p.link(seq, "trigger 0", cubeTr, "render").link(cubeTr, "trigger", cubeMat, "render").link(cubeMat, "trigger", cube, "Render");
      p.link(seq, "trigger 1", rectTr, "render").link(rectTr, "trigger", rectMat, "render").link(rectMat, "trigger", rect, "render");
      return p.json();
    },
  },
  {
    id: "alpha-blending",
    covers: [MATERIAL, MAINLOOP],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.15, 0.15, 0.2);
      const seq = p.op("Ops.Trigger.Sequence");
      const a = p.op(TRANSFORM, { posX: -0.2, posZ: 0.01 });
      const b = p.op(TRANSFORM, { posX: 0.2, posZ: 0.02 });
      const red = p.op(MATERIAL, { r: 1, g: 0.1, b: 0.1, a: 0.5 });
      const blue = p.op(MATERIAL, { r: 0.1, g: 0.3, b: 1, a: 0.5 });
      const ra = p.op(RECT, { width: 0.8, height: 0.8 });
      const rb = p.op(RECT, { width: 0.8, height: 0.8 });
      p.link(clear, "trigger", seq, "exe");
      p.link(seq, "trigger 0", a, "render").link(a, "trigger", red, "render").link(red, "trigger", ra, "render");
      p.link(seq, "trigger 1", b, "render").link(b, "trigger", blue, "render").link(blue, "trigger", rb, "render");
      return p.json();
    },
  },
  {
    // BasicMaterial's default colour is Math.random(): with a seeded random, the native player
    // must draw random numbers in exactly the same order as the JavaScript ops.
    id: "material-random-default",
    covers: [MATERIAL],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const left = p.op(TRANSFORM, { posX: -0.5 });
      const right = p.op(TRANSFORM, { posX: 0.5 });
      const m1 = p.op(MATERIAL);
      const m2 = p.op(MATERIAL);
      const r1 = p.op(RECT, { width: 0.7, height: 0.7 });
      const r2 = p.op(RECT, { width: 0.7, height: 0.7 });
      p.link(clear, "trigger", seq, "exe");
      p.link(seq, "trigger 0", left, "render").link(left, "trigger", m1, "render").link(m1, "trigger", r1, "render");
      p.link(seq, "trigger 1", right, "render").link(right, "trigger", m2, "render").link(m2, "trigger", r2, "render");
      return p.json();
    },
  },
  {
    id: "circle-steps",
    covers: [CIRCLE],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const mat = material(p, 1, 0.8, 0.3);
      const circle = p.op(CIRCLE, { radius: 0.7, innerRadius: 0.6, segments: 36, steps: 3 });
      p.link(clear, "trigger", mat, "render").link(mat, "trigger", circle, "render");
      return p.json();
    },
  },
  {
    id: "rectangle-pivot-grid",
    covers: [RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const mat = material(p, 0.7, 0.4, 1);
      const rect = p.op(RECT, { width: 1.2, height: 0.5, "pivot x": "left", "pivot y": "top", "num columns": 4, "num rows": 2 });
      p.link(clear, "trigger", mat, "render").link(mat, "trigger", rect, "render");
      return p.json();
    },
  },
  {
    id: "mainloop-transparent",
    covers: [MAINLOOP, "Ops.Gl.ClearColor"],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP, { Transparent: true });
      const clear = p.op("Ops.Gl.ClearColor", { r: 0.2, g: 0.5, b: 0.3, a: 0.5 });
      const mat = material(p, 1, 1, 1);
      const rect = p.op(RECT, { width: 0.5, height: 0.5 });
      p.link(loop, "trigger", clear, "render").link(clear, "trigger", mat, "render").link(mat, "trigger", rect, "render");
      return p.json();
    },
  },
  {
    id: "math-chain-color",
    covers: ["Ops.Anim.Timer_v2", "Ops.Math.Sine", "Ops.Math.Sum", "Ops.Math.Multiply", "Ops.Number.Number"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const timer = p.op("Ops.Anim.Timer_v2", { Speed: 1 });
      const sine = p.op("Ops.Math.Sine", { frequency: 2, amplitude: 0.5 });
      const half = p.op("Ops.Number.Number", { value: 0.5 });
      const sum = p.op("Ops.Math.Sum");
      const width = p.op("Ops.Math.Multiply", { number2: 1.5 });
      const mat = material(p, 0.5, 1, 0.8);
      const rect = p.op(RECT, { height: 0.5 });
      p.link(timer, "Time", sine, "value").link(sine, "result", sum, "number1").link(half, "result", sum, "number2");
      p.link(sum, "result", mat, "r").link(sum, "result", width, "number1").link(width, "result", rect, "width");
      p.link(clear, "trigger", mat, "render").link(mat, "trigger", rect, "render");
      return p.json();
    },
  },
  {
    // MainLoop v1 plus logic ops driving a material: colour flips every half second
    id: "mainloop-v1-logic",
    covers: ["Ops.Gl.MainLoop", "Ops.Math.Modulo", "Ops.Math.Abs", "Ops.Number.Integer", "Ops.Math.Compare.Equals", "Ops.Boolean.Not", "Ops.Number.Number"],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op("Ops.Gl.MainLoop");
      const clear = p.op("Ops.Gl.ClearColor", { r: 0.1, g: 0.1, b: 0.15, a: 1 });
      const timer = p.op("Ops.Anim.Timer_v2");
      const twice = p.op("Ops.Math.Multiply", { number2: 2 });
      const int = p.op("Ops.Number.Integer");
      const mod = p.op("Ops.Math.Modulo", { number2: 2 });
      const eq = p.op("Ops.Math.Compare.Equals", { number2: 1 });
      const not = p.op("Ops.Boolean.Not");
      const back = p.op("Ops.Math.Sum", { number2: -0.7 });
      const abs = p.op("Ops.Math.Abs");
      const width = p.op("Ops.Number.Number", { value: 1.2 });
      const mat = material(p, 0.5, 0.5, 0.9);
      const rect = p.op(RECT, { height: 0.6 });
      p.link(loop, "trigger", clear, "render").link(clear, "trigger", mat, "render").link(mat, "trigger", rect, "render");
      p.link(timer, "Time", twice, "number1").link(twice, "result", int, "Integer").link(int, "Number out", mod, "number1");
      p.link(mod, "result", eq, "number1").link(eq, "result", mat, "r").link(eq, "result", not, "Boolean").link(not, "Result", mat, "g");
      p.link(timer, "Time", back, "number1").link(back, "result", abs, "number").link(abs, "result", mat, "b");
      p.link(width, "result", rect, "width");
      return p.json();
    },
  },
  // -- image composition --------------------------------------------------------------------
  imageCase("image-color", [["Color_v2", { r: 0.9, g: 0.4, b: 0.1 }]]),
  imageCase("image-compose-bgcolor", [], { compose: { R: 0.2, G: 0.3, B: 0.8, A: 1 } }),
  imageCase("image-waveform-invert-levels", [["WaveformGradient_v4", { Frequency: 6, Rotate: 0.2, r: 1, g: 0.6, b: 0.2 }], ["Invert_v2", { "Invert G": false }], ["Levels_v2", { "In Min": 0.1, Midpoint: 0.4, "Out Max": 0.9 }]]),
  imageCase("image-fbm-vignette", [["Noise.FBMNoise_v2", { scale: 3, r: 0.5, g: 0.8, b: 1 }], ["Vignette_v3", { Radius: 0.4, Strength: 1, Sharp: 0.4 }]]),
  imageCase("image-pixelate-posterize", [["WaveformGradient_v4", { Mode: "Triangle", Frequency: 3, Rotate: 0.6 }], ["Pixelate_v2", { width: 40, height: 22 }], ["Posterize_v2", { levels: 4 }]]),
  imageCase("image-kaleidoscope-twirl", [["Noise.FBMNoise_v2", { scale: 1.5 }], ["Kaleidoscope_v2", { Sides: 6, Angle: 0.2 }], ["Twirl_v2", { Amount: 300, Radius: 0.4 }]]),
  imageCase("image-edges-barrel", [["Noise.FBMNoise_v2", { scale: 3 }], ["EdgeDetection_v4", { Strength: 6, Width: 0.3 }], ["BarrelDistortion_v3", { Intensity: 60 }]]),
  imageCase("image-blendmodes", [["WaveformGradient_v4", { Frequency: 3, r: 0.2, g: 0.8, b: 1 }], ["Color_v2", { r: 1, g: 0.5, b: 0, "Blend Mode": "multiply", Amount: 0.8 }], ["Noise.FBMNoise_v2", { "Blend Mode": "screen", Amount: 0.5, scale: 4 }], ["Color_v2", { r: 0.5, g: 0.5, b: 0.5, "Blend Mode": "difference", Amount: 0.6 }]]),
  imageCase("image-brightness-rgb", [["Noise.FBMNoise_v2", { scale: 2.5 }], ["BrightnessContrast", { contrast: 0.7, brightness: 0.55 }], ["RgbMultiply", { r: 1.2, g: 0.6, b: 0.9 }]]),
  imageCase("image-wobble-animated", [["WaveformGradient_v4", { Frequency: 8, Rotate: 0.1 }], ["Wobble_v2", { Multiply: 0.03 }]], { timer: [1, "time", 1] }),
  imageCase("image-zoomblur", [["Noise.FBMNoise_v2", { scale: 5 }], ["ZoomBlur_v2", { Strength: 0.6, X: 0.1, Y: -0.1 }]]),
  imageCase("image-manual-size-fit", [["WaveformGradient_v4", { Frequency: 2 }]], { compose: { Size: "Manual", Width: 256, Height: 256, Filter: "nearest" }, fullscreen: { Scale: "Fit" } }),
  {
    id: "texture-jpg-fullscreen",
    covers: ["Ops.Gl.Texture_v3", FULLSCREEN],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const tex = p.op("Ops.Gl.Texture_v3", { File: "photo.jpg", Filter: "linear" });
      const fs = p.op(FULLSCREEN, { Scale: "Fit" });
      p.link(clear, "trigger", fs, "render").link(tex, "Texture", fs, "Texture");
      return p.json();
    },
  },
  {
    id: "texture-png-compose",
    covers: ["Ops.Gl.Texture_v3", COMPOSE, IC + "Invert_v2"],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const seq = p.op("Ops.Trigger.Sequence");
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png", Filter: "nearest", Wrap: "clamp to edge" });
      const ic = p.op(COMPOSE);
      const inv = p.op(IC + "Invert_v2", { Amount: 0.5 });
      const fs = p.op(FULLSCREEN, { Scale: "Stretch" });
      p.link(loop, "trigger", seq, "exe").link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", fs, "render");
      p.link(tex, "Texture", ic, "Base Texture").link(ic, "Next", inv, "render").link(ic, "texture_out", fs, "Texture");
      return p.json();
    },
  },
  {
    id: "texture-alpha-flip-premultiplied",
    covers: ["Ops.Gl.Texture_v3", FULLSCREEN],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.2, 0.25, 0.3);
      const seq = p.op("Ops.Trigger.Sequence");
      const a = p.op("Ops.Gl.Texture_v3", { File: "alpha.png", Flip: true });
      const b = p.op("Ops.Gl.Texture_v3", { File: "alpha.png", "Pre Multiplied Alpha": true });
      const left = p.op(FULLSCREEN, { Scale: "Fit", Offset: -0.5 });
      const right = p.op(FULLSCREEN, { Scale: "Fit", Offset: 0.5 });
      p.link(clear, "trigger", seq, "exe").link(seq, "trigger 0", left, "render").link(seq, "trigger 1", right, "render");
      p.link(a, "Texture", left, "Texture").link(b, "Texture", right, "Texture");
      return p.json();
    },
  },
  imageCase("image-manual-size-cover", [["Noise.FBMNoise_v2", { scale: 2 }]], { compose: { Size: "Manual", Width: 300, Height: 400 }, fullscreen: { Scale: "Cover", Offset: 0.3 } }),
  {
    id: "text-mesh-default",
    covers: ["Ops.Gl.Meshes.TextMesh_v2"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const t = p.op(TRANSFORM, { scale: 0.5 });
      const text = p.op("Ops.Gl.Meshes.TextMesh_v2", { r: 1, g: 0.8, b: 0.3 });
      p.link(clear, "trigger", t, "render").link(t, "trigger", text, "Render");
      return p.json();
    },
  },
  {
    id: "text-mesh-multiline-layout",
    covers: ["Ops.Gl.Meshes.TextMesh_v2", TRANSFORM],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.1, 0.2);
      const t = p.op(TRANSFORM, { posX: -0.9, scale: 0.25, rotZ: 8 });
      const text = p.op("Ops.Gl.Meshes.TextMesh_v2", {
        Text: "Hello cables\nnative 123\n{[ok]}?", align: "left", "vertical align": "Top",
        "Line Height": 1.3, "Letter Spacing": 0.05, "Scale Text": 0.9, a: 0.85,
      });
      p.link(clear, "trigger", t, "render").link(t, "trigger", text, "Render");
      return p.json();
    },
  },
  {
    id: "text-mesh-shared-atlas-fonts",
    covers: ["Ops.Gl.Meshes.TextMesh_v2", TRANSFORM],
    patch: () => {
      // two ops share Arial's glyph atlas (each adds its characters), a third uses a serif font
      const p = new PatchBuilder();
      const clear = stage(p, 0.9, 0.9, 0.85);
      const seq = p.op("Ops.Trigger.Sequence");
      const t1 = p.op(TRANSFORM, { posY: 0.6, scale: 0.3 });
      const t2 = p.op(TRANSFORM, { posY: 0.1, scale: 0.3 });
      const t3 = p.op(TRANSFORM, { posX: 0.9, posY: -0.8, scale: 0.35 });
      const a = p.op("Ops.Gl.Meshes.TextMesh_v2", { Text: "shared atlas", r: 0.1, g: 0.1, b: 0.6 });
      const b = p.op("Ops.Gl.Meshes.TextMesh_v2", { Text: "XYZ jump!", r: 0.6, g: 0.1, b: 0.1, Scale: 1.2 });
      const c = p.op("Ops.Gl.Meshes.TextMesh_v2", { Text: "Serif\nright", Font: "Times New Roman", align: "right", "vertical align": "Bottom", r: 0, g: 0, b: 0 });
      p.link(clear, "trigger", seq, "exe");
      p.link(seq, "trigger 0", t1, "render").link(t1, "trigger", a, "Render");
      p.link(seq, "trigger 1", t2, "render").link(t2, "trigger", b, "Render");
      p.link(seq, "trigger 2", t3, "render").link(t3, "trigger", c, "Render");
      return p.json();
    },
  },
  {
    id: "text-texture-mesh",
    covers: ["Ops.Gl.Textures.TextTexture_v6"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.2, 0.3, 0.4);
      const t = p.op("Ops.Gl.Textures.TextTexture_v6", { text: "cables native", r: 1, g: 0.9, b: 0.2, "background R": 0.1, "background A": 1, "Scale Mesh": 0.6 });
      p.link(clear, "trigger", t, "Render");
      return p.json();
    },
  },
  {
    id: "text-texture-fullscreen-layout",
    covers: ["Ops.Gl.Textures.TextTexture_v6", FULLSCREEN],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.15, 0.15, 0.15);
      const seq = p.op("Ops.Trigger.Sequence");
      const t = p.op("Ops.Gl.Textures.TextTexture_v6", {
        text: "  Left aligned\nbold, spaced\n12345  ", "Draw Mesh": false, align: "left", weight: "bold",
        "Letter Spacing": 4, "Padding X": 20, "Padding Y Top": 10, "Line Height Add": 6, fontSize: 64,
        "background R": 0.9, "background G": 0.9, "background B": 1, r: 0.1, g: 0.2, b: 0.5,
      });
      const fs = p.op(FULLSCREEN, { Scale: "Fit" });
      p.link(clear, "trigger", seq, "exe").link(seq, "trigger 0", t, "Render").link(seq, "trigger 1", fs, "render");
      p.link(t, "texture", fs, "Texture");
      return p.json();
    },
  },
  {
    id: "text-texture-manual-wrap",
    covers: ["Ops.Gl.Textures.TextTexture_v6", FULLSCREEN],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.3, 0.1, 0.2);
      const seq = p.op("Ops.Trigger.Sequence");
      const t = p.op("Ops.Gl.Textures.TextTexture_v6", {
        text: "A longer sentence that wraps across several lines in a manual width texture.",
        "Draw Mesh": false, Size: "Manual", Width: 600, "Auto Height": false, Height: 400, "Vertical align": "Middle",
        align: "right", font: "Times New Roman", fontSize: 48, "background A": 0,
      });
      const fs = p.op(FULLSCREEN, { Scale: "Fit" });
      p.link(clear, "trigger", seq, "exe").link(seq, "trigger 0", t, "Render").link(seq, "trigger 1", fs, "render");
      p.link(t, "texture", fs, "Texture");
      return p.json();
    },
  },
  // -- timeline: keyframe-animated ports, driven by the patch timer --------------------------------
  {
    id: "anim-transform-easings",
    covers: [TRANSFORM, RECT, MATERIAL],
    frames: [1, 20, 30, 45, 60, 90, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const t = p.op(TRANSFORM, { scale: 0.4 });
      const m = material(p, 1, 0.5, 0.2);
      const r = p.op(RECT);
      p.link(clear, "trigger", t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
      p.animate(t, "posX", [[0, -2], [1.5, 2]], LOOP.repeat);
      p.animate(t, "rotZ", [[0, 0, EASE.cubicInOut], [1, 180, EASE.elasticOut], [2, 90]]);
      p.animate(t, "scale", [[0.25, 0.3, EASE.smoothstep], [1.25, 0.6]]);
      p.animate(m, "g", [[0, 0.2, EASE.absolute], [0.5, 0.9, EASE.absolute], [1, 0.4]]);
      return p.json();
    },
  },
  {
    id: "anim-loop-modes-easings",
    covers: [TRANSFORM, RECT, MATERIAL, "Ops.Trigger.Sequence"],
    frames: [1, 15, 30, 50, 60, 80, 100, 120],
    patch: () => {
      // one row per loop mode, one column per easing family; x is fixed, y is animated
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.05, 0.08);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const easings = [EASE.linear, EASE.spline, EASE.expoInOut, EASE.backInOut, EASE.bounceOut, EASE.quintIn, EASE.sinInOut, EASE.elasticIn];
      const loops = [LOOP.off, LOOP.repeat, LOOP.mirror, LOOP.offset];
      let slot = 0;
      loops.forEach((loop, li) => {
        easings.forEach((e, ei) => {
          const t = p.op(TRANSFORM, { posX: -1.5 + ei * 0.42, scale: 0.08 });
          const m = material(p, 0.3 + li * 0.2, 0.9 - ei * 0.08, 0.4);
          const r = p.op(RECT);
          p.link(seq, `trigger ${slot++ % 16}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
          const keys = e === EASE.spline
            ? [{ t: 0.1, v: -0.4 + li * 0.25, e, cp1: [-0.2, 0] as [number, number], cp2: [0.3, 0.15] as [number, number] }, { t: 0.7, v: -0.2 + li * 0.25, e: 0, cp1: [-0.25, -0.1] as [number, number], cp2: [0.2, 0] as [number, number] }]
            : [{ t: 0.1, v: -0.4 + li * 0.25, e }, { t: 0.7, v: -0.2 + li * 0.25, e: 0 }];
          p.animate(t, "posY", keys, loop);
        });
      });
      return p.json();
    },
  },
  {
    id: "timeline-ops",
    covers: ["Ops.TimeLine.TimeLineTime", "Ops.TimeLine.TimeLineLoop", "Ops.TimeLine.TimelineValue", TRANSFORM, CIRCLE],
    frames: [1, 30, 50, 60, 90, 120],
    patch: () => {
      // the timeline loops every 0.8 s; one circle follows the timeline time, one a
      // TimelineValue curve sampled at the timeline time
      const p = new PatchBuilder();
      const clear = stage(p);
      const loop = p.op("Ops.TimeLine.TimeLineLoop", { duration: 0.8 });
      const seq = p.op("Ops.Trigger.Sequence");
      const time = p.op("Ops.TimeLine.TimeLineTime");
      const value = p.op("Ops.TimeLine.TimelineValue");
      p.animate(value, "Value", [[0, -0.6, EASE.sinInOut], [0.4, 0.6, EASE.quartOut], [0.8, -0.6]]);
      const t1 = p.op(TRANSFORM, { posY: 0.4, scale: 0.15 });
      const t2 = p.op(TRANSFORM, { posY: -0.4, scale: 0.15 });
      const c1 = p.op(CIRCLE);
      const c2 = p.op(CIRCLE);
      p.link(clear, "trigger", loop, "Execute").link(loop, "trigger", seq, "exe");
      p.link(seq, "trigger 0", t1, "render").link(t1, "trigger", c1, "render");
      p.link(seq, "trigger 1", t2, "render").link(t2, "trigger", c2, "render");
      p.link(time, "time", t1, "posX").link(time, "time", value, "Time").link(value, "Result", t2, "posX");
      return p.json();
    },
  },
  // --- anim ---
  {
    id: "anim-sineanim",
    covers: ["Ops.Anim.SineAnim", TRANSFORM, RECT, MATERIAL],
    frames: [1, 20, 45, 90],
    patch: () => {
      // sine on x, cosine (phase, frequency) on y; the second runs from the first's trigger
      const p = new PatchBuilder();
      const clear = stage(p);
      const s1 = p.op("Ops.Anim.SineAnim", { frequency: 2.3, amplitude: 1.2 });
      const s2 = p.op("Ops.Anim.SineAnim", { Mode: "Cosine", frequency: 3.1, phase: 0.5, amplitude: 0.6 });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", s1, "exe").link(s1, "Trigger out", s2, "exe").link(s2, "Trigger out", seq, "exe");
      p.link(s1, "result", animRect(p, seq, 0, { posY: 0.5 }, [1, 0.4, 0.2]), "posX");
      p.link(s2, "result", animRect(p, seq, 1, { posX: -0.8 }, [0.2, 0.8, 1]), "posY");
      return p.json();
    },
  },
  {
    id: "anim-lfo-v4",
    covers: ["Ops.Anim.LFO_v4", "Ops.Anim.Timer_v2", TRANSFORM, RECT, MATERIAL],
    frames: [1, 25, 50, 77, 110],
    patch: () => {
      // one column per waveform / timer mode; each LFO drives its rectangle's y
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.05, 0.08);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2", { Speed: 0.8 });
      const lfos: Record<string, any>[] = [
        { Frequency: 0.7 },
        { Waveform: "triangle", Frequency: 1.3, "Range Min": -0.5, "Range Max": 0.9 },
        { Waveform: "square", "Pulse Width": 0.3, Frequency: 1.1 },
        { Waveform: "random", Seed: 3, Frequency: 2.2 },
        { Waveform: "smooth random", Seed: 7, Frequency: 1.6, Phase: 0.25 },
        { Waveform: "ramp up", Timer: "Timeline", Frequency: 0.9 },
        { Waveform: "ramp down", Timer: "Time Input", Frequency: 1.5 },
        { Play: 0, Phase: 0.3 },
      ];
      lfos.forEach((v, i) => {
        const l = p.op("Ops.Anim.LFO_v4", v);
        if (v.Timer === "Time Input") p.link(timer, "Time", l, "Time");
        p.link(l, "Result", animRect(p, seq, i, { posX: -1.5 + i * 0.42, scale: 0.1 }, [0.3 + i * 0.09, 0.9 - i * 0.08, 0.4]), "posY");
        if (i === 1) p.link(l, "Cycle Position", animRect(p, seq, 8, { posY: -0.85, scale: 0.06 }, [1, 1, 1]), "posX");
      });
      return p.json();
    },
  },
  {
    id: "anim-smooth",
    covers: ["Ops.Anim.Smooth", "Ops.Number.Number", TRANSFORM, RECT, MATERIAL],
    frames: [1, 10, 31, 40, 60, 77, 90, 120],
    patch: () => {
      // a stepping target (middle row); the rows above/below follow it through Smooth
      const p = new PatchBuilder();
      const clear = stage(p);
      const n = p.op("Ops.Number.Number");
      p.animate(n, "value", [[0, -0.8, EASE.absolute], [0.51, 0.8, EASE.absolute], [1.27, -0.3, EASE.absolute]]);
      const s1 = p.op("Ops.Anim.Smooth", { "Inc factor": 6 });
      const s2 = p.op("Ops.Anim.Smooth", { "Separate inc/dec": 1, "Inc factor": 12, "Dec factor": 2.5 });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", s1, "Update").link(s1, "Next", s2, "Update").link(s2, "Next", seq, "exe");
      p.link(n, "result", s1, "Value").link(n, "result", s2, "Value");
      p.link(n, "result", animRect(p, seq, 0, { posY: 0, scale: 0.15 }, [1, 1, 1]), "posX");
      p.link(s1, "Result", animRect(p, seq, 1, { posY: 0.45, scale: 0.15 }, [1, 0.5, 0.2]), "posX");
      p.link(s2, "Result", animRect(p, seq, 2, { posY: -0.45, scale: 0.15 }, [0.2, 0.7, 1]), "posX");
      return p.json();
    },
  },
  {
    id: "anim-randomanim-v2",
    covers: ["Ops.Anim.RandomAnim_v2", TRANSFORM, RECT, MATERIAL],
    frames: [1, 20, 40, 70, 100, 120],
    patch: () => {
      // random x, random y with pause and easing, random scale with bounce
      const p = new PatchBuilder();
      const clear = stage(p);
      const r1 = p.op("Ops.Anim.RandomAnim_v2", { min: -1.2, max: 1.2, duration: 0.37 });
      const r2 = p.op("Ops.Anim.RandomAnim_v2", { min: -0.7, max: 0.7, duration: 0.43, "pause between": 0.21, easing: "Cubic In Out" });
      const r3 = p.op("Ops.Anim.RandomAnim_v2", { min: 0.05, max: 0.4, duration: 0.29, easing: "Bounce Out" });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", r1, "exe").link(r1, "Next", r2, "exe").link(r2, "Next", r3, "exe").link(r3, "Next", seq, "exe");
      p.link(r1, "result", animRect(p, seq, 0, { posY: 0.3, scale: 0.15 }, [1, 0.4, 0.2]), "posX");
      p.link(r2, "result", animRect(p, seq, 1, { posX: 0.6, scale: 0.15 }, [0.2, 0.8, 1]), "posY");
      p.link(r3, "result", animRect(p, seq, 2, { posX: -0.6, posY: -0.3 }, [0.9, 0.9, 0.3]), "scale");
      return p.json();
    },
  },
  {
    id: "anim-simpleanim-v2",
    covers: ["Ops.Anim.SimpleAnim_v2", TRANSFORM, RECT, MATERIAL],
    frames: [1, 20, 40, 50, 55, 60, 90, 120],
    patch: () => {
      // top: one-shot with easing (a white square appears once it finished); middle: looping;
      // bottom: waits for a reset that never comes, so it stays at start
      const p = new PatchBuilder();
      const clear = stage(p);
      const a1 = p.op("Ops.Anim.SimpleAnim_v2", { "Wait for Reset": 0, start: -1.2, end: 1.2, duration: 0.83, easing: "Bounce Out" });
      const a2 = p.op("Ops.Anim.SimpleAnim_v2", { "Wait for Reset": 0, loop: 1, start: -0.5, end: 0.5, duration: 0.47 });
      const a3 = p.op("Ops.Anim.SimpleAnim_v2", { start: 0.3, end: -1, duration: 0.2 });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", a1, "exe").link(a1, "Next", a2, "exe").link(a2, "Next", a3, "exe").link(a3, "Next", seq, "exe");
      p.link(a1, "result", animRect(p, seq, 0, { posY: 0.4, scale: 0.15 }, [1, 0.4, 0.2]), "posX");
      p.link(a1, "finished", animRect(p, seq, 1, { posX: 1.2, posY: -0.8 }, [1, 1, 1]), "scale");
      p.link(a2, "result", animRect(p, seq, 2, { scale: 0.15 }, [0.2, 0.8, 1]), "posX");
      p.link(a3, "result", animRect(p, seq, 3, { posY: -0.4, scale: 0.15 }, [0.9, 0.9, 0.3]), "posX");
      return p.json();
    },
  },
  {
    id: "anim-boolanim",
    covers: ["Ops.Anim.BoolAnim", "Ops.Number.Number", TRANSFORM, RECT, MATERIAL],
    frames: [1, 20, 33, 45, 60, 80, 85, 100, 120],
    patch: () => {
      // a bool toggled by the timeline (false, true at 0.53 s, false at 1.31 s), animated three ways
      const p = new PatchBuilder();
      const clear = stage(p);
      const n = p.op("Ops.Number.Number");
      p.animate(n, "value", [[0, 0, EASE.absolute], [0.53, 1, EASE.absolute], [1.31, 0, EASE.absolute]]);
      const b1 = p.op("Ops.Anim.BoolAnim", { duration: 0.4, "value false": -1, "value true": 1 });
      const b2 = p.op("Ops.Anim.BoolAnim", { Direction: "Only True", duration: 0.3, easing: "Expo Out", "value false": -0.8, "value true": 0.8 });
      const b3 = p.op("Ops.Anim.BoolAnim", { Direction: "Only False", duration: 0.6, easing: "smoothstep", "value false": -0.9, "value true": 0.9 });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", b1, "exe").link(b1, "trigger", b2, "exe").link(b2, "trigger", b3, "exe").link(b3, "trigger", seq, "exe");
      for (const b of [b1, b2, b3]) p.link(n, "result", b, "bool");
      p.link(b1, "value", animRect(p, seq, 0, { posY: 0.4, scale: 0.15 }, [1, 0.4, 0.2]), "posX");
      p.link(b1, "finished", animRect(p, seq, 1, { posX: 1.2, posY: -0.8 }, [1, 1, 1]), "scale");
      p.link(b2, "value", animRect(p, seq, 2, { scale: 0.15 }, [0.2, 0.8, 1]), "posX");
      p.link(b3, "value", animRect(p, seq, 3, { posY: -0.4, scale: 0.15 }, [0.9, 0.9, 0.3]), "posX");
      return p.json();
    },
  },
  {
    id: "anim-animnumber",
    covers: ["Ops.Anim.AnimNumber", "Ops.Number.Number", TRANSFORM, RECT, MATERIAL],
    frames: [1, 20, 38, 50, 70, 86, 100, 120],
    patch: () => {
      // a stepping value (middle row) eased by AnimNumber, linear and elastic
      const p = new PatchBuilder();
      const clear = stage(p);
      const n = p.op("Ops.Number.Number");
      p.animate(n, "value", [[0, -0.6, EASE.absolute], [0.61, 0.7, EASE.absolute], [1.41, -0.2, EASE.absolute]]);
      const a1 = p.op("Ops.Anim.AnimNumber");
      const a2 = p.op("Ops.Anim.AnimNumber", { duration: 0.9, easing: "Elastic Out" });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", a1, "exe").link(a1, "Next", a2, "exe").link(a2, "Next", seq, "exe");
      p.link(n, "result", a1, "Value").link(n, "result", a2, "Value");
      p.link(n, "result", animRect(p, seq, 0, { scale: 0.15 }, [1, 1, 1]), "posX");
      p.link(a1, "result", animRect(p, seq, 1, { posY: 0.4, scale: 0.15 }, [1, 0.4, 0.2]), "posX");
      p.link(a2, "result", animRect(p, seq, 2, { posY: -0.4, scale: 0.15 }, [0.2, 0.8, 1]), "posX");
      return p.json();
    },
  },
  // --- trigger ---
  {
    id: "trigger-repeat",
    covers: ["Ops.Trigger.Repeat_v2", "Ops.Trigger.Sequence", "Ops.Math.Multiply", "Ops.Math.Sum", TRANSFORM, MATERIAL, RECT],
    patch: () => {
      // two rows of overlapping squares, x and red from the repeat index: the forward row draws
      // index 4 last (on top, right), the backward row (Repeats 4.5 -> 4) draws index 0 last (on top, left)
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      ([["Forward", 5, 0.45], ["Backward", 4.5, -0.45]] as const).forEach(([dir, n, y], i) => {
        const rep = p.op("Ops.Trigger.Repeat_v2", { Repeats: n, Direction: dir });
        const mx = p.op("Ops.Math.Multiply", { number2: 0.3 });
        const sx = p.op("Ops.Math.Sum", { number2: -0.6 });
        const mc = p.op("Ops.Math.Multiply", { number2: 0.25 });
        const t = p.op(TRANSFORM, { posY: y, scale: 0.4 });
        const m = material(p, 0, 0.4, 0.8 - i * 0.5);
        const r = p.op(RECT);
        p.link(seq, `trigger ${i}`, rep, "Execute").link(rep, "Next", t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(rep, "index", mx, "number1").link(mx, "result", sx, "number1").link(sx, "result", t, "posX");
        p.link(rep, "index", mc, "number1").link(mc, "result", m, "r");
      });
      return p.json();
    },
  },
  {
    id: "trigger-changed-counter",
    covers: ["Ops.Trigger.TriggerCounter", "Ops.Boolean.TriggerChangedTrue", "Ops.Boolean.TriggerChangedFalse", "Ops.Number.Integer", "Ops.Math.Modulo"],
    frames: [1, 19, 20, 21, 39, 40, 45, 60, 80, 100],
    patch: () => {
      // a frame counter makes a bool that is true for frames 20-39, 60-79, ...;
      // red x = rising edges, blue x = falling edges, green x = frames since the last rising edge (reset)
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const toggle = frameToggle(p, seq, "trigger 0");
      const up = p.op("Ops.Boolean.TriggerChangedTrue");
      const down = p.op("Ops.Boolean.TriggerChangedFalse");
      p.link(toggle, "result", up, "Value").link(toggle, "result", down, "Value");
      const cntUp = p.op("Ops.Trigger.TriggerCounter");
      const cntDown = p.op("Ops.Trigger.TriggerCounter");
      const cntSince = p.op("Ops.Trigger.TriggerCounter");
      p.link(up, "Next", cntUp, "exe").link(down, "Next", cntDown, "exe").link(up, "Next", cntSince, "reset");
      const bar = (y: number, rgb: [number, number, number], count: string, step: number) => {
        const t = p.op(TRANSFORM, { posY: y, scale: 0.2 });
        const mx = p.op("Ops.Math.Multiply", { number2: step });
        const sx = p.op("Ops.Math.Sum", { number2: -1.2 });
        const m = material(p, ...rgb);
        const r = p.op(RECT);
        p.link(count, "timesTriggered", mx, "number1").link(mx, "result", sx, "number1").link(sx, "result", t, "posX");
        p.link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        return t;
      };
      p.link(seq, "trigger 1", bar(0.5, [1, 0.2, 0.2], cntUp, 0.4), "render");
      p.link(seq, "trigger 2", bar(-0.5, [0.2, 0.4, 1], cntDown, 0.4), "render");
      // the counter itself passes the trigger on to its bar
      p.link(seq, "trigger 3", cntSince, "exe").link(cntSince, "trigger", bar(0, [0.2, 1, 0.3], cntSince, 0.04), "render");
      return p.json();
    },
  },
  {
    id: "trigger-once-gate-if",
    covers: ["Ops.Trigger.TriggerOnce", "Ops.Trigger.GateTrigger", "Ops.Boolean.IfTrueThen_v2", "Ops.Boolean.TriggerChangedFalse", "Ops.Trigger.TriggerCounter"],
    frames: [1, 19, 20, 39, 40, 60, 80],
    patch: () => {
      // bool true for frames 20-39, 60-79: it gates TriggerOnce (reset on the falling edge), whose
      // count moves the top square and whose "Was Triggered" turns it yellow; IfTrueThen draws a green
      // square (then) or a magenta circle (else)
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const toggle = frameToggle(p, seq, "trigger 0");
      const gate = p.op("Ops.Trigger.GateTrigger");
      const once = p.op("Ops.Trigger.TriggerOnce");
      const down = p.op("Ops.Boolean.TriggerChangedFalse");
      const cnt = p.op("Ops.Trigger.TriggerCounter");
      p.link(toggle, "result", gate, "Pass Through").link(toggle, "result", down, "Value");
      p.link(seq, "trigger 1", gate, "Execute").link(gate, "Trigger out", once, "Exec").link(down, "Next", once, "Reset");
      p.link(once, "Next", cnt, "exe");
      const t = p.op(TRANSFORM, { posY: 0.5, scale: 0.3 });
      const mx = p.op("Ops.Math.Multiply", { number2: 0.4 });
      const sx = p.op("Ops.Math.Sum", { number2: -0.8 });
      const m = material(p, 1, 0, 0);
      const r = p.op(RECT);
      p.link(cnt, "timesTriggered", mx, "number1").link(mx, "result", sx, "number1").link(sx, "result", t, "posX");
      p.link(once, "Was Triggered", m, "g");
      p.link(seq, "trigger 2", t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
      const iff = p.op("Ops.Boolean.IfTrueThen_v2");
      p.link(toggle, "result", iff, "boolean").link(seq, "trigger 3", iff, "exe");
      const tThen = p.op(TRANSFORM, { posX: -0.5, posY: -0.4, scale: 0.4 });
      const mThen = material(p, 0.2, 0.9, 0.3);
      const rThen = p.op(RECT);
      const tElse = p.op(TRANSFORM, { posX: 0.5, posY: -0.4, scale: 0.4 });
      const mElse = material(p, 0.9, 0.2, 0.9);
      const cElse = p.op(CIRCLE, { radius: 0.5 });
      p.link(iff, "then", tThen, "render").link(tThen, "trigger", mThen, "render").link(mThen, "trigger", rThen, "render");
      p.link(iff, "else", tElse, "render").link(tElse, "trigger", mElse, "render").link(mElse, "trigger", cElse, "render");
      return p.json();
    },
  },
  // --- arrays ---
  {
    id: "arrays-array-getnumbers",
    covers: ["Ops.Array.Array_v3", "Ops.Array.Array3GetNumbers", "Ops.Number.Integer", "Ops.Anim.Timer_v2", TRANSFORM, RECT, MATERIAL],
    frames: [1, 20, 40, 70, 100],
    patch: () => {
      const p = new PatchBuilder();
      // background colour: "0-1" mode, 9 values, reversed -> [1, .875, ...]; index 1 -> .625 .5 .375
      const a0 = p.op("Ops.Array.Array_v3", { "Array length": 9, "Mode select": "0-1", Reverse: true });
      const g0 = p.op("Ops.Array.Array3GetNumbers", { Index: 1 });
      const clear = stage(p);
      p.link(a0, "Array", g0, "Array").link(g0, "X", clear, "r").link(g0, "Y", clear, "g").link(g0, "Z", clear, "b");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const rect = (slot: number, r: number, g: number, b: number, values: Record<string, number> = {}) => {
        const t = p.op(TRANSFORM, values);
        const m = material(p, r, g, b);
        const q = p.op(RECT);
        p.link(seq, `trigger ${slot}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", q, "render");
        return t;
      };
      // "Number" mode: every value is the default value 0.3 -> pos (0.3, 0.3), scale 0.3
      const a1 = p.op("Ops.Array.Array_v3", { "Array length": 6, "Default Value": 0.3 });
      const g1 = p.op("Ops.Array.Array3GetNumbers");
      const t1 = rect(0, 0.9, 0.2, 0.2);
      p.link(a1, "Array", g1, "Array").link(g1, "X", t1, "posX").link(g1, "Y", t1, "posY").link(g1, "Z", t1, "scale");
      // "Array length out" (6) * 0.05 -> scale 0.3 of a blue square on the left
      const lenMul = p.op("Ops.Math.Multiply", { number2: 0.05 });
      const t2 = rect(1, 0.2, 0.3, 0.9, { posX: -0.9 });
      p.link(a1, "Array length out", lenMul, "number1").link(lenMul, "result", t2, "scale");
      // "1,2,3,4" mode [0..6]; index = floor(time * 2), clamped to the last triple [4, 5, 6]
      const a2 = p.op("Ops.Array.Array_v3", { "Array length": 7, "Mode select": "1,2,3,4" });
      const g2 = p.op("Ops.Array.Array3GetNumbers");
      const timer = p.op("Ops.Anim.Timer_v2");
      const tm = p.op("Ops.Math.Multiply", { number2: 2 });
      const int = p.op("Ops.Number.Integer");
      p.link(timer, "Time", tm, "number1").link(tm, "result", int, "Integer").link(int, "Number out", g2, "Index");
      const mx = p.op("Ops.Math.Multiply", { number2: -0.2 });
      const my = p.op("Ops.Math.Multiply", { number2: -0.1 });
      const ms = p.op("Ops.Math.Multiply", { number2: 0.05 });
      const t3 = rect(2, 0.2, 0.9, 0.3);
      p.link(a2, "Array", g2, "Array").link(g2, "X", mx, "number1").link(g2, "Y", my, "number1").link(g2, "Z", ms, "number1");
      p.link(mx, "result", t3, "posX").link(my, "result", t3, "posY").link(ms, "result", t3, "scale");
      return p.json();
    },
  },
  {
    id: "arrays-random-numbers",
    covers: ["Ops.Array.RandomNumbersArray_v4", "Ops.Array.Array3GetNumbers", "Ops.Number.Integer", "Ops.Anim.Timer_v2", TRANSFORM, RECT, MATERIAL],
    frames: [1, 20, 40, 70, 100],
    patch: () => {
      const p = new PatchBuilder();
      // seed 0: Math.seededRandom seeds itself from Math.random (keeps the LCG in step)
      const r0 = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 6, "Min A": 0, "Max A": 1 });
      const g0 = p.op("Ops.Array.Array3GetNumbers", { Index: 1 });
      const clear = stage(p);
      p.link(r0, "Array Out", g0, "Array").link(g0, "X", clear, "r").link(g0, "Y", clear, "g").link(g0, "Z", clear, "b");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const rect = (slot: number, values: Record<string, number> = {}) => {
        const t = p.op(TRANSFORM, values);
        const m = material(p, 1, 1, 1);
        const q = p.op(RECT);
        p.link(seq, `trigger ${slot}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", q, "render");
        return [t, m];
      };
      // ABC tuples (x, y, scale) with a fixed seed; the shown tuple steps with the timer
      const r1 = p.op("Ops.Array.RandomNumbersArray_v4", {
        "Num Values": 5, Mode: "ABC", "Random Seed ": 7, "Last == First": true,
        "Min A": -1.5, "Max A": 1.5, "Min B": -0.8, "Max B": 0.8, "Min C": 0.05, "Max C": 0.3,
      });
      const g1 = p.op("Ops.Array.Array3GetNumbers");
      const timer = p.op("Ops.Anim.Timer_v2");
      const tm = p.op("Ops.Math.Multiply", { number2: 2.5 });
      const int = p.op("Ops.Number.Integer");
      p.link(timer, "Time", tm, "number1").link(tm, "result", int, "Integer").link(int, "Number out", g1, "Index");
      const [t1] = rect(0);
      p.link(r1, "Array Out", g1, "Array").link(g1, "X", t1, "posX").link(g1, "Y", t1, "posY").link(g1, "Z", t1, "scale");
      // ABCD integers in [0, 1] as colours; "Chunks Amount" (3) * 0.1 sets the scale.
      // Last == First with 4 components writes one element past the end (13 values).
      const r2 = p.op("Ops.Array.RandomNumbersArray_v4", {
        "Num Values": 3, Mode: "ABCD", "Random Seed ": 2, Integer: true, "Last == First": true,
        "Min A": 0, "Max A": 1, "Min B": 0, "Max B": 1, "Min C": 0, "Max C": 1, "Min D": 0, "Max D": 1,
      });
      const chunks = p.op("Ops.Math.Multiply", { number2: 0.1 });
      const [t2, m2] = rect(1, { posX: -1.2, posY: 0.5 });
      const g2 = p.op("Ops.Array.Array3GetNumbers", { Index: 1 });
      p.link(r2, "Chunks Amount", chunks, "number1").link(chunks, "result", t2, "scale");
      p.link(r2, "Array Out", g2, "Array").link(g2, "X", m2, "r").link(g2, "Y", m2, "g").link(g2, "Z", m2, "b");
      const [, m3] = rect(2, { posX: 1.2, posY: 0.5, scale: 0.3 });
      const g3 = p.op("Ops.Array.Array3GetNumbers", { Index: 4 });
      p.link(r2, "Array Out", g3, "Array").link(g3, "X", m3, "r").link(g3, "Y", m3, "g").link(g3, "Z", m3, "b");
      return p.json();
    },
  },
  // --- imagecompose ---
  icCase("imagecompose-fastblur", "testcard.png", [["FastBlur_v2", {}]]),
  icCase("imagecompose-fastblur-horizontal-mask", "testcard.png", [["FastBlur_v2", { Passes: 5, direction: "horizontal", Clamp: true, "Mask Invert": true }]], { side: [["WaveformGradient_v4", { Mode: "Square", Frequency: 2, "Pow factor": 0.75 }]], sideTo: [[0, "Mask"]] }),
  icCase("imagecompose-blur", "testcard.png", [["Blur", { amount: 6 }]]),
  icCase("imagecompose-blur-slow-vertical-mask", "photo.jpg", [["Blur", { amount: 25, Fast: false, direction: "vertical" }]], { side: [["WaveformGradient_v4", { Mode: "Square", Frequency: 1.5, "Pow factor": 0.75, Rotate: 0.25 }]], sideTo: [[0, "mask"]] }),
  icCase("imagecompose-hue", "photo.jpg", [["Hue", { hue: 0.33 }]]),
  icCase("imagecompose-hue-mask-offset", "testcard.png", [["Hue", { hue: 0.5 }]], { side: [["Noise.FBMNoise_v2", { scale: 2 }]], sideTo: [[0, "Mask"], [0, "Offset"]] }),
  icCase("imagecompose-clamp", "photo.jpg", [["ClampTexture_v2", { "R Min": 0.3, "R Max": 0.6, G: false, "B Min": 0.5 }]]),
  icCase("imagecompose-clamp-remap-smooth", null, [["WaveformGradient_v4", { Mode: "Sawtooth", Frequency: 2, r: 1, g: 0.6, b: 0.2 }], ["ClampTexture_v2", { Mode: "Remap smooth", "R Min": 0.2, "R Max": 0.5, "G Min": 0.4, "G Max": 0.9, "B Min": 0, "B Max": 0.3, Amount: 0.8 }]]),
  icCase("imagecompose-clamp-remap-blend", null, [["WaveformGradient_v4", { Mode: "Triangle", Frequency: 3 }], ["ClampTexture_v2", { Mode: "Remap", "R Max": 2, "G Min": 0.5, B: false, "Blend Mode": "multiply", Amount: 0.7 }]]),
  icCase("imagecompose-colormap", null, [["Noise.FBMNoise_v2", { scale: 3 }], ["ColorMap_v2", { Position: 0.3 }]], { side: [["Noise.PerlinNoise_v2", { Color: "RGB", Scale: 3 }]], sideTo: [[1, "Gradient"]] }),
  icCase("imagecompose-colormap-channels", "testcard.png", [["ColorMap_v2", { Method: "Channels", Min: 0.2, Max: 0.8, Position: 0.7, "Blend Mode": "add", Amount: 0.6 }]], { gradient: "photo.jpg" }),
  icCase("imagecompose-colormap-no-gradient", "testcard.png", [["ColorMap_v2", {}], ["Invert_v2", {}]]),
  { ...icCase("imagecompose-perlin", null, [["Noise.PerlinNoise_v2", {}]], { timer: [0, "Z", 0.5] }), frames: [1, 30, 90] },
  icCase("imagecompose-perlin-rgb-harmonics", null, [["Noise.PerlinNoise_v2", { Color: "RGB", Harmonics: "3", Scale: 4, X: 0.3, Y: -0.2, Z: 1.5 }]]),
  icCase("imagecompose-perlin-channel-range-blend", "photo.jpg", [["Noise.PerlinNoise_v2", { Color: "G", Value: "-1-1", Multiply: 1.5, "Blend Mode": "screen", Amount: 0.7, Harmonics: "2" }]]),
  icCase("imagecompose-perlin-offset-mask", null, [["Noise.PerlinNoise_v2", { Scale: 5, "Offset X": "G", "Offset Multiply": 2 }]], { side: [["WaveformGradient_v4", { Frequency: 2, r: 1, g: 0.5, b: 0 }]], sideTo: [[0, "Offset"], [0, "Mask"]] }),
  { ...icCase("imagecompose-cellular", null, [["Noise.CellularNoise_v2", {}]], { timer: [0, "Z", 0.5] }), frames: [1, 30, 90] },
  icCase("imagecompose-cellular-harmonics-tile-blend", "photo.jpg", [["Noise.CellularNoise_v2", { Harmonics: "4", Tileable: true, Scale: 3, X: 0.2, "Blend Mode": "multiply", Amount: 0.8 }]]),
  icCase("imagecompose-cellular-offset-mask", null, [["Noise.CellularNoise_v2", { Scale: 8, "Offset Z": "G", "Offset Y": "R", "Offset Multiply": 0.5 }]], { side: [["WaveformGradient_v4", { Frequency: 1.5, Rotate: 0.3 }]], sideTo: [[0, "Offset"], [0, "Mask"]] }),
  // --- gl ---
  {
    id: "gl-translate",
    covers: ["Ops.Gl.Matrix.Translate", "Ops.Gl.Matrix.Scale", RECT, MATERIAL],
    frames: [1, 30, 60],
    patch: () => {
      // left: fixed x/y; right: pushed back in z (smaller); middle: nested translates, the inner
      // x following a sine of the timer
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const branch = (slot: number, first: string, rgb: [number, number, number]) => {
        const s = p.op("Ops.Gl.Matrix.Scale", { scale: 0.3 });
        const m = material(p, ...rgb);
        const r = p.op(RECT);
        p.link(seq, `trigger ${slot}`, first, "render");
        return { s, m, r, chain: (last: string) => p.link(last, "trigger", s, "render").link(s, "trigger", m, "render").link(m, "trigger", r, "render") };
      };
      const a = p.op("Ops.Gl.Matrix.Translate", { x: -1.2, y: 0.4 });
      branch(0, a, [1, 0.3, 0.2]).chain(a);
      const b = p.op("Ops.Gl.Matrix.Translate", { x: 1.2, y: -0.2, z: -1.5 });
      branch(1, b, [0.2, 0.8, 0.3]).chain(b);
      const outer = p.op("Ops.Gl.Matrix.Translate", { y: -0.5 });
      const inner = p.op("Ops.Gl.Matrix.Translate", { z: 0.3 });
      p.link(outer, "trigger", inner, "render");
      branch(2, outer, [0.3, 0.5, 1]).chain(inner);
      const timer = p.op("Ops.Anim.Timer_v2");
      const sine = p.op("Ops.Math.Sine", { frequency: 2, amplitude: 0.8 });
      p.link(timer, "Time", sine, "value").link(sine, "result", inner, "x");
      return p.json();
    },
  },
  {
    id: "gl-rendertotexture-canvas",
    covers: ["Ops.Gl.RenderToTexture_v3", FULLSCREEN, TRANSFORM, RECT, MATERIAL],
    frames: [1, 30, 60],
    patch: () => {
      // a rotating rectangle right of centre on a clear colour, rendered into a canvas-sized
      // texture and shown mirrored ("Flip X"), so it must appear left of centre
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.05, 0.3);
      const seq = p.op("Ops.Trigger.Sequence");
      const rtt = p.op("Ops.Gl.RenderToTexture_v3");
      const inner = p.op("Ops.Gl.ClearColor", { r: 0.6, g: 0.3, b: 0.1, a: 1 });
      const t = p.op(TRANSFORM, { posX: 0.6, scale: 0.6 });
      const m = material(p, 0.2, 0.9, 0.9);
      const r = p.op(RECT);
      const fs = p.op(FULLSCREEN, { Scale: "Fit", "Flip X": true });
      p.link(clear, "trigger", seq, "exe").link(seq, "trigger 0", rtt, "render").link(seq, "trigger 1", fs, "render");
      p.link(rtt, "trigger", inner, "render").link(inner, "trigger", t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
      p.link(rtt, "texture", fs, "Texture");
      const timer = p.op("Ops.Anim.Timer_v2");
      const mul = p.op("Ops.Math.Multiply", { number2: 90 });
      p.link(timer, "Time", mul, "number1").link(mul, "result", t, "rotZ");
      return p.json();
    },
  },
  {
    id: "gl-rendertotexture-manual",
    covers: ["Ops.Gl.RenderToTexture_v3", FULLSCREEN, TRANSFORM, CIRCLE, MATERIAL],
    patch: () => {
      // left: 64x64 nearest, no auto aspect (the canvas projection squeezes the circle);
      // right: 200x200 with 4x MSAA and no depth. Both are cleared to transparent black, so the
      // main clear colour shows around the circles.
      const p = new PatchBuilder();
      const clear = stage(p, 0.15, 0.15, 0.15);
      const seq = p.op("Ops.Trigger.Sequence");
      const a = p.op("Ops.Gl.RenderToTexture_v3", { Size: "Manual", "texture width": 64, "texture height": 64, "Auto Aspect": false, filter: "nearest", Wrap: "Clamp" });
      const b = p.op("Ops.Gl.RenderToTexture_v3", { Size: "Manual", "texture width": 200, "texture height": 200, MSAA: "4x", Depth: false });
      for (const [rtt, rgb] of [[a, [1, 0.8, 0.1]], [b, [0.3, 1, 0.4]]] as [string, [number, number, number]][]) {
        const t = p.op(TRANSFORM, { posX: 0.2, scale: 0.8 });
        const m = material(p, ...rgb);
        const c = p.op(CIRCLE);
        p.link(rtt, "trigger", t, "render").link(t, "trigger", m, "render").link(m, "trigger", c, "render");
      }
      const left = p.op(FULLSCREEN, { Scale: "Fit", Offset: -0.5 });
      const right = p.op(FULLSCREEN, { Scale: "Fit", Offset: 0.5 });
      p.link(clear, "trigger", seq, "exe");
      p.link(seq, "trigger 0", a, "render").link(seq, "trigger 1", b, "render").link(seq, "trigger 2", left, "render").link(seq, "trigger 3", right, "render");
      p.link(a, "texture", left, "Texture").link(b, "texture", right, "Texture");
      return p.json();
    },
  },
  {
    id: "gl-rendertotexture-depthbuffer",
    covers: ["Ops.Gl.RenderToTexture_v3", FULLSCREEN, TRANSFORM, RECT, CIRCLE, MATERIAL],
    patch: () => {
      // the first target only renders a (never shown) rectangle in front; the second copies
      // its depth ("Depth Buffer" <- "Framebuffer") before drawing a circle further back, so the
      // shown circle has a rectangular hole where the main clear colour shows through
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.35);
      const seq = p.op("Ops.Trigger.Sequence");
      const a = p.op("Ops.Gl.RenderToTexture_v3");
      const b = p.op("Ops.Gl.RenderToTexture_v3");
      const ta = p.op(TRANSFORM, { posX: 0.3, posY: 0.1, posZ: 0.5, scale: 0.4 });
      const ma = material(p, 1, 0, 0);
      const ra = p.op(RECT);
      const tb = p.op(TRANSFORM, { scale: 1.2 });
      const mb = material(p, 0.9, 0.9, 0.3);
      const cb = p.op(CIRCLE);
      const fs = p.op(FULLSCREEN);
      p.link(clear, "trigger", seq, "exe").link(seq, "trigger 0", a, "render").link(seq, "trigger 1", b, "render").link(seq, "trigger 2", fs, "render");
      p.link(a, "trigger", ta, "render").link(ta, "trigger", ma, "render").link(ma, "trigger", ra, "render");
      p.link(b, "trigger", tb, "render").link(tb, "trigger", mb, "render").link(mb, "trigger", cb, "render");
      p.link(a, "Framebuffer", b, "Depth Buffer").link(b, "texture", fs, "Texture");
      return p.json();
    },
  },
  {
    id: "gl-copytexture",
    covers: ["Ops.Gl.Textures.CopyTexture_v3", "Ops.Gl.Texture_v3", FULLSCREEN],
    patch: () => {
      // left (4:3): flipped in y, red inverted (hidden port, value only); right edge: a
      // nearest-filtered 24x36 copy of that copy, greyscale by luminance
      const p = new PatchBuilder();
      const clear = stage(p, 0.2, 0.25, 0.3);
      const seq = p.op("Ops.Trigger.Sequence");
      const tex = p.op("Ops.Gl.Texture_v3", { File: "photo.jpg", Filter: "linear" });
      const c1 = p.op("Ops.Gl.Textures.CopyTexture_v3", { "Flip Y": true, "Invert R": true });
      const c2 = p.op("Ops.Gl.Textures.CopyTexture_v3", { "use original size": false, width: 24, height: 36, filter: "nearest", "Convert Greyscale": "Luminance" });
      const left = p.op(FULLSCREEN, { Scale: "Fit", Offset: -1 });
      const right = p.op(FULLSCREEN, { Scale: "Fit", Offset: 1 });
      p.link(clear, "trigger", seq, "exe").link(seq, "trigger 0", c1, "render").link(c1, "trigger", c2, "render");
      p.link(seq, "trigger 1", left, "render").link(seq, "trigger 2", right, "render");
      p.link(tex, "Texture", c1, "Texture").link(c1, "texture_out", c2, "Texture");
      p.link(c1, "texture_out", left, "Texture").link(c2, "texture_out", right, "Texture");
      return p.json();
    },
  },
  // --- math ---
  {
    // three circles move along x, each mapped from the timer by a differently configured MapRange:
    // clamped linear, reversed input + smoothstep, unclamped reversed output + smootherstep
    id: "math-maprange",
    covers: ["Ops.Math.MapRange", TRANSFORM, CIRCLE],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const maps = [
        { "old min": 0, "old max": 2, "new min": -1.5, "new max": 1.5 },
        { "old min": 2.2, "old max": 0, "new min": -1, "new max": 1, Easing: "Smoothstep" },
        { "old min": 0.5, "old max": 1.5, "new min": 1.5, "new max": -1.5, Easing: "Smootherstep", Clamp: false },
      ];
      maps.forEach((values, i) => {
        const map = p.op("Ops.Math.MapRange", values);
        const t = p.op(TRANSFORM, { posY: 0.6 - i * 0.6, scale: 0.2 });
        const m = material(p, 1 - i * 0.3, 0.4 + i * 0.25, 0.3 + i * 0.3);
        const c = p.op(CIRCLE);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", c, "render");
        p.link(timer, "Time", map, "value").link(map, "result", t, "posX");
      });
      return p.json();
    },
  },
  {
    // Round (1 decimal) -> Subtract steps a square along x; Clamp scales a second square and
    // Clamp with "ignore outside values" holds its last in-range value as green; Divide drives red;
    // an unlinked Clamp keeps its result 0 (no exec in the constructor) and drives blue
    id: "math-round-clamp-divide-subtract",
    covers: ["Ops.Math.Round", "Ops.Math.Subtract", "Ops.Math.Clamp", "Ops.Math.Divide", RECT],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");

      const round = p.op("Ops.Math.Round", { "Decimal Places": 1 });
      const sub = p.op("Ops.Math.Subtract", { number2: 1.2 });
      const t1 = p.op(TRANSFORM, { posY: 0.5, scale: 0.3 });
      const m1 = material(p, 0.9, 0.8, 0.2);
      const r1 = p.op(RECT);
      p.link(seq, "trigger 0", t1, "render").link(t1, "trigger", m1, "render").link(m1, "trigger", r1, "render");
      p.link(timer, "Time", round, "number").link(round, "result", sub, "number1").link(sub, "result", t1, "posX");

      const clamp = p.op("Ops.Math.Clamp", { min: 0.3, max: 1.2 });
      const ignore = p.op("Ops.Math.Clamp", { min: 0.5, max: 1.5, "ignore outside values": true });
      const div = p.op("Ops.Math.Divide", { number2: 2.5 });
      const idle = p.op("Ops.Math.Clamp");
      const t2 = p.op(TRANSFORM, { posY: -0.4 });
      const m2 = material(p, 0.5, 0.5, 0.5);
      const r2 = p.op(RECT);
      p.link(seq, "trigger 1", t2, "render").link(t2, "trigger", m2, "render").link(m2, "trigger", r2, "render");
      p.link(timer, "Time", clamp, "val").link(clamp, "result", t2, "scale");
      p.link(timer, "Time", ignore, "val").link(ignore, "result", m2, "g");
      p.link(timer, "Time", div, "number1").link(div, "result", m2, "r");
      p.link(idle, "result", m2, "b");
      return p.json();
    },
  },
  {
    // GreaterThan / LessThan / Between on the timer switch three squares' colours; a GreaterThan
    // with constant inputs (set on load) and a default Between (exec in the constructor) light the
    // fourth square red and green
    id: "math-compare",
    covers: ["Ops.Math.Compare.GreaterThan", "Ops.Math.Compare.LessThan", "Ops.Math.Compare.Between", RECT],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const cmps = [
        p.op("Ops.Math.Compare.GreaterThan", { number2: 1.25 }),
        p.op("Ops.Math.Compare.LessThan", { number2: 0.75 }),
        p.op("Ops.Math.Compare.Between", { number1: 1.8, number2: 0.6 }),
      ];
      cmps.forEach((cmp, i) => {
        const t = p.op(TRANSFORM, { posX: -1.2 + i * 0.8, scale: 0.3 });
        const m = material(p, 0.2, 0.2, 0.9);
        const r = p.op(RECT);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(timer, "Time", cmp, cmp === cmps[2] ? "value" : "number1").link(cmp, "result", m, "g");
      });
      const gt = p.op("Ops.Math.Compare.GreaterThan", { number1: 2, number2: 1 });
      const btw = p.op("Ops.Math.Compare.Between");
      const t = p.op(TRANSFORM, { posX: 1.2, scale: 0.3 });
      const m = material(p, 0, 0, 0.1);
      const r = p.op(RECT);
      p.link(seq, "trigger 3", t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
      p.link(gt, "result", m, "r").link(btw, "result", m, "g");
      return p.json();
    },
  },
  // --- arrays2 ---
  {
    // Array_v2 (all modes) -> ArrayMultiply (timer-driven) -> ArrayMathArray with every function:
    // one square per function, triple [X, Y, Z] -> posY, red, scale. ClearColor shows max(1-0, 0.25).
    // Bottom row: "Array length" of a valid result (big), of mismatched lengths and of a missing
    // input (both 0: invisible), and Array_v2 "Array length out" (3).
    id: "arrays2-array-math",
    covers: ["Ops.Array.Array_v2", "Ops.Array.ArrayMultiply", "Ops.Array.ArrayMathArray", "Ops.Array.Array3GetNumbers", "Ops.Anim.Timer_v2", "Ops.Math.Multiply", "Ops.Math.Sum", TRANSFORM, RECT, MATERIAL],
    frames: [1, 40, 80, 120, 160],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const slot = arrays2Slots(p, clear, "trigger");
      const timer = p.op("Ops.Anim.Timer_v2");
      const tm = p.op("Ops.Math.Multiply", { number2: 0.08 });
      p.link(timer, "Time", tm, "number1");
      const count = p.op("Ops.Array.Array_v2", { "Array length": 6, "Mode select": "1,2,3,4" });
      const down = p.op("Ops.Array.Array_v2", { "Mode select": "1-0", "Array length": 6 });
      const flat = p.op("Ops.Array.Array_v2", { "Array length": 6, "Default Value": 0.25 });
      const up3 = p.op("Ops.Array.Array_v2", { "Mode select": "0-1", "Array length": 3 });
      const mul = p.op("Ops.Array.ArrayMultiply");
      p.link(count, "Array", mul, "In").link(tm, "result", mul, "Value");
      ["+", "-", "*", "/", "%", "min", "max"].forEach((fn, i) => {
        const m = p.op("Ops.Array.ArrayMathArray", { "Math function": fn });
        p.link(mul, "Result", m, "array 0").link(down, "Array", m, "array 1");
        const g = p.op("Ops.Array.Array3GetNumbers", { Index: fn === "/" ? 0 : 1 });
        p.link(m, "Array result", g, "Array");
        const [t, mat] = arrays2Rect(p, slot(), { posX: -1.35 + i * 0.45 }, [0, 0.6, 0.3]);
        arrays2Lin(p, [g, "X"], 0.6, -0.3, [t, "posY"]);
        p.link(g, "Y", mat, "r");
        arrays2Lin(p, [g, "Z"], 0.2, 0.08, [t, "scale"]);
        if (fn === "+") arrays2Lin(p, [m, "Array length"], 0.05, 0, [arrays2Rect(p, slot(), { posX: -1.2, posY: -0.65 }, [1, 1, 1])[0], "scale"]);
      });
      const max = p.op("Ops.Array.ArrayMathArray", { "Math function": "max" });
      p.link(down, "Array", max, "array 0").link(flat, "Array", max, "array 1");
      const gc = p.op("Ops.Array.Array3GetNumbers", { Index: 1 });
      p.link(max, "Array result", gc, "Array");
      arrays2Lin(p, [gc, "X"], 0.3, 0, [clear, "r"]);
      arrays2Lin(p, [gc, "Y"], 0.3, 0, [clear, "g"]);
      arrays2Lin(p, [gc, "Z"], 0.3, 0, [clear, "b"]);
      const mismatch = p.op("Ops.Array.ArrayMathArray");
      p.link(mul, "Result", mismatch, "array 0").link(up3, "Array", mismatch, "array 1");
      arrays2Lin(p, [mismatch, "Array length"], 0.05, 0.02, [arrays2Rect(p, slot(), { posX: -0.4, posY: -0.65 }, [1, 0.2, 0.2])[0], "scale"]);
      const missing = p.op("Ops.Array.ArrayMathArray", { "Math function": "*" });
      p.link(flat, "Array", missing, "array 0");
      arrays2Lin(p, [missing, "Array length"], 0.05, 0.02, [arrays2Rect(p, slot(), { posX: 0.4, posY: -0.65 }, [0.2, 1, 0.2])[0], "scale"]);
      arrays2Lin(p, [up3, "Array length out"], 0.05, 0, [arrays2Rect(p, slot(), { posX: 1.2, posY: -0.65 }, [0.3, 0.3, 1])[0], "scale"]);
      return p.json();
    },
  },
  {
    // RandomNumbersArray3 (seed 0: seeds from Math.random, and every link of "values" regenerates
    // it) as white points, TransformArray3 of it (scale, translate, timer rotation) as orange points;
    // integer + Last == First variants of RandomNumbersArray3 / _v2 (fractional count: 7 values,
    // array grows to 9) as small grids; lengths and an empty _v2 drive the top-left squares.
    id: "arrays2-random-transform",
    covers: ["Ops.Array.RandomNumbersArray3", "Ops.Array.RandomNumbersArray3_v2", "Ops.Array.TransformArray3", "Ops.Array.Array3GetNumbers", "Ops.Anim.Timer_v2", "Ops.Math.Multiply", "Ops.Math.Sum", TRANSFORM, RECT, MATERIAL],
    frames: [1, 40, 80, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const slot = arrays2Slots(p, clear, "trigger");
      const timer = p.op("Ops.Anim.Timer_v2");
      const r1 = p.op("Ops.Array.RandomNumbersArray3", { numValues: 4, Min: -1, Max: 1 });
      const tr = p.op("Ops.Array.TransformArray3", { "Scale X": 0.8, "Scale Y": 0.8, "Translate Y": 0.1 });
      const [trSeq, trSlot] = slot();
      p.link(trSeq, trSlot, tr, "Transform").link(r1, "values", tr, "Array");
      arrays2Lin(p, [timer, "Time"], 40, 0, [tr, "Rotation Z"]);
      for (let i = 0; i < 4; i++) {
        for (const [src, port, rgb] of [[r1, "values", [1, 1, 1]], [tr, "Result", [1, 0.5, 0]]] as const) {
          const g = p.op("Ops.Array.Array3GetNumbers", { Index: i });
          p.link(src, port, g, "Array");
          const [t, m] = arrays2Rect(p, slot(), { scale: 0.06 }, [...rgb]);
          arrays2Lin(p, [g, "X"], 1.2, 0, [t, "posX"]);
          arrays2Lin(p, [g, "Y"], 0.7, 0, [t, "posY"]);
          arrays2Lin(p, [g, "Z"], 0.5, 0.5, [m, "b"]);
        }
      }
      const r2 = p.op("Ops.Array.RandomNumbersArray3", { numValues: 3, Min: 0, Max: 3, "random seed": 5, Integer: true, "Last == First": true });
      const r3 = p.op("Ops.Array.RandomNumbersArray3_v2", { numValues: 2.5, Min: 0, Max: 1, "random seed": 11, Integer: true, "Last == First": true });
      for (const [src, x0, rgb] of [[r2, 0.9, [0.3, 1, 0.3]], [r3, -1.3, [0.3, 0.5, 1]]] as const) {
        for (let i = 0; i < 3; i++) {
          const g = p.op("Ops.Array.Array3GetNumbers", { Index: i });
          p.link(src, "values", g, "Array");
          const [t] = arrays2Rect(p, slot(), {}, [...rgb]);
          arrays2Lin(p, [g, "X"], 0.25, x0, [t, "posX"]);
          arrays2Lin(p, [g, "Y"], 0.25, -0.6, [t, "posY"]);
          arrays2Lin(p, [g, "Z"], 0.04, 0.05, [t, "scale"]);
        }
      }
      arrays2Lin(p, [r3, "Array length"], 0.02, 0, [arrays2Rect(p, slot(), { posX: -1.3, posY: 0.6 }, [1, 1, 0])[0], "scale"]);
      arrays2Lin(p, [r3, "Total points"], 0.05, 0, [arrays2Rect(p, slot(), { posX: -0.9, posY: 0.6 }, [0, 1, 1])[0], "scale"]);
      const r4 = p.op("Ops.Array.RandomNumbersArray3_v2", { numValues: 0 });
      arrays2Lin(p, [r4, "Total points"], 0.1, 0.05, [arrays2Rect(p, slot(), { posX: -0.5, posY: 0.6 }, [1, 0, 1])[0], "scale"]);
      return p.json();
    },
  },
  {
    // PointsSphereRandom: Uniform (seeded), Poles (seed 0 + random distance: Math.random, and a
    // regeneration per link of the output), Half (fractional amount: 6 points) with the shown
    // index stepping on the timer; lengths drive the corner squares
    id: "arrays2-points-sphere",
    covers: ["Ops.Array.PointArray.PointsSphereRandom", "Ops.Array.Array3GetNumbers", "Ops.Anim.Timer_v2", "Ops.Number.Integer", "Ops.Math.Multiply", "Ops.Math.Sum", TRANSFORM, RECT, MATERIAL],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const slot = arrays2Slots(p, clear, "trigger");
      const s1 = p.op("Ops.Array.PointArray.PointsSphereRandom", { "Amount of points": 8, "Sphere size": 0.6, "Random seed": 3 });
      const s2 = p.op("Ops.Array.PointArray.PointsSphereRandom", { "Amount of points": 6, "Sphere size": 0.5, "Random distance from sphere": 0.3, Distribution: "Poles" });
      const s3 = p.op("Ops.Array.PointArray.PointsSphereRandom", { "Amount of points": 5.4, "Sphere size": 0.4, "Random seed": 369374.23, Distribution: "Half" });
      const show = (src: string, index: number | [string, string], x0: number, rgb: number[]) => {
        const g = p.op("Ops.Array.Array3GetNumbers", typeof index === "number" ? { Index: index } : {});
        p.link(src, "Array out", g, "Array");
        if (typeof index !== "number") p.link(index[0], index[1], g, "Index");
        const [t, m] = arrays2Rect(p, slot(), { scale: 0.05 }, rgb);
        arrays2Lin(p, [g, "X"], 1, x0, [t, "posX"]);
        p.link(g, "Y", t, "posY");
        arrays2Lin(p, [g, "Z"], 1, 0.5, [m, "b"]);
      };
      for (let i = 0; i < 8; i++) show(s1, i, -0.8, [1, 0.3, 0.3]);
      for (let i = 0; i < 6; i++) show(s2, i, 0.8, [0.3, 1, 0.3]);
      const timer = p.op("Ops.Anim.Timer_v2");
      const int = p.op("Ops.Number.Integer");
      arrays2Lin(p, [timer, "Time"], 3, 0, [int, "Integer"]);
      show(s3, [int, "Number out"], 0, [1, 1, 0.3]);
      arrays2Lin(p, [s3, "Array length"], 0.01, 0, [arrays2Rect(p, slot(), { posX: -1.35, posY: 0.7 }, [1, 1, 1])[0], "scale"]);
      arrays2Lin(p, [s3, "Total points"], 0.02, 0, [arrays2Rect(p, slot(), { posX: 1.35, posY: 0.7 }, [0.3, 0.3, 1])[0], "scale"]);
      return p.json();
    },
  },
  {
    // StringToArray_v2 (trim, split lines, custom and "\n" separators) and ParseArray_v2 parse
    // number triples shown as squares; string arrays (Numbers off) are joined by ArrayToString_v3
    // into TextMeshes (new line / prefix); a timer-driven number array goes ArrayToString ->
    // StringToArray and back to a square (text shown at the bottom); a TriggerCounter on its
    // "Parsed" moves the white marker.
    id: "arrays2-string-arrays",
    covers: ["Ops.Array.StringToArray_v2", "Ops.Array.ParseArray_v2", "Ops.Array.ArrayToString_v3", "Ops.Array.Array_v2", "Ops.Array.ArrayMultiply", "Ops.Array.Array3GetNumbers", "Ops.Gl.Meshes.TextMesh_v2", "Ops.Trigger.TriggerCounter", "Ops.Anim.Timer_v2", TRANSFORM, RECT, MATERIAL],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const slot = arrays2Slots(p, clear, "trigger");
      const triple = (src: string, rgb: number[], scaleAdd = 0) => {
        const g = p.op("Ops.Array.Array3GetNumbers");
        p.link(src, "array", g, "Array");
        const [t] = arrays2Rect(p, slot(), {}, rgb);
        p.link(g, "X", t, "posX").link(g, "Y", t, "posY");
        arrays2Lin(p, [g, "Z"], 1, scaleAdd, [t, "scale"]);
        return g;
      };
      const text = (str: [string, string], values: Record<string, number>, rgb: number[]) => {
        const [seq, s] = slot();
        const t = p.op(TRANSFORM, values);
        const tm = p.op("Ops.Gl.Meshes.TextMesh_v2", { r: rgb[0], g: rgb[1], b: rgb[2] });
        p.link(seq, s, t, "render").link(t, "trigger", tm, "Render").link(str[0], str[1], tm, "Text");
      };
      triple(p.op("Ops.Array.StringToArray_v2", { text: " 0.5, -0.25 ,\n0.2," }), [1, 0.3, 0.3]);
      triple(p.op("Ops.Array.StringToArray_v2", { text: "-0.9\n0.3\n0.15\n", "Split Lines": true }), [0.3, 1, 0.3]);
      triple(p.op("Ops.Array.StringToArray_v2", { text: "1.2|-0.2|1e-1", separator: "|" }), [0.3, 0.3, 1]);
      triple(p.op("Ops.Array.StringToArray_v2", { text: "-0.4\n-0.3\n0x0", separator: "\\n", Trim: false }), [1, 1, 0.3], 0.12);
      triple(p.op("Ops.Array.ParseArray_v2", { text: "0.6;-0.45;;", separator: ";" }), [1, 0.3, 1], 0.1);
      const p3 = p.op("Ops.Array.ParseArray_v2");
      arrays2Lin(p, [p3, "length"], 0.03, 0, [arrays2Rect(p, slot(), { posX: 1.3, posY: -0.4 }, [0.3, 1, 1])[0], "scale"]);

      const words = p.op("Ops.Array.ParseArray_v2", { text: "hund,katze,maus", separator: ",", Numbers: false });
      const wordsStr = p.op("Ops.Array.ArrayToString_v3", { Seperator: "", "New Line": true });
      p.link(words, "array", wordsStr, "Array");
      text([wordsStr, "Result"], { posX: -1.0, posY: 0.7, scale: 0.12 }, [1, 0.8, 0.3]);
      const nums = p.op("Ops.Array.StringToArray_v2", { text: "1,\n2,\n3,\n4,\n5,", Numbers: false });
      const numsStr = p.op("Ops.Array.ArrayToString_v3", { Seperator: "-", Prefix: "<" });
      p.link(nums, "array", numsStr, "Array");
      text([numsStr, "Result"], { posX: 0.7, posY: 0.7, scale: 0.12 }, [0.6, 0.9, 1]);

      const counter = p.op("Ops.Trigger.TriggerCounter");
      const timer = p.op("Ops.Anim.Timer_v2");
      const quarters = p.op("Ops.Array.Array_v2", { "Array length": 4, "Mode select": "0-1" });
      const mul = p.op("Ops.Array.ArrayMultiply");
      p.link(quarters, "Array", mul, "In");
      arrays2Lin(p, [timer, "Time"], 0.37, 0.4, [mul, "Value"]);
      const str = p.op("Ops.Array.ArrayToString_v3", { Seperator: ";" });
      const back = p.op("Ops.Array.StringToArray_v2", { separator: ";" });
      p.link(mul, "Result", str, "Array").link(str, "Result", back, "text").link(back, "Parsed", counter, "exe");
      text([str, "Result"], { posY: -0.75, scale: 0.07 }, [1, 1, 1]);
      const g = p.op("Ops.Array.Array3GetNumbers", { Index: 1 });
      p.link(back, "array", g, "Array");
      const [t] = arrays2Rect(p, slot(), {}, [0.9, 0.5, 0.1]);
      arrays2Lin(p, [g, "X"], 1, 0.3, [t, "posX"]);
      arrays2Lin(p, [g, "Y"], 1, -0.6, [t, "posY"]);
      arrays2Lin(p, [g, "Z"], 0.2, 0, [t, "scale"]);
      arrays2Lin(p, [counter, "timesTriggered"], 0.01, -1.4, [arrays2Rect(p, slot(), { posY: -0.45, scale: 0.04 }, [1, 1, 1])[0], "posX"]);
      return p.json();
    },
  },
];

// --- arrays2 ---
/** Unlimited Sequence slots below `from`.`port`: each call returns the next [sequence, "trigger n"]. */
function arrays2Slots(p: PatchBuilder, from: string, port: string): () => [string, string] {
  let seq = "";
  let used = 15;
  return () => {
    if (used === 15) {
      const s = p.op("Ops.Trigger.Sequence");
      if (seq) p.link(seq, "trigger 15", s, "exe");
      else p.link(from, port, s, "exe");
      seq = s;
      used = 0;
    }
    return [seq, `trigger ${used++}`];
  };
}

/** Transform -> BasicMaterial -> Rectangle on a slot. Returns [transform, material]. */
function arrays2Rect(p: PatchBuilder, [seq, s]: [string, string], transform: Record<string, number>, [r, g, b]: number[]): [string, string] {
  const t = p.op(TRANSFORM, { scale: 0.1, ...transform });
  const m = material(p, r, g, b);
  const rect = p.op(RECT);
  p.link(seq, s, t, "render").link(t, "trigger", m, "render").link(m, "trigger", rect, "render");
  return [t, m];
}

/** from * mul + add (Multiply, then Sum when add != 0) into `to`. */
function arrays2Lin(p: PatchBuilder, [op, port]: [string, string], mul: number, add: number, [to, toPort]: [string, string]) {
  const m = p.op("Ops.Math.Multiply", { number2: mul });
  p.link(op, port, m, "number1");
  if (!add) return void p.link(m, "result", to, toPort);
  const s = p.op("Ops.Math.Sum", { number2: add });
  p.link(m, "result", s, "number1").link(s, "result", to, toPort);
}

// --- anim ---
/** Sequence trigger `slot` -> Transform -> BasicMaterial -> Rectangle. Returns the Transform id. */
function animRect(p: PatchBuilder, seq: string, slot: number, transform: Record<string, number>, [r, g, b]: number[]) {
  const t = p.op(TRANSFORM, transform);
  const m = material(p, r, g, b);
  const rect = p.op(RECT);
  p.link(seq, `trigger ${slot}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", rect, "render");
  return t;
}

/** A TriggerCounter on `seq`/`slot` counting frames, -> floor(n / 20) % 2: 1 for frames 20-39, 60-79, ... Returns the Modulo op. */
function frameToggle(p: PatchBuilder, seq: string, slot: string) {
  const clock = p.op("Ops.Trigger.TriggerCounter");
  const div = p.op("Ops.Math.Multiply", { number2: 0.05 });
  const int = p.op("Ops.Number.Integer");
  const mod = p.op("Ops.Math.Modulo", { number1: 0, number2: 2 });
  p.link(seq, slot, clock, "exe").link(clock, "timesTriggered", div, "number1").link(div, "result", int, "Integer").link(int, "Number out", mod, "number1");
  return mod;
}

/**
 * imagecompose group: MainLoop -> Sequence -> [side ImageCompose (optional, feeds mask/offset
 * textures)] -> [ImageCompose on `base` image (or empty) -> effect chain] -> FullscreenRectangle.
 * `sideTo` links the side compose's texture to [effect index, port]; `gradient` links an image
 * file to the effects' "Gradient" port; `timer` drives [effect index, port, multiplier].
 */
function icCase(id: string, base: string | null, effects: [string, Record<string, any>][], extra: {
  side?: [string, Record<string, any>][]; sideTo?: [number, string][]; gradient?: string; timer?: [number, string, number];
} = {}): OpCase {
  const sideOps = extra.side ?? [];
  return {
    id,
    covers: [COMPOSE, FULLSCREEN, ...[...effects, ...sideOps].map(([n]) => IC + n)],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(loop, "trigger", seq, "exe");
      const chain = (ic: string, list: [string, Record<string, any>][]) => {
        let prev = ic, prevOut = "Next";
        return list.map(([name, values]) => {
          const op = p.op(IC + name, values);
          p.link(prev, prevOut, op, TRIGGER_IN[name] ?? "render");
          prev = op;
          prevOut = TRIGGER_OUT[name] ?? "trigger";
          return op;
        });
      };
      let side: string | undefined;
      if (sideOps.length) {
        side = p.op(COMPOSE, { Size: "Manual", Width: 320, Height: 180 });
        p.link(seq, "trigger 0", side, "Render");
        chain(side, sideOps);
      }
      const ic = p.op(COMPOSE, base ? {} : { Size: "Manual", Width: 640, Height: 360 });
      const fs = p.op(FULLSCREEN, { Scale: "Stretch" });
      p.link(seq, "trigger 1", ic, "Render").link(seq, "trigger 2", fs, "render").link(ic, "texture_out", fs, "Texture");
      if (base) p.link(p.op("Ops.Gl.Texture_v3", { File: base }), "Texture", ic, "Base Texture");
      const ids = chain(ic, effects);
      for (const [i, port] of extra.sideTo ?? []) p.link(side!, "texture_out", ids[i], port);
      if (extra.gradient) {
        const g = p.op("Ops.Gl.Texture_v3", { File: extra.gradient });
        ids.forEach((id, i) => effects[i][0] === "ColorMap_v2" && p.link(g, "Texture", id, "Gradient"));
      }
      if (extra.timer) {
        const t = p.op("Ops.Anim.Timer_v2");
        const m = p.op("Ops.Math.Multiply", { number2: extra.timer[2] });
        p.link(t, "Time", m, "number1").link(m, "result", ids[extra.timer[0]], extra.timer[1]);
      }
      return p.json();
    },
  };
}
