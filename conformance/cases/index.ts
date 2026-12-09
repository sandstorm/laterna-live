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
];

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
