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

const TRIGGER_IN: Record<string, string> = { "Gradient_v2": "Render", "Noise.Noise_v2": "Render", "Levels_v2": "Render", "Vignette_v3": "Render", "Twirl_v2": "Render", "Posterize_v2": "Render", "Kaleidoscope_v2": "Render", "EdgeDetection_v4": "Render", "Wobble_v2": "Render" };
const TRIGGER_OUT: Record<string, string> = { "Gradient_v2": "Next", "Noise.Noise_v2": "Next", "Levels_v2": "Next", "BarrelDistortion_v3": "Trigger", "Vignette_v3": "Trigger", "Twirl_v2": "Next", "Posterize_v2": "Trigger", "Kaleidoscope_v2": "Next", "EdgeDetection_v4": "Trigger", "Wobble_v2": "Trigger" };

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
    // The fill + key test patch (default of `mise r laterna:show`, printed by decklink:setup): transparent
    // background; a lower third with a 60 % bar, an opaque box and text; alpha steps 100 / 50 / 25 %; a circle moving
    // left and right (fill and key must move together).
    id: "decklink-alpha-test",
    covers: [MAINLOOP, "Ops.Gl.ClearColor", MATERIAL, RECT, CIRCLE, TRANSFORM, "Ops.Gl.Meshes.TextMesh_v2", "Ops.Anim.SineAnim"],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP, { Transparent: true });
      const clear = p.op("Ops.Gl.ClearColor", { r: 0, g: 0, b: 0, a: 0 });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(loop, "trigger", clear, "render").link(clear, "trigger", seq, "exe");
      const shape = (from: [string, string], mesh: string, size: Record<string, number>, at: Record<string, number>, [r, g, b, a]: number[]) => {
        const t = p.op(TRANSFORM, at);
        const m = p.op(MATERIAL, { r, g, b, a });
        p.link(from[0], from[1], t, "render").link(t, "trigger", m, "render").link(m, "trigger", p.op(mesh, size), "render");
        return t;
      };
      shape([seq, "trigger 0"], RECT, { width: 3.2, height: 0.4 }, { posY: -0.7 }, [0.05, 0.08, 0.15, 0.6]);
      shape([seq, "trigger 1"], RECT, { width: 0.4, height: 0.4 }, { posX: -1.4, posY: -0.7 }, [1, 0.55, 0, 1]);
      const tt = p.op(TRANSFORM, { posX: -1.1, posY: -0.7, scale: 0.22 });
      const text = p.op("Ops.Gl.Meshes.TextMesh_v2", { Text: "cables native - fill + key", align: "left", r: 1, g: 1, b: 1 });
      p.link(seq, "trigger 2", tt, "render").link(tt, "trigger", text, "Render");
      [1, 0.5, 0.25].forEach((a, i) => shape([seq, `trigger ${3 + i}`], RECT, { width: 0.35, height: 0.35 }, { posX: -1.4 + i * 0.45, posY: 0.75 }, [1, 1, 1, a]));
      const sine = p.op("Ops.Anim.SineAnim", { frequency: 1, amplitude: 1.2 });
      p.link(seq, "trigger 6", sine, "exe");
      const circle = shape([sine, "Trigger out"], CIRCLE, { radius: 0.18, segments: 48 }, { posY: 0.15 }, [0.2, 0.8, 1, 1]);
      p.link(sine, "result", circle, "posX");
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
    // a still clip (every frame the testcard): the reference plays the <video> on the wall clock, so only a
    // clip that looks the same at every time compares; VP9 4:2:0, BT.709 limited range
    id: "video-texture-v4-still",
    covers: ["Ops.Gl.Textures.VideoTexture_v4", FULLSCREEN],
    frames: [30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.2, 0.25, 0.3);
      const video = p.op("Ops.Gl.Textures.VideoTexture_v4", { file: "still.webm", play: true });
      const fs = p.op(FULLSCREEN, { Scale: "Fit" });
      p.link(clear, "trigger", video, "Update").link(video, "Next", fs, "render").link(video, "texture", fs, "Texture");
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
  // --- inputs ---
  {
    // Mouse_v2 without a mouse: x/y start at the canvas centre in pixels (320, 180), unscaled by
    // multiply. normalize=true on load resets them to (-1, -1) * the multiply set so far: before
    // multiply in port order -> (-1, -1); after it -> (-0.5, -0.5).
    id: "inputs-mouse-v2",
    covers: ["Ops.Devices.Mouse.Mouse_v2", RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const mice = [
        [p.op("Ops.Devices.Mouse.Mouse_v2"), 0.003, 0.004],
        [p.op("Ops.Devices.Mouse.Mouse_v2", { normalize: true, multiply: 0.5 }), 0.8, 0.8],
        [p.op("Ops.Devices.Mouse.Mouse_v2", { multiply: 0.5, normalize: true }), -1.6, 0.8],
      ] as const;
      mice.forEach(([mouse, fx, fy], i) => {
        const { t, m } = inputsShape(p, seq, i, { scale: 0.25 }, [[1, 0.2, 0.2], [0.2, 1, 0.2], [0.2, 0.4, 1]][i]);
        inputsScaled(p, mouse, "x", fx, t, "posX");
        inputsScaled(p, mouse, "y", fy, t, "posY");
        p.link(mouse, "button down", m, "b");
      });
      // mouseOver / button stay 0: the small square at the origin is magenta (g = 0)
      const { t, m } = inputsShape(p, seq, 3, { scale: 0.1 }, [1, 1, 1]);
      p.link(mice[0][0], "mouseOver", m, "g").link(mice[0][0], "button", t, "posX");
      return p.json();
    },
  },
  {
    // Mouse_v4 sets its start position when the patch values are loaded, per coordinate mode:
    // -1 to 1 -> (0, 0), 0 to 1 -> (0.5, 0.5), Pixel and Pixel Display -> canvas centre (320, 180)
    id: "inputs-mouse-v4",
    covers: ["Ops.Devices.Mouse.Mouse_v4", RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const modes: [Record<string, any>, number, number, number[]][] = [
        [{}, 1, 1, [1, 1, 1]],
        [{ Coordinates: "0 to 1" }, 1.6, 1.2, [1, 0.3, 0.3]],
        [{ Coordinates: "Pixel", Area: "Canvas" }, 0.003, 0.004, [0.3, 1, 0.3]],
        [{ Coordinates: "Pixel Display", "flip y": false }, -0.003, -0.004, [0.3, 0.5, 1]],
      ];
      modes.forEach(([values, fx, fy, color], i) => {
        const mouse = p.op("Ops.Devices.Mouse.Mouse_v4", values);
        const { t, m } = inputsShape(p, seq, i, { scale: 0.25 }, color);
        inputsScaled(p, mouse, "x", fx, t, "posX");
        inputsScaled(p, mouse, "y", fy, t, "posY");
        p.link(mouse, "Button is down", t, "posZ").link(mouse, "Mouse is hovering", m, "b");
      });
      return p.json();
    },
  },
  {
    // KeyPressLearn shows its key name ("Space", "Alt-F", "1"; "" when no key code is set, so
    // the last text is empty); MouseButtons' pressed flags stay 0 (the squares stay dark blue)
    id: "inputs-keyboard-buttons",
    covers: ["Ops.Devices.Keyboard.KeyPressLearn", "Ops.Devices.Mouse.MouseButtons", "Ops.Gl.Meshes.TextMesh_v2"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const keys = [{ "key code": 32 }, { "key code": 70, "Mod Key": "alt" }, { "key code": 49 }, {}];
      keys.forEach((values, i) => {
        const key = p.op("Ops.Devices.Keyboard.KeyPressLearn", values);
        const t = p.op(TRANSFORM, { posX: -0.8, posY: 0.75 - i * 0.5, scale: 0.4 });
        const text = p.op("Ops.Gl.Meshes.TextMesh_v2", { r: 1, g: 0.8, b: 0.3 });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", text, "Render");
        p.link(key, "Key", text, "Text").link(key, "Pressed", text, "b");
      });
      const buttons = p.op("Ops.Devices.Mouse.MouseButtons");
      ["Left", "Middle", "Right"].forEach((side, i) => {
        const { m } = inputsShape(p, seq, 4 + i, { posX: 0.8, posY: 0.6 - i * 0.6, scale: 0.25 }, [0.1, 0.1, 0.6]);
        p.link(buttons, `Button pressed ${side}`, m, "r");
      });
      return p.json();
    },
  },
  {
    // TouchScreen without touches: all zero ("Touched" is false); Pinch's Scale starts at 1
    // (drives a Matrix.Scale), Delta at 0
    id: "inputs-touch-pinch",
    covers: ["Ops.Devices.TouchScreen", "Ops.Devices.Mobile.Pinch", "Ops.Gl.Matrix.Scale"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const touch = p.op("Ops.Devices.TouchScreen", { Active: false, "Normalize Coordinates": true });
      const a = inputsShape(p, seq, 0, { posX: -0.8, scale: 0.3 }, [0.2, 0.6, 1]);
      p.link(touch, "Touched", a.m, "r").link(touch, "Fingers", a.t, "posY").link(touch, "Finger 1 X", a.m, "g").link(touch, "Finger 2 Force", a.t, "posZ");
      const pinch = p.op("Ops.Devices.Mobile.Pinch", { "Min Scale": -0.1, "Max Scale": 9, Limit: false });
      const t = p.op(TRANSFORM, { posX: 0.6 });
      const scale = p.op("Ops.Gl.Matrix.Scale", { scale: 0.1 });
      const m = material(p, 1, 0.5, 0.1);
      const rect = p.op(RECT, { width: 0.6, height: 0.6 });
      p.link(seq, "trigger 1", t, "render").link(t, "trigger", scale, "render").link(scale, "trigger", m, "render").link(m, "trigger", rect, "render");
      p.link(pinch, "Scale", scale, "scale").link(pinch, "Delta", t, "posY");
      return p.json();
    },
  },
  {
    // Sidebar ops without clicks: Slider results after load (Input/Default/clamping order),
    // Toggle values and the Toggled triggers fired by op.init, SideBarSwitch index/string from
    // its Default once Names arrive, Sidebar "Opened" (minimized or not), Button never pressed.
    id: "inputs-sidebar",
    covers: ["Ops.Sidebar.Sidebar", "Ops.Sidebar.Group", "Ops.Sidebar.Slider_v3", "Ops.Sidebar.Toggle_v4", "Ops.Sidebar.SideBarSwitch", "Ops.Sidebar.SidebarText_v3", "Ops.Sidebar.SideBarStyle", "Ops.Sidebar.Button_v2", "Ops.Trigger.TriggerCounter"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const bar = p.op("Ops.Sidebar.Sidebar", { Title: "test" });
      const barMin = p.op("Ops.Sidebar.Sidebar", { "Default Minimized": true, Side: true });
      const group = p.op("Ops.Sidebar.Group", { Text: "Values" });
      p.link(bar, "childs", group, "link");
      const sliders = [
        p.op("Ops.Sidebar.Slider_v3", { Text: "A", Max: 500, Step: 1, Input: 0, Default: 200 }), // 200
        p.op("Ops.Sidebar.Slider_v3", { Text: "B", Max: 1, Input: 2, Default: 2 }), // 2 (unclamped)
        p.op("Ops.Sidebar.Slider_v3", { Text: "C", Max: 1, Input: 0, Default: 2 }), // 1
        p.op("Ops.Sidebar.Slider_v3"), // 0.5
      ];
      p.link(group, "childs", sliders[0], "link");
      for (let i = 1; i < sliders.length; i++) p.link(sliders[i - 1], "childs", sliders[i], "link");
      const factors = [0.004, 0.4, 0.4, 0.4];
      sliders.forEach((s, i) => {
        const { t } = inputsShape(p, seq, i, { posX: -1.5 + i * 0.4, scale: 0.15 }, [0.9, 0.9, 0.9]);
        inputsScaled(p, s, "Result", factors[i], t, "posY");
      });
      const toggles = [
        p.op("Ops.Sidebar.Toggle_v4"), // value 0, toggled twice
        p.op("Ops.Sidebar.Toggle_v4", { Input: true, Default: true }), // value 1, toggled once
        p.op("Ops.Sidebar.Toggle_v4", { Input: false, Default: true }), // value 1, toggled twice
      ];
      p.link(group, "next", toggles[0], "link").link(toggles[0], "childs", toggles[1], "link").link(toggles[1], "childs", toggles[2], "link");
      toggles.forEach((tg, i) => {
        const { t, m } = inputsShape(p, seq, 4 + i, { posX: 0.2 + i * 0.4, scale: 0.15 }, [0.2, 0.2, 1]);
        const count = p.op("Ops.Trigger.TriggerCounter");
        p.link(tg, "Value", m, "r").link(tg, "Toggled", count, "exe");
        inputsScaled(p, count, "timesTriggered", 0.3, t, "posY");
      });
      const sw = p.op("Ops.Sidebar.SideBarSwitch", { Text: "Mode", Input: 1, Default: 2 });
      const names = p.op("Ops.Array.Array_v3", { "Array length": 4, "Mode select": "1,2,3,4" });
      p.link(toggles[2], "childs", sw, "link").link(names, "Array", sw, "Names");
      const swShape = inputsShape(p, seq, 7, { posX: 1.5, scale: 0.15 }, [1, 0.6, 0.1]);
      inputsScaled(p, sw, "Index", 0.3, swShape.t, "posY");
      const tt = p.op(TRANSFORM, { posX: 1.5, posY: -0.5, scale: 0.4 });
      const text = p.op("Ops.Gl.Meshes.TextMesh_v2", { r: 1, g: 0.6, b: 0.1 });
      p.link(seq, "trigger 8", tt, "render").link(tt, "trigger", text, "Render").link(sw, "String", text, "Text");
      const label = p.op("Ops.Sidebar.SidebarText_v3", { Text: "info" });
      const style = p.op("Ops.Sidebar.SideBarStyle", { Width: 252 });
      const button = p.op("Ops.Sidebar.Button_v2", { Text: "Press" });
      p.link(sw, "childs", label, "link").link(label, "childs", style, "link").link(style, "childs", button, "link");
      const pressed = p.op("Ops.Trigger.TriggerCounter");
      p.link(button, "Pressed Trigger", pressed, "exe");
      const open = inputsShape(p, seq, 9, { posX: -0.5, posY: -0.8, scale: 0.15 }, [0.2, 0.2, 0.2]);
      p.link(bar, "Opfened", open.m, "g").link(pressed, "timesTriggered", open.t, "posZ");
      const closed = inputsShape(p, seq, 10, { posX: 0.5, posY: -0.8, scale: 0.15 }, [0.2, 0.2, 0.2]);
      p.link(barMin, "Opfened", closed.m, "g");
      return p.json();
    },
  },
  {
    // Performance passes its trigger on and counts FPS on the (virtual) Date.now clock: 0 until
    // frame 61, then 61 (frames 1-61), then 60. Inactive it stays 0 but still renders its
    // children. FullscreenMode: supported, not fullscreen; ScrollPosition 0; SaveScreenShot
    // never triggered.
    id: "inputs-html-performance",
    covers: ["Ops.Gl.Performance", "Ops.Html.FullscreenMode", "Ops.Html.ScrollPosition", "Ops.Gl.SaveScreenShot_v3"],
    frames: [1, 60, 61, 90, 121, 150],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const perf = p.op("Ops.Gl.Performance", { Visible: false });
      const clear = p.op("Ops.Gl.ClearColor", { r: 0.1, g: 0.1, b: 0.1, a: 1 });
      p.link(loop, "trigger", perf, "exe").link(perf, "childs", clear, "render");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const fpsShape = inputsShape(p, seq, 0, { posX: -0.6, scale: 0.2 }, [0.2, 1, 0.4]);
      const sub = p.op("Ops.Math.Subtract", { number2: 30 });
      p.link(perf, "FPS", sub, "number1");
      inputsScaled(p, sub, "result", 0.04, fpsShape.t, "posX");
      inputsScaled(p, perf, "FPS", 0.01, fpsShape.t, "posY");
      const idle = p.op("Ops.Gl.Performance", { Active: false });
      const idleShape = inputsShape(p, null, 0, { posY: -0.7, scale: 0.2 }, [1, 0.3, 0.3]);
      p.link(seq, "trigger 1", idle, "exe").link(idle, "childs", idleShape.t, "render");
      inputsScaled(p, idle, "FPS", 0.02, idleShape.t, "posX");
      const fs = p.op("Ops.Html.FullscreenMode", { Element: "Document" });
      const scroll = p.op("Ops.Html.ScrollPosition");
      const shot = p.op("Ops.Gl.SaveScreenShot_v3", { Filename: "shot" });
      const done = p.op("Ops.Trigger.TriggerCounter");
      p.link(shot, "Finished", done, "exe");
      const info = inputsShape(p, seq, 2, { posX: -1.2, posY: 0.6, scale: 0.2 }, [0.1, 0.1, 0.8]);
      p.link(fs, "Supported", info.m, "g").link(fs, "Is Fullscreen", info.m, "r");
      const left = p.op("Ops.Math.Sum", { number2: -1.2 });
      const top = p.op("Ops.Math.Sum", { number2: 0.6 });
      p.link(scroll, "left", left, "number1").link(left, "result", info.t, "posX");
      p.link(scroll, "top", top, "number1").link(top, "result", info.t, "posY");
      p.link(done, "timesTriggered", info.t, "posZ");
      return p.json();
    },
  },
  // --- vars ---
  {
    // a Sine of the timer goes through the variable "wave" to a square's x; a VarGet created
    // before its VarSet (bound in op.init) scales a second square from the constant "size"; a
    // VarGet of an unknown variable outputs 0 (blue stays off)
    id: "vars-number-getset",
    covers: ["Ops.Vars.VarSetNumber_v2", "Ops.Vars.VarGetNumber_v2", RECT],
    frames: [1, 30, 60, 90, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const getSize = p.op("Ops.Vars.VarGetNumber_v2", { Variable: "size" });
      const timer = p.op("Ops.Anim.Timer_v2");
      const sine = p.op("Ops.Math.Sine", { frequency: 2 });
      const setWave = p.op("Ops.Vars.VarSetNumber_v2", { Variable: "wave" });
      p.op("Ops.Vars.VarSetNumber_v2", { Value: 0.45, Variable: "size" });
      p.link(timer, "Time", sine, "value").link(sine, "result", setWave, "Value");
      const getWave = p.op("Ops.Vars.VarGetNumber_v2", { Variable: "wave" });
      const unknown = p.op("Ops.Vars.VarGetNumber_v2", { Variable: "nothing" });
      const t1 = varsRect(p, seq, 0, { posY: 0.4, scale: 0.3 }, [0.9, 0.6, 0.1]);
      p.link(getWave, "Value", t1.transform, "posX").link(unknown, "Value", t1.material, "b");
      const t2 = varsRect(p, seq, 1, { posY: -0.5 }, [0.2, 0.8, 0.4]);
      p.link(getSize, "Value", t2.transform, "scale");
      return p.json();
    },
  },
  {
    // strings through variables: a constant string, a String_v2 linked into a VarSetString, and
    // OrString picking its second input because an unknown VarGetString outputs 0
    id: "vars-string-or",
    covers: ["Ops.Vars.VarSetString_v2", "Ops.Vars.VarGetString", "Ops.String.String_v2", "Ops.String.OrString", "Ops.Gl.Meshes.TextMesh_v2"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      p.op("Ops.Vars.VarSetString_v2", { Value: "hello vars", Variable: "msg" });
      const str = p.op("Ops.String.String_v2", { value: "from String_v2" });
      const set2 = p.op("Ops.Vars.VarSetString_v2", { Variable: "msg2" });
      p.link(str, "String", set2, "Value");
      const get1 = p.op("Ops.Vars.VarGetString", { Variable: "msg" });
      const get2 = p.op("Ops.Vars.VarGetString", { Variable: "msg2" });
      const unknown = p.op("Ops.Vars.VarGetString", { Variable: "missing" });
      const fallback = p.op("Ops.String.String_v2", { value: "or fallback" });
      const or = p.op("Ops.String.OrString");
      p.link(unknown, "Value", or, "String 1").link(fallback, "String", or, "String 2");
      [get1, get2, or].forEach((src, i) => {
        const t = p.op(TRANSFORM, { posY: 0.6 - i * 0.6, scale: 0.35 });
        const text = p.op("Ops.Gl.Meshes.TextMesh_v2", { r: 1, g: 0.9 - i * 0.3, b: 0.3 + i * 0.3 });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", text, "Render");
        p.link(src, i == 2 ? "Result" : "Value", text, "Text");
      });
      return p.json();
    },
  },
  {
    // an array through VarSetArray: read back by VarGetArray (v1) and VarGetArray_v2 (created
    // before the setter), two squares placed by its entries; the random seed steps with the timer
    id: "vars-array-getset",
    covers: ["Ops.Vars.VarSetArray", "Ops.Vars.VarGetArray", "Ops.Vars.VarGetArray_v2", "Ops.Array.RandomNumbersArray_v4", "Ops.Array.Array3GetNumbers"],
    frames: [1, 40, 80, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const getV2 = p.op("Ops.Vars.VarGetArray_v2", { Variable: "points" });
      const timer = p.op("Ops.Anim.Timer_v2");
      const mul = p.op("Ops.Math.Multiply", { number2: 1.5 });
      const int = p.op("Ops.Number.Integer");
      const rnd = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 4, Mode: "ABC", "Min A": 0, "Min B": 0, "Min C": 0 });
      const set = p.op("Ops.Vars.VarSetArray", { Variable: "points" });
      p.link(timer, "Time", mul, "number1").link(mul, "result", int, "Integer").link(int, "Number out", rnd, "Random Seed ");
      p.link(rnd, "Array Out", set, "Array");
      // v1 reads its own variable: cables removes event listeners by id prefix (EventTarget.off), so when the v2
      // wrapper re-subscribes on variablesChanged it can drop a v1 listener on the same variable whose global id
      // starts with its own ("4" removes "41"); the native player does not model those global ids
      const set1 = p.op("Ops.Vars.VarSetArray", { Variable: "points1" });
      p.link(rnd, "Array Out", set1, "Array");
      const getV1 = p.op("Ops.Vars.VarGetArray", { Variable: "points1" });
      [getV1, getV2].forEach((get, i) => {
        const pick = p.op("Ops.Array.Array3GetNumbers", { Index: i + 1 });
        const sx = p.op("Ops.Math.Multiply", { number2: 2 });
        const sy = p.op("Ops.Math.Multiply", { number2: 1.4 });
        const ox = p.op("Ops.Math.Sum", { number2: -1 });
        const oy = p.op("Ops.Math.Sum", { number2: -0.7 });
        const r = varsRect(p, seq, i, { scale: 0.25 }, i ? [0.3, 0.5, 1] : [1, 0.4, 0.2]);
        p.link(get, i ? "Value" : "Array", pick, "Array");
        p.link(pick, "X", sx, "number1").link(sx, "result", ox, "number1").link(ox, "result", r.transform, "posX");
        p.link(pick, "Y", sy, "number1").link(sy, "result", oy, "number1").link(oy, "result", r.transform, "posY");
        p.link(pick, "Z", r.material, "g");
      });
      return p.json();
    },
  },
  {
    // CallBack_v2 calls the patch function registered by Ops.Cables.Function every frame: its Next
    // renders a square that a TriggerCounter moves right; a callback to an unknown name does
    // nothing, and a function nobody calls never draws its red square
    id: "vars-function-callback",
    covers: ["Ops.Cables.Function", "Ops.Cables.CallBack_v2", RECT],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const call = p.op("Ops.Cables.CallBack_v2", { "Callback Name": "drawIt", "Parameter 1": "x" });
      const miss = p.op("Ops.Cables.CallBack_v2", { "Callback Name": "missing" });
      p.link(seq, "trigger 0", call, "exe").link(seq, "trigger 1", miss, "exe");
      const fn = p.op("Ops.Cables.Function", { "Function Name": "drawIt" });
      const counter = p.op("Ops.Trigger.TriggerCounter");
      const mul = p.op("Ops.Math.Multiply", { number2: 0.02 });
      const sub = p.op("Ops.Math.Sum", { number2: -1.2 });
      p.link(fn, "Next", counter, "exe").link(counter, "timesTriggered", mul, "number1").link(mul, "result", sub, "number1");
      const r = varsRect(p, null, 0, { scale: 0.3 }, [0.2, 0.9, 0.5]);
      p.link(counter, "trigger", r.transform, "render").link(sub, "result", r.transform, "posX");
      const idle = p.op("Ops.Cables.Function", { "Function Name": "other" });
      const r2 = varsRect(p, null, 0, { posY: -0.6, scale: 0.3 }, [1, 0, 0]);
      p.link(idle, "Next", r2.transform, "render");
      return p.json();
    },
  },
  {
    // SwitchNumberOnTrigger: outputs start as the empty Default Value (0 for the transforms);
    // the timer crossing 0.75 s fires "Trigger 2", crossing 1.75 s fires "Trigger 1". Value moves
    // one square along x, Last Value the other along y
    id: "vars-switch-number-on-trigger",
    covers: ["Ops.Number.SwitchNumberOnTrigger", "Ops.Boolean.TriggerChangedTrue", RECT],
    frames: [1, 30, 75, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const sw = p.op("Ops.Number.SwitchNumberOnTrigger", { "Value 1": -0.8, "Value 2": 0.7, "Value 3": 3 });
      const timer = p.op("Ops.Anim.Timer_v2");
      [[0.75, "Trigger 2"], [1.75, "Trigger 1"]].forEach(([at, port]) => {
        const gt = p.op("Ops.Math.Compare.GreaterThan", { number2: at });
        const edge = p.op("Ops.Boolean.TriggerChangedTrue");
        p.link(timer, "Time", gt, "number1").link(gt, "result", edge, "Value").link(edge, "Next", sw, port as string);
      });
      const a = varsRect(p, seq, 0, { posY: 0.5, scale: 0.25 }, [0.9, 0.8, 0.2]);
      const b = varsRect(p, seq, 1, { posX: -1, scale: 0.25 }, [0.3, 0.6, 1]);
      p.link(sw, "Value", a.transform, "posX").link(sw, "Last Value", b.transform, "posY");
      return p.json();
    },
  },
  {
    // Ops.Number.Preset: "Preset" selects a set and writes its values into the preset variables;
    // a Transform port bound to one of them (useVariable) and a VarGet read them. A second Preset
    // cross-fades between two sets with Fade from the timer, a third interpolates "a-b" by a
    // fractional Preset A from the timer
    id: "vars-preset",
    covers: ["Ops.Number.Preset", "Ops.Vars.VarGetNumber_v2", RECT],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const half = p.op("Ops.Math.Multiply", { number2: 0.5 });
      p.link(timer, "Time", half, "number1");
      const sets = (names: string[], rows: number[][]) => rows.map((row, i) => ({ name: names[i], values: Object.fromEntries(row.map((v, k) => [`.preset_v${k}_${names.join("")}`, v])) }));
      const presetOp = (names: string[], rows: number[][], values: Record<string, any>) => {
        const keys = Object.keys(sets(names, rows)[0].values);
        return [p.op("Ops.Number.Preset", {
          data: JSON.stringify(keys.map((varname, k) => ({ varname, title: `Value ${k}`, type: 0 }))),
          sets: JSON.stringify(sets(names, rows)),
          presetid: "vars" + names.join(""),
          ...values,
        }), keys] as const;
      };
      // fixed preset "two": x = 0.8 bound to Transform.posX, scale 0.35 through a VarGet
      const [, keysA] = presetOp(["one", "two"], [[-0.8, 0.2], [0.8, 0.35]], { Interpolation: "None", Preset: "two" });
      const a = varsRect(p, seq, 0, { posY: 0.55 }, [0.9, 0.7, 0.1]);
      varsUseVariable(p, a.transform, "posX", keysA[0]);
      const getScale = p.op("Ops.Vars.VarGetNumber_v2", { Variable: keysA[1] });
      p.link(getScale, "Value", a.transform, "scale");
      // xfade between sets 0 and 1 by the timer (fade = t / 2)
      const [xf, keysB] = presetOp(["a", "b"], [[-1.2, 0.1], [1.2, 0.9]], { Interpolation: "xfade", "Preset A": 0, "Preset B": 1 });
      p.link(half, "result", xf, "Fade");
      const b = varsRect(p, seq, 1, { scale: 0.25 }, [0.2, 0.8, 0.4]);
      const bx = p.op("Ops.Vars.VarGetNumber_v2", { Variable: keysB[0] });
      p.link(bx, "Value", b.transform, "posX");
      varsUseVariable(p, b.material, "b", keysB[1]);
      // a-b over three sets with Preset A = t / 2
      const [ab, keysC] = presetOp(["p", "q", "r"], [[-1, 0.15], [0, 0.4], [1, 0.15]], { Interpolation: "a-b" });
      p.link(half, "result", ab, "Preset A");
      const c = varsRect(p, seq, 2, { posY: -0.55 }, [0.4, 0.5, 1]);
      const cx = p.op("Ops.Vars.VarGetNumber_v2", { Variable: keysC[0] });
      const cs = p.op("Ops.Vars.VarGetNumber_v2", { Variable: keysC[1] });
      p.link(cx, "Value", c.transform, "posX").link(cs, "Value", c.transform, "scale");
      return p.json();
    },
  },
  // --- logic ---
  {
    // a frame counter -> Modulo 30 -> IfFalseThen toggles both ToggleBools on frames 30, 60, 90,
    // 120; Modulo 45 -> IfFalseThen resets ToggleBool (Default false) on frames 45 and 90.
    // Top row: ToggleBool (green) and ToggleBool_v2 (Default true, blue-green), then the count
    // of its Next triggers as size. Middle: TriggerOnChangeBoolean on ToggleBool_v2, True / False
    // counts as size. Bottom: an IfFalseThen without exe link on ToggleBool, then / else counts.
    id: "logic-bool-toggles",
    covers: ["Ops.Boolean.ToggleBool", "Ops.Boolean.ToggleBool_v2", "Ops.Boolean.IfFalseThen", "Ops.Boolean.TriggerOnChangeBoolean", "Ops.Trigger.TriggerCounter", RECT],
    frames: [1, 30, 45, 60, 90, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const cnt = p.op("Ops.Trigger.TriggerCounter");
      p.link(seq, "trigger 0", cnt, "exe");
      const every = (n: number, slot: string) => {
        const mod = p.op("Ops.Math.Modulo", { number2: n });
        const ift = p.op("Ops.Boolean.IfFalseThen");
        p.link(cnt, "timesTriggered", mod, "number1").link(mod, "result", ift, "Boolean").link(seq, slot, ift, "Exe");
        return ift;
      };
      const toggle = every(30, "trigger 1");
      const reset = every(45, "trigger 2");
      const tb1 = p.op("Ops.Boolean.ToggleBool", { Default: false });
      const tb2 = p.op("Ops.Boolean.ToggleBool_v2", { Default: true });
      p.link(toggle, "then", tb1, "trigger").link(toggle, "then", tb2, "trigger").link(reset, "then", tb1, "reset");
      const next = p.op("Ops.Trigger.TriggerCounter");
      p.link(tb2, "Next", next, "exe");
      const chg = p.op("Ops.Boolean.TriggerOnChangeBoolean");
      const cT = p.op("Ops.Trigger.TriggerCounter");
      const cF = p.op("Ops.Trigger.TriggerCounter");
      p.link(tb2, "result", chg, "Value").link(chg, "True", cT, "exe").link(chg, "False", cF, "exe");
      const ifu = p.op("Ops.Boolean.IfFalseThen");
      const cuT = p.op("Ops.Trigger.TriggerCounter");
      const cuE = p.op("Ops.Trigger.TriggerCounter");
      p.link(tb1, "result", ifu, "Boolean").link(ifu, "then", cuT, "exe").link(ifu, "else", cuE, "exe");

      const r1 = logicRect(p, seq, 3, { posX: -1.2, posY: 0.6, scale: 0.35 }, [1, 0, 0.2]);
      p.link(tb1, "result", r1.m, "g");
      const r2 = logicRect(p, seq, 4, { posX: -0.4, posY: 0.6, scale: 0.35 }, [0.2, 0, 1]);
      p.link(tb2, "result", r2.m, "g");
      let slot = 5;
      for (const [c, x, y, rgb] of [[next, 0.4, 0.6, [1, 1, 1]], [cT, -1.2, 0, [0.3, 1, 0.3]], [cF, -0.4, 0, [1, 0.3, 0.3]], [cuT, -1.2, -0.6, [1, 0.8, 0.2]], [cuE, -0.4, -0.6, [0.2, 0.8, 1]]] as [string, number, number, number[]][]) {
        logicCountRect(p, seq, slot++, c, "timesTriggered", x, y, rgb);
      }
      return p.json();
    },
  },
  {
    // Interval timers run on the browser clock (real time in the reference, while frames run on
    // a virtual clock). Left: Active false in the patch, then switched on by a link -> a 10 ms
    // timer that has fired before frame 1 in both runtimes (the reference spends >300 ms
    // loading) -> TriggerOnce lights it green. Right: inactive, never fires (stays dark).
    id: "logic-interval",
    covers: ["Ops.Trigger.Interval", "Ops.Trigger.TriggerOnce", RECT],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const on = p.op("Ops.Number.Number", { value: 1 });
      const a = p.op("Ops.Trigger.Interval", { interval: 10, Active: false });
      const b = p.op("Ops.Trigger.Interval", { interval: 10, Active: false });
      p.link(on, "result", a, "Active");
      [a, b].forEach((iv, i) => {
        const once = p.op("Ops.Trigger.TriggerOnce");
        const r = logicRect(p, seq, i, { posX: -0.6 + i * 1.2, scale: 0.5 }, [0.2, 0, 0.2]);
        p.link(iv, "trigger", once, "Exec").link(once, "Was Triggered", r.m, "g");
      });
      return p.json();
    },
  },
  {
    // Top row: TimedSequence with current = 2 x Timer time picks one of four squares (triggers
    // 0-3); a white bar (triggerAlways) moves with "Current". Bottom row: current keyframed
    // (absolute easing) to 0/1/2/3 at 0/0.55/1.05/1.55 s, with overwriteTime; the picked square
    // is scaled by currentKeyTime (time since that key).
    id: "logic-timedsequence",
    covers: ["Ops.Trigger.TimedSequence", "Ops.Anim.Timer_v2", RECT],
    frames: [1, 20, 40, 60, 80, 100, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const mul = p.op("Ops.Math.Multiply", { number2: 2 });
      const ts1 = p.op("Ops.Trigger.TimedSequence");
      const ts2 = p.op("Ops.Trigger.TimedSequence", { overwriteTime: true });
      p.animate(ts2, "current", [[0, 0, EASE.absolute], [0.55, 1, EASE.absolute], [1.05, 2, EASE.absolute], [1.55, 3, EASE.absolute]]);
      p.link(timer, "Time", mul, "number1").link(mul, "result", ts1, "current");
      p.link(seq, "trigger 0", ts1, "exe").link(seq, "trigger 1", ts2, "exe");
      const colors = [[1, 0.3, 0.3], [0.3, 1, 0.3], [0.3, 0.3, 1], [1, 1, 0.3]];
      const ckt = p.op("Ops.Math.Sum", { number2: 0.15 });
      p.link(ts2, "currentKeyTime", ckt, "number1");
      for (let i = 0; i < 4; i++) {
        const top = logicRect(p, null, 0, { posX: -1.2 + i * 0.8, posY: 0.5, scale: 0.3 }, colors[i]);
        p.link(ts1, `trigger ${i}`, top.t, "render");
        const bottom = logicRect(p, null, 0, { posX: -1.2 + i * 0.8, posY: -0.4 }, colors[i]);
        p.link(ts2, `trigger ${i}`, bottom.t, "render").link(ckt, "result", bottom.t, "scale");
      }
      const bar = logicRect(p, null, 0, { posY: 0.05, scale: 0.08 }, [1, 1, 1]);
      const barX = p.op("Ops.Math.Multiply", { number2: 0.8 });
      const barX0 = p.op("Ops.Math.Sum", { number2: -1.2 });
      p.link(ts1, "triggerAlways", bar.t, "render").link(ts1, "Current", barX, "number1").link(barX, "result", barX0, "number1").link(barX0, "result", bar.t, "posX");
      return p.json();
    },
  },
  {
    // Seeded RandomNumbers (deterministic): a square coloured by X/Y/Z (seed 17710, 0.4-0.7, the
    // corpus values) and a small square placed by X/Y (seed 5, -0.9..0.9), both indexed by
    // floor(frame / 30); three rows of small squares placed by integer values 0-3 (seed 42)
    // indexed by the frame number, which passes the initial 100 values at frame 100.
    id: "logic-randomnumbers",
    covers: ["Ops.Math.RandomNumbers", "Ops.Trigger.TriggerCounter", RECT],
    frames: [1, 30, 60, 90, 105, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const cnt = p.op("Ops.Trigger.TriggerCounter");
      p.link(seq, "trigger 0", cnt, "exe");
      const slow = p.op("Ops.Math.Multiply", { number2: 1 / 30 });
      const idx = p.op("Ops.Number.Integer");
      p.link(cnt, "timesTriggered", slow, "number1").link(slow, "result", idx, "Integer");
      const r1 = p.op("Ops.Math.RandomNumbers", { "random seed": 17710, Min: 0.4, Max: 0.7 });
      const r2 = p.op("Ops.Math.RandomNumbers", { "random seed": 5, Min: -0.9, Max: 0.9 });
      const r3 = p.op("Ops.Math.RandomNumbers", { "random seed": 42, Min: 0, Max: 4, Integer: true });
      p.link(idx, "Number out", r1, "index").link(idx, "Number out", r2, "index").link(cnt, "timesTriggered", r3, "index");
      const a = logicRect(p, seq, 1, { posX: -1.1, posY: 0.4, scale: 0.6 }, [0, 0, 0]);
      p.link(r1, "X", a.m, "r").link(r1, "Y", a.m, "g").link(r1, "Z", a.m, "b");
      const b = logicRect(p, seq, 2, { scale: 0.15 }, [1, 0.6, 0.1]);
      p.link(r2, "X", b.t, "posX").link(r2, "Y", b.t, "posY");
      (["X", "Y", "Z"] as const).forEach((port, i) => {
        const c = logicRect(p, seq, 3 + i, { posY: -0.4 - i * 0.2, scale: 0.08 }, [0.3, 0.9, 1]);
        const x = p.op("Ops.Math.Multiply", { number2: 0.4 });
        p.link(r3, port, x, "number1").link(x, "result", c.t, "posX");
      });
      return p.json();
    },
  },
  {
    // TriggerRandomNumber_v2 on frames 30/60/90/120 (Modulo + IfFalseThen): one value in -1.2..1.2
    // moves a square along x, an integer 0-3 without consecutive duplicates moves one along y.
    // Math.random based: matches the reference only while both draw in the same order.
    id: "logic-triggerrandomnumber",
    covers: ["Ops.Math.TriggerRandomNumber_v2", "Ops.Boolean.IfFalseThen", RECT],
    frames: [1, 30, 60, 90, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const cnt = p.op("Ops.Trigger.TriggerCounter");
      const mod = p.op("Ops.Math.Modulo", { number2: 30 });
      const ift = p.op("Ops.Boolean.IfFalseThen");
      p.link(seq, "trigger 0", cnt, "exe").link(cnt, "timesTriggered", mod, "number1").link(mod, "result", ift, "Boolean").link(seq, "trigger 1", ift, "Exe");
      const t1 = p.op("Ops.Math.TriggerRandomNumber_v2", { min: -1.2, max: 1.2 });
      const t2 = p.op("Ops.Math.TriggerRandomNumber_v2", { min: 0, max: 3, Integer: true, "No consecutive duplicates": true });
      p.link(ift, "then", t1, "Generate").link(ift, "then", t2, "Generate");
      const a = logicRect(p, seq, 2, { posY: 0.5, scale: 0.3 }, [1, 0.4, 0.2]);
      p.link(t1, "result", a.t, "posX");
      const b = logicRect(p, seq, 3, { posX: -1.2, scale: 0.2 }, [0.2, 0.6, 1]);
      const y = p.op("Ops.Math.Multiply", { number2: 0.3 });
      const y0 = p.op("Ops.Math.Sum", { number2: -0.8 });
      p.link(t2, "result", y, "number1").link(y, "result", y0, "number1").link(y0, "result", b.t, "posY");
      return p.json();
    },
  },
  {
    // ColorPalettes: left, palette 10 + floor(frame / 30), nearest; right, index 999 (out of
    // range -> palette 0) smoothed (linear filter across the 5 colour columns). The clear colour
    // is colour 2 of the left palette, read from "Color Array". The counter changes the index
    // while frame 30 renders: palette and clear colour both switch on frame 31 (next-frame build).
    id: "logic-colorpalettes",
    covers: ["Ops.Color.ColorPalettes", FULLSCREEN, "Ops.Array.Array3GetNumbers", "Ops.Gl.ClearColor"],
    frames: [1, 30, 31, 60, 90, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const cnt = p.op("Ops.Trigger.TriggerCounter");
      const slow = p.op("Ops.Math.Multiply", { number2: 1 / 30 });
      const int = p.op("Ops.Number.Integer");
      const plus = p.op("Ops.Math.Sum", { number2: 10 });
      p.link(seq, "trigger 0", cnt, "exe").link(cnt, "timesTriggered", slow, "number1").link(slow, "result", int, "Integer").link(int, "Number out", plus, "number1");
      const left = p.op("Ops.Color.ColorPalettes");
      const right = p.op("Ops.Color.ColorPalettes", { Index: 999, Smooth: true });
      p.link(plus, "result", left, "Index");
      const fl = p.op(FULLSCREEN, { Scale: "Fit", Offset: -1 });
      const fr = p.op(FULLSCREEN, { Scale: "Fit", Offset: 1 });
      p.link(seq, "trigger 1", fl, "render").link(seq, "trigger 2", fr, "render");
      p.link(left, "Texture", fl, "Texture").link(right, "Texture", fr, "Texture");
      const get = p.op("Ops.Array.Array3GetNumbers", { Index: 2 });
      p.link(left, "Color Array", get, "Array").link(get, "X", clear, "r").link(get, "Y", clear, "g").link(get, "Z", clear, "b");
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
  // --- points ---
  {
    // PointCloudFromArray_v2 under PointMaterial_v6: "Num Points" grows with the timer (0 = all);
    // a second cloud with vertex colours, square pixel-sized points; a third scaled by distance
    id: "points-cloud-material-v6",
    covers: ["Ops.Gl.Meshes.PointCloudFromArray_v2", "Ops.Gl.Shader.PointMaterial_v6", "Ops.Array.RandomNumbersArray_v4", TRANSFORM],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p, 0.05, 0.05, 0.12), "trigger", seq, "exe");
      const pos = pointsRandom(p, 150, 11, [1.0, 0.8, 0.3]);
      const timer = p.op("Ops.Anim.Timer_v2");
      const mul = p.op("Ops.Math.Multiply", { number2: 50 });
      const int = p.op("Ops.Number.Integer");
      p.link(timer, "Time", mul, "number1").link(mul, "result", int, "Integer");
      const t0 = p.op(TRANSFORM, { posX: -0.75 });
      const m0 = p.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 7, "Random Size": 2, r: 1, g: 0.6, b: 0.1 });
      const c0 = p.op("Ops.Gl.Meshes.PointCloudFromArray_v2", { Seed: 3 });
      p.link(seq, "trigger 0", t0, "render").link(t0, "trigger", m0, "render").link(m0, "trigger", c0, "exe");
      p.link(pos, "Array Out", c0, "Array").link(int, "Number out", c0, "Num Points");
      // vertex colours, squares, size in pixels
      const cols = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 60, Mode: "ABCD", "Random Seed ": 4, "Min A": 0, "Min B": 0, "Min C": 0, "Min D": 1 });
      const pos1 = pointsRandom(p, 60, 12, [0.6, 0.8, 0.3]);
      const t1 = p.op(TRANSFORM, { posX: 0.9, posY: 0.35, scale: 0.6 });
      const m1 = p.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 9, "Size in Pixels": true, Round: false, "Vertex Colors": true, r: 1, g: 1, b: 1 });
      const c1 = p.op("Ops.Gl.Meshes.PointCloudFromArray_v2");
      p.link(seq, "trigger 1", t1, "render").link(t1, "trigger", m1, "render").link(m1, "trigger", c1, "exe");
      p.link(pos1, "Array Out", c1, "Array").link(cols, "Array Out", c1, "Vertex Colors");
      // scaled by distance, round antialiased, half transparent
      const pos2 = pointsRandom(p, 40, 13, [0.6, 0.3, 1.0]);
      const t2 = p.op(TRANSFORM, { posX: 0.9, posY: -0.5, rotX: 30 });
      const m2 = p.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 12, "Scale by Distance": true, "Round Antialias": true, r: 0.3, g: 0.9, b: 1, a: 0.7 });
      const c2 = p.op("Ops.Gl.Meshes.PointCloudFromArray_v2");
      p.link(seq, "trigger 2", t2, "render").link(t2, "trigger", m2, "render").link(m2, "trigger", c2, "exe");
      p.link(pos2, "Array Out", c2, "Array");
      return p.json();
    },
  },
  {
    // PointMaterial_v3 / _v4 (defines only update on a port change; texture defines follow the texture):
    // v3 default colour; v3 textured, square, pixel sized; v4 textured with Random Atlas (4 columns);
    // v4 colourised by a texture, Colorize Randomize off, scaled by distance
    id: "points-material-v3-v4",
    covers: ["Ops.Gl.Shader.PointMaterial_v3", "Ops.Gl.Shader.PointMaterial_v4", "Ops.Gl.Meshes.PointCloudFromArray_v2", "Ops.Gl.Texture_v3", "Ops.Array.RandomNumbersArray_v4", TRANSFORM],
    frames: [1, 60],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p, 0.05, 0.05, 0.12), "trigger", seq, "exe");
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      const variants: [string, Record<string, any>, boolean, boolean][] = [
        ["Ops.Gl.Shader.PointMaterial_v3", { PointSize: 8 }, false, false],
        ["Ops.Gl.Shader.PointMaterial_v3", { PointSize: 24, "Size in Pixels": true, Round: false, r: 1, g: 1, b: 1 }, true, false],
        ["Ops.Gl.Shader.PointMaterial_v4", { PointSize: 30, "Size in Pixels": true, "Random Atlas": true, r: 1, g: 1, b: 1 }, true, false],
        ["Ops.Gl.Shader.PointMaterial_v4", { PointSize: 14, "Scale by Distance": true, "Colorize Randomize": false, r: 1, g: 1, b: 1 }, false, true],
      ];
      variants.forEach(([name, values, diffuse, colorize], i) => {
        const pos = pointsRandom(p, 40, 20 + i, [0.6, 0.6, 0.3]);
        const t = p.op(TRANSFORM, { posX: -1.2 + (i % 2) * 2.4 * 0.75, posY: i < 2 ? 0.45 : -0.45 });
        const m = p.op(name, values);
        const cloud = p.op("Ops.Gl.Meshes.PointCloudFromArray_v2");
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", cloud, "exe");
        p.link(pos, "Array Out", cloud, "Array");
        if (diffuse) p.link(tex, "Texture", m, "texture");
        if (colorize) p.link(tex, "Texture", m, "Texture Colorize");
      });
      return p.json();
    },
  },
  {
    // The corpus combination: PointCloudFromArray (v1) under PointMaterial (v1), PointMaterial_v2
    // (default random colour, size by vertex index + texcoord) and PointMaterial_v2 colourised by a
    // texture (randomized lookup) with explicit texture coordinates turned off (Scramble off)
    id: "points-cloud-material-v1-v2",
    covers: ["Ops.Gl.Meshes.PointCloudFromArray", "Ops.Gl.Shader.PointMaterial", "Ops.Gl.Shader.PointMaterial_v2", "Ops.Gl.Texture_v3", TRANSFORM],
    frames: [1, 40, 80],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p, 0.12, 0.08, 0.05), "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const rot = p.op("Ops.Math.Multiply", { number2: 40 });
      p.link(timer, "Time", rot, "number1");
      const cloud = (slot: number, material: string, values: Record<string, any>, transform: Record<string, number>, seed: number, cloudValues: Record<string, any> = {}) => {
        const t = p.op(TRANSFORM, transform);
        const m = p.op(material, values);
        const c = p.op("Ops.Gl.Meshes.PointCloudFromArray", cloudValues);
        p.link(seq, `trigger ${slot}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", c, "exe");
        p.link(pointsRandom(p, 80, seed, [0.55, 0.7, 0.55]), "Array Out", c, "Array").link(rot, "result", t, "rotY");
        return m;
      };
      // v1 with a texture looked up at the (random) texture coordinates, colourised
      const m0 = cloud(0, "Ops.Gl.Shader.PointMaterial", { PointSize: 6, "Random Size": 3, r: 1, g: 0.7, b: 1, colorizeTexture: true, "texture Lookup": true }, { posX: -1.1 }, 21);
      cloud(1, "Ops.Gl.Shader.PointMaterial_v2", { PointSize: 5 }, { posX: 0 }, 22, { Seed: 5 });
      const m = cloud(2, "Ops.Gl.Shader.PointMaterial_v2", { PointSize: 9, "Random Size": 1, r: 1, g: 1, b: 1 }, { posX: 1.1 }, 23, { "Scramble Texcoords": false });
      // v1 without texture: squares scaled by distance
      cloud(3, "Ops.Gl.Shader.PointMaterial", { PointSize: 20, Round: false, "Scale by Distance": true, r: 0.3, g: 1, b: 0.4 }, { posX: -1.3, posY: 0.75, scale: 0.4 }, 24);
      // textures last: their creation must not shift the default colours' random draws
      p.link(p.op("Ops.Gl.Texture_v3", { File: "testcard.png" }), "Texture", m, "Texture Colorize");
      p.link(p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" }), "Texture", m0, "texture");
      return p.json();
    },
  },
  {
    // MeshInstancer_v4 on a cube's geometry: random positions, colours (multiplied), Euler
    // rotations, per-instance scales; the whole set turns with the timer. A second instancer
    // limits to 4 instances, rotates by quaternions and adds the colours.
    id: "points-instancer-v4",
    covers: ["Ops.Gl.MeshInstancer_v4", CUBE, MATERIAL, "Ops.Array.RandomNumbersArray_v4", TRANSFORM],
    frames: [1, 45, 90],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p), "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const rot = p.op("Ops.Math.Multiply", { number2: 30 });
      p.link(timer, "Time", rot, "number1");
      const t = p.op(TRANSFORM, { posX: -0.6, rotX: 20 });
      const m = material(p, 1, 1, 1);
      const cube = p.op(CUBE, { "Render Mesh": false });
      const inst = p.op("Ops.Gl.MeshInstancer_v4", { Scale: 0.18 });
      p.link(seq, "trigger 0", t, "render").link(t, "trigger", m, "render").link(m, "trigger", cube, "Render");
      p.link(cube, "Next", inst, "exe").link(cube, "geometry", inst, "geom").link(rot, "result", t, "rotY");
      p.link(pointsRandom(p, 12, 31, [0.7, 0.7, 0.7]), "Array Out", inst, "positions");
      const cols = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 12, Mode: "ABCD", "Random Seed ": 32, "Min A": 0.2, "Min B": 0.2, "Min C": 0.2, "Min D": 1 });
      const rots = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 12, Mode: "ABC", "Random Seed ": 33, "Min A": 0, "Max A": 90, "Min B": 0, "Max B": 90, "Min C": 0, "Max C": 90 });
      const scales = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 12, Mode: "ABC", "Random Seed ": 34, "Min A": 0.5, "Max A": 1.5, "Min B": 0.5, "Max B": 1.5, "Min C": 0.5, "Max C": 1.5 });
      p.link(cols, "Array Out", inst, "Colors").link(rots, "Array Out", inst, "Rotations").link(scales, "Array Out", inst, "Scale Array");
      // limited, quaternion rotations, additive colours on a dark material
      const t2 = p.op(TRANSFORM, { posX: 1.2 });
      const m2 = material(p, 0.1, 0.1, 0.3);
      const cube2 = p.op(CUBE, { "Render Mesh": false, Width: 2 });
      const inst2 = p.op("Ops.Gl.MeshInstancer_v4", { Scale: 0.15, "Limit Instances": true, Limit: 4, "Rotation Type": "Quaternions", "Material blend mode": "Add" });
      p.link(seq, "trigger 1", t2, "render").link(t2, "trigger", m2, "render").link(m2, "trigger", cube2, "Render");
      p.link(cube2, "Next", inst2, "exe").link(cube2, "geometry", inst2, "geom");
      const pos2 = p.op("Ops.Array.Array_v3", { "Array length": 18, "Mode select": "0-1" });
      const quats = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 6, Mode: "ABCD", "Random Seed ": 35 });
      const cols2 = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 6, Mode: "ABCD", "Random Seed ": 36, "Min A": 0, "Min B": 0, "Min C": 0, "Min D": 1 });
      p.link(pos2, "Array", inst2, "positions").link(quats, "Array Out", inst2, "Rotations").link(cols2, "Array Out", inst2, "Colors");
      return p.json();
    },
  },
  {
    // MeshInstancer_v4 on a circle's geometry (Circle_v4 with Draw off provides it): 300 dots at random
    // positions, the field turning with the timer (the tutorial's lesson 13b); a second one on a
    // Rectangle_v4's geometry (built at its real size once the output is linked)
    id: "points-instancer-circle",
    covers: ["Ops.Gl.MeshInstancer_v4", CIRCLE, RECT, MATERIAL, "Ops.Array.RandomNumbersArray_v4", TRANSFORM],
    frames: [1, 45],
    patch: () => {
      const p = new PatchBuilder();
      const timer = p.op("Ops.Anim.Timer_v2");
      const rot = p.op("Ops.Math.Multiply", { number2: 30 });
      p.link(timer, "Time", rot, "number1");
      const t = p.op(TRANSFORM);
      const m = material(p, 1, 0.85, 0.6);
      const circle = p.op(CIRCLE, { radius: 0.03, segments: 12, Draw: false });
      const inst = p.op("Ops.Gl.MeshInstancer_v4");
      p.link(stage(p), "trigger", t, "render").link(t, "trigger", m, "render").link(m, "trigger", circle, "render");
      p.link(circle, "trigger", inst, "exe").link(circle, "geometry", inst, "geom").link(rot, "result", t, "rotZ");
      p.link(pointsRandom(p, 300, 41, [1.6, 0.9, 0]), "Array Out", inst, "positions");
      const m2 = material(p, 0.3, 0.6, 1);
      const rect = p.op(RECT, { width: 0.12, height: 0.05, "Render Mesh": false });
      const inst2 = p.op("Ops.Gl.MeshInstancer_v4");
      p.link(circle, "trigger", m2, "render").link(m2, "trigger", rect, "render");
      p.link(rect, "trigger", inst2, "exe").link(rect, "geometry", inst2, "geom");
      p.link(pointsRandom(p, 40, 42, [1.5, 0.8, 0]), "Array Out", inst2, "positions");
      return p.json();
    },
  },
  {
    // MeshInstancer_v2 (corpus: phonegap-skeleton) on a cube: positions, Scale 0.1, scale array;
    // a second one limited to 3 instances with rotations; instances of a point cloud's geometry
    // under PointMaterial_v6 (instanced points, v4)
    id: "points-instancer-v2",
    covers: ["Ops.Gl.MeshInstancer_v2", "Ops.Gl.MeshInstancer_v4", "Ops.Gl.Meshes.PointCloudFromArray_v2", "Ops.Gl.Shader.PointMaterial_v6", CUBE, MATERIAL, TRANSFORM],
    frames: [1, 60],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p, 0.15, 0.15, 0.15), "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const rot = p.op("Ops.Math.Multiply", { number2: 45 });
      p.link(timer, "Time", rot, "number1");
      const t = p.op(TRANSFORM, { posX: -1.1 });
      const m = material(p, 0.9, 0.4, 0.2);
      const cube = p.op(CUBE, { "Render Mesh": false });
      const inst = p.op("Ops.Gl.MeshInstancer_v2", { Scale: 0.1 });
      p.link(seq, "trigger 0", t, "render").link(t, "trigger", m, "render").link(m, "trigger", cube, "Render");
      p.link(cube, "Next", inst, "exe").link(cube, "geometry", inst, "geom").link(rot, "result", t, "rotX");
      p.link(pointsRandom(p, 20, 41, [0.5, 0.8, 0.5]), "Array Out", inst, "positions");
      const scales = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 20, Mode: "ABC", "Random Seed ": 42, "Min A": 0.5, "Max A": 2, "Min B": 0.5, "Max B": 2, "Min C": 0.5, "Max C": 2 });
      p.link(scales, "Array Out", inst, "Scale Array");
      const t2 = p.op(TRANSFORM, { posY: -0.2 });
      const m2 = material(p, 0.2, 0.8, 0.4);
      const cube2 = p.op(CUBE, { "Render Mesh": false });
      const inst2 = p.op("Ops.Gl.MeshInstancer_v2", { Scale: 0.3, "Limit Instances": true, Limit: 3 });
      p.link(seq, "trigger 1", t2, "render").link(t2, "trigger", m2, "render").link(m2, "trigger", cube2, "Render");
      p.link(cube2, "Next", inst2, "exe").link(cube2, "geometry", inst2, "geom");
      p.link(p.op("Ops.Array.Array_v3", { "Array length": 15, "Mode select": "0-1" }), "Array", inst2, "positions");
      const rots = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 5, Mode: "ABC", "Random Seed ": 43, "Min A": 0, "Max A": 180, "Min B": 0, "Max B": 180, "Min C": 0, "Max C": 180 });
      p.link(rots, "Array Out", inst2, "Rotations");
      // instanced point cloud
      const t3 = p.op(TRANSFORM, { posX: 1.1, posY: -0.4 });
      const m3 = p.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 5, r: 1, g: 1, b: 0.3 });
      const cloud = p.op("Ops.Gl.Meshes.PointCloudFromArray_v2");
      const inst3 = p.op("Ops.Gl.MeshInstancer_v4", { Scale: 0.5 });
      p.link(seq, "trigger 2", t3, "render").link(t3, "trigger", m3, "render").link(m3, "trigger", cloud, "exe");
      p.link(pointsRandom(p, 30, 44, [0.4, 0.4, 0.4]), "Array Out", cloud, "Array");
      p.link(cloud, "Trigger out", inst3, "exe").link(cloud, "Geometry", inst3, "geom");
      p.link(p.op("Ops.Array.Array_v3", { "Array length": 9, "Mode select": "0-1" }), "Array", inst3, "positions");
      return p.json();
    },
  },
  {
    // Cube geometry -> GeometryUnIndex -> RenderGeometry: drawn as triangles (BasicMaterial) and as
    // points (PointMaterial_v6, random size by vertex index: 36 unindexed vertices); a point
    // cloud's geometry rendered through RenderGeometry without vertex numbers
    id: "points-render-geometry",
    covers: ["Ops.Gl.RenderGeometry", "Ops.Graphics.Geometry.GeometryUnIndex", "Ops.Gl.Meshes.PointCloudFromArray_v2", "Ops.Gl.Shader.PointMaterial_v6", CUBE, MATERIAL, TRANSFORM],
    frames: [1, 50, 100],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p, 0.08, 0.1, 0.08), "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const rot = p.op("Ops.Math.Multiply", { number2: 35 });
      p.link(timer, "Time", rot, "number1");
      const cube = p.op(CUBE, { "Render Mesh": false, Width: 0.8, Height: 0.6, Length: 0.7 });
      p.link(seq, "trigger 0", cube, "Render");
      const un = p.op("Ops.Graphics.Geometry.GeometryUnIndex");
      p.link(cube, "geometry", un, "Geometry");
      const draw = (slot: number, mat: string, transform: Record<string, number>, rg: Record<string, any> = {}) => {
        const t = p.op(TRANSFORM, transform);
        const r = p.op("Ops.Gl.RenderGeometry", rg);
        p.link(seq, `trigger ${slot}`, t, "render").link(t, "trigger", mat, "render").link(mat, "trigger", r, "render").link(un, "Result", r, "Geometry");
        p.link(rot, "result", t, "rotY");
      };
      draw(1, material(p, 0.4, 0.6, 1), { posX: -1, rotX: 25 });
      draw(2, p.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 10, "Random Size": 3, r: 1, g: 0.3, b: 0.5 }), { posX: 0.1, rotX: 25 });
      // point cloud geometry rendered twice: by the cloud op and by RenderGeometry (no vertex numbers)
      const t = p.op(TRANSFORM, { posX: 1.2, posY: 0.3 });
      const m = p.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 6, "Random Size": 2, r: 0.9, g: 0.9, b: 0.2 });
      const cloud = p.op("Ops.Gl.Meshes.PointCloudFromArray_v2", { "Num Points": 10 });
      const below = p.op("Ops.Gl.Matrix.Translate", { y: -0.8 });
      const r = p.op("Ops.Gl.RenderGeometry", { "Vertex Numbers": false });
      p.link(seq, "trigger 3", t, "render").link(t, "trigger", m, "render").link(m, "trigger", cloud, "exe");
      p.link(cloud, "Trigger out", below, "render").link(below, "trigger", r, "render").link(cloud, "Geometry", r, "Geometry");
      p.link(pointsRandom(p, 30, 51, [0.5, 0.3, 0.3]), "Array Out", cloud, "Array");
      return p.json();
    },
  },
  // --- materials ---
  {
    // LambertMaterial with its default light (5,5,5): a spinning cube, a tilted cube whose red is
    // driven by the timer, and two back-facing rectangles, the right one Double Sided
    id: "materials-lambert",
    covers: ["Ops.Gl.Phong.LambertMaterial", CUBE, RECT, TRANSFORM],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.15, 0.15, 0.2);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const LAMBERT: MaterialsOp = ["Ops.Gl.Phong.LambertMaterial", "execute", "next"];
      const a = materialsObject(p, seq, 0, { posX: -0.9, posY: 0.2, rotX: 25, scale: 0.6 }, LAMBERT, { "diffuse r": 0.9, "diffuse g": 0.5, "diffuse b": 0.1 }, CUBE);
      materialsTimer(p, timer, 60, a.transform, "rotY");
      const b = materialsObject(p, seq, 1, { posX: 0.9, posY: 0.2, rotX: -30, rotY: 40, scale: 0.6 }, LAMBERT, { "diffuse g": 0.6, "diffuse b": 1 }, CUBE);
      materialsTimer(p, timer, 0.6, b.material, "diffuse r");
      materialsObject(p, seq, 2, { posX: -0.4, posY: -0.75, rotY: 180, scale: 0.4 }, LAMBERT, { "diffuse r": 0.3, "diffuse g": 0.9, "diffuse b": 0.3 }, RECT);
      materialsObject(p, seq, 3, { posX: 0.4, posY: -0.75, rotY: 180, scale: 0.4 }, LAMBERT, { "diffuse r": 0.3, "diffuse g": 0.9, "diffuse b": 0.3, "Double Sided": true }, RECT);
      return p.json();
    },
  },
  {
    // LambertMaterial_v2 with the default light at the camera: a spinning cube, a cube with a
    // colourised NoiseTexture as diffuse texture, and a rectangle with the alpha from a timer
    id: "materials-lambert-v2",
    covers: ["Ops.Gl.Phong.LambertMaterial_v2", "Ops.Gl.Textures.NoiseTexture", CUBE, RECT, TRANSFORM],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.2, 0.15, 0.15);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const LAMBERT2: MaterialsOp = ["Ops.Gl.Phong.LambertMaterial_v2", "Execute", "next"];
      const a = materialsObject(p, seq, 0, { posX: -1, rotX: 30, scale: 0.6 }, LAMBERT2, { "Diffuse R": 1, "Diffuse G": 0.8, "Diffuse B": 0.2 }, CUBE);
      materialsTimer(p, timer, 45, a.transform, "rotY");
      const b = materialsObject(p, seq, 1, { rotX: -20, rotY: 35, scale: 0.6 }, LAMBERT2, { "Diffuse R": 0.5, "Diffuse G": 1, "Diffuse B": 1, "Colorize Texture": true }, CUBE);
      const noise = p.op("Ops.Gl.Textures.NoiseTexture", { Width: 8, Height: 8, Color: true, Seed: 4 });
      p.link(noise, "Texture", b.material, "Diffuse Texture");
      materialsTimer(p, timer, 30, b.transform, "rotZ");
      const c = materialsObject(p, seq, 2, { posX: 1.05, scale: 0.5 }, LAMBERT2, { "Diffuse R": 0.2, "Diffuse G": 0.5, "Diffuse B": 1 }, RECT);
      materialsTimer(p, timer, 0.5, c.material, "Diffuse A");
      return p.json();
    },
  },
  {
    // MatCapMaterial (saved as MatCapMaterialNew by older patches): the default matcap on a
    // spinning cube; a photo as matcap, tinted, with a repeated diffuse texture and timer opacity
    id: "materials-matcap",
    covers: ["Ops.Gl.Shader.MatCapMaterial", "Ops.Gl.Texture_v3", CUBE, TRANSFORM],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.3, 0.3, 0.35);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const MATCAP: MaterialsOp = ["Ops.Gl.Shader.MatCapMaterial", "render", "trigger"];
      const a = materialsObject(p, seq, 0, { posX: -0.8, rotX: 30, scale: 0.7 }, MATCAP, {}, CUBE);
      materialsTimer(p, timer, 50, a.transform, "rotY");
      const b = materialsObject(p, seq, 1, { posX: 0.8, rotX: -25, scale: 0.7 }, MATCAP, { g: 0.8, b: 0.6, "Repeat X": 2, "Offset Y": 0.25 }, CUBE);
      materialsTimer(p, timer, 40, b.transform, "rotY");
      materialsTimer(p, timer, 0.5, b.material, "Opacity");
      p.link(p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" }), "Texture", b.material, "MatCap");
      p.link(p.op("Ops.Gl.Texture_v3", { File: "testcard.png" }), "Texture", b.material, "Diffuse");
      return p.json();
    },
  },
  {
    // MatCapMaterial_v3: default matcap (spinning cube), a ColorTexture as matcap, and the photo
    // as matcap with a diffuse texture and Double Sided on a back-facing rectangle
    id: "materials-matcap-v3",
    covers: ["Ops.Gl.Shader.MatCapMaterial_v3", "Ops.Gl.Textures.ColorTexture", "Ops.Gl.Texture_v3", CUBE, RECT, TRANSFORM],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.25, 0.2, 0.3);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const MATCAP3: MaterialsOp = ["Ops.Gl.Shader.MatCapMaterial_v3", "Render", "Next"];
      const a = materialsObject(p, seq, 0, { posX: -1, rotX: 30, scale: 0.6 }, MATCAP3, {}, CUBE);
      materialsTimer(p, timer, 50, a.transform, "rotY");
      const b = materialsObject(p, seq, 1, { rotX: -25, rotY: 30, scale: 0.6 }, MATCAP3, { r: 0.9 }, CUBE);
      p.link(p.op("Ops.Gl.Textures.ColorTexture", { r: 0.2, g: 0.7, b: 0.4, a: 1 }), "texture_out", b.material, "MatCap");
      const c = materialsObject(p, seq, 2, { posX: 1.05, rotY: 160, scale: 0.6 }, MATCAP3, { "Double Sided": true, "Repeat Y": 2 }, RECT);
      materialsTimer(p, timer, 40, c.transform, "rotX");
      p.link(p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" }), "Texture", c.material, "MatCap");
      p.link(p.op("Ops.Gl.Texture_v3", { File: "testcard.png" }), "Texture", c.material, "Diffuse");
      return p.json();
    },
  },
  {
    // WireframeMaterial: a filled wireframe cube (spinning), a 4x3 rectangle grid with lines only
    // (width from the timer) and a cube without depth testing
    id: "materials-wireframe",
    covers: ["Ops.Gl.Shader.WireframeMaterial", CUBE, RECT, TRANSFORM],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.2, 0.3);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const WIRE: MaterialsOp = ["Ops.Gl.Shader.WireframeMaterial", "render", "trigger"];
      const colors = { "diffuse r": 1, "diffuse g": 0.9, "diffuse b": 0.3, "Fill R": 0.1, "Fill G": 0.1, "Fill B": 0.4 };
      const a = materialsObject(p, seq, 0, { posX: -1, rotX: 30, scale: 0.6 }, WIRE, { ...colors, width: 0.5 }, CUBE);
      materialsTimer(p, timer, 40, a.transform, "rotY");
      const b = materialsObject(p, seq, 1, { scale: 0.8 }, WIRE, { ...colors, fill: false }, RECT, { "num columns": 4, "num rows": 3 });
      materialsTimer(p, timer, 0.6, b.material, "width");
      const c = materialsObject(p, seq, 2, { posX: 1, rotX: -20, rotY: 30, scale: 0.6 }, WIRE, { ...colors, fill: false, "enable depth testing": false, width: 1, opacity: 0.8 }, CUBE);
      materialsTimer(p, timer, 30, c.transform, "rotZ");
      return p.json();
    },
  },
  {
    // WireframeMaterial_v2: filled cube (wire width from the timer), wire-only grid with alpha (discard where
    // transparent), and a cube without depth test/write and low AntiAlias
    id: "materials-wireframe-v2",
    covers: ["Ops.Gl.Shader.WireframeMaterial_v2", CUBE, RECT, TRANSFORM],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.2, 0.3);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const WIRE: MaterialsOp = ["Ops.Gl.Shader.WireframeMaterial_v2", "render", "trigger"];
      const colors = { "diffuse r": 1, "diffuse g": 0.9, "diffuse b": 0.3, "Fill R": 0.1, "Fill G": 0.1, "Fill B": 0.4 };
      const a = materialsObject(p, seq, 0, { posX: -1, rotX: 30, scale: 0.6 }, WIRE, { ...colors, width: 2 }, CUBE);
      materialsTimer(p, timer, 40, a.transform, "rotY");
      materialsTimer(p, timer, 1.5, a.material, "width");
      materialsObject(p, seq, 1, { scale: 0.8 }, WIRE, { ...colors, fill: false, "diffuse A": 0.7 }, RECT, { "num columns": 4, "num rows": 3 });
      const c = materialsObject(p, seq, 2, { posX: 1, rotX: -20, rotY: 30, scale: 0.6 }, WIRE, { ...colors, "Fill A": 0.5, "enable depth testing": false, "Write to depth buffer": false, AntiAlias: 0.4, width: 1.5 }, CUBE);
      materialsTimer(p, timer, 30, c.transform, "rotZ");
      return p.json();
    },
  },
  {
    // ColorTexture shown with FullscreenRectangle: left its red follows the timer (from 1.0 on it
    // becomes a float texture), right a half-transparent colour
    id: "materials-colortexture",
    covers: ["Ops.Gl.Textures.ColorTexture", FULLSCREEN],
    frames: [1, 2, 30, 60, 90, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.5, 0.2);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const left = p.op("Ops.Gl.Textures.ColorTexture", { g: 0.3, b: 0.8, a: 1 });
      materialsTimer(p, timer, 0.6, left, "r");
      const right = p.op("Ops.Gl.Textures.ColorTexture", { r: 0.9, g: 0.2, b: 0.4, a: 0.5 });
      const fl = p.op(FULLSCREEN, { Scale: "Stretch" });
      const fr = p.op(FULLSCREEN, { Scale: "Fit", Offset: 1 });
      p.link(seq, "trigger 0", fl, "render").link(seq, "trigger 1", fr, "render");
      p.link(left, "texture_out", fl, "Texture").link(right, "texture_out", fr, "Texture");
      return p.json();
    },
  },
  {
    // NoiseTexture shown with FullscreenRectangle (Fit): left 20x30 grey 8 bit, right 20x30
    // colour 32 bit float with ranges, blue channel off and integer values off
    id: "materials-noisetexture",
    covers: ["Ops.Gl.Textures.NoiseTexture", FULLSCREEN],
    frames: [1, 30],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.5, 0.1, 0.1);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const grey = p.op("Ops.Gl.Textures.NoiseTexture", { Width: 20, Height: 30, Seed: 3 });
      const color = p.op("Ops.Gl.Textures.NoiseTexture", {
        Width: 20, Height: 30, Seed: 7, Color: true, "Pixel Format": "RGBA 32bit float",
        "Min R": 0.2, "Max R": 0.8, "Min G": 0.5, "Max G": 1, "Channel B": false, "Min A": 1, "Max A": 1,
      });
      const fl = p.op(FULLSCREEN, { Scale: "Fit", Offset: -1 });
      const fr = p.op(FULLSCREEN, { Scale: "Fit", Offset: 1 });
      p.link(seq, "trigger 0", fl, "render").link(seq, "trigger 1", fr, "render");
      p.link(grey, "Texture", fl, "Texture").link(color, "Texture", fr, "Texture");
      return p.json();
    },
  },
  {
    // NoiseTexture with Seed 0 (seeded from Math.random), colour, 32 bit float, nearest: the
    // settings of the scan-portrait corpus patch; green channel off, alpha 0.5..1
    id: "materials-noisetexture-seed0",
    covers: ["Ops.Gl.Textures.NoiseTexture", FULLSCREEN],
    frames: [1, 30],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.2, 0.2, 0.9);
      const noise = p.op("Ops.Gl.Textures.NoiseTexture", { Width: 32, Height: 18, Seed: 0, Color: true, "Pixel Format": "RGBA 32bit float", "Channel G": false, "Min A": 0.5 });
      const fs = p.op(FULLSCREEN, { Scale: "Stretch" });
      p.link(clear, "trigger", fs, "render").link(noise, "Texture", fs, "Texture");
      return p.json();
    },
  },
  {
    // VertexDisplacementMap_v5 on 30x30 rectangles, the photo as height map. Left: BasicMaterial,
    // mode "+" along Y, colourised, extrude from the timer. Right: LambertMaterial_v2 tilted back,
    // along the normals, inverted red channel, Calc Normals. The texture is pushed after the bind,
    // so frame 1 renders without it (as in cables).
    id: "materials-vertexdisplacement",
    covers: ["Ops.Gl.ShaderEffects.VertexDisplacementMap_v5", "Ops.Gl.Phong.LambertMaterial_v2", MATERIAL, "Ops.Gl.Texture_v3", RECT, TRANSFORM],
    frames: [1, 2, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.1);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      const photo = p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" });
      p.link(clear, "trigger", seq, "exe");
      const grid = { "num columns": 30, "num rows": 30 };
      const a = materialsDisplaced(p, seq, 0, { posX: -0.85, posY: -0.2, scale: 0.9 }, [MATERIAL, "render", "trigger"], { r: 0.9, g: 0.9, b: 1, a: 1 },
        { Mode: "+", Axis: "Y", colorize: true, "Colorize Min": 0.3, "Colorize Max": 1 }, grid);
      p.link(photo, "Texture", a.displace, "Texture");
      materialsTimer(p, timer, 0.4, a.displace, "Extrude");
      const b = materialsDisplaced(p, seq, 1, { posX: 0.85, rotX: -55, scale: 0.9 }, ["Ops.Gl.Phong.LambertMaterial_v2", "Execute", "next"], { "Diffuse R": 1, "Diffuse G": 0.7, "Diffuse B": 0.4 },
        { Mode: "Norm", Extrude: 0.25, Channel: "R", Range: "1-0", "Calc Normals": true, Scale: 1.5, "Offset X": 0.1 }, grid);
      p.link(photo, "Texture", b.displace, "Texture");
      materialsTimer(p, timer, 30, b.transform, "rotZ");
      return p.json();
    },
  },
  // --- imagecompose2 ---
  // DrawImage_v3: the testcard drawn at half size, rotated, clipped (Clip Repeat), lightened onto the photo
  imagecompose2Case("imagecompose2-drawimage-transform", "photo.jpg", [["DrawImage_v3", { blendMode: "lighten", amount: 0.85, Transform: true, "Scale X": 2, "Scale Y": 2, "Position X": -0.35, "Position Y": 0.1, Rotation: 15, "Clip Repeat": true }]], { textures: [[0, "Image", "testcard.png"]] }),
  // DrawImage_v3: alpha.png with aspect correction (Y axis, cropped, flipped) and the photo's luminance as mask
  imagecompose2Case("imagecompose2-drawimage-aspect-mask", "testcard.png", [["DrawImage_v3", { "Aspect Ratio": true, "Stretch Axis": "Y", Position: 0.25, Crop: true, "flip x": true, "Invert alpha channel": true }]], { textures: [[0, "Image", "alpha.png"], [0, "Mask", "photo.jpg"]] }),
  // DrawImage_v3: premultiplied, alpha source removed, base alpha kept; Image driven to half amount
  imagecompose2Case("imagecompose2-drawimage-premul-blend", "photo.jpg", [["DrawImage_v3", { blendMode: "difference", amount: 0.7, Premultiplied: true, removeAlphaSrc: true, "Alpha Mask": true, "Aspect Ratio": true, Position: 0.5, "flip y": true }]], { textures: [[0, "Image", "alpha.png"]] }),
  imagecompose2Case("imagecompose2-clarity", "photo.jpg", [["Clarity", { amount: 1.5 }], ["Clarity", { amount: -0.4 }]]),
  imagecompose2FogCase("imagecompose2-fog", { "Fog Start": 1, "Fog End": 6, nearplane: 0.1, farplane: 1000, "Fog R": 0.36, "Fog G": 0.6, "Fog B": 0.98, "Ignore Infinity": true }),
  imagecompose2FogCase("imagecompose2-fog-gradient-blend", { "Fog Start": 2, "Fog End": 9, "Fog Density": 0.8, nearplane: 0.1, farplane: 1000, "Ignore Infinity": true, blendMode: "multiply", Amount: 0.9 }, "testcard.png"),
  imagecompose2Case("imagecompose2-chromatic", "photo.jpg", [["ChromaticAberration_v2", { Pixel: 14, "Lens Distort": 0.6 }]]),
  imagecompose2Case("imagecompose2-chromatic-smooth-mask", "testcard.png", [["ChromaticAberration_v2", { Pixel: 20, Smooth: true, "Blend Mode": "screen", Amount: 0.8 }]], { textures: [[0, "Mask", "alpha.png"]] }),
  { ...imagecompose2Case("imagecompose2-glitchnoise", "photo.jpg", [["Noise.GlitchNoise_v2", { strength: 6, "Blend Mode": "lighten" }]], { timer: [0, "Seed", 1] }), frames: [1, 30, 60, 90] },
  { ...imagecompose2Case("imagecompose2-glitchnoise-blocks-mask", "testcard.png", [["Noise.GlitchNoise_v2", { Seed: 2.37, frequency: 3, strength: 12, "Block size small x": 40, "Block size small y": 20, "Block size large x": 3, "Block size large y": 6, "Scroll X": 0.3, "Scroll Y": 0.1, "Blend Mode": "add", Amount: 0.6, "Alpha Mask": "On" }]], { timer: [0, "Scroll Y", 0.2] }), frames: [1, 45] },
  imagecompose2Case("imagecompose2-pixeldisplace", "photo.jpg", [["PixelDisplacement_v3", { "amount X": 0.3, "amount Y": 0.15 }]], { textures: [[0, "displaceTex", "testcard.png"]] }),
  imagecompose2Case("imagecompose2-pixeldisplace-redgreen-repeat", "testcard.png", [["PixelDisplacement_v3", { Input: "RedGreen", Wrap: "Repeat", "Zero Displace": "Black", "amount X": 0.5, "amount Y": -0.4, "Blend Mode": "average" }]], { textures: [[0, "displaceTex", "photo.jpg"]] }),
  imagecompose2Case("imagecompose2-pixeldisplace-blue-clamp", "photo.jpg", [["PixelDisplacement_v3", { Input: "Blue", Wrap: "Clamp", "amount X": 0.6, "amount Y": 0.6 }]], { textures: [[0, "displaceTex", "alpha.png"]] }),
  { ...imagecompose2Case("imagecompose2-scroll", "photo.jpg", [["ScrollTexture", { amountY: 0.25 }]], { timer: [0, "amountX", 0.2] }), frames: [1, 60, 120] },
  // Repeat off: the offset is scaled by 0.1 and the uncovered edge is transparent; the Mask defines MASK, which the shader ignores
  imagecompose2Case("imagecompose2-scroll-norepeat-mask", "testcard.png", [["ScrollTexture", { amountX: 1.5, amountY: -2, Repeat: false }]], { textures: [[0, "Mask", "alpha.png"]] }),
  imagecompose2SnapshotCase("imagecompose2-snapshot"),
  // --- legacy ---
  legacyTexCase("legacy-imagecompose-drawimage-pixelate", [["DrawImage", { image: "photo.jpg" }], ["Pixelate", { width: 48, height: 27 }]]),
  legacyTexCase("legacy-imagecompose-size-nearest", [["DrawImage", { image: "testcard.png" }]], { "use viewport size": false, width: 96, height: 54, filter: "nearest" }),
  legacyTexCase("legacy-color-drawimage-transform", [
    ["Color", { r: 0.15, g: 0.35, b: 0.7 }],
    ["DrawImage", { image: "testcard.png", amount: 0.8, scale: 1.6, "pos x": 0.15, "pos y": -0.1, rotate: 25, "flip y": true }],
  ]),
  legacyTexCase("legacy-color-mask-blend", [
    ["DrawImage", { image: "photo.jpg" }],
    ["Color", { "Blend Mode": "multiply", Amount: 0.8, r: 1, g: 0.4, b: 0.1, Mask: "testcard.png", "Mask Invert": true }],
  ]),
  legacyTexCase("legacy-drawimage-v2-aspect-transform", [
    ["Color", { r: 0.8, g: 0.75, b: 0.2 }],
    ["DrawImage_v2", { image: "photo.jpg", "Aspect Ratio": true, "Stretch Axis": "Y", Position: 0.3, Crop: true, Transform: true, "Scale X": 0.8, "Scale Y": 1.1, "Position X": 0.1, Rotation: 12, amount: 0.9 }],
  ]),
  legacyTexCase("legacy-drawimage-v2-add-alpha", [
    ["DrawImage_v2", { image: "photo.jpg" }],
    ["DrawImage_v2", { image: "testcard.png", blendMode: "add", imageAlpha: "alpha.png", alphaSrc: "luminance", "flip x": true, "Clip Repeat": true }],
  ]),
  legacyTexCase("legacy-polarcoords-circle", [
    ["DrawImage", { image: "testcard.png" }],
    ["PolarCoords", { "Radius Inner": 0.1, "Radius Outer": 0.6, Crop: true }],
    ["CircleTexture_v2", { size: 0.4, Inner: 0.3, Stretch: 0.2, "Pos X": 0.1, fallOff: "SmoothStep", "fade Out": 0.1, r: 1, g: 0.3, b: 0.2, "warn overflow": false }],
  ]),
  legacyTexCase("legacy-circle-v2-warn-fbmnoise", [
    ["Color", { r: 0.2, g: 0.4, b: 0.6 }],
    ["Noise.FBMNoise", { scale: 3, anim: 1.5, "Blend Mode": "multiply", Amount: 0.8, r: 0.6, "Layer 2": false, Tileable: true }],
    ["CircleTexture_v2", { "Pos Y": 0.35, "Blend Mode": "add", Amount: 0.7 }],
  ]),
  {
    // old Rectangle (v1): pivots, grid, axis xz under a rotation
    id: "legacy-rectangle-v1",
    covers: ["Ops.Gl.Meshes.Rectangle", "Ops.Gl.RenderGeometry_v2", TRANSFORM, MATERIAL, "Ops.Trigger.Sequence"],
    frames: [1],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p), "trigger", seq, "exe");
      [[{ width: 0.6, height: 0.4 }, -1.2, 0.4], [{ width: 0.6, height: 0.4, "pivot x": "left", "pivot y": "top" }, -0.3, 0.4], [{ "num columns": 3, "num rows": 2, height: 0.5 }, 0.8, 0.4], [{ axis: "xz", width: 0.8, height: 0.8 }, -0.5, -0.5], [{ Active: false }, 0.8, -0.5]].forEach(([v, x, y], i) => {
        const t = p.op(TRANSFORM, { posX: x as number, posY: y as number, rotX: i === 3 ? -60 : 0 });
        const m = material(p, 0.3 + 0.15 * i, 0.8 - 0.1 * i, 0.5);
        const r = p.op("Ops.Gl.Meshes.Rectangle", v as Record<string, any>);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
      });
      // never rendered: its geometry output (set at construction) is drawn by RenderGeometry
      const g = p.op("Ops.Gl.Meshes.Rectangle", { width: 0.3, height: 0.6 });
      const rg = p.op("Ops.Gl.RenderGeometry_v2");
      const t = p.op(TRANSFORM, { posX: 1.5, posY: -0.5 });
      const m = material(p, 1, 0.9, 0.2);
      p.link(g, "geometry", rg, "Geometry").link(seq, "trigger 5", t, "render").link(t, "trigger", m, "render").link(m, "trigger", rg, "render");
      return p.json();
    },
  },
  // legacy (export-only) value ops + ArrayLogic
  probeCase("legacy-value-probes", [
    { op: "Ops.Array.IteratorArray3", trigger: "Execute", arrays: [["Array", [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]]], out: "Value 2", scale: [0.6, 0.05] },
    { op: "Ops.Array.IteratorArray3", trigger: "Execute", values: { Step: 2 }, arrays: [["Array", [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]]], out: "Index", scale: [0.3, 0.1] },
    { op: "Ops.Trigger.SetNumberOnTrigger", trigger: "Set", values: { Number: 0.45 }, out: "Out Value", scale: [1, 0] },
    { op: "Ops.Boolean.ToggleBoolValue", values: { "in bool": true }, out: "out bool", scale: [0.5, 0.2] },
    { op: "Ops.Boolean.ToggleBoolValue", values: { "in bool": false }, out: "out bool", scale: [0.5, 0.2] },
    { op: "Ops.String.StringOld2New", values: { String: "0.35" }, out: "Result", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [1, 0] },
    { op: "Ops.Array.ArrayChangedTrigger", arrays: [["Array", [0.2, 0.55]]], out: "New Array", index: 1, scale: [1, 0] },
    { op: "Ops.String.Split_v2", values: { "Input String": "a;b;c;d" , Separator: ";" }, out: "Result", via: ["Ops.Array.ArrayLength", "array", "length"], scale: [0.15, 0] },
    { op: "Ops.String.Split_v2", values: { "Split Lines": true, "Input String": "1\n2" }, out: "Result", via: ["Ops.Array.ArrayLength", "array", "length"], scale: [0.2, 0.1] },
    { op: "Ops.Array.ArrayLogic", values: { "Comparison mode": ">=pass", "Number for comparison": 0.3, "value if false": 0.05 }, arrays: [["array 0", [0.2, 0.7]]], out: "Array result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.ArrayLogic", values: { "Comparison mode": "<" }, arrays: [["array 0", [0.2, 0.7]]], out: "Array result", index: 0, scale: [0.5, 0.2] },
    { op: "Ops.Array.ArrayLogic", arrays: [["array 0", [0.2, 0.7, 0.9]]], out: "Array length", scale: [0.2, 0] },
  ]),
  probeCase("legacy-value-probes-2", [
    { op: "Ops.Value.SwitchNumberOnTrigger", trigger: "Trigger 2", values: { "Value 2": 0.4, "Default Value": "0.1" }, out: "Value", scale: [1, 0] },
    { op: "Ops.Boolean.TriggerBoolean", trigger: "True", out: "Result", scale: [0.5, 0.1] },
    { op: "Ops.Array.Array1To3", arrays: [["Array1x", [0.3, 0.6]]], out: "Array3x", index: 4, scale: [1, 0] },
    { op: "Ops.Array.Array1To3", arrays: [["Array1x", [0.3, 0.6]]], out: "Total points", scale: [0.2, 0] },
    { op: "Ops.Boolean.BoolToNumber", values: { bool: true }, out: "number", scale: [0.5, 0.1] },
    { op: "Ops.Array.ArrayPack2", trigger: "Trigger in", arrays: [["Array 1", [0.1, 0.2]], ["Array 2", [0.3, 0.5]]], out: "Array out", index: 3, scale: [1, 0] },
    { op: "Ops.Array.ArrayPack2", trigger: "Trigger in", arrays: [["Array 1", [0.1, 0.2, 0.3]]], out: "Array length", scale: [0.1, 0] },
    { op: "Ops.Array.ArrayLogicArray", values: { "Comparison mode": ">pass", "value if false": 0.15 }, arrays: [["array 0", [0.2, 0.7]], ["array 1", [0.5, 0.5]]], out: "Array result", index: 0, scale: [1, 0] },
    { op: "Ops.Array.ArrayLogicArray", values: { "Comparison mode": "<=" }, arrays: [["array 0", [0.2, 0.7]], ["array 1", [0.5, 0.5]]], out: "Array result", index: 0, scale: [0.5, 0.2] },
    { op: "Ops.Sidebar.Toggle_v3", values: { Input: false }, out: "Value", scale: [0.4, 0.2] },
    { op: "Ops.Sidebar.Toggle_v3", out: "Value", scale: [0.4, 0.1] },
  ]),
  {
    id: "legacy-value-changed-trigger",
    covers: ["Ops.Value.ValueChangedTrigger", "Ops.Boolean.TriggerBoolean", "Ops.Boolean.BoolToNumber", "Ops.Trigger.TriggerCounter", "Ops.Anim.Timer_v2", "Ops.Math.Multiply", "Ops.Number.Integer", "Ops.Trigger.Sequence", TRANSFORM, MATERIAL, RECT],
    frames: [1, 40, 80, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      // the value changes every 1/2.3 s; Execute (every frame) fires once per change
      const timer = p.op("Ops.Anim.Timer_v2");
      const mul = p.op("Ops.Math.Multiply", { number2: 2.3 });
      const int = p.op("Ops.Number.Integer");
      const vct = p.op("Ops.Value.ValueChangedTrigger");
      const count = p.op("Ops.Trigger.TriggerCounter");
      const sc = p.op("Ops.Math.Multiply", { number2: 0.12 });
      p.link(timer, "Time", mul, "number1").link(mul, "result", int, "Integer").link(int, "Number out", vct, "Value");
      p.link(seq, "trigger 0", vct, "Execute").link(vct, "trigger", count, "exe").link(count, "timesTriggered", sc, "number1");
      const r = varsRect(p, seq, 1, { posX: -0.5 }, [0.9, 0.5, 0.2]);
      p.link(sc, "result", r.transform, "scale");
      // after the first change: true -> 1 -> a second square
      const tb = p.op("Ops.Boolean.TriggerBoolean");
      const bn = p.op("Ops.Boolean.BoolToNumber");
      const sc2 = p.op("Ops.Math.Multiply", { number2: 0.3 });
      p.link(count, "trigger", tb, "True").link(tb, "Result", bn, "bool").link(bn, "number", sc2, "number1");
      const r2 = varsRect(p, seq, 2, { posX: 0.6 }, [0.3, 0.6, 1]);
      p.link(sc2, "result", r2.transform, "scale");
      return p.json();
    },
  },
  legacyTexCase("legacy-blur", [["DrawImage", { image: "testcard.png" }], ["Blur", { amount: 4 }]]),
  legacyTexCase("legacy-fastblur", [["DrawImage", { image: "testcard.png" }], ["FastBlur", { amount: 3, direction: "horizontal" }]]),
  {
    id: "legacy-render2texture-copytexture",
    covers: ["Ops.Gl.Render2Texture", "Ops.Gl.Textures.CopyTexture", "Ops.Gl.Matrix.Transform", "Ops.Gl.Shader.BasicMaterial", "Ops.Gl.Meshes.Cube", "Ops.Gl.Meshes.FullscreenRectangle", "Ops.Sequence"],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const seq = p.op("Ops.Sequence");
      p.link(loop, "trigger", seq, "exe");
      // left: R2T at canvas size, right: R2T 256x256 with auto aspect; both copied and shown
      const r2t = p.op("Ops.Gl.Render2Texture");
      const r2t2 = p.op("Ops.Gl.Render2Texture", { "use viewport size": false, "texture width": 256, "texture height": 256, "Auto Aspect": true, filter: "nearest", MSAA: "4x" });
      const timer = p.op("Ops.Anim.Timer_v2");
      const rot = p.op("Ops.Math.Multiply", { number2: 90 });
      p.link(timer, "Time", rot, "number1");
      for (const [i, r] of [r2t, r2t2].entries()) {
        p.link(seq, `trigger ${i}`, r, "render");
        const clear = p.op("Ops.Gl.ClearColor", { r: 0.1 + i * 0.3, g: 0.2, b: 0.3 });
        const t = p.op("Ops.Gl.Matrix.Transform", { rotX: 20, posZ: -1, scale: 0.8 - i * 0.2 });
        const m = p.op("Ops.Gl.Shader.BasicMaterial", { r: 0.9, g: 0.5 + i * 0.4, b: 0.1 });
        const c = p.op("Ops.Gl.Meshes.Cube", { width: 1.2, height: 0.6, length: 0.9 });
        p.link(r, "trigger", clear, "render").link(clear, "trigger", t, "render").link(t, "trigger", m, "render").link(m, "trigger", c, "render");
        p.link(rot, "result", t, "rotY");
      }
      const copy = p.op("Ops.Gl.Textures.CopyTexture");
      const copy2 = p.op("Ops.Gl.Textures.CopyTexture", { "use original size": false, width: 128, height: 128, filter: "nearest" });
      p.link(seq, "trigger 2", copy, "render").link(r2t, "texture", copy, "Texture");
      p.link(seq, "trigger 3", copy2, "render").link(r2t2, "texture", copy2, "Texture");
      // the two copies on textured rectangles, left and right
      for (const [i, cp] of [copy, copy2].entries()) {
        const t = p.op(TRANSFORM, { posX: -0.9 + i * 1.8, scale: 1.4 });
        const m = p.op("Ops.Gl.Shader.BasicMaterial", { r: 1, g: 1, b: 1 });
        const rect = p.op(RECT, { width: 1, height: i ? 1 : 0.5625 });
        p.link(seq, `trigger ${4 + i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", rect, "render").link(cp, "texture_out", m, "texture");
      }
      return p.json();
    },
  },
  {
    id: "legacy-fullscreenrect-fit-flip",
    covers: ["Ops.Gl.Meshes.FullscreenRectangle", "Ops.Gl.Textures.CopyTexture"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.3, 0.1, 0.1);
      const seq = p.op("Ops.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      const copy = p.op("Ops.Gl.Textures.CopyTexture", { "Convert Greyscale": "Luminance", "Invert A": false });
      const fs = p.op("Ops.Gl.Meshes.FullscreenRectangle", { "Flip X": true });
      p.link(seq, "trigger 3", copy, "render").link(tex, "Texture", copy, "Texture");
      p.link(seq, "trigger 4", fs, "render").link(copy, "texture_out", fs, "Texture");
      return p.json();
    },
  },
  {
    id: "legacy-circle",
    covers: ["Ops.Gl.Meshes.Circle", "Ops.Gl.Shader.BasicMaterial"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.15);
      const seq = p.op("Ops.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      const variants: Record<string, any>[] = [
        {},
        { mapping: "round", percent: 0.7, segments: 7 },
        { innerRadius: 0.6, steps: 3 },
        { innerRadius: 0.4, steps: 4, invertSteps: true, mapping: "round" },
        { Spline: true, segments: 12, percent: 0.8 },
      ];
      variants.forEach((v, i) => {
        const t = p.op(TRANSFORM, { posX: -1.4 + (i % 3) * 1.4, posY: i < 3 ? 0.5 : -0.5, scale: 0.8 });
        const m = p.op("Ops.Gl.Shader.BasicMaterial", { r: 1, g: 1, b: 1, colorizeTexture: true });
        const c = p.op("Ops.Gl.Meshes.Circle", v);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", c, "render").link(tex, "Texture", m, "texture");
      });
      return p.json();
    },
  },
  {
    // Circle_v3 (round mapping and ring segments differ from v4) and the export-only Ops.Gl.Meshes.Sphere_v3
    id: "circle-v3-sphere-v3",
    covers: ["Ops.Graphics.Meshes.Circle_v3", "Ops.Gl.Meshes.Sphere_v3", "Ops.Gl.Texture_v3", MATERIAL, TRANSFORM, "Ops.Trigger.Sequence"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.15);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      const variants: [string, Record<string, any>][] = [
        ["Ops.Graphics.Meshes.Circle_v3", {}],
        ["Ops.Graphics.Meshes.Circle_v3", { mapping: "round", percent: 0.7, segments: 7 }],
        ["Ops.Graphics.Meshes.Circle_v3", { innerRadius: 0.6, steps: 3 }],
        ["Ops.Graphics.Meshes.Circle_v3", { innerRadius: 0.4, steps: 4, invertSteps: true, mapping: "round" }],
        ["Ops.Gl.Meshes.Sphere_v3", { radius: 0.4, stacks: 12, slices: 16 }],
        ["Ops.Gl.Meshes.Sphere_v3", { radius: 0.45, Filloffset: 0.6 }],
      ];
      variants.forEach(([name, v], i) => {
        const t = p.op(TRANSFORM, { posX: -1.4 + (i % 3) * 1.4, posY: i < 3 ? 0.5 : -0.5, scale: 0.8, rotX: name.includes("Sphere") ? 30 : 0 });
        const m = p.op(MATERIAL, { r: 1, g: 1, b: 1 });
        const c = p.op(name, v);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", c, "render").link(tex, "Texture", m, "texture");
      });
      return p.json();
    },
  },
  {
    id: "legacy-cube-mapping",
    covers: ["Ops.Gl.Meshes.Cube", "Ops.Gl.Shader.BasicMaterial", "Ops.Gl.Matrix.Transform"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.15, 0.15, 0.15);
      const seq = p.op("Ops.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      const variants: Record<string, any>[] = [{}, { Mapping: "Cube" }, { Mapping: "Cube Biased", center: false, width: 0.6 }];
      variants.forEach((v, i) => {
        const t = p.op("Ops.Gl.Matrix.Transform", { posX: -1.3 + i * 1.3, rotX: 30, rotY: 35, scale: 0.7 });
        const m = p.op("Ops.Gl.Shader.BasicMaterial", { r: 1, g: 0.8, b: 0.8, "diffuseRepeatX": 2, "Tex Offset Y": 0.25 });
        const c = p.op("Ops.Gl.Meshes.Cube", v);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", c, "render").link(tex, "Texture", m, "texture");
      });
      return p.json();
    },
  },
  legacyOrbitCase("legacy-orbitcontrols-v3", "Ops.Graphics.OrbitControls_v3", { "initial radius": 3, "initial axis y": 0.65, "initial axis x": 0.1, Smoothness: 4 }),
  legacyOrbitCase("legacy-orbitcontrols-v3-limits", "Ops.Graphics.OrbitControls_v3", { "initial radius": 0.5, "min distance": 2.5, "max rot y": 45, "initial axis y": 0.8, "initial axis x": 0.7, Identity: false }),
  legacyOrbitCase("legacy-orbitcontrols-v1", "Ops.Gl.Matrix.OrbitControls", { "initial radius": 2.5, mul: 1.2, "initial axis y": 0.4, "initial axis x": 0.15 }),
  {
    id: "legacy-transformview",
    covers: ["Ops.Graphics.TransformView", "Ops.Gl.Matrix.TransformView"],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.12, 0.1);
      const seq = p.op("Ops.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const rot = p.op("Ops.Math.Multiply", { number2: 40 });
      p.link(timer, "Time", rot, "number1");
      const tv = p.op("Ops.Graphics.TransformView", { posX: 0.5, posZ: -1, rotZ: 20, scale: 0.8 });
      const tv2 = p.op("Ops.Gl.Matrix.TransformView", { posY: -0.4, posZ: -0.5, rotX: 15 });
      p.link(rot, "result", tv2, "rotY");
      for (const [i, v] of [tv, tv2].entries()) {
        const m = material(p, 0.9 - i * 0.6, 0.4, 0.2 + i * 0.6);
        const mesh = p.op(i ? CUBE : RECT, i ? { Width: 0.5, Height: 0.5, Length: 0.5 } : {});
        const t = p.op(TRANSFORM, { posX: i ? 0.8 : -0.6 });
        p.link(seq, `trigger ${i}`, v, "render").link(v, "trigger", t, "render").link(t, "trigger", m, "render").link(m, "trigger", mesh, i ? "Render" : "render");
      }
      return p.json();
    },
  },
  // --- compat ---
  // old Ops.Gl.TextureEffects.* names used by the cables-daplaya export
  legacyTexCase("compat-te-scroll-pixeldisplace", [
    ["DrawImage", { image: "testcard.png" }],
    ["ScrollTexture", { amountX: 0.25, amountY: 0.1 }],
    ["PixelDisplacement_v3", { displaceTex: "photo.jpg", "amount X": 0.08, "amount Y": 0.04, Input: "RedGreen", "Zero Displace": "Black" }],
  ]),
  legacyTexCase("compat-te-scroll-norepeat-displace-clamp", [
    ["DrawImage", { image: "photo.jpg" }],
    ["ScrollTexture", { amountX: -1.5, amountY: 0.8, Repeat: false }],
    ["PixelDisplacement_v3", { displaceTex: "testcard.png", Wrap: "Clamp", "amount X": 0.3, "amount Y": 0.3, "Blend Mode": "add", Amount: 0.5 }],
  ]),
  legacyTexCase("compat-te-chromatic", [["DrawImage", { image: "testcard.png" }], ["ChromaticAberration", { Pixel: 12, "Lens Distort": 0.5 }]]),
  legacyTexCase("compat-te-chromatic-smooth-mask", [
    ["DrawImage", { image: "testcard.png" }],
    ["ChromaticAberration", { Pixel: 20, Smooth: true, Mask: "alpha.png", "Blend Mode": "screen", Amount: 0.8 }],
  ]),
  legacyTexCase("compat-te-glitchnoise", [["DrawImage", { image: "photo.jpg" }], ["Noise.GlitchNoise", { Seed: 1.7, strength: 6, "Blend Mode": "lighten" }]]),
  // Seed keeps its old default (0.5); block sizes as in cables-daplaya
  legacyTexCase("compat-te-glitchnoise-default-seed", [
    ["DrawImage", { image: "testcard.png" }],
    ["Noise.GlitchNoise", { "Block size small x": 39, "Block size small y": 39, "Block size large x": 20 }],
  ]),
  // the same v1 ops under their current ImageCompose names, Seed animated
  imagecompose2Case("compat-ic-chromatic-v1", "photo.jpg", [["ChromaticAberration", { Pixel: 14, "Lens Distort": 0.6, "Blend Mode": "difference", Amount: 0.7 }]]),
  { ...imagecompose2Case("compat-ic-glitchnoise-v1", "photo.jpg", [["Noise.GlitchNoise", { strength: 6, "Blend Mode": "lighten" }]], { timer: [0, "Seed", 1] }), frames: [1, 30, 60, 90] },
  {
    // left: old CablesLogo (textured, Scale animated: rebuilt on every change); right: current
    // CablesLogo; bottom: the current op's geometry output drawn by RenderGeometry, red
    id: "compat-cableslogo",
    covers: ["Ops.Gl.Meshes.CablesLogo", "Ops.Graphics.Meshes.CablesLogo", "Ops.Gl.RenderGeometry", "Ops.Gl.Shader.BasicMaterial"],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.15);
      const seq = p.op("Ops.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const mul = p.op("Ops.Math.Multiply", { number2: 0.5 });
      const sum = p.op("Ops.Math.Sum", { number2: 0.8 });
      p.link(timer, "Time", mul, "number1").link(mul, "result", sum, "number1");
      const t0 = p.op(TRANSFORM, { posX: -0.9, posY: 0.2 });
      const m0 = p.op("Ops.Gl.Shader.BasicMaterial", { r: 1, g: 1, b: 1 });
      const logo0 = p.op("Ops.Gl.Meshes.CablesLogo", { Scale: 1.5 });
      p.link(seq, "trigger 0", t0, "render").link(t0, "trigger", m0, "render").link(m0, "trigger", logo0, "render");
      p.link(p.op("Ops.Gl.Texture_v3", { File: "testcard.png" }), "Texture", m0, "texture");
      p.link(sum, "result", logo0, "Scale");
      const t1 = p.op(TRANSFORM, { posX: 0.9, posY: 0.3, rotZ: 30 });
      const m1 = material(p, 0.3, 0.8, 1);
      const logo1 = p.op("Ops.Graphics.Meshes.CablesLogo", { Scale: 1.2 });
      p.link(seq, "trigger 1", t1, "render").link(t1, "trigger", m1, "render").link(m1, "trigger", logo1, "render");
      const t2 = p.op(TRANSFORM, { posX: 0, posY: -0.55, scale: 0.6 });
      const m2 = material(p, 1, 0.2, 0.2);
      const rg = p.op("Ops.Gl.RenderGeometry");
      p.link(seq, "trigger 2", t2, "render").link(t2, "trigger", m2, "render").link(m2, "trigger", rg, "render");
      p.link(logo1, "Geometry", rg, "Geometry");
      return p.json();
    },
  },
  {
    // the cables-daplaya setup: material -> [ExplodeDividedMesh -> RenderGeometry(GeometryUnIndex(logo)), logo (Draw off)].
    // left: v1 (module added to MatCapMaterialNew's shader), explosion centre x moving with time;
    // right: _v2 (ShaderModifier) on BasicMaterial_v3, Distance growing with time (the current
    // logo sets its geometry at its first render, after RenderGeometry ran: nothing in frame 1)
    id: "compat-explode-divided-mesh",
    covers: ["Ops.Gl.ShaderEffects.ExplodeDividedMesh", "Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2", "Ops.Gl.Shader.MatCapMaterialNew", MATERIAL, "Ops.Gl.Meshes.CablesLogo", "Ops.Graphics.Meshes.CablesLogo", "Ops.Graphics.Geometry.GeometryUnIndex", "Ops.Gl.RenderGeometry"],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.05, 0.1);
      const seq = p.op("Ops.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const variants = [
        { logo: "Ops.Gl.Meshes.CablesLogo", explode: "Ops.Gl.ShaderEffects.ExplodeDividedMesh", io: ["render", "trigger"], values: { Distance: 40, Absolute: true, "add z": 0.01, Size: 0.64 }, anim: ["x", 0.4, -0.5] },
        { logo: "Ops.Graphics.Meshes.CablesLogo", explode: "Ops.Gl.ShaderEffects.ExplodeDividedMesh_v2", io: ["Render", "Next"], values: { Size: 0.5, "mul y": 2, x: 0.2, y: 0.2 }, anim: ["Distance", 8, 1] },
      ] as const;
      variants.forEach((v, i) => {
        const t = p.op(TRANSFORM, { posX: i ? 0.9 : -0.9, scale: 1.2 });
        // (the old BasicMaterial's shader has no attrVertIndex, so it cannot take this module)
        const m = i ? material(p, 1, 0.6, 0.2) : p.op("Ops.Gl.Shader.MatCapMaterialNew");
        if (!i) p.link(p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" }), "Texture", m, "MatCap");
        const ex = p.op(v.explode, v.values);
        const rg = p.op("Ops.Gl.RenderGeometry");
        const un = p.op("Ops.Graphics.Geometry.GeometryUnIndex");
        const logo = p.op(v.logo, { Draw: false });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render");
        p.link(m, "trigger", ex, v.io[0]).link(ex, v.io[1], rg, "render").link(m, "trigger", logo, "render");
        p.link(logo, "Geometry", un, "Geometry").link(un, "Result", rg, "Geometry");
        const mul = p.op("Ops.Math.Multiply", { number2: v.anim[1] });
        const sum = p.op("Ops.Math.Sum", { number2: v.anim[2] });
        p.link(timer, "Time", mul, "number1").link(mul, "result", sum, "number1").link(sum, "result", ex, v.anim[0]);
      });
      return p.json();
    },
  },
  // --- geomtex ---
  {
    // Cube_v2 geometry (width pulsing with the timer) -> GeometryToTexture_v3 (vertex positions,
    // RGBA32F) -> PointCloudFromTexture under PointMaterial_v6, turning; the position texture
    // itself is shown on a quad (top left), its "Total Vertices" sets the quad's width
    id: "geomtex-cube-positions",
    covers: ["Ops.Gl.Meshes.GeometryToTexture_v3", "Ops.Gl.Meshes.PointCloudFromTexture", CUBE, "Ops.Gl.Shader.PointMaterial_v6", "Ops.Gl.Shader.BasicMaterial", RECT, TRANSFORM],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p, 0.05, 0.06, 0.1), "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const cube = p.op(CUBE, { "Render Mesh": false, Height: 0.8, Length: 0.6 });
      p.link(geomtexLin(p, [timer, "Time"], 0.4, 0.4), "result", cube, "Width");
      const g2t = p.op("Ops.Gl.Meshes.GeometryToTexture_v3");
      p.link(seq, "trigger 0", cube, "Render").link(seq, "trigger 1", g2t, "Render").link(cube, "geometry", g2t, "Geometry");
      const t = p.op(TRANSFORM, { rotX: 25 });
      p.link(geomtexLin(p, [timer, "Time"], 30, 10), "result", t, "rotY");
      const m = p.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 14, r: 1, g: 0.8, b: 0.2 });
      const cloud = p.op("Ops.Gl.Meshes.PointCloudFromTexture");
      p.link(seq, "trigger 2", t, "render").link(t, "trigger", m, "render").link(m, "trigger", cloud, "render");
      p.link(g2t, "Texture", cloud, "Texture");
      // the texture on a quad
      const tq = p.op(TRANSFORM, { posX: -1.3, posY: 0.55, scale: 0.6 });
      const mq = p.op("Ops.Gl.Shader.BasicMaterial", { r: 1, g: 1, b: 1, a: 1 });
      const rq = p.op(RECT, { height: 1 });
      p.link(seq, "trigger 3", tq, "render").link(tq, "trigger", mq, "render").link(mq, "trigger", rq, "render");
      p.link(g2t, "Texture", mq, "texture").link(geomtexLin(p, [g2t, "Total Vertices"], 0.05, 0), "result", rq, "width");
      return p.json();
    },
  },
  {
    // A random sphere point cloud's geometry (PointCloudFromArray_v2, drawn out of view) into
    // GeometryToTexture_v3 with Random order + Rescale (left: "Num Points" grows with the timer,
    // so the order shows), and as TexCoords in a manual 16x16 RGBA16F texture drawn flat (XY,
    // Normalize) on the right, with the position texture as "Point Size" texture
    id: "geomtex-sphere-order-texcoords",
    covers: ["Ops.Gl.Meshes.GeometryToTexture_v3", "Ops.Gl.Meshes.PointCloudFromTexture", "Ops.Gl.Meshes.PointCloudFromArray_v2", "Ops.Array.PointArray.PointsSphereRandom", "Ops.Gl.Shader.PointMaterial_v6", TRANSFORM],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p, 0.08, 0.05, 0.05), "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const sphere = p.op("Ops.Array.PointArray.PointsSphereRandom", { "Amount of points": 150, "Random seed": 7, "Sphere size": 3 });
      const away = p.op(TRANSFORM, { posZ: 50 });
      const src = p.op("Ops.Gl.Meshes.PointCloudFromArray_v2", { Seed: 2 });
      p.link(seq, "trigger 0", away, "render").link(away, "trigger", src, "exe").link(sphere, "Array out", src, "Array");
      const g2t = p.op("Ops.Gl.Meshes.GeometryToTexture_v3", { Order: "Random", Resize: "Rescale", "New Size": 1.2 });
      p.link(seq, "trigger 1", g2t, "Render").link(src, "Geometry", g2t, "Geometry");
      const t = p.op(TRANSFORM, { posX: -0.8, rotX: 20 });
      p.link(geomtexLin(p, [timer, "Time"], 25, 0), "result", t, "rotY");
      const m = p.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 10, r: 0.3, g: 0.9, b: 1 });
      const cloud = p.op("Ops.Gl.Meshes.PointCloudFromTexture");
      p.link(seq, "trigger 2", t, "render").link(t, "trigger", m, "render").link(m, "trigger", cloud, "render");
      p.link(g2t, "Texture", cloud, "Texture");
      const num = p.op("Ops.Number.Integer");
      p.link(geomtexLin(p, [timer, "Time"], 60, 5), "result", num, "Integer").link(num, "Number out", cloud, "Num Points");
      // texture coordinates, flat
      const g2tc = p.op("Ops.Gl.Meshes.GeometryToTexture_v3", { Content: "TexCoords", Size: "Manual", "Tex Width": 16, "Pixel Format": "RGBA 16bit float", "Continously Update": false });
      p.link(seq, "trigger 3", g2tc, "Render").link(src, "Geometry", g2tc, "Geometry");
      const t2 = p.op(TRANSFORM, { posX: 0.9, scale: 0.7 });
      const m2 = p.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 6, r: 1, g: 0.5, b: 0.8 });
      const cloud2 = p.op("Ops.Gl.Meshes.PointCloudFromTexture", { Axis: "XY", Normalize: true });
      p.link(seq, "trigger 4", t2, "render").link(t2, "trigger", m2, "render").link(m2, "trigger", cloud2, "render");
      p.link(g2tc, "Texture", cloud2, "Texture").link(g2t, "Texture", cloud2, "Point Size");
      return p.json();
    },
  },
  {
    // GeometryToTexture_v3 contents: cube normals sorted by "Vertex Z" (left, Ignore Alpha 0 off),
    // and "Texture Color" (testcard corner colours at the cube's texture coordinates, nearest + clamp: a
    // vertex shader lookup of a mipmapped texture is LOD-dependent) used as positions
    // (middle, Normalize); a third writes the cube positions in "Vertex Y" order (vertex i goes to
    // texel sorted[i], so the first 12 texels are not the 12 lowest vertices) with a linear
    // filter and draws the first 12 points (right)
    id: "geomtex-normals-texcolor",
    covers: ["Ops.Gl.Meshes.GeometryToTexture_v3", "Ops.Gl.Meshes.PointCloudFromTexture", CUBE, "Ops.Gl.Texture_v3", "Ops.Gl.Shader.PointMaterial_v6", TRANSFORM],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p, 0.04, 0.08, 0.05), "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const rot = geomtexLin(p, [timer, "Time"], 40, 15);
      const cube = p.op(CUBE, { "Render Mesh": false });
      p.link(seq, "trigger 0", cube, "Render");
      const contents: [string, Record<string, any>, Record<string, any>, Record<string, number>, number[]][] = [
        ["Normals", { Order: "Vertex Z" }, { "Ignore Alpha 0": false }, { posX: -1.1, scale: 0.5 }, [1, 0.4, 0.3]],
        ["Texture Color", {}, { Normalize: true }, { posX: 0, scale: 0.6 }, [0.5, 1, 0.5]],
        ["Vertex Pos", { Order: "Vertex Y", filter: "linear" }, { "Num Points": 12 }, { posX: 1.1, scale: 1 }, [0.5, 0.6, 1]],
      ];
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png", Filter: "nearest", Wrap: "clamp to edge" });
      contents.forEach(([content, g2tValues, cloudValues, tr, [r, g, b]], i) => {
        const g2t = p.op("Ops.Gl.Meshes.GeometryToTexture_v3", { Content: content, ...g2tValues });
        p.link(seq, `trigger ${1 + i * 2}`, g2t, "Render").link(cube, "geometry", g2t, "Geometry");
        if (content == "Texture Color") p.link(tex, "Texture", g2t, "Color Texture");
        const t = p.op(TRANSFORM, { rotX: 30, ...tr });
        const m = p.op("Ops.Gl.Shader.PointMaterial_v6", { PointSize: 12, r, g, b });
        const cloud = p.op("Ops.Gl.Meshes.PointCloudFromTexture", cloudValues);
        p.link(seq, `trigger ${2 + i * 2}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", cloud, "render");
        p.link(rot, "result", t, "rotY").link(g2t, "Texture", cloud, "Texture");
      });
      return p.json();
    },
  },
  // --- gltf ---
  {
    // GltfScene_v4 with defaults (Center XYZ, Rescale 2.5 -> 1.6 here) under LambertMaterial_v2:
    // the node hierarchy (Root -> Box, Pyramid -> Tip; Lonely, Cam), given normals (Box, the
    // unindexed Strip) and calculated flat ones (Pyramid). "Anim Time" with the timeline synced and
    // no animations is time % -1 (the fractional seconds): it moves the small white cube.
    id: "gltf-scene",
    covers: ["Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.Phong.LambertMaterial_v2", TRANSFORM, CUBE],
    frames: [1, 30, 45, 60],
    patch: () => {
      const p = new PatchBuilder();
      const { seq, timer } = gltfStage(p);
      const t = p.op(TRANSFORM, { rotX: 20 });
      gltfTimer(p, timer, 40, t, "rotY");
      const mat = p.op("Ops.Gl.Phong.LambertMaterial_v2", { "Diffuse R": 1, "Diffuse G": 0.75, "Diffuse B": 0.4 });
      const scene = p.op("Ops.Gl.GLTF.GltfScene_v4", { "glb File": GLTF_FILE, "Rescale Size": 1.6, "Sync to timeline": true });
      p.link(seq, "trigger 0", t, "render").link(t, "trigger", mat, "Execute").link(mat, "next", scene, "Render");
      gltfMarker(p, seq, 1, scene, "Anim Time", "posX", 1.5, -0.75, { posY: -0.75 });
      return p.json();
    },
  },
  {
    // Options: Center XZ (the bounds' minimum y at 0), no rescale, Calc Normals "Force Smooth"
    // (smooth over the pyramid's 5 shared vertices), Vertices Format XZ-Y. "Render Before" draws a cube in the
    // scene's centered space (1 above its origin) before the nodes.
    id: "gltf-scene-options",
    covers: ["Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.Phong.LambertMaterial_v2", TRANSFORM, CUBE],
    frames: [1, 40, 80],
    patch: () => {
      const p = new PatchBuilder();
      const { seq, timer } = gltfStage(p);
      const t = p.op(TRANSFORM, { posY: -0.6, rotX: 15, scale: 0.5 });
      gltfTimer(p, timer, 30, t, "rotY");
      const mat = p.op("Ops.Gl.Phong.LambertMaterial_v2", { "Diffuse R": 0.5, "Diffuse G": 0.9, "Diffuse B": 1 });
      const scene = p.op("Ops.Gl.GLTF.GltfScene_v4", { "glb File": GLTF_FILE, Center: "XZ", Rescale: false, "Calc Normals": "Force Smooth", "Vertices Format": "XZ-Y" });
      p.link(seq, "trigger 0", t, "render").link(t, "trigger", mat, "Execute").link(mat, "next", scene, "Render");
      const before = p.op(MATERIAL, { r: 1, g: 0.2, b: 0.6, a: 1 });
      const cube = p.op(CUBE, { Width: 0.3, Height: 0.3, Length: 0.3 });
      const bt = p.op(TRANSFORM, { posX: -0.6, posY: 1 });
      p.link(scene, "Render Before", bt, "render").link(bt, "trigger", before, "render").link(before, "trigger", cube, "Render");
      return p.json();
    },
  },
  {
    // GltfNode_v2 under a hidden scene (Draw off): "Pyramid" with Transformation (its matrix is
    // applied twice, as in cables) and without its child; "Box" without Transformation but with
    // its children; the Box geometry output drawn by RenderGeometry; "Found" scales two cubes (a
    // missing node: 0, invisible; Box: 1).
    id: "gltf-node",
    covers: ["Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.GLTF.GltfNode_v2", "Ops.Gl.RenderGeometry", MATERIAL, TRANSFORM, CUBE],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const { seq, timer } = gltfStage(p);
      const t = p.op(TRANSFORM, { rotX: 25 });
      gltfTimer(p, timer, 35, t, "rotY");
      const scene = p.op("Ops.Gl.GLTF.GltfScene_v4", { "glb File": GLTF_FILE, Draw: false, "Rescale Size": 1.4 });
      p.link(seq, "trigger 0", t, "render").link(t, "trigger", scene, "Render");
      const s2 = p.op("Ops.Trigger.Sequence");
      p.link(scene, "Next", s2, "exe");
      const nodes: [string, Record<string, any>, number[]][] = [
        ["Pyramid", { "Draw Childs": false }, [0.3, 0.5, 1]],
        ["Box", { Transformation: false }, [1, 0.6, 0.2]],
        ["Nope", {}, [1, 1, 1]],
      ];
      const ids = nodes.map(([name, values, c], i) => {
        const m = p.op(MATERIAL, { r: c[0], g: c[1], b: c[2], a: 1 });
        const n = p.op("Ops.Gl.GLTF.GltfNode_v2", { "Node Name": name, ...values });
        p.link(s2, `trigger ${i}`, m, "render").link(m, "trigger", n, "Render");
        return n;
      });
      // the Box geometry, drawn again 0.9 below
      const gm = p.op(MATERIAL, { r: 0.2, g: 1, b: 0.4, a: 1 });
      const gt = p.op(TRANSFORM, { posY: -0.9 });
      const rg = p.op("Ops.Gl.RenderGeometry");
      p.link(ids[1], "Next", gt, "render").link(gt, "trigger", gm, "render").link(gm, "trigger", rg, "render").link(ids[1], "Geometry", rg, "Geometry");
      // Found -> scale of a cube (Nope: 0, Box: 1)
      for (const [i, x] of [[2, -1.3], [1, 1.3]]) {
        const ft = p.op(TRANSFORM, { posX: x, posY: 0.7 });
        const fm = p.op(MATERIAL, { r: 1, g: 1, b: 1, a: 1 });
        const fc = p.op(CUBE, { Width: 0.25, Height: 0.25, Length: 0.25 });
        p.link(seq, `trigger ${i + 1}`, ft, "render").link(ft, "trigger", fm, "render").link(fm, "trigger", fc, "Render").link(ids[i], "Found", ft, "scale");
      }
      return p.json();
    },
  },
  {
    // The glTF camera node "Cam" as view (frame 1 still uses the matrix from loading, without the
    // rescale), Center None, and the hidden `data` port hiding the "Lonely" node. The timer moves
    // the whole scene, camera included: from frame 2 on the image stays the same.
    id: "gltf-camera",
    covers: ["Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.Phong.LambertMaterial_v2", TRANSFORM],
    frames: [1, 2, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const { seq, timer } = gltfStage(p);
      const t = p.op(TRANSFORM, {});
      gltfTimer(p, timer, 0.3, t, "posX");
      const mat = p.op("Ops.Gl.Phong.LambertMaterial_v2", { "Diffuse R": 0.9, "Diffuse G": 0.9, "Diffuse B": 0.5 });
      const scene = p.op("Ops.Gl.GLTF.GltfScene_v4", { "glb File": GLTF_FILE, Camera: "Cam", Center: "None", data: JSON.stringify({ hiddenNodes: { Lonely: true } }) });
      p.link(seq, "trigger 0", t, "render").link(t, "trigger", mat, "Execute").link(mat, "next", scene, "Render");
      return p.json();
    },
  },
  {
    // A file that is not a .glb (parseGltf finds no "glTF" magic): the error cube with the current
    // shader; "Next" still runs.
    id: "gltf-scene-error",
    covers: ["Ops.Gl.GLTF.GltfScene_v4", MATERIAL, TRANSFORM, CUBE],
    frames: [1, 30],
    patch: () => {
      const p = new PatchBuilder();
      const { seq, timer } = gltfStage(p);
      const t = p.op(TRANSFORM, { scale: 0.4, rotX: 30 });
      gltfTimer(p, timer, 40, t, "rotY");
      const mat = p.op(MATERIAL, { r: 1, g: 0.3, b: 0.3, a: 1 });
      const scene = p.op("Ops.Gl.GLTF.GltfScene_v4", { "glb File": "photo.jpg" });
      p.link(seq, "trigger 0", t, "render").link(t, "trigger", mat, "render").link(mat, "trigger", scene, "Render");
      const nt = p.op(TRANSFORM, { posX: 3 });
      const nc = p.op(CUBE, {});
      p.link(scene, "Next", nt, "render").link(nt, "trigger", nc, "Render");
      return p.json();
    },
  },
  {
    // "Use Material Properties" (v4): the glTF base colour / metallic / roughness factors on the current
    // shader's uniforms for each mesh, then restored. Left under a PbrMaterial (Box "orange": metallic 0 is
    // no override and sets 0, roughness 0.8; Pyramid "blue": both factors absent = 1; the Strip has no
    // material and keeps the op's colour), right under LambertMaterial_v2 with GltfSetMaterial giving
    // material "blue" the shader of a second PbrMaterial (rendered first, drawing a small sphere).
    id: "gltf-material-properties",
    covers: ["Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.GLTF.GltfSetMaterial", "Ops.Gl.Pbr.PbrMaterial", "Ops.Gl.Phong.LambertMaterial_v2", "Ops.Graphics.Meshes.Sphere_v2", TRANSFORM],
    frames: [1, 60],
    patch: () => {
      const p = new PatchBuilder();
      const { seq, timer } = gltfStage(p);
      const t = p.op(TRANSFORM, { posX: -1, rotX: 20, scale: 0.8 });
      gltfTimer(p, timer, 40, t, "rotY");
      const pbr = p.op("Ops.Gl.Pbr.PbrMaterial", { R: 0.9, G: 0.9, B: 0.9, Roughness: 0.3, Metalness: 0.5 });
      const scene = p.op("Ops.Gl.GLTF.GltfScene_v4", { "glb File": GLTF_FILE, "Rescale Size": 1.6, "Use Material Properties": true });
      p.link(seq, "trigger 0", t, "render").link(t, "trigger", pbr, "render").link(pbr, "Next", scene, "Render");
      // the shader for "blue", rendered once per frame before the right scene
      const pt = p.op(TRANSFORM, { posX: 0, posY: -0.8, scale: 0.4 });
      const pbr2 = p.op("Ops.Gl.Pbr.PbrMaterial", { R: 0.6, G: 0.1, B: 0.8, Roughness: 0.2, Metalness: 0.9 });
      const sph = p.op("Ops.Graphics.Meshes.Sphere_v2", { radius: 0.3 });
      p.link(seq, "trigger 1", pt, "render").link(pt, "trigger", pbr2, "render").link(pbr2, "Next", sph, "render");
      const t2 = p.op(TRANSFORM, { posX: 1.1, rotX: 20, scale: 0.8 });
      gltfTimer(p, timer, -30, t2, "rotY");
      const lam = p.op("Ops.Gl.Phong.LambertMaterial_v2", { "Diffuse R": 1, "Diffuse G": 1, "Diffuse B": 1 });
      const setMat = p.op("Ops.Gl.GLTF.GltfSetMaterial", { "Material Name": "blue" });
      p.link(pbr2, "Shader", setMat, "Shader");
      const scene2 = p.op("Ops.Gl.GLTF.GltfScene_v4", { "glb File": GLTF_FILE, "Rescale Size": 1.6, "Use Material Properties": true });
      p.link(setMat, "Material", scene2, "Materials");
      p.link(seq, "trigger 2", t2, "render").link(t2, "trigger", lam, "Execute").link(lam, "next", scene2, "Render");
      return p.json();
    },
  },
  {
    // GltfGeometry under a scene that does not draw (Draw off): mesh "Box" (exact), the first mesh
    // starting with "Py", "Strip" via "contains" "tri", and a missing submesh 1 of "Box" (nothing drawn),
    // each drawn by RenderGeometry_v2 with its own BasicMaterial.
    id: "gltf-geometry",
    covers: ["Ops.Gl.GLTF.GltfGeometry", "Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.RenderGeometry_v2", MATERIAL, TRANSFORM, "Ops.Trigger.Sequence"],
    frames: [1, 30],
    patch: () => {
      const p = new PatchBuilder();
      const { seq, timer } = gltfStage(p);
      const scene = p.op("Ops.Gl.GLTF.GltfScene_v4", { "glb File": GLTF_FILE, Draw: false, Rescale: false, Center: "None" });
      p.link(seq, "trigger 0", scene, "Render");
      const inner = p.op("Ops.Trigger.Sequence");
      p.link(scene, "Next", inner, "exe");
      const geoms: [Record<string, any>, number, number[]][] = [
        [{ Name: "Box" }, -1.3, [1, 0.5, 0.2]],
        [{ Name: "Py", "Name Match": "starts with" }, 0, [0.3, 0.6, 1]],
        [{ Name: "tri", "Name Match": "contains" }, 1.2, [0.4, 1, 0.4]],
        [{ Name: "Box", Submesh: 1 }, 0, [1, 1, 1]],
      ];
      geoms.forEach(([values, x, [r, g, b]], i) => {
        const gg = p.op("Ops.Gl.GLTF.GltfGeometry", values);
        const t = p.op(TRANSFORM, { posX: x, posY: i == 3 ? -1 : 0, rotX: 25, scale: 0.8 });
        gltfTimer(p, timer, 30 + i * 10, t, "rotY");
        const m = material(p, r, g, b);
        const rg = p.op("Ops.Gl.RenderGeometry_v2");
        p.link(inner, `trigger ${i}`, gg, "Update").link(gg, "Next", t, "render").link(t, "trigger", m, "render").link(m, "trigger", rg, "render");
        p.link(gg, "Geometry", rg, "Geometry");
      });
      return p.json();
    },
  },
  {
    // GltfTexture (v1) under a scene that does not draw: "checker" (nearest, Wrap changed to "repeat",
    // drawn with 2x texture repeat), "stripes" with Flip and Pre Multiplied Alpha (linear; its lowest
    // stripe has alpha 128), and a missing name (the empty texture). The browser decodes the image
    // asynchronously after the first trigger, so frame 1 is not compared.
    id: "gltf-texture",
    covers: ["Ops.Gl.GLTF.GltfTexture", "Ops.Gl.GLTF.GltfScene_v4", MATERIAL, RECT, TRANSFORM, "Ops.Trigger.Sequence"],
    frames: [30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const { seq } = gltfStage(p);
      const scene = p.op("Ops.Gl.GLTF.GltfScene_v4", { "glb File": "gltf-textured.glb", Draw: false });
      p.link(seq, "trigger 0", scene, "Render");
      const inner = p.op("Ops.Trigger.Sequence");
      p.link(scene, "Next", inner, "exe");
      const texs: [Record<string, any>, Record<string, any>, number][] = [
        [{ Name: "checker", Filter: "nearest", Wrap: "repeat" }, { diffuseRepeatX: 2, diffuseRepeatY: 2 }, -1.3],
        [{ Name: "stripes", Filter: "linear", Flip: true, "Pre Multiplied Alpha": true }, {}, 0],
        [{ Name: "missing" }, {}, 1.3],
      ];
      texs.forEach(([values, matValues, x], i) => {
        const gt = p.op("Ops.Gl.GLTF.GltfTexture", values);
        p.link(inner, `trigger ${i}`, gt, "Render");
        const t = p.op(TRANSFORM, { posX: x });
        const m = p.op(MATERIAL, { r: 1, g: 1, b: 1, a: 1, ...matValues });
        const r = p.op(RECT, { width: 1.1, height: 1.1 });
        p.link(inner, `trigger ${3 + i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(gt, "Texture", m, "texture");
      });
      return p.json();
    },
  },
  {
    // GltfScene_v5 with its materials bound to the current shader (materialPropUniforms): the textured
    // glTF under BasicMaterial_v3 with a texture linked (texDiffuse replaced by the material's image),
    // under PbrMaterial_v3 (albedo map, factors; the default light) and under LambertMaterial_v2, which
    // has no materialPropUniforms (plain colour). Frames after the textures loaded.
    id: "gltf-v5-materials",
    covers: ["Ops.Gl.GLTF.GltfScene_v5", "Ops.Gl.Pbr.PbrMaterial_v3", "Ops.Gl.Phong.LambertMaterial_v2", MATERIAL, TRANSFORM, "Ops.Gl.Texture_v3"],
    frames: [30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const { seq, timer } = gltfStage(p);
      const mk = (y: number, rotSign: number) => {
        const t = p.op(TRANSFORM, { posY: y, rotX: 20, scale: 0.4 });
        gltfTimer(p, timer, 30 * rotSign, t, "rotY");
        return t;
      };
      const scene = () => p.op("Ops.Gl.GLTF.GltfScene_v5", { "glb File": "gltf-textured.glb", "Rescale Size": 3 });
      // top: BasicMaterial_v3 with a texture linked, colorized (factor x image)
      const t0 = mk(0.75, 1);
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      const basic = p.op(MATERIAL, { r: 1, g: 1, b: 1, a: 1, colorizeTexture: true });
      const s0 = scene();
      p.link(tex, "Texture", basic, "texture");
      p.link(seq, "trigger 0", t0, "render").link(t0, "trigger", basic, "render").link(basic, "trigger", s0, "Render");
      // middle: PbrMaterial_v3
      const t1 = mk(0, -1);
      const pbr = p.op("Ops.Gl.Pbr.PbrMaterial_v3");
      const s1 = scene();
      p.link(seq, "trigger 1", t1, "render").link(t1, "trigger", pbr, "render").link(pbr, "Next", s1, "Render");
      // bottom: LambertMaterial_v2
      const t2 = mk(-0.75, 1);
      const lam = p.op("Ops.Gl.Phong.LambertMaterial_v2", { "Diffuse R": 1, "Diffuse G": 1, "Diffuse B": 1 });
      const s2 = scene();
      p.link(seq, "trigger 2", t2, "render").link(t2, "trigger", lam, "Execute").link(lam, "next", s2, "Render");
      return p.json();
    },
  },
  {
    // GltfTexture_v2 under a GltfScene_v5 that does not draw: the scene's loaded images "checker"
    // and "stripes" (the scene's nearest filter, unflipped) and a missing name (the empty texture), each
    // on a rect with BasicMaterial_v3.
    id: "gltf-texture-v2",
    covers: ["Ops.Gl.GLTF.GltfTexture_v2", "Ops.Gl.GLTF.GltfScene_v5", MATERIAL, RECT, TRANSFORM, "Ops.Trigger.Sequence"],
    frames: [30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const { seq } = gltfStage(p);
      const scene = p.op("Ops.Gl.GLTF.GltfScene_v5", { "glb File": "gltf-textured.glb", Draw: false });
      p.link(seq, "trigger 0", scene, "Render");
      const inner = p.op("Ops.Trigger.Sequence");
      p.link(scene, "Next", inner, "exe");
      ["checker", "stripes", "missing"].forEach((name, i) => {
        const gt = p.op("Ops.Gl.GLTF.GltfTexture_v2", { Name: name });
        p.link(inner, `trigger ${i}`, gt, "Render");
        const t = p.op(TRANSFORM, { posX: (i - 1) * 1.3 });
        const m = p.op(MATERIAL, { r: 1, g: 1, b: 1, a: 1 });
        const r = p.op(RECT, { width: 1.1, height: 1.1 });
        p.link(inner, `trigger ${3 + i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(gt, "Texture", m, "texture");
      });
      return p.json();
    },
  },
  {
    // GltfScene_v5 with EXT_mesh_gpu_instancing (gltf-instanced.glb): a ring of 10 boxes (translation,
    // unnormalized rotation, scale), a column of 4 quads (translation only) and the ring's box drawn once
    // more without instances. Left under PbrMaterial_v3 (the material binds to the instancer's shader
    // copy), right with "Use GPU Instancing" off under LambertMaterial_v2 (one of each; the bounds, and
    // with them "Rescale", cover the instances only when instancing is on).
    id: "gltf-v5-instancing",
    covers: ["Ops.Gl.GLTF.GltfScene_v5", "Ops.Gl.Pbr.PbrMaterial_v3", "Ops.Gl.Phong.LambertMaterial_v2", TRANSFORM],
    frames: [1, 60],
    patch: () => {
      const p = new PatchBuilder();
      const { seq, timer } = gltfStage(p);
      const t0 = p.op(TRANSFORM, { posX: -0.8, rotX: 25 });
      gltfTimer(p, timer, 30, t0, "rotY");
      const pbr = p.op("Ops.Gl.Pbr.PbrMaterial_v3");
      const s0 = p.op("Ops.Gl.GLTF.GltfScene_v5", { "glb File": "gltf-instanced.glb", "Rescale Size": 1.1 });
      p.link(seq, "trigger 0", t0, "render").link(t0, "trigger", pbr, "render").link(pbr, "Next", s0, "Render");
      const t1 = p.op(TRANSFORM, { posX: 1.2, rotX: 25 });
      gltfTimer(p, timer, -30, t1, "rotY");
      const lam = p.op("Ops.Gl.Phong.LambertMaterial_v2", { "Diffuse R": 1, "Diffuse G": 1, "Diffuse B": 1 });
      const s1 = p.op("Ops.Gl.GLTF.GltfScene_v5", { "glb File": "gltf-instanced.glb", "Rescale Size": 0.9, "Use GPU Instancing": false });
      p.link(seq, "trigger 1", t1, "render").link(t1, "trigger", lam, "Execute").link(lam, "next", s1, "Render");
      return p.json();
    },
  },
  {
    // GltfScene_v5's node orders (the hidden data port, { nodeOrders: { name: order } }): three
    // coplanar overlapping child quads (gltf-ordered.glb), the last drawn covers the others. Left
    // without data (file order Red, Green, Blue: blue on top), right with Blue 0, Red 1, Green 2
    // (green on top), under BasicMaterial_v3.
    id: "gltf-v5-node-order",
    covers: ["Ops.Gl.GLTF.GltfScene_v5", MATERIAL, TRANSFORM],
    frames: [1, 30],
    patch: () => {
      const p = new PatchBuilder();
      const { seq } = gltfStage(p);
      [[-1, ""], [1, JSON.stringify({ nodeOrders: { Blue: 0, Red: 1, Green: 2 } })]].forEach(([x, data], i) => {
        const t = p.op(TRANSFORM, { posX: x as number });
        const m = p.op(MATERIAL, { r: 1, g: 1, b: 1, a: 1 });
        const sc = p.op("Ops.Gl.GLTF.GltfScene_v5", { "glb File": "gltf-ordered.glb", "Rescale Size": 1.6, data });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", sc, "Render");
      });
      return p.json();
    },
  },
  {
    // glTF node animations (gltf-animated.glb), synced to the timeline: "Spinner" rotation (LINEAR,
    // slerp), "Mover" translation (STEP), "Pulse" scale (CUBICSPLINE from 0.5 s; cables puts the first
    // in-tangent at 0). Top: GltfScene_v4 without an animation name (the tracks loaded last play: the
    // Spinner moves by "Alt"; Loop over "Main"'s 2 s). Bottom: GltfScene_v5 with Animation "Alt" (only
    // the Spinner's translation changes; Loop over 3 s). Both under PbrMaterial_v3 (glTF colours).
    id: "gltf-animation",
    covers: ["Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.GLTF.GltfScene_v5", "Ops.Gl.Pbr.PbrMaterial_v3", TRANSFORM],
    frames: [1, 45, 100, 170],
    patch: () => {
      const p = new PatchBuilder();
      const { seq } = gltfStage(p);
      [["Ops.Gl.GLTF.GltfScene_v4", 0.45, { "Use Material Properties": true }], ["Ops.Gl.GLTF.GltfScene_v5", -0.75, { Animation: "Alt" }]].forEach(([op, y, values], i) => {
        const t = p.op(TRANSFORM, { posY: y as number, rotX: 15, scale: 0.5 });
        const m = p.op("Ops.Gl.Pbr.PbrMaterial_v3");
        const sc = p.op(op as string, { "glb File": "gltf-animated.glb", Rescale: false, Center: "None", "Sync to timeline": true, ...(values as object) });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "Next", sc, "Render");
      });
      return p.json();
    },
  },
  {
    // glTF morph targets (gltf-morph.glb): a plane with a bulge target (with normals) and a shear target,
    // weights animated (LINEAR) on the node "Morph", synced to the timeline. Left GltfScene_v4, right
    // GltfScene_v5, both with the node "Static" (same mesh, no weights) hidden through the data port: v5's
    // shader needs weights, and v4 in the browser draws nothing for it (not understood yet, see README).
    // Under PbrMaterial_v3, seen from below so the bulge shows in the outline.
    id: "gltf-morph-targets",
    covers: ["Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.GLTF.GltfScene_v5", "Ops.Gl.Pbr.PbrMaterial_v3", TRANSFORM],
    frames: [1, 45, 90, 135, 170],
    patch: () => {
      const p = new PatchBuilder();
      const { seq } = gltfStage(p);
      const rows: [string, number, Record<string, unknown>][] = [
        ["Ops.Gl.GLTF.GltfScene_v4", -0.75, { "Use Material Properties": true, data: JSON.stringify({ hiddenNodes: { Static: true } }) }],
        ["Ops.Gl.GLTF.GltfScene_v5", 1.25, { data: JSON.stringify({ hiddenNodes: { Static: true } }) }],
      ];
      rows.forEach(([op, x, values], i) => {
        const t = p.op(TRANSFORM, { posX: x, posY: 0.45, rotX: -35, rotY: 20, scale: 0.55 });
        const m = p.op("Ops.Gl.Pbr.PbrMaterial_v3");
        const sc = p.op(op, { "glb File": "gltf-morph.glb", Rescale: false, Center: "None", "Sync to timeline": true, ...values });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "Next", sc, "Render");
      });
      return p.json();
    },
  },
  {
    // Skins (GltfSkin): gltf-skin.glb (tools/gltf-skin-asset.ts), a square tube on two joints "Root" / "Bend"
    // with animation "Swing" (rotations, LINEAR) synced to the timeline: bone matrices (joint absMat *
    // inverse bind matrix) as a mat4[] uniform, JOINTS_0 as UNSIGNED_BYTE. Left GltfScene_v4, right
    // GltfScene_v5, each under PbrMaterial_v3 and a Transform (the joints carry it, the skinned mesh draws
    // with an identity model matrix).
    id: "gltf-skin",
    covers: ["Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.GLTF.GltfScene_v5", "Ops.Gl.Pbr.PbrMaterial_v3", TRANSFORM],
    frames: [1, 30, 60, 100, 150],
    patch: () => {
      const p = new PatchBuilder();
      const { seq } = gltfStage(p);
      ["Ops.Gl.GLTF.GltfScene_v4", "Ops.Gl.GLTF.GltfScene_v5"].forEach((op, i) => {
        const t = p.op(TRANSFORM, { posX: i ? 0.8 : -0.8, posY: -0.9, rotY: 25, scale: 0.8 });
        const m = p.op("Ops.Gl.Pbr.PbrMaterial_v3");
        const sc = p.op(op, { "glb File": "gltf-skin.glb", Rescale: false, Center: "None", "Sync to timeline": true });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "Next", sc, "Render");
      });
      return p.json();
    },
  },
  // --- pbr ---
  {
    // PbrMaterial (v1) without lights or environment: the default point light at the camera
    // (intensity 120, radius 60). A row of spheres from rough dielectric to smooth metal and a cube with
    // the "None" tonemapping, Exposure 2 and the opaque alpha mode, spinning.
    id: "pbr-default-light",
    covers: ["Ops.Gl.Pbr.PbrMaterial", "Ops.Graphics.Meshes.Sphere_v2", CUBE, TRANSFORM, "Ops.Trigger.Sequence", "Ops.Anim.Timer_v2"],
    frames: [1, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.05, 0.07);
      const timer = p.op("Ops.Anim.Timer_v2");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const spheres: [number, number, number[]][] = [[1, 0, [0.9, 0.2, 0.15]], [0.5, 0.5, [0.2, 0.8, 0.3]], [0.15, 1, [1, 0.8, 0.4]]];
      spheres.forEach(([rough, metal, [R, G, B]], i) => {
        const t = p.op(TRANSFORM, { posX: -1.2 + i * 0.9, posY: 0.35 });
        const m = p.op("Ops.Gl.Pbr.PbrMaterial", { R, G, B, Roughness: rough, Metalness: metal });
        const sph = p.op("Ops.Graphics.Meshes.Sphere_v2", { radius: 0.38 });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "Next", sph, "render");
      });
      const t = p.op(TRANSFORM, { posX: 1.3, posY: -0.1, rotX: 30, scale: 0.4 });
      materialsTimer(p, timer, 40, t, "rotY");
      const m = p.op("Ops.Gl.Pbr.PbrMaterial", { R: 0.3, G: 0.5, B: 1, Roughness: 0.3, Metalness: 0.2, "Alpha Mode": "Opaque", Tonemapping: "None", Exposure: 2 });
      const cube = p.op(CUBE);
      p.link(seq, "trigger 3", t, "render").link(t, "trigger", m, "render").link(m, "Next", cube, "Render");
      return p.json();
    },
  },
  {
    // PbrEnvironmentLight from the RGBE test environment (Texture_v3, mipmap filter): BRDF LUT,
    // 64px irradiance and 128px pre-filtered cubemaps, captured once. Under it PbrMaterial_v2 spheres
    // from smooth metal to rough plastic, a v1 sphere and a v3 sphere with emission; the env light's
    // Intensity is 1.3 and its cubemap outputs show on the bottom row (LUT on a rect).
    id: "pbr-environment",
    covers: ["Ops.Gl.Pbr.PbrEnvironmentLight", "Ops.Gl.Pbr.PbrMaterial", "Ops.Gl.Pbr.PbrMaterial_v2", "Ops.Gl.Pbr.PbrMaterial_v3", "Ops.Gl.Texture_v3", "Ops.Graphics.Meshes.Sphere_v2", RECT, MATERIAL, TRANSFORM, "Ops.Trigger.Sequence"],
    frames: [1, 30],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.12);
      const timer = p.op("Ops.Anim.Timer_v2");
      const env = p.op("Ops.Gl.Texture_v3", { File: "env.rgbe.png", Filter: "mipmap" });
      const light = p.op("Ops.Gl.Pbr.PbrEnvironmentLight", { Intensity: 1.3 });
      p.link(env, "Texture", light, "RGBE Environment map");
      const spin = p.op(TRANSFORM, { rotX: 15 });
      materialsTimer(p, timer, 30, spin, "rotY");
      p.link(clear, "trigger", spin, "render").link(spin, "trigger", light, "render");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(light, "next", seq, "exe");
      const balls: [string, Record<string, any>, number, number][] = [
        ["Ops.Gl.Pbr.PbrMaterial_v2", { R: 1, G: 0.85, B: 0.6, Roughness: 0.05, Metalness: 1 }, -1.4, 0.45],
        ["Ops.Gl.Pbr.PbrMaterial_v2", { R: 0.9, G: 0.9, B: 0.9, Roughness: 0.4, Metalness: 1 }, -0.5, 0.45],
        ["Ops.Gl.Pbr.PbrMaterial_v2", { R: 0.8, G: 0.2, B: 0.2, Roughness: 0.85, Metalness: 0 }, 0.4, 0.45],
        ["Ops.Gl.Pbr.PbrMaterial", { R: 0.2, G: 0.5, B: 0.9, Roughness: 0.25, Metalness: 0 }, 1.3, 0.45],
        ["Ops.Gl.Pbr.PbrMaterial_v3", { R: 0.3, G: 0.3, B: 0.3, Roughness: 0.6, Metalness: 0.5, "Emissive R": 0.2, "Emissive G": 0.6, "Emissive B": 0.1, "Use Clear Coat": true }, 0, -0.45],
      ];
      balls.forEach(([op, values, x, y], i) => {
        const t = p.op(TRANSFORM, { posX: x, posY: y });
        const m = p.op(op, values);
        const sph = p.op("Ops.Graphics.Meshes.Sphere_v2", { radius: 0.4 });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "Next", sph, "render");
      });
      const lutT = p.op(TRANSFORM, { posX: -1.3, posY: -0.6, scale: 0.5 });
      const lutM = p.op(MATERIAL, { r: 1, g: 1, b: 1, a: 1 });
      const rect = p.op(RECT);
      p.link(clear, "trigger", lutT, "render").link(lutT, "trigger", lutM, "render").link(lutM, "trigger", rect, "render");
      p.link(light, "IBL LUT", lutM, "texture");
      return p.json();
    },
  },
  {
    // PbrMaterial_v3 lit by scene lights instead of the default one: a point light swinging left and
    // right and a blue directional light, over a rough backdrop and metal/plastic spheres; the shader is
    // rebuilt for the two-light stack. Alpha mode Masked with A 1, Photographic and HejiDawson tonemapping.
    id: "pbr-lights",
    covers: ["Ops.Gl.Pbr.PbrMaterial_v3", "Ops.Gl.Phong.PointLight_v5", "Ops.Gl.Phong.DirectionalLight_v5", "Ops.Graphics.Meshes.Sphere_v2", RECT, TRANSFORM, "Ops.Math.Sine"],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.03, 0.03, 0.04);
      const timer = p.op("Ops.Anim.Timer_v2");
      const point = p.op("Ops.Gl.Phong.PointLight_v5", { R: 1, G: 0.7, B: 0.4, Y: 0.6, Z: 1.2, Radius: 5, Intensity: 6 });
      lightsSine(p, timer, 1.3, 2, point, "X");
      const dir = p.op("Ops.Gl.Phong.DirectionalLight_v5", { X: -1, Y: 0.5, Z: 1, R: 0.3, G: 0.4, B: 1, Intensity: 2 });
      p.link(clear, "trigger", point, "Trigger In").link(point, "Trigger Out", dir, "Trigger In");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(dir, "Trigger Out", seq, "exe");
      const objs: [Record<string, number>, Record<string, any>, string, Record<string, any>][] = [
        [{ posZ: -0.6, scale: 4 }, { R: 0.7, G: 0.7, B: 0.7, Roughness: 0.9 }, RECT, {}],
        [{ posX: -0.9 }, { R: 1, G: 1, B: 1, Roughness: 0.2, Metalness: 1, Tonemapping: "Photographic" }, "Ops.Graphics.Meshes.Sphere_v2", { radius: 0.45 }],
        [{ posX: 0.2 }, { R: 0.9, G: 0.3, B: 0.5, Roughness: 0.4, "Alpha Mode": "Masked" }, "Ops.Graphics.Meshes.Sphere_v2", { radius: 0.45 }],
        [{ posX: 1.2 }, { R: 0.4, G: 0.9, B: 0.4, Roughness: 0.6, Metalness: 0.3, Tonemapping: "HejiDawson" }, "Ops.Graphics.Meshes.Sphere_v2", { radius: 0.4 }],
      ];
      objs.forEach(([tr, values, mesh, meshValues], i) => {
        const t = p.op(TRANSFORM, tr);
        const m = p.op("Ops.Gl.Pbr.PbrMaterial_v3", values);
        const g = p.op(mesh, meshValues);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "Next", g, "render");
      });
      return p.json();
    },
  },
  // --- lights ---
  {
    // PointLight_v5 (orange-red, under a Transform posY -0.2) swinging left/right over a Phong
    // backdrop, a Phong cube and a LambertMaterial_v2 cube; a yellow marker sits at its World Position
    id: "lights-point",
    covers: ["Ops.Gl.Phong.PointLight_v5", "Ops.Gl.Phong.PhongMaterial_v7", "Ops.Gl.Phong.LambertMaterial_v2", CUBE, RECT, TRANSFORM, "Ops.Math.Sine"],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.05, 0.08);
      const timer = p.op("Ops.Anim.Timer_v2");
      const t = p.op(TRANSFORM, { posY: -0.2 });
      const light = p.op("Ops.Gl.Phong.PointLight_v5", { R: 1, G: 0.45, B: 0.2, Y: 0.5, Z: 0.9, Radius: 4, Intensity: 1.5 });
      const top = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", top, "exe").link(top, "trigger 0", t, "render").link(t, "trigger", light, "Trigger In");
      lightsSine(p, timer, 1.2, 2, light, "X");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(light, "Trigger Out", seq, "exe");
      lightsObjects(p, seq, [
        [{ posZ: -0.6, scale: 4 }, LIGHTS_PHONG, { R: 0.9, G: 0.9, B: 0.9 }, RECT],
        [{ posX: -0.6, rotX: 30, rotY: 40, scale: 0.5 }, LIGHTS_PHONG, { R: 1, G: 1, B: 1, Shininess: 30, "Specular Amount": 1 }, CUBE],
        [{ posX: 0.6, rotX: 30, rotY: -40, scale: 0.5 }, LIGHTS_LAMBERT, { "Diffuse R": 1, "Diffuse G": 1, "Diffuse B": 1 }, CUBE],
      ]);
      lightsMarker(p, top, light, [1, 1, 0]);
      return p.json();
    },
  },
  {
    // DirectionalLight_v5 (light blue, white specular) whose direction swings over time, with
    // AmbientLight_v4 (dim red) below it: Phong and Lambert cubes spinning in front of a Phong backdrop
    id: "lights-directional-ambient",
    covers: ["Ops.Gl.Phong.DirectionalLight_v5", "Ops.Gl.Phong.AmbientLight_v4", "Ops.Gl.Phong.PhongMaterial_v7", "Ops.Gl.Phong.LambertMaterial_v2", CUBE, RECT, TRANSFORM],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.05, 0.05);
      const timer = p.op("Ops.Anim.Timer_v2");
      const dir = p.op("Ops.Gl.Phong.DirectionalLight_v5", { X: 1, Y: 1, Z: 1, R: 0.5, G: 0.7, B: 1, "Specular R": 1, "Specular G": 1, "Specular B": 1 });
      const amb = p.op("Ops.Gl.Phong.AmbientLight_v4", { R: 0.35, G: 0.1, B: 0.05, Intensity: 0.8 });
      p.link(clear, "trigger", dir, "Trigger In").link(dir, "Trigger Out", amb, "Trigger In");
      lightsSine(p, timer, 1.5, 1.5, dir, "X");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(amb, "Trigger Out", seq, "exe");
      const [, a, b] = lightsObjects(p, seq, [
        [{ posZ: -0.6, scale: 4 }, LIGHTS_PHONG, { R: 0.6, G: 0.6, B: 0.6 }, RECT],
        [{ posX: -0.6, rotX: 25, scale: 0.55 }, LIGHTS_PHONG, { R: 0.9, G: 0.9, B: 0.9, Shininess: 20, "Specular Amount": 1 }, CUBE],
        [{ posX: 0.6, rotX: 25, scale: 0.55 }, LIGHTS_LAMBERT, { "Diffuse R": 0.9, "Diffuse G": 0.9, "Diffuse B": 0.9 }, CUBE],
      ]);
      materialsTimer(p, timer, 40, a.transform, "rotY");
      materialsTimer(p, timer, -40, b.transform, "rotY");
      return p.json();
    },
  },
  {
    // SpotLight_v5 (warm, under a Transform posX 0.2) aiming at a point that moves along X: the
    // cone shows on a Phong backdrop (left half) and a LambertMaterial_v2 backdrop (right half); a
    // green marker at its World Position
    id: "lights-spot",
    covers: ["Ops.Gl.Phong.SpotLight_v5", "Ops.Gl.Phong.PhongMaterial_v7", "Ops.Gl.Phong.LambertMaterial_v2", RECT, TRANSFORM, "Ops.Math.Sine"],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.05, 0.08);
      const timer = p.op("Ops.Anim.Timer_v2");
      const t = p.op(TRANSFORM, { posX: 0.2 });
      const spot = p.op("Ops.Gl.Phong.SpotLight_v5", { X: 0, Y: 0.2, Z: 1.2, "Point At Z": -0.5, R: 1, G: 0.8, B: 0.4, Intensity: 5, "Cone Angle": 150, "Inner Cone Angle": 90 });
      const top = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", top, "exe").link(top, "trigger 0", t, "render").link(t, "trigger", spot, "Trigger In");
      lightsSine(p, timer, 0.9, 2, spot, "Point At X");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(spot, "Trigger Out", seq, "exe");
      lightsObjects(p, seq, [
        [{ posX: -1, posZ: -0.5, scale: 2 }, LIGHTS_PHONG, { R: 1, G: 1, B: 1, "Specular Amount": 0.2 }, RECT],
        [{ posX: 1, posZ: -0.5, scale: 2 }, LIGHTS_LAMBERT, { "Diffuse R": 1, "Diffuse G": 1, "Diffuse B": 1 }, RECT],
      ]);
      lightsMarker(p, top, spot, [0, 1, 0]);
      return p.json();
    },
  },
  {
    // Several lights: ambient (dim) -> red point light left -> green point light right, then a
    // blue directional light that is added only after 1 s (the light count changes, so the
    // materials rebuild their shaders). Top: Phong and Lambert cubes lit by all of them. Bottom:
    // ResetLights on (default light only) with a Phong cube, ResetLights off with a Lambert cube.
    id: "lights-multi-reset",
    covers: ["Ops.Gl.Phong.PointLight_v5", "Ops.Gl.Phong.DirectionalLight_v5", "Ops.Gl.Phong.AmbientLight_v4", "Ops.Gl.Phong.ResetLights", "Ops.Gl.Phong.PhongMaterial_v7", "Ops.Gl.Phong.LambertMaterial_v2", CUBE, TRANSFORM, "Ops.Boolean.IfTrueThen_v2"],
    frames: [1, 30, 61, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.08, 0.08, 0.08);
      const timer = p.op("Ops.Anim.Timer_v2");
      const amb = p.op("Ops.Gl.Phong.AmbientLight_v4", { R: 0.15, G: 0.15, B: 0.15 });
      const red = p.op("Ops.Gl.Phong.PointLight_v5", { X: -1.2, Y: 0.6, Z: 0.8, R: 1, G: 0.1, B: 0.1, Radius: 5 });
      const green = p.op("Ops.Gl.Phong.PointLight_v5", { X: 1.2, Y: 0.6, Z: 0.8, R: 0.1, G: 1, B: 0.1, Radius: 5 });
      const gt = p.op("Ops.Math.Compare.GreaterThan", { number2: 1 });
      const iff = p.op("Ops.Boolean.IfTrueThen_v2");
      const blue = p.op("Ops.Gl.Phong.DirectionalLight_v5", { X: 0, Y: -1, Z: 0.5, R: 0.2, G: 0.3, B: 1, "Specular R": 0.5, "Specular G": 0.5, "Specular B": 1 });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", amb, "Trigger In").link(amb, "Trigger Out", red, "Trigger In").link(red, "Trigger Out", green, "Trigger In");
      p.link(green, "Trigger Out", iff, "exe").link(timer, "Time", gt, "number1").link(gt, "result", iff, "boolean");
      p.link(iff, "then", blue, "Trigger In").link(blue, "Trigger Out", seq, "exe").link(iff, "else", seq, "exe");
      const [a, b] = lightsObjects(p, seq, [
        [{ posX: -0.5, posY: 0.35, rotX: 30, scale: 0.45 }, LIGHTS_PHONG, { R: 1, G: 1, B: 1, Shininess: 25, "Specular Amount": 0.8 }, CUBE],
        [{ posX: 0.5, posY: 0.35, rotX: 30, scale: 0.45 }, LIGHTS_LAMBERT, { "Diffuse R": 1, "Diffuse G": 1, "Diffuse B": 1 }, CUBE],
      ]);
      materialsTimer(p, timer, 35, a.transform, "rotY");
      materialsTimer(p, timer, -35, b.transform, "rotY");
      const resetOn = p.op("Ops.Gl.Phong.ResetLights");
      const resetOff = p.op("Ops.Gl.Phong.ResetLights", { "Reset Lights": false });
      p.link(seq, "trigger 2", resetOn, "Trigger In").link(seq, "trigger 3", resetOff, "Trigger In");
      const s2 = p.op("Ops.Trigger.Sequence");
      const s3 = p.op("Ops.Trigger.Sequence");
      p.link(resetOn, "Trigger Out", s2, "exe").link(resetOff, "Trigger Out", s3, "exe");
      const [c] = lightsObjects(p, s2, [[{ posX: -0.5, posY: -0.45, rotX: 30, rotY: 30, scale: 0.4 }, LIGHTS_PHONG, { R: 0.9, G: 0.9, B: 0.9 }, CUBE]]);
      const [d] = lightsObjects(p, s3, [[{ posX: 0.5, posY: -0.45, rotX: 30, rotY: 30, scale: 0.4 }, LIGHTS_LAMBERT, { "Diffuse R": 0.9, "Diffuse G": 0.9, "Diffuse B": 0.9 }, CUBE]]);
      materialsTimer(p, timer, 30, c.transform, "rotZ");
      materialsTimer(p, timer, 30, d.transform, "rotZ");
      return p.json();
    },
  },
  {
    // PhongMaterial_v7 options under one white point light: the four specular models (top row),
    // energy conservation, falloff mode B, Oren-Nayar, emissive colour with timer intensity,
    // fresnel and a double-sided back-facing rectangle (bottom row)
    id: "lights-phong-options",
    covers: ["Ops.Gl.Phong.PhongMaterial_v7", "Ops.Gl.Phong.PointLight_v5", CUBE, RECT, TRANSFORM],
    frames: [1, 45, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.12);
      const timer = p.op("Ops.Anim.Timer_v2");
      const light = p.op("Ops.Gl.Phong.PointLight_v5", { X: 0.3, Y: 1, Z: 1.5, R: 1, G: 1, B: 1, Radius: 8 });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", light, "Trigger In").link(light, "Trigger Out", seq, "exe");
      const spec = { R: 0.15, G: 0.2, B: 0.5, Shininess: 8, "Specular Amount": 1 };
      const cube = (x: number, y: number) => ({ posX: x, posY: y, rotX: 25, rotY: 35, scale: 0.32 });
      const plane = (x: number) => ({ posX: x, posY: 0.35, rotX: -15, scale: 0.6 });
      // (a saved "Blinn" equals the port default: no onChange, the shader keeps SPECULAR_PHONG)
      const objs = lightsObjects(p, seq, [
        [plane(-1.05), LIGHTS_PHONG, { ...spec, "Specular Model": "Phong" }, RECT],
        [plane(-0.35), LIGHTS_PHONG, { ...spec, "Specular Model": "Blinn" }, RECT],
        [plane(0.35), LIGHTS_PHONG, { ...spec, "Specular Model": "Gauss" }, RECT],
        [plane(1.05), LIGHTS_PHONG, { ...spec, "Specular Model": "Schlick" }, RECT],
        [cube(-1.15, -0.4), LIGHTS_PHONG, { ...spec, "Energy Conservation": true, "Falloff Mode": "B" }, CUBE],
        [cube(-0.6, -0.4), LIGHTS_PHONG, { R: 0.8, G: 0.6, B: 0.4, Enable: true, Roughness: 0.9 }, CUBE],
        [cube(-0.05, -0.4), LIGHTS_PHONG, { R: 0.2, G: 0.2, B: 0.2, "Emissive Active": true, "Emissive R": 1, "Emissive G": 0.2, "Emissive B": 0.6 }, CUBE],
        [cube(0.5, -0.4), LIGHTS_PHONG, { R: 0.2, G: 0.3, B: 0.2, Active: true, "Fresnel Intensity": 1, "Fresnel Exponent": 2, "Fresnel G": 0.5, "Fresnel B": 0.2 }, CUBE],
        [{ posX: 1.1, posY: -0.4, rotY: 160, scale: 0.4 }, LIGHTS_PHONG, { R: 0.9, G: 0.8, B: 0.2, "Double Sided Material": true }, RECT],
      ]);
      materialsTimer(p, timer, 0.6, objs[6].material, "Color Intensity");
      return p.json();
    },
  },
  // --- text ---
  {
    // Width (widest line x Scale x Scale Text) places the green marker at the right end of the
    // left-aligned text; Scale Text is animated, so the marker has to follow every frame
    id: "text-mesh-v3-width",
    covers: ["Ops.Gl.Meshes.TextMesh_v3", TRANSFORM, MATERIAL, RECT],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.2);
      const seq = p.op("Ops.Trigger.Sequence");
      const outer = p.op(TRANSFORM, { posX: -1.5, posY: 0.4, scale: 0.35 });
      const text = p.op("Ops.Gl.Meshes.TextMesh_v3", { Text: "Width v3\nlonger line two", align: "left", "vertical align": "Top", Scale: 1.5, r: 1, g: 0.8, b: 0.4 });
      p.animate(text, "Scale Text", [[0, 0.5], [2, 1.1]]);
      const marker = p.op(TRANSFORM, { posY: 0.5 });
      const m = material(p, 0.2, 1, 0.3);
      const r = p.op(RECT, { width: 0.15, height: 3 });
      p.link(clear, "trigger", seq, "exe").link(seq, "trigger 0", outer, "render").link(outer, "trigger", text, "Render");
      p.link(text, "Next", marker, "render").link(marker, "trigger", m, "render").link(m, "trigger", r, "render");
      p.link(text, "Width", marker, "posX");
      return p.json();
    },
  },
  {
    id: "text-texture-v5-mesh",
    covers: ["Ops.Gl.Textures.TextTexture_v5"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.2, 0.3, 0.4);
      const t = p.op("Ops.Gl.Textures.TextTexture_v5", {
        text: "cables\nnative v5 Ag", fontSize: 120, "Letter Spacing": 3, "Line Height Add": 4, "Padding Y Top": 12,
        r: 1, g: 0.9, b: 0.2, "background R": 0.1, "background B": 0.3, "Scale Mesh": 0.6,
      });
      p.link(clear, "trigger", t, "Render");
      return p.json();
    },
  },
  {
    id: "text-texture-v5-manual-wrap",
    covers: ["Ops.Gl.Textures.TextTexture_v5", FULLSCREEN],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.3, 0.1, 0.2);
      const seq = p.op("Ops.Trigger.Sequence");
      const t = p.op("Ops.Gl.Textures.TextTexture_v5", {
        text: "A longer sentence that wraps across several lines of a manual width texture.",
        "Draw Mesh": false, Size: "Manual", Width: 500, "Auto Height": false, Height: 320, "Vertical align": "Bottom",
        align: "right", font: "Times New Roman", fontSize: 44, "background G": 0.4, "background A": 0.6, "Show Debug": true,
      });
      const fs = p.op(FULLSCREEN, { Scale: "Fit" });
      p.link(clear, "trigger", seq, "exe").link(seq, "trigger 0", t, "Render").link(seq, "trigger 1", fs, "render");
      p.link(t, "texture", fs, "Texture");
      return p.json();
    },
  },
  {
    id: "text-texture-v4-maximize",
    covers: ["Ops.Gl.Textures.TextTexture_v4", TRANSFORM],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.15, 0.2, 0.15);
      const seq = p.op("Ops.Trigger.Sequence");
      const t1 = p.op(TRANSFORM, { posY: 0.5, scale: 0.4 });
      const a = p.op("Ops.Gl.Textures.TextTexture_v4", { text: "Maximize v4\nsecond line", align: "center", r: 1, g: 0.6, b: 0.2 });
      const t2 = p.op(TRANSFORM, { posY: -0.4, scale: 0.4 });
      const b = p.op("Ops.Gl.Textures.TextTexture_v4", { text: "Hard Edges bold", weight: "bold", "Hard Edges": true, align: "right", "vertical align": "bottom", "texture height": 96, r: 0.4, g: 0.8, b: 1 });
      p.link(clear, "trigger", seq, "exe");
      p.link(seq, "trigger 0", t1, "render").link(t1, "trigger", a, "Render");
      p.link(seq, "trigger 1", t2, "render").link(t2, "trigger", b, "Render");
      return p.json();
    },
  },
  {
    id: "text-texture-v4-wrap-debug",
    covers: ["Ops.Gl.Textures.TextTexture_v4", FULLSCREEN],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.3);
      const seq = p.op("Ops.Trigger.Sequence");
      const t = p.op("Ops.Gl.Textures.TextTexture_v4", {
        text: "Words wrap at the texture width, the line limit cuts the rest of this rather long text off after the third line of it",
        "Maximize Size": false, fontSize: 40, "Line Height": 1.3, "Vertical Offset": 0.2, "Limit Lines": 3,
        "texture width": 600, "texture height": 300, align: "right", "vertical align": "top", "Show Debug": true,
        "Draw Mesh": false, r: 0.9, g: 0.9, b: 0.5, Opacity: 0.8,
      });
      const fs = p.op(FULLSCREEN, { Scale: "Fit" });
      p.link(clear, "trigger", seq, "exe").link(seq, "trigger 0", t, "Render").link(seq, "trigger 1", fs, "render");
      p.link(t, "texture", fs, "Texture");
      return p.json();
    },
  },
  {
    // the first op keeps its random default colour (Math.random at construction)
    id: "text-texture-v3",
    covers: ["Ops.Gl.Textures.TextTexture_v3", TRANSFORM],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.12, 0.12, 0.12);
      const seq = p.op("Ops.Trigger.Sequence");
      const t1 = p.op(TRANSFORM, { posY: 0.5, scale: 0.4 });
      const a = p.op("Ops.Gl.Textures.TextTexture_v3", { text: "TextTexture v3" });
      const t2 = p.op(TRANSFORM, { posY: -0.45, scale: 0.4 });
      const b = p.op("Ops.Gl.Textures.TextTexture_v3", {
        text: "no maximize, border and bottom aligned words", "Maximize Size": false, fontSize: 36, border: 6,
        "vertical align": "bottom", align: "left", "texture width": 400, "texture height": 160, "Hard Edges": true,
        r: 0.3, g: 1, b: 0.6, Opacity: 0.9,
      });
      p.link(clear, "trigger", seq, "exe");
      p.link(seq, "trigger 0", t1, "render").link(t1, "trigger", a, "Render");
      p.link(seq, "trigger 1", t2, "render").link(t2, "trigger", b, "Render");
      return p.json();
    },
  },
  // texture-only first versions (no render port), shown with a fullscreen rectangle
  textFullscreenCase("text-texture-v2", "Ops.Gl.Textures.TextTexture_v2", { text: "version two<br>top left", border: 8, "vertical align": "top", align: "left", fontSize: 60, "texture height": 256 }),
  textFullscreenCase("text-texture-v1", "Ops.Gl.Textures.TextTexture", { text: "v1\nmax", "Maximize Size": true, "texture width": 256, "texture height": 256, align: "right", "vertical align": "bottom" }),
  {
    // FontFile_v2 and FontFile register Open Sans (WOFF) under new family names; a TextTexture_v6
    // and a TextMesh_v3 draw with them. FontFile_v2's Loaded moves the red marker from the centre to the right.
    id: "text-fontfile-woff",
    covers: ["Ops.Html.FontFile_v2", "Ops.Html.FontFile", "Ops.Gl.Textures.TextTexture_v6", "Ops.Gl.Meshes.TextMesh_v3"],
    frames: [10, 30],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.15, 0.2);
      const ff2 = p.op("Ops.Html.FontFile_v2", { file: "OpenSans-Regular.woff", family: "Open Sans Test" });
      p.op("Ops.Html.FontFile", { file: "OpenSans-Light.woff", family: "OSLight" });
      const seq = p.op("Ops.Trigger.Sequence");
      const t1 = p.op(TRANSFORM, { posY: 0.45 });
      const tt = p.op("Ops.Gl.Textures.TextTexture_v6", { text: "Open Sans (woff) Qg", font: "Open Sans Test", fontSize: 90, "Scale Mesh": 0.22, "background A": 0 });
      const t2 = p.op(TRANSFORM, { posY: -0.3, scale: 0.3 });
      const tm = p.op("Ops.Gl.Meshes.TextMesh_v3", { Text: "Light family Rg", Font: "OSLight", r: 0.6, g: 1, b: 0.8 });
      const marker = p.op(TRANSFORM, { posY: -0.85, scale: 0.15 });
      const loaded = p.op("Ops.Math.Multiply", { number2: 1.2 });
      const m = material(p, 1, 0.3, 0.3);
      const r = p.op(RECT);
      p.link(clear, "trigger", seq, "exe");
      p.link(seq, "trigger 0", t1, "render").link(t1, "trigger", tt, "Render");
      p.link(seq, "trigger 1", t2, "render").link(t2, "trigger", tm, "Render");
      p.link(seq, "trigger 2", marker, "render").link(marker, "trigger", m, "render").link(m, "trigger", r, "render");
      p.link(ff2, "Loaded", loaded, "number1");
      p.link(loaded, "result", marker, "posX");
      return p.json();
    },
  },
  // --- timeline ---
  {
    id: "timeline-frame-config",
    covers: ["Ops.TimeLine.TimelineConfig", "Ops.TimeLine.TimeLineFrame_v2", TRANSFORM, RECT, MATERIAL],
    frames: [1, 15, 30, 45, 60, 90, 120],
    patch: () => {
      // TimelineConfig sets 4 fps: the frame number steps every 0.25 s and moves the rect in steps
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      p.op("Ops.TimeLine.TimelineConfig", { FPS: 4 });
      const frame = p.op("Ops.TimeLine.TimeLineFrame_v2");
      const t = animRect(p, seq, 0, { scale: 0.25 }, [1, 0.6, 0.2]);
      timelineLinear(p, frame, "time", t, "posX", 0.35, -1.6);
      return p.json();
    },
  },
  {
    id: "timeline-frame-value-frames",
    covers: ["Ops.TimeLine.TimeLineFrame_v2", "Ops.TimeLine.TimelineValue", TRANSFORM, RECT, MATERIAL],
    // MainLoop renders before TimeLineFrame_v2 updates, so frame k shows frame number
    // round((k - 1) / 2): k odd keeps clear of the .5 rounding boundary
    frames: [1, 21, 31, 45, 61, 75, 91, 121],
    patch: () => {
      // no TimelineConfig: frames at 30 fps. One rect follows the frame number, one a TimelineValue
      // curve read in frames (Unit "Frames", keys in seconds), which drops when the anim has finished.
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const frame = p.op("Ops.TimeLine.TimeLineFrame_v2");
      const value = p.op("Ops.TimeLine.TimelineValue", { Unit: "Frames" });
      p.animate(value, "Value", [[0.1, -1.4, EASE.cubicInOut], [0.8, 1.4, EASE.bounceOut], [1.4, 0.2]]);
      p.link(frame, "time", value, "Time");
      const t1 = animRect(p, seq, 0, { posY: 0.45, scale: 0.2 }, [0.3, 0.8, 1]);
      timelineLinear(p, frame, "time", t1, "posX", 0.045, -1.6);
      const t2 = animRect(p, seq, 1, { scale: 0.2 }, [1, 0.4, 0.5]);
      p.link(value, "Result", t2, "posX");
      timelineLinear(p, value, "Anim Finished", t2, "posY", -0.6, -0.1);
      return p.json();
    },
  },
  {
    id: "timeline-length-rewind",
    covers: ["Ops.TimeLine.TimeLineLength", "Ops.TimeLine.TimeLineRewind", "Ops.TimeLine.TimeLineTime", "Ops.Math.Compare.GreaterThan", "Ops.Boolean.IfTrueThen_v2", TRANSFORM, RECT, MATERIAL],
    frames: [1, 30, 55, 56, 57, 58, 90, 112, 113, 114, 115, 120],
    patch: () => {
      // the timeline rewinds once its time passes the last key (TimeLineLength = 0.91 s, off the
      // 1/60 s frame grid). The rewind runs in the render chain before the animated transform,
      // which already shows time 0 in that frame; the length itself sets the second rect's x.
      // TimeLineTime updates after the render, so the rewind comes one frame late and repeats once.
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const len = p.op("Ops.TimeLine.TimeLineLength");
      const time = p.op("Ops.TimeLine.TimeLineTime");
      const gt = p.op("Ops.Math.Compare.GreaterThan");
      p.link(time, "time", gt, "number1").link(len, "Length", gt, "number2");
      const ift = p.op("Ops.Boolean.IfTrueThen_v2");
      const rewind = p.op("Ops.TimeLine.TimeLineRewind");
      p.link(gt, "result", ift, "boolean").link(seq, "trigger 0", ift, "exe").link(ift, "then", rewind, "exe");
      const t = p.op(TRANSFORM, { posY: 0.4, scale: 0.25 });
      const m = material(p, 1, 0.5, 0.2);
      const r = p.op(RECT);
      p.link(seq, "trigger 1", t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
      p.animate(t, "posX", [[0, -1.5, EASE.sinInOut], [0.91, 1.5]]);
      p.animate(m, "g", [[0, 0.1], [0.6, 1]]);
      const t2 = animRect(p, seq, 2, { posY: -0.4, scale: 0.2 }, [0.4, 0.7, 1]);
      timelineLinear(p, len, "Length", t2, "posX", 2, -1);
      return p.json();
    },
  },
  {
    id: "timeline-settime",
    covers: ["Ops.TimeLine.TimeLineSetTime", "Ops.TimeLine.TimeLineTime", "Ops.Anim.Timer_v2", TRANSFORM, RECT, MATERIAL],
    frames: [1, 30, 60, 90, 120],
    patch: () => {
      // every frame the render chain sets the timeline to a quarter of the Timer's time before
      // the animated transform (which shows that time in the same frame); TimeLineTime gets the
      // time at the frame's start (last set time + 1/60), one frame late as it runs after MainLoop
      const p = new PatchBuilder();
      const timer = p.op("Ops.Anim.Timer_v2");
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const quarter = p.op("Ops.Math.Multiply", { number2: 0.25 });
      const set = p.op("Ops.TimeLine.TimeLineSetTime");
      p.link(timer, "Time", quarter, "number1").link(quarter, "result", set, "Time");
      const t = p.op(TRANSFORM, { posY: 0.4, scale: 0.25 });
      const m = material(p, 1, 0.8, 0.3);
      const r = p.op(RECT);
      p.link(seq, "trigger 0", set, "Update").link(set, "Next", t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
      p.animate(t, "posX", [[0, -1.5], [0.5, 1.5]]);
      const time = p.op("Ops.TimeLine.TimeLineTime");
      const t2 = animRect(p, seq, 1, { posY: -0.4, scale: 0.2 }, [0.3, 0.9, 0.5]);
      timelineLinear(p, time, "time", t2, "posX", 6, -1.5);
      return p.json();
    },
  },
  {
    id: "timeline-gotoframe",
    covers: ["Ops.TimeLine.GotoFrame", "Ops.TimeLine.TimeLineTime", "Ops.Anim.Timer_v2", "Ops.Math.Round", TRANSFORM, RECT, MATERIAL],
    frames: [1, 10, 20, 30, 45, 60, 90, 120],
    patch: () => {
      // GotoFrame jumps the timeline to round(timer * 7.3) / 30 s whenever that frame number
      // changes; the timeline runs at normal speed in between
      const p = new PatchBuilder();
      const timer = p.op("Ops.Anim.Timer_v2");
      const mul = p.op("Ops.Math.Multiply", { number2: 7.3 });
      const round = p.op("Ops.Math.Round");
      const goto = p.op("Ops.TimeLine.GotoFrame");
      p.link(timer, "Time", mul, "number1").link(mul, "result", round, "number").link(round, "result", goto, "Frame");
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const t = animRect(p, seq, 0, { posY: 0.4, scale: 0.25 }, [0.9, 0.3, 0.8]);
      p.animate(t, "posX", [[0, -1.5, EASE.quartOut], [0.8, 1.5]]);
      const time = p.op("Ops.TimeLine.TimeLineTime");
      const t2 = animRect(p, seq, 1, { posY: -0.4, scale: 0.2 }, [0.3, 0.9, 0.5]);
      timelineLinear(p, time, "time", t2, "posX", 4, -1.5);
      return p.json();
    },
  },
  {
    id: "timeline-play-pause-triggers",
    covers: ["Ops.TimeLine.TimeLinePlay", "Ops.TimeLine.AutoPlay", "Ops.Boolean.TriggerChangedTrue", "Ops.Anim.Timer_v2", "Ops.Math.Compare.GreaterThan", TRANSFORM, RECT, MATERIAL],
    frames: [1, 20, 30, 45, 60, 70, 80, 90, 100, 120],
    patch: () => {
      // a free-running Timer pauses the timeline at 0.41 s, plays it at 1.01 s and toggles it
      // (pause) at 1.51 s; one rect has an animated x, one follows TimeLineTime
      const p = new PatchBuilder();
      p.op("Ops.TimeLine.AutoPlay");
      const timer = p.op("Ops.Anim.Timer_v2");
      const play = p.op("Ops.TimeLine.TimeLinePlay");
      for (const [at, port] of [[0.41, "Pause"], [1.01, "Play"], [1.51, "Toggle"]] as const) {
        const gt = p.op("Ops.Math.Compare.GreaterThan", { number2: at });
        const edge = p.op("Ops.Boolean.TriggerChangedTrue");
        p.link(timer, "Time", gt, "number1").link(gt, "result", edge, "Value").link(edge, "Next", play, port);
      }
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const t = animRect(p, seq, 0, { posY: 0.4, scale: 0.25 }, [1, 0.5, 0.2]);
      p.animate(t, "posX", [[0, -1.5], [1.2, 1.5]]);
      const time = p.op("Ops.TimeLine.TimeLineTime");
      const t2 = animRect(p, seq, 1, { posY: -0.4, scale: 0.2 }, [0.3, 0.6, 1]);
      timelineLinear(p, time, "time", t2, "posX", 2.5, -1.5);
      return p.json();
    },
  },
  {
    id: "timeline-toggleplay",
    covers: ["Ops.TimeLine.TimeLineTogglePlay", "Ops.Anim.Timer_v2", "Ops.Math.Modulo", "Ops.Math.Compare.LessThan", TRANSFORM, RECT, MATERIAL],
    frames: [1, 20, 30, 45, 55, 70, 90, 105, 120],
    patch: () => {
      // the timeline plays while (timer mod 0.83) < 0.41 and is paused otherwise
      const p = new PatchBuilder();
      const timer = p.op("Ops.Anim.Timer_v2");
      const mod = p.op("Ops.Math.Modulo", { number2: 0.83 });
      const lt = p.op("Ops.Math.Compare.LessThan", { number2: 0.41 });
      const toggle = p.op("Ops.TimeLine.TimeLineTogglePlay");
      p.link(timer, "Time", mod, "number1").link(mod, "result", lt, "number1").link(lt, "result", toggle, "Play");
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const t = animRect(p, seq, 0, { posY: 0.4, scale: 0.25 }, [0.9, 0.9, 0.3]);
      p.animate(t, "posX", [[0, -1.5], [0.9, 1.5]]);
      const time = p.op("Ops.TimeLine.TimeLineTime");
      const t2 = animRect(p, seq, 1, { posY: -0.4, scale: 0.2 }, [0.3, 0.6, 1]);
      timelineLinear(p, time, "time", t2, "posX", 3, -1.5);
      return p.json();
    },
  },
  {
    id: "timeline-anim-getvalue",
    covers: ["Ops.TimeLine.Anim", "Ops.TimeLine.AnimGetValue", "Ops.TimeLine.TimeLineTime", TRANSFORM, RECT, MATERIAL],
    frames: [1, 2, 30, 60, 90, 120],
    patch: () => {
      // an Anim op (mirror loop) sampled by AnimGetValue at 1.5x the timeline time: value -> x,
      // loop index -> y; the anim's Length and Loop Length place two small rects
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const anim = p.op("Ops.TimeLine.Anim", { Value: 0, loop: "Mirror" });
      p.animate(anim, "Value", [[0.2, -1.2, EASE.cubicInOut], [0.7, 1.2]]);
      const time = p.op("Ops.TimeLine.TimeLineTime");
      const speed = p.op("Ops.Math.Multiply", { number2: 1.5 });
      const get = p.op("Ops.TimeLine.AnimGetValue");
      p.link(time, "time", speed, "number1").link(speed, "result", get, "Time").link(anim, "Anim", get, "Anim");
      const t = animRect(p, seq, 0, { scale: 0.2 }, [1, 0.6, 0.2]);
      p.link(get, "Value", t, "posX");
      timelineLinear(p, get, "Loop", t, "posY", 0.15, -0.6);
      const t2 = animRect(p, seq, 1, { posY: 0.8, scale: 0.1 }, [0.3, 0.9, 0.5]);
      timelineLinear(p, anim, "Length", t2, "posX", 2, -1.5);
      const t3 = animRect(p, seq, 2, { posY: 0.6, scale: 0.1 }, [0.3, 0.6, 1]);
      timelineLinear(p, anim, "Loop Length", t3, "posX", 2, -1.5);
      return p.json();
    },
  },
  {
    id: "timeline-anim-clip",
    covers: ["Ops.TimeLine.Anim", TRANSFORM, RECT, MATERIAL],
    frames: [1, 15, 30, 45, 60, 90, 110, 130],
    patch: () => {
      // the Anim op is stored as clip "_clipwave"; a transform's clip key (easing 28) plays it
      // stretched over the key's 2 s. A clip key naming a missing clip holds its value.
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const wave = p.op("Ops.TimeLine.Anim", { Value: 0, "Clip Name": "wave", Clip: true });
      p.animate(wave, "Value", [[0, -1.5, EASE.sinInOut], [0.5, 1.5, EASE.sinInOut], [1, -0.5]]);
      const t1 = animRect(p, seq, 0, { posY: 0.4, scale: 0.2 }, [1, 0.5, 0.2]);
      p.animate(t1, "posX", [timelineClipKey(0, 0.3, "_clipwave"), [2, 1.2]]);
      const t2 = animRect(p, seq, 1, { posY: -0.4, scale: 0.2 }, [0.3, 0.6, 1]);
      p.animate(t2, "posX", [timelineClipKey(0, 0.3, "_clipnope"), [1.5, -1.2]]);
      return p.json();
    },
  },
  // --- arr3 ---
  {
    // CircularPoints_v2 (8 points, r 0.6) shown as red squares; ArrayChunk (begin 3, size 6 ->
    // points 1 and 2) as bigger green squares; ArrayGetNumber valid/invalid index and on a string
    // array; ArrayBuffer of the timer (oldest entry) moving a blue square; ArrayGetString -> TextMesh
    id: "arr3-arrays",
    covers: ["Ops.Array.PointArray.CircularPoints_v2", "Ops.Array.ArrayChunk", "Ops.Array.ArrayMath", "Ops.Array.ArrayGetNumber", "Ops.Array.ArrayBuffer", "Ops.Array.ArrayGetString", "Ops.Array.ParseArray_v2", "Ops.Array.Array3GetNumbers", "Ops.Gl.Meshes.TextMesh_v2", "Ops.Anim.Timer_v2", "Ops.Math.Multiply", "Ops.Math.Sum", TRANSFORM, RECT, MATERIAL],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const slot = arrays2Slots(p, clear, "trigger");
      const circ = p.op("Ops.Array.PointArray.CircularPoints_v2", { Radius: 0.6, "Round Segments": 8, Rotate: 10 });
      const point = (src: string, port: string, index: number, scale: number, rgb: number[]) => {
        const g = p.op("Ops.Array.Array3GetNumbers", { Index: index });
        p.link(src, port, g, "Array");
        const [t] = arrays2Rect(p, slot(), { scale }, rgb);
        p.link(g, "X", t, "posX").link(g, "Y", t, "posY");
      };
      for (let i = 0; i < 8; i++) point(circ, "Points", i, 0.05, [1, 0.3, 0.3]);
      const chunk = p.op("Ops.Array.ArrayChunk", { "Begin Index": 3, "Chunk Size": 6 });
      p.link(circ, "Points", chunk, "Input Array");
      for (let i = 0; i < 2; i++) point(chunk, "Output Array", i, 0.09, [0.3, 1, 0.3]);
      // ArrayMath (legacy): points * 0.5 -> an inner ring of 3 orange squares; "min" 0.2 -> point 1 clamped to (0.2, 0.2) (grey)
      const half = p.op("Ops.Array.ArrayMath", { "Number for math": 0.5, "Math function": "*" });
      p.link(circ, "Points", half, "array 0");
      for (const i of [0, 3, 6]) point(half, "Array result", i, 0.04, [1, 0.6, 0.2]);
      const mn = p.op("Ops.Array.ArrayMath", { "Number for math": 0.2, "Math function": "min" });
      p.link(circ, "Points", mn, "array 0");
      point(mn, "Array result", 1, 0.04, [0.8, 0.8, 0.8]);
      arrays2Lin(p, [chunk, "Array length"], 0.03, 0, [arrays2Rect(p, slot(), { posX: -1.3, posY: 0.7 }, [0.3, 1, 0.3])[0], "scale"]);
      arrays2Lin(p, [circ, "Total points"], 0.02, 0, [arrays2Rect(p, slot(), { posX: 1.3, posY: 0.7 }, [1, 0.3, 0.3])[0], "scale"]);

      // ArrayGetNumber: index 1 of the points (y of point 0) -> posY; index 100 -> invalid value 0.4 -> posX
      const gn = p.op("Ops.Array.ArrayGetNumber", { index: 1 });
      const gi = p.op("Ops.Array.ArrayGetNumber", { index: 100, "Value Invalid Index": 0.4 });
      p.link(circ, "Points", gn, "array").link(circ, "Points", gi, "array");
      const [tn] = arrays2Rect(p, slot(), { posX: -1.1, scale: 0.08 }, [1, 1, 0.3]);
      p.link(gn, "value", tn, "posY");
      arrays2Lin(p, [gn, "Valid Index"], 0.1, 0, [tn, "scale"]);
      const [ti] = arrays2Rect(p, slot(), { posY: -0.85, scale: 0.08 }, [1, 0.3, 1]);
      p.link(gi, "value", ti, "posX");
      arrays2Lin(p, [gi, "Valid Index"], 0.1, 0.05, [ti, "scale"]);
      // strings: isNaN("0.35px") -> invalid, default 0 -> posY of a cyan square; "abc" invalid -> -0.3
      const strs = p.op("Ops.Array.ParseArray_v2", { text: "0.35px,abc", separator: ",", Numbers: false });
      const gs0 = p.op("Ops.Array.ArrayGetNumber", { index: 0 });
      const gs1 = p.op("Ops.Array.ArrayGetNumber", { index: 1, "Value Invalid Index": -0.3 });
      p.link(strs, "array", gs0, "array").link(strs, "array", gs1, "array");
      const [ts] = arrays2Rect(p, slot(), { posX: 1.1, scale: 0.08 }, [0.3, 1, 1]);
      p.link(gs0, "value", ts, "posY");
      const [ts1] = arrays2Rect(p, slot(), { posX: 1.3, scale: 0.05 }, [0.3, 0.6, 1]);
      p.link(gs1, "value", ts1, "posY");

      // ArrayBuffer (5 entries) of the timer, exec'd every frame; entry 0 = value 4 frames ago
      const timer = p.op("Ops.Anim.Timer_v2");
      const buf = p.op("Ops.Array.ArrayBuffer", { "Max Length": 5 });
      arrays2Lin(p, [timer, "Time"], 0.5, -0.8, [buf, "Value"]);
      const [bs, bp] = slot();
      p.link(bs, bp, buf, "exec");
      const gb0 = p.op("Ops.Array.ArrayGetNumber", { index: 0 });
      const gb4 = p.op("Ops.Array.ArrayGetNumber", { index: 4 });
      p.link(buf, "Result", gb0, "array").link(buf, "Result", gb4, "array");
      const [tb0] = arrays2Rect(p, slot(), { posY: -0.5, scale: 0.06 }, [0.3, 0.3, 1]);
      p.link(gb0, "value", tb0, "posX");
      const [tb4] = arrays2Rect(p, slot(), { posY: -0.6, scale: 0.04 }, [1, 1, 1]);
      p.link(gb4, "value", tb4, "posX");
      arrays2Lin(p, [buf, "Array length"], 0.02, 0, [arrays2Rect(p, slot(), { posX: -1.3, posY: -0.7 }, [0.3, 0.3, 1])[0], "scale"]);

      // ArrayGetString: word 1 -> text
      const words = p.op("Ops.Array.ParseArray_v2", { text: "hund,katze,maus", separator: ",", Numbers: false });
      const gw = p.op("Ops.Array.ArrayGetString", { index: 1 });
      p.link(words, "array", gw, "array");
      const [ws, wp] = slot();
      const tt = p.op(TRANSFORM, { posY: 0.15, scale: 0.15 });
      const tm = p.op("Ops.Gl.Meshes.TextMesh_v2", { r: 1, g: 0.8, b: 0.3 });
      p.link(ws, wp, tt, "render").link(tt, "trigger", tm, "Render").link(gw, "result", tm, "Text");
      return p.json();
    },
  },
  // --- math2 ---
  {
    // t/4 from the timer moves five squares along x through OneMinus, FlipSign, Floor(t)/4,
    // Max(.., 0.5) and Min_v3(.., 0.8); And(t>1.5, t<3.5) drives green and Or(t>4, t<1) red of a
    // sixth square; HSBtoRGB(hue t/4) colours a wide bar
    id: "math2-unary-minmax-bool-hsb",
    covers: ["Ops.Math.OneMinus", "Ops.Math.FlipSign", "Ops.Math.Floor", "Ops.Math.Max", "Ops.Math.Min_v3", "Ops.Boolean.And", "Ops.Boolean.Or", "Ops.Color.HSBtoRGB", RECT],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const quarter = p.op("Ops.Math.Divide", { number2: 4 });
      p.link(timer, "Time", quarter, "number1");
      const floor = p.op("Ops.Math.Floor");
      const floorQ = p.op("Ops.Math.Divide", { number2: 4 });
      p.link(timer, "Time", floor, "Number").link(floor, "Result", floorQ, "number1");
      const movers: [string, string, string][] = [
        [p.op("Ops.Math.OneMinus"), "Value", "Result"],
        [p.op("Ops.Math.FlipSign"), "Value", "Result"],
        [floorQ, "", "result"],
        [p.op("Ops.Math.Max", { Maximum: 0.5 }), "value", "result"],
        [p.op("Ops.Math.Min_v3", { "Value 2": 0.8 }), "Value 1", "result"],
      ];
      movers.forEach(([op, inp, out], i) => {
        if (inp) p.link(quarter, "result", op, inp);
        const t = p.op(TRANSFORM, { posY: 0.85 - i * 0.3, scale: 0.12 });
        const m = material(p, 0.3 + i * 0.15, 0.8 - i * 0.1, 0.4);
        const r = p.op(RECT);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(op, out, t, "posX");
      });
      const gt15 = p.op("Ops.Math.Compare.GreaterThan", { number2: 1.5 });
      const lt35 = p.op("Ops.Math.Compare.LessThan", { number2: 3.5 });
      const gt4 = p.op("Ops.Math.Compare.GreaterThan", { number2: 4 });
      const lt1 = p.op("Ops.Math.Compare.LessThan", { number2: 1 });
      for (const c of [gt15, lt35, gt4, lt1]) p.link(timer, "Time", c, "number1");
      const and = p.op("Ops.Boolean.And");
      const or = p.op("Ops.Boolean.Or");
      p.link(gt15, "result", and, "bool 1").link(lt35, "result", and, "bool 2");
      p.link(gt4, "result", or, "bool 1").link(lt1, "result", or, "bool 3");
      const tb = p.op(TRANSFORM, { posX: -1, posY: -0.65, scale: 0.2 });
      const mb = material(p, 0, 0, 0.3);
      const rb = p.op(RECT);
      p.link(seq, "trigger 5", tb, "render").link(tb, "trigger", mb, "render").link(mb, "trigger", rb, "render");
      p.link(and, "result", mb, "g").link(or, "result", mb, "r");
      const hsb = p.op("Ops.Color.HSBtoRGB", { Saturation: 0.8 });
      p.link(quarter, "result", hsb, "Hue");
      const th = p.op(TRANSFORM, { posX: 0.5, posY: -0.65, scale: 0.2 });
      const mh = material(p, 1, 1, 1);
      const rh = p.op(RECT, { width: 4 });
      p.link(seq, "trigger 6", th, "render").link(th, "trigger", mh, "render").link(mh, "trigger", rh, "render");
      p.link(hsb, "R", mh, "r").link(hsb, "G", mh, "g").link(hsb, "B", mh, "b");
      return p.json();
    },
  },
  {
    // Two Incrementors counted up every frame (Limit 40 rewinding, Limit 70 stopping, Default 5)
    // move squares along x; RandomNumbers_v2 at index floor(t*2) places a square (X, Y) and an
    // integer instance (Min 0, Max 2) picks its red level
    id: "math2-incrementor-randomnumbers",
    covers: ["Ops.Math.Incrementor", "Ops.Math.RandomNumbers_v2", "Ops.Math.Floor", RECT],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const incs = [
        p.op("Ops.Math.Incrementor", { Limit: true, Length: 40 }),
        p.op("Ops.Math.Incrementor", { Limit: true, Length: 70, Mode: "Stop at Max", Default: 5 }),
      ];
      incs.forEach((inc, i) => {
        p.link(seq, `trigger ${i}`, inc, "Increment");
        const d = p.op("Ops.Math.Divide", { number2: 40 });
        const s = p.op("Ops.Math.Subtract", { number2: 0.8 });
        p.link(inc, "Value", d, "number1").link(d, "result", s, "number1");
        const t = p.op(TRANSFORM, { posY: 0.7 - i * 0.4, scale: 0.15 });
        const m = material(p, 0.4, 0.8 - i * 0.3, 0.3 + i * 0.5);
        const r = p.op(RECT);
        p.link(seq, `trigger ${i + 2}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(s, "result", t, "posX");
      });
      const idx = p.op("Ops.Math.Floor");
      const twice = p.op("Ops.Math.Divide", { number2: 0.5 });
      p.link(timer, "Time", twice, "number1").link(twice, "result", idx, "Number");
      const rnd = p.op("Ops.Math.RandomNumbers_v2", { Min: -0.8, Max: 0.8 });
      const rndInt = p.op("Ops.Math.RandomNumbers_v2", { Min: 0, Max: 2, Integer: true });
      const half = p.op("Ops.Math.Divide", { number2: 2 });
      p.link(idx, "Result", rnd, "index").link(idx, "Result", rndInt, "index").link(rndInt, "X", half, "number1");
      const t = p.op(TRANSFORM, { scale: 0.15 });
      const m = material(p, 1, 0.9, 0.2);
      const r = p.op(RECT);
      p.link(seq, "trigger 4", t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
      p.link(rnd, "X", t, "posX").link(rnd, "Y", t, "posY").link(half, "result", m, "r");
      return p.json();
    },
  },
  {
    // ToggleNumber (Use Value 1 = t > 2) jumps a square between x -0.8 and 0.6; NumberSwitchBoolean
    // (Boolean = t < 3) picks the second square's x between 0.5 and -0.5 and its value -0.5 is
    // only sent once the boolean changes
    id: "math2-toggle-switch-number",
    covers: ["Ops.Value.ToggleNumber", "Ops.Value.NumberSwitchBoolean", RECT],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const gt = p.op("Ops.Math.Compare.GreaterThan", { number2: 2 });
      const lt = p.op("Ops.Math.Compare.LessThan", { number2: 3 });
      p.link(timer, "Time", gt, "number1").link(timer, "Time", lt, "number1");
      const toggle = p.op("Ops.Value.ToggleNumber", { "Value 0": -0.8, "Value 1": 0.6 });
      const sw = p.op("Ops.Value.NumberSwitchBoolean", { "Value true": 0.5, "Value false": -0.5 });
      p.link(gt, "result", toggle, "Use Value 1").link(lt, "result", sw, "Boolean");
      [[toggle, "Out Value"], [sw, "Result"]].forEach(([op, out], i) => {
        const t = p.op(TRANSFORM, { posY: 0.4 - i * 0.8, scale: 0.25 });
        const m = material(p, 0.9 - i * 0.6, 0.5, 0.2 + i * 0.7);
        const r = p.op(RECT);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(op, out, t, "posX");
      });
      return p.json();
    },
  },
  {
    // five old LFOs (sine, triangle, ramp up, ramp down, block; amplitude 0.6, the last with
    // phase 0.3) on the timer move a column of squares up and down; two old SimpleAnims (no wait
    // for reset, duration 3, one looping) move a bar along x
    id: "math2-lfo-simpleanim",
    covers: ["Ops.Anim.LFO", "Ops.Anim.SimpleAnim", RECT],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      ["sine", "triangle", "ramp up", "ramp down", "block"].forEach((Type, i) => {
        const lfo = p.op("Ops.Anim.LFO", { Type, Amplitude: 0.6, Phase: i === 4 ? 0.3 : 0 });
        p.link(timer, "Time", lfo, "Time");
        const t = p.op(TRANSFORM, { posX: -1.2 + i * 0.45, scale: 0.12 });
        const m = material(p, 0.3 + i * 0.15, 0.9 - i * 0.15, 0.5);
        const r = p.op(RECT);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(lfo, "Result", t, "posY");
      });
      [false, true].forEach((loop, i) => {
        const anim = p.op("Ops.Anim.SimpleAnim", { start: -1, end: 1, duration: 3, loop, "Wait for Reset": false });
        const t = p.op(TRANSFORM, { posX: 0, posY: 0.5 - i, scale: 0.1 });
        const m = material(p, 1, 0.6, 0.2 + i * 0.6);
        const r = p.op(RECT);
        p.link(seq, `trigger ${i + 5}`, anim, "exe").link(anim, "Next", t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(anim, "result", t, "posX");
      });
      return p.json();
    },
  },
  {
    // two seeded old RandomAnims (seed 7, duration 1; seed 3, duration 0.7 with 0.4 pause) move a
    // square along x and y between -0.8 and 0.8
    id: "math2-randomanim",
    covers: ["Ops.Anim.RandomAnim", RECT],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const ax = p.op("Ops.Anim.RandomAnim", { min: -0.8, max: 0.8, "random seed": 7, duration: 1 });
      const ay = p.op("Ops.Anim.RandomAnim", { min: -0.8, max: 0.8, "random seed": 3, duration: 0.7, "pause between": 0.4 });
      const t = p.op(TRANSFORM, { scale: 0.2 });
      const m = material(p, 0.3, 0.8, 1);
      const r = p.op(RECT);
      p.link(clear, "trigger", ax, "exe").link(ax, "Next", ay, "exe").link(ay, "Next", t, "render");
      p.link(t, "trigger", m, "render").link(m, "trigger", r, "render");
      p.link(ax, "result", t, "posX").link(ay, "result", t, "posY");
      return p.json();
    },
  },
  {
    // t/5 through Ease (linear; Cubic In with Min 0, Max 1; Expo Out with Min 1, Max 0) moves three
    // squares along x
    id: "math2-ease",
    covers: ["Ops.Math.Ease", RECT],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const fifth = p.op("Ops.Math.Divide", { number2: 2.5 });
      p.link(timer, "Time", fifth, "number1");
      [{}, { Easing: "Cubic In" }, { Easing: "Expo Out", Min: 1, Max: 0 }].forEach((values, i) => {
        const ease = p.op("Ops.Math.Ease", values);
        const s = p.op("Ops.Math.Subtract", { number2: 0.5 });
        p.link(fifth, "result", ease, "Value").link(ease, "Result", s, "number1");
        const t = p.op(TRANSFORM, { posY: 0.5 - i * 0.5, scale: 0.15 });
        const m = material(p, 0.9, 0.4 + i * 0.25, 0.3);
        const r = p.op(RECT);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(s, "result", t, "posX");
      });
      return p.json();
    },
  },
  // --- trig ---
  {
    // TriggerButton -> TriggerSend "a": both TriggerReceive "a" draw (green left, yellow middle),
    // Send's Next -> TriggerExtender draws the blue square right. TriggerReceive "b" has no sender
    // (red, never drawn). Ui ops (Area, Comment_v2) are present and draw nothing.
    id: "trig-named-triggers",
    covers: ["Ops.Trigger.TriggerSend", "Ops.Trigger.TriggerReceive", "Ops.Trigger.TriggerButton", "Ops.Trigger.TriggerExtender", "Ops.Ui.Area", "Ops.Ui.Comment_v2", RECT],
    frames: [1, 10],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      p.op("Ops.Ui.Area", { Title: "area" });
      p.op("Ops.Ui.Comment_v2", { title: "hello", text: "comment" });
      const recA = p.op("Ops.Trigger.TriggerReceive", { "Named Trigger": "a" });
      const recB = p.op("Ops.Trigger.TriggerReceive", { "Named Trigger": "b" });
      const btn = p.op("Ops.Trigger.TriggerButton");
      const send = p.op("Ops.Trigger.TriggerSend", { "Named Trigger": "a" });
      const recA2 = p.op("Ops.Trigger.TriggerReceive", { "Named Trigger": "a" });
      const ext = p.op("Ops.Trigger.TriggerExtender");
      p.link(clear, "trigger", btn, "Trigger").link(btn, "Next", send, "Trigger").link(send, "Next", ext, "Execute");
      const a = logicRect(p, null, 0, { posX: -0.6, scale: 0.3 }, [0.2, 0.9, 0.3]);
      const a2 = logicRect(p, null, 0, { posX: 0, scale: 0.3 }, [0.9, 0.9, 0.2]);
      const b = logicRect(p, null, 0, { posY: 0.6, scale: 0.3 }, [1, 0, 0]);
      const e = logicRect(p, null, 0, { posX: 0.6, scale: 0.3 }, [0.2, 0.4, 1]);
      p.link(recA, "Triggered", a.t, "render").link(recA2, "Triggered", a2.t, "render").link(recB, "Triggered", b.t, "render").link(ext, "Next", e.t, "render");
      return p.json();
    },
  },
  {
    // Left: TriggerNumber copies 0.8 on trigger -> square posY (and through VizNumber to green).
    // Middle: IfEqualsThen (toggle == 1): green square (then) / magenta square (else), toggle flips
    // every 20 frames. Right: TriggerOnChangeNumber on the toggle counts changes (square size).
    // Bottom: TriggerString "x" -> TriggerOnChangeString fires once (count 1 -> small square).
    id: "trig-value-ops",
    covers: ["Ops.Trigger.TriggerNumber", "Ops.Trigger.IfEqualsThen", "Ops.Value.TriggerOnChangeNumber", "Ops.Trigger.TriggerString", "Ops.Trigger.TriggerOnChangeString", "Ops.Ui.VizNumber", "Ops.Trigger.TriggerCounter", RECT],
    frames: [1, 19, 20, 40, 65],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const toggle = frameToggle(p, seq, "trigger 0");
      // TriggerNumber
      const tn = p.op("Ops.Trigger.TriggerNumber", { Number: 0.8 });
      const viz = p.op("Ops.Ui.VizNumber");
      const left = logicRect(p, null, 0, { posX: -0.6, scale: 0.2 }, [0.3, 0, 0.3]);
      p.link(seq, "trigger 1", tn, "Set").link(tn, "Next", left.t, "render").link(tn, "Out Value", left.t, "posY");
      p.link(tn, "Out Value", viz, "Number").link(viz, "Result", left.m, "g");
      // IfEqualsThen
      const ife = p.op("Ops.Trigger.IfEqualsThen", { "Value 2": 1 });
      p.link(toggle, "result", ife, "Value 1").link(seq, "trigger 2", ife, "exe");
      const th = logicRect(p, null, 0, { posX: 0, posY: 0.3, scale: 0.2 }, [0.2, 0.9, 0.3]);
      const el = logicRect(p, null, 0, { posX: 0, posY: -0.3, scale: 0.2 }, [0.9, 0.2, 0.9]);
      p.link(ife, "then", th.t, "render").link(ife, "else", el.t, "render");
      // TriggerOnChangeNumber -> counter
      const ocn = p.op("Ops.Value.TriggerOnChangeNumber");
      const cnt = p.op("Ops.Trigger.TriggerCounter");
      p.link(toggle, "result", ocn, "Value").link(ocn, "Next", cnt, "exe");
      logicCountRect(p, seq, 3, cnt, "timesTriggered", 0.6, 0.3, [0.2, 0.6, 1]);
      // TriggerString -> TriggerOnChangeString -> counter
      const ts = p.op("Ops.Trigger.TriggerString", { String: "x" });
      const ocs = p.op("Ops.Trigger.TriggerOnChangeString");
      const cnt2 = p.op("Ops.Trigger.TriggerCounter");
      p.link(seq, "trigger 4", ts, "Trigger").link(ts, "Result", ocs, "String").link(ocs, "Changed", cnt2, "exe");
      logicCountRect(p, seq, 5, cnt2, "timesTriggered", 0.6, -0.5, [1, 0.6, 0.2]);
      return p.json();
    },
  },
  {
    // DelayedTrigger (delay 0.5 s) fired once at the start (TriggerOnce): "Delaying" makes the left
    // square red while waiting; its "next" fires TriggerOnce #2 which turns the right square green.
    id: "trig-delayed",
    covers: ["Ops.Trigger.DelayedTrigger", "Ops.Trigger.TriggerOnce", "Ops.Ui.VizTexture", RECT],
    frames: [1, 10, 20, 40, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      p.op("Ops.Ui.VizTexture");
      const once = p.op("Ops.Trigger.TriggerOnce");
      const dt = p.op("Ops.Trigger.DelayedTrigger", { delay: 0.5 });
      const once2 = p.op("Ops.Trigger.TriggerOnce");
      p.link(seq, "trigger 0", once, "Exec").link(once, "Next", dt, "exe").link(dt, "next", once2, "Exec");
      const l = logicRect(p, seq, 1, { posX: -0.5, scale: 0.4 }, [0.2, 0.2, 0.2]);
      const r = logicRect(p, seq, 2, { posX: 0.5, scale: 0.4 }, [0.2, 0.2, 0.2]);
      p.link(dt, "Delaying", l.m, "r").link(once2, "Was Triggered", r.m, "g");
      return p.json();
    },
  },
  // --- vars2 ---
  {
    // a parsed JSON object through VarSetObject_v2/VarGetObject_v2 (getter created first): square 1
    // at x=-0.5, scale from the string "0.3", green from nested.g (ObjectGetObject_v2), blue from
    // Found of a missing key (0); square 2 at x=nested.x, blue from Found of "x" (1); the string
    // "name" (ObjectGetString) as text
    id: "vars2-object-json",
    covers: ["Ops.Vars.VarSetObject_v2", "Ops.Vars.VarGetObject_v2", "Ops.Json.ParseObject_v2", "Ops.Json.ObjectGetNumber_v2", "Ops.Json.ObjectGetObject_v2", "Ops.Json.ObjectGetString", RECT, "Ops.Gl.Meshes.TextMesh_v2"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const get = p.op("Ops.Vars.VarGetObject_v2", { Variable: "obj" });
      const parse = p.op("Ops.Json.ParseObject_v2", { "JSON String": '{"x":-0.5,"size":"0.3","nested":{"g":0.8,"x":0.6},"name":"json text"}' });
      const set = p.op("Ops.Vars.VarSetObject_v2", { Variable: "obj" });
      p.link(parse, "Result", set, "Value");
      const num = (from: string, port: string, key: string) => {
        const o = p.op("Ops.Json.ObjectGetNumber_v2", { Key: key });
        p.link(from, port, o, "Data");
        return o;
      };
      const nested = p.op("Ops.Json.ObjectGetObject_v2", { Key: "nested" });
      p.link(get, "Value", nested, "Object");
      const r1 = varsRect(p, seq, 0, { posY: 0.45 }, [0.9, 0.2, 0.9]);
      p.link(num(get, "Value", "x"), "Result", r1.transform, "posX");
      p.link(num(get, "Value", "size"), "Result", r1.transform, "scale");
      p.link(num(nested, "Result", "g"), "Result", r1.material, "g");
      p.link(num(get, "Value", "missing"), "Found", r1.material, "b");
      const r2 = varsRect(p, seq, 1, { posY: 0.45, scale: 0.2 }, [0.9, 0.5, 0.1]);
      p.link(num(nested, "Result", "x"), "Result", r2.transform, "posX");
      p.link(num(get, "Value", "x"), "Found", r2.material, "b");
      const str = p.op("Ops.Json.ObjectGetString", { Key: "name" });
      p.link(get, "Value", str, "data");
      const t = p.op(TRANSFORM, { posY: -0.5, scale: 0.35 });
      const text = p.op("Ops.Gl.Meshes.TextMesh_v2", { r: 1, g: 0.9, b: 0.3 });
      p.link(seq, "trigger 2", t, "render").link(t, "trigger", text, "Render");
      p.link(str, "Result", text, "Text");
      return p.json();
    },
  },
  {
    // a random array (seed steps with the timer) through VarSetArray_v2, read by VarGetArray_v2
    // (created before the setter); two squares placed by entries 0 and 1
    id: "vars2-array-v2",
    covers: ["Ops.Vars.VarSetArray_v2", "Ops.Vars.VarGetArray_v2", "Ops.Array.RandomNumbersArray_v4", "Ops.Array.Array3GetNumbers"],
    frames: [1, 40, 80, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const get = p.op("Ops.Vars.VarGetArray_v2", { Variable: "pts" });
      const timer = p.op("Ops.Anim.Timer_v2");
      const mul = p.op("Ops.Math.Multiply", { number2: 1.5 });
      const int = p.op("Ops.Number.Integer");
      const rnd = p.op("Ops.Array.RandomNumbersArray_v4", { "Num Values": 4, Mode: "ABC", "Min A": 0, "Min B": 0, "Min C": 0 });
      const set = p.op("Ops.Vars.VarSetArray_v2", { Variable: "pts" });
      p.link(timer, "Time", mul, "number1").link(mul, "result", int, "Integer").link(int, "Number out", rnd, "Random Seed ");
      p.link(rnd, "Array Out", set, "Value");
      [0, 1].forEach((i) => {
        const pick = p.op("Ops.Array.Array3GetNumbers", { Index: i });
        const sx = p.op("Ops.Math.Multiply", { number2: 2 });
        const sy = p.op("Ops.Math.Multiply", { number2: 1.4 });
        const ox = p.op("Ops.Math.Sum", { number2: -1 });
        const oy = p.op("Ops.Math.Sum", { number2: -0.7 });
        const r = varsRect(p, seq, i, { scale: 0.25 }, i ? [0.3, 0.5, 1] : [1, 0.4, 0.2]);
        p.link(get, "Value", pick, "Array");
        p.link(pick, "X", sx, "number1").link(sx, "result", ox, "number1").link(ox, "result", r.transform, "posX");
        p.link(pick, "Y", sy, "number1").link(sy, "result", oy, "number1").link(oy, "result", r.transform, "posY");
        p.link(pick, "Z", r.material, "g");
      });
      return p.json();
    },
  },
  {
    // ColorTexture (red follows the timer) through VarSetTexture_v2 / VarGetTexture_v2 (getter
    // created first), shown with FullscreenRectangle (Fit); an unknown texture variable on the right
    id: "vars2-texture",
    covers: ["Ops.Vars.VarSetTexture_v2", "Ops.Vars.VarGetTexture_v2", "Ops.Gl.Textures.ColorTexture", FULLSCREEN],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.2, 0.4);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const get = p.op("Ops.Vars.VarGetTexture_v2", { Variable: "tex" });
      const timer = p.op("Ops.Anim.Timer_v2");
      const tex = p.op("Ops.Gl.Textures.ColorTexture", { g: 0.6, b: 0.2, a: 1 });
      p.link(timer, "Time", tex, "r");
      const set = p.op("Ops.Vars.VarSetTexture_v2", { Variable: "tex" });
      p.link(tex, "texture_out", set, "Value");
      const fs = p.op(FULLSCREEN, { Scale: "Fit" });
      p.link(seq, "trigger 0", fs, "render").link(get, "Value", fs, "Texture");
      return p.json();
    },
  },
  // --- fxcolor ---
  ...((): OpCase[] => {
    Object.assign(TRIGGER_IN, { "Vibrance": "Render", "Alpha": "Render", "Math.RgbTransform_v2": "Render", "Math.RgbMath": "Render", "Math.Normalize": "Render" });
    Object.assign(TRIGGER_OUT, { "Vibrance": "Trigger", "Alpha": "Next" });
    const grad: [string, Record<string, any>][] = [["WaveformGradient_v4", { Mode: "Square", Frequency: 1.5, "Pow factor": 0.75, Rotate: 0.25 }]];
    return [
      icCase("fxcolor-vibrance-gamma-balance", "photo.jpg", [["Vibrance", { amount: 3 }], ["GammaCorrection_v2", { "Gamma correction": 1.4, "Multiply texture": 1.2, Amount: 0.8 }], ["ColorBalance_v2", { Tone: "Midtones", r: 3, g: -1, b: 2 }]]),
      icCase("fxcolor-desaturate-mask", "photo.jpg", [["Desaturate", { amount: 1, "Invert Mask": true }]], { side: grad, sideTo: [[0, "Mask"]] }),
      icCase("fxcolor-hsv-channel", "testcard.png", [["RgbToHsvTexture", { "Output RGB": "HSB" }], ["ColorChannel_v3", { ChannelR: "B", ChannelG: "R", ChannelB: "1", ChannelA: "1" }]]),
      icCase("fxcolor-maprange-normalize-alpha", "photo.jpg", [["Math.ColorMapRange", { "Old Min": 0.2, "Old Max": 0.7, "New Min": 0.1, "New Max": 0.9, A: true }], ["Math.Normalize", { Fade: 0.5, Safe: true }], ["Alpha", { Method: "Mul", Amount: 0.5 }]]),
      icCase("fxcolor-rgbtransform", "photo.jpg", [["Math.RgbTransform_v2", { "Pos X": 0.2, "Scale Y": 0.6, "Rotation Z": 20 }]]),
      icCase("fxcolor-rgbmath-texture", "photo.jpg", [["Math.RgbMath", { Operation: "c+x", "Multiply Texture": 0.5, "A Active": true }]], { side: grad, sideTo: [[0, "Texture"]] }),
      icCase("fxcolor-pixelcolor-blend", "photo.jpg", [["PixelColor", { "Pos X": 0.3, "Pos Y": 0.6, Amount: 0.7, "Blend Mode": "multiply" }]], { side: [["WaveformGradient_v4", { Mode: "Sine", Frequency: 0.7 }]], sideTo: [[0, "Source Texture"]] }),
      icCase("fxcolor-lutmap", "photo.jpg", [["LUTMap", { Amount: 0.8 }]], { side: grad, sideTo: [[0, "LUT Image"]] }),
    ];
  })(),
  // --- fxfilter ---
  ...fxfilterCases(),
  // --- fxgen ---
  ...(() => {
    Object.assign(TRIGGER_IN, { "Stripes_v4": "Render", "CircleTexture_v4": "Render" });
    Object.assign(TRIGGER_OUT, { "CircleTexture_v4": "Next" });
    return [
      icCase("fxgen-checker-stripes-grid", "testcard.png", [
        ["CheckerBoard_v2", { "Blend Mode": "multiply", Amount: 0.7, Square: false, "Num X": 6, "Num Y": 4, Rotate: 0.1, Centered: false }],
        ["Stripes_v4", { "Blend Mode": "add", Amount: 0.5, Num: 8, Width: 0.3, Rotate: 0.25, Offset: 0.2, Circular: true, r: 0.9, g: 0.2, b: 0.4 }],
        ["GridTexture_v2", { Amount: 0.35, "Line thickness X": 0.5, "Line thickness Y": 0.6, "Cells X": 12, "Cells Y": 7, Rotate: 0.05, "Offset X": 0.1, "Line red": 0.1, "Line green": 1, "Line Blue": 0.3 }],
      ]),
      icCase("fxgen-circle-rect-shapes", "photo.jpg", [
        ["CircleTexture_v4", { Size: 0.3, Inner: 0.2, "Pos X": 0.2, "Pos Y": -0.1, fallOff: "SmoothStep", "fade Out": 0.3, r: 1, g: 0.5, b: 0.1, a: 1 }],
        ["RectangleTexture_v5", { Coordinates: "-1-1", Center: true, X: -0.4, Y: 0.3, Width: 0.5, Height: 0.4, Rotate: 20, roundness: 0.3, r: 0.2, g: 0.4, b: 1, Amount: 0.8 }],
        ["Shapes2d_v2", { Shape: "hexagon", "Offset X": 0.25, "Offset Y": 0.2, fillShape: false, "Line thickness": 3, width: 0.3, height: 0.3, Rotate: 0.2, r: 0.1, g: 1, b: 0.6 }],
      ]),
      icCase("fxgen-plasma-wave", null, [
        ["Plasma_v2", { Width: 8, Height: 6, Mul: 1.5, X: 0.3, Time: 2.5, Greyscale: false, "Offset Time": "None" }],
        ["Waveform_v3", { Waveform: "Triangle", Amplitude: 0.3, Frequency: 3, "Line Width": 0.08, "Line Glow": 0.05, "Offset Y": 0.4, r: 1, g: 0.9, b: 0.2 }],
      ]),
    ];
  })(),
  // --- fxkey ---
  fxkeyCase("fxkey-chroma-alphamask", "testcard.png", [["ChromaKeyAlpha", { R: 1, G: 1, B: 1, WeightMul: 0.5 }], ["AlphaMask_v2", { method: "green", Method: "Mul", Invert: true, Amount: 0.8 }, { image: "photo.jpg" }]]),
  fxkeyCase("fxkey-round-modulo", "photo.jpg", [["Math.Round", { Multiplier: 4, Amount: 0.9 }], ["TexMathModulo", { modulo: 0.6, Amount: 0.8, "Blend Mode": "add" }]]),
  fxkeyCase("fxkey-lumakey-compare", "testcard.png", [["LumaKey_v3", { "Black White": true, Invert: true, "Threshold low ": 0.3, "Threshold high": 0.8 }], ["Math.TexMathCompare", { Comparison: "<", Result: "0,pass", Number: 0.5, "A Active": true }]]),
  fxkeyCase("fxkey-mix", "testcard.png", [["Mix", { Fade: 0.3 }, { "Texture 1": "photo.jpg", "Texture 2": "alpha.png" }]]),
  fxkeyCase("fxkey-texture-difference", "testcard.png", [["TextureDifference_v2", { Threshold: 0.1 }, { "Texture 1": "testcard.png", "Texture 2": "photo.jpg" }]]),
  fxkeyCase("fxkey-pixel-difference", "photo.jpg", [["PixelDifference", { Strength: 8, Step: 2, Blue: "Vertical Luminance", "Green Flip": true }]]),
  fxkeyCase("fxkey-float32-to-rgbe", "photo.jpg", [["Float32ToRgbeTexture", {}]]),
  fxkeyCase("fxkey-rgbe-to-float32", "testcard.png", [["Math.RgbeToFloat32Texture", {}]]),
  fxkeyCase("fxkey-depth-texture", "photo.jpg", [["DepthTexture_v2", { farplane: 5, nearplane: 0.5, Amount: 0.7, "Blend Mode": "multiply" }, { image: "testcard.png" }]]),
  fxkeyCase("fxkey-depth-focus", "testcard.png", [["DepthTextureFocus_v2", { Focus: 0.4, Width: 0.3, farplane: 2, Invert: true }, { "Depth Texture": "photo.jpg" }]]),
  // --- fxnoise ---
  fxnoiseCase("fxnoise-tri-value-grain", "photo.jpg", [
    ["TriangleNoise_v2", { scale: 6, angle: 30, Add: 0.2, "Blend Mode": "multiply", Amount: 0.8 }, "Render", "Next"],
    ["ValueNoise_v2", { Scale: 12, X: 0.3, Z: 0.5, "Blend Mode": "add", Amount: 0.4 }, "render", "trigger"],
    ["Grain", { Animated: false, Amount: 0.5, Variance: 0.7, Mean: 0.1 }, "Render", "Next"],
  ]),
  fxnoiseCase("fxnoise-polka-gabor", "testcard.png", [
    ["GaborNoise", { Channels: "RGB", Phase: 2.5, Scale: 6, X: 0.2, Amount: 0.35, "Blend Mode": "screen" }, "Render", "Next"],
    ["PolkaDotNoise_v2", { Scale: 8, Threshold: 0.4, "Radius Low": 0.1, "Blend Mode": "multiply" }, "Render", "Next"],
  ]),
  fxnoiseCase("fxnoise-hex-shard-voronoise", "photo.jpg", [
    ["HexagonNoise_v2", { RGB: true, Scale: 6, Seed: 1.3, Amount: 0.6, "Blend Mode": "difference" }, "Render", "Next"],
    ["Shardnoise", { Harmonics: "3", Scale: 5, Round: true, Amount: 0.5, "Blend Mode": "overlay" }, "Render", "Next"],
    ["Voronoise_v2", { Num: 12, seed: 2, "Draw Isolines": true, "Draw Center": 0.3, Fill: "Gradient", Amount: 0.6 }, "Render", "Trigger"],
  ]),
  fxnoiseCase("fxnoise-pixel-simplex", "testcard.png", [
    ["PixelNoise_v3", { RGB: true, "Num X": 16, "Num Y": 9, Seed: 3, Centered: true, Amount: 0.5 }, "Render", "Next"],
    ["SimplexNoise_v2", { Harmonics: "3", scale: 4, x: 0.5, time: 1.2, Amount: 0.6, "Blend Mode": "add" }, "render", "trigger"],
  ]),
  fxnoiseCase("fxnoise-layer-worley", "photo.jpg", [
    ["LayerNoise_v3", { mode: "logarithmic", RGBA: true, scale: 4, layers: 4, factor: 0.5, Amount: 0.6 }, "render", "trigger"],
    ["WorleyNoise_v2", { Scale: 4, Harmonics: "2", RangeA: 0.2, RangeB: 0.6, Amount: 0.6, "Blend Mode": "lighten" }, "render", "trigger"],
  ]),
  // --- fxuv ---
  ...((): OpCase[] => {
    const io: Record<string, [string, string]> = { Twirl_v4: ["Render", "Next"], RGBOffset_v2: ["Render", "trigger"] };
    const fx = (id: string, base: string, effects: [string, Record<string, any>][], textures: [number, string, string][] = []): OpCase => ({
      id,
      covers: [COMPOSE, FULLSCREEN, "Ops.Gl.Texture_v3", ...effects.map(([n]) => IC + n)],
      patch: () => {
        const p = new PatchBuilder();
        const loop = p.op(MAINLOOP);
        const seq = p.op("Ops.Trigger.Sequence");
        p.link(loop, "trigger", seq, "exe");
        const ic = p.op(COMPOSE);
        const fs = p.op(FULLSCREEN, { Scale: "Stretch" });
        p.link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", fs, "render").link(ic, "texture_out", fs, "Texture");
        p.link(p.op("Ops.Gl.Texture_v3", { File: base }), "Texture", ic, "Base Texture");
        let prev = ic, prevOut = "Next";
        const ids = effects.map(([name, values]) => {
          const op = p.op(IC + name, values);
          p.link(prev, prevOut, op, io[name]?.[0] ?? "render");
          prev = op;
          prevOut = io[name]?.[1] ?? "trigger";
          return op;
        });
        for (const [i, port, file] of textures) p.link(p.op("Ops.Gl.Texture_v3", { File: file }), "Texture", ids[i], port);
        return p.json();
      },
    });
    return [
      fx("fxuv-flip-bulge-polar", "testcard.png", [["Flip", { X: true }], ["BulgePinch", { Radius: 0.4, Strength: 0.7, "Center X": 0.4 }], ["PolarCoords", { "Radius Inner": 0.2, "Radius Outer": 0.9, Crop: true }]]),
      fx("fxuv-twirl-mirror", "photo.jpg", [["Twirl_v4", { "Twist amount": 300, Radius: 0.4, "Center X": 0.1, "Center Y": -0.1 }], ["Mirror", { axis: "Y", width: 0.4, offset: 0.1, flip: true }]]),
      fx("fxuv-repeat-rotate", "testcard.png", [["RepeatTexture_v2", { x: 2, y: 3, Clear: false }], ["RotateTexture_v2", { Rotate: 0.3, Crop: false, "Blend Mode": "average", Amount: 0.8 }]]),
      fx("fxuv-repeat-mul-rotate-mul", "testcard.png", [["RepeatTexture_v2", { x: 4, y: 2 }], ["RotateTexture_v2", { Rotate: 0.2 }]], [[0, "Multiply", "photo.jpg"], [1, "Multiplier", "photo.jpg"]]),
      fx("fxuv-skew-scale", "photo.jpg", [["SkewStretchImage_v2", { "Stretch Top": 0.6, "Stretch Left": 1.3, "Stretch Right": 0.8 }], ["ScaleTexture_v3", { "Scale X": 0.7, "Scale Y": 1.2, "offset X": 0.1, "center Y": 0.4, Clear: false }]]),
      fx("fxuv-scale-mul", "testcard.png", [["ScaleTexture_v3", { "Scale X": 2, "Scale Y": 2 }]], [[0, "Multiplier", "photo.jpg"]]),
      fx("fxuv-displace-rgboffset", "photo.jpg", [["PixelDisplacement_v4", { "amount X": 0.3, "amount Y": 0.1, Input: "RedGreen", Wrap: "Repeat", "Pixel Mapping": "Repeat" }], ["RGBOffset_v2", { "Red offset X": 0.02, "Blue offset Y": -0.03, "Green amount": 0.8 }]], [[0, "displaceTex", "testcard.png"]]),
      fx("fxuv-patternlookup-interlace", "photo.jpg", [["PatternLookup_v2", { Parts: 4, Columns: 40, "Atlas Inset": 0.05 }], ["Interlace", { amount: 0.7, "Line Size": 6, "X or Y": true, Displacement: 0.3 }]], [[0, "Atlas", "testcard.png"]]),
    ];
  })(),
  // --- gl2 ---
  {
    // A red cube in front, then a larger green cube behind it. Left: drawn directly, the red cube
    // hides the middle of the green one (depth test). Right: ClearDepth before the green cube, so
    // it is drawn over the red one.
    id: "gl2-cleardepth",
    covers: ["Ops.Gl.ClearDepth", CUBE, TRANSFORM],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      gl2DepthPair(p, seq, 0, -0.9, false);
      gl2DepthPair(p, seq, 2, 0.9, true);
      return p.json();
    },
  },
  {
    // SwitchTextures_v2 shown with FullscreenRectangle: num 20 (out of range) falls back to texture0,
    // blue over the whole canvas; num 1 picks the pink texture1 as a centred square (Fit); num 7 (Offset 1) has no
    // texture linked and gets the empty transparent texture, so the right square stays blue.
    id: "gl2-switchtextures",
    covers: ["Ops.Gl.Textures.SwitchTextures_v2", "Ops.Gl.Textures.ColorTexture", FULLSCREEN],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.5, 0.2);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const blue = p.op("Ops.Gl.Textures.ColorTexture", { r: 0.1, g: 0.2, b: 0.9, a: 1 });
      const pink = p.op("Ops.Gl.Textures.ColorTexture", { r: 0.9, g: 0.3, b: 0.6, a: 1 });
      const views: [number, Record<string, any>][] = [[20, { Scale: "Stretch" }], [1, { Scale: "Fit", Offset: 0 }], [7, { Scale: "Fit", Offset: 1 }]];
      views.forEach(([num, view], i) => {
        const sw = p.op("Ops.Gl.Textures.SwitchTextures_v2", { num });
        p.link(blue, "texture_out", sw, "texture0").link(pink, "texture_out", sw, "texture1");
        const rect = p.op(FULLSCREEN, view);
        p.link(seq, `trigger ${i}`, sw, "exec").link(sw, "Next", rect, "render").link(sw, "texture", rect, "Texture");
      });
      return p.json();
    },
  },
  {
    // CanvasInfo (640x360): Aspect Ratio 1.78 drives the rectangle width, Landscape (1) its green,
    // height/1000 (0.36) its height and Pixel Ratio (1) its blue.
    id: "gl2-canvasinfo",
    covers: ["Ops.Gl.CanvasInfo", "Ops.Math.Multiply", MATERIAL, RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const info = p.op("Ops.Gl.CanvasInfo");
      const m = material(p, 0.9, 0, 0);
      const scale = p.op("Ops.Math.Multiply", { number2: 0.001 });
      const rect = p.op(RECT);
      p.link(info, "Aspect Ratio", rect, "width").link(info, "Landscape", m, "g").link(info, "Pixel Ratio", m, "b");
      p.link(info, "height", scale, "number1").link(scale, "result", rect, "height");
      p.link(clear, "trigger", m, "render").link(m, "trigger", rect, "render");
      return p.json();
    },
  },
  {
    // Camera: a perspective camera at eye (3, 2, 4) looking at the origin, panned 10 degrees and
    // trucked 0.5, draws an orange cube with a blue rectangle at x 1.5; an orthogonal camera
    // (fov 28 -> +-2 units wide) seen from above-front draws the same pair over it.
    id: "gl2-camera",
    covers: ["Ops.Gl.Matrix.Camera", CUBE, RECT, MATERIAL, TRANSFORM],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const cams: Record<string, any>[] = [
        { "eye X": 3, "eye Y": 2, "eye Z": 6, pan: 10, truck: 1.5 },
        { "projection mode": "ortogonal", fov: 28, "eye X": 2.5, "eye Y": 3, "eye Z": 3, "center X": 2.5 },
      ];
      cams.forEach((values, i) => {
        const cam = p.op("Ops.Gl.Matrix.Camera", values);
        const inner = p.op("Ops.Trigger.Sequence");
        const m1 = material(p, 0.9, 0.5, 0.2 + i * 0.6);
        const cube = p.op(CUBE);
        const m2 = material(p, 0.2, 0.6, 1);
        const t = p.op(TRANSFORM, { posX: 1.5 });
        const rect = p.op(RECT);
        p.link(seq, `trigger ${i}`, cam, "render").link(cam, "trigger", inner, "exe");
        p.link(inner, "trigger 0", m1, "render").link(m1, "trigger", cube, "Render");
        p.link(inner, "trigger 1", t, "render").link(t, "trigger", m2, "render").link(m2, "trigger", rect, "render");
      });
      return p.json();
    },
  },
  {
    // Camera_v2 inside a Camera (eye 0,0,5 rolled 20 degrees): with Identity (default) the outer view matrix is
    // dropped, without it the two multiply. Left half: Identity on, right: off (different eye/tilt each).
    id: "gl2-camera-v2",
    covers: ["Ops.Gl.Matrix.Camera_v2", "Ops.Gl.Matrix.Camera", CUBE, MATERIAL, TRANSFORM],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const outer = p.op("Ops.Gl.Matrix.Camera", { roll: 20 });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", outer, "render").link(outer, "trigger", seq, "exe");
      [true, false].forEach((identity, i) => {
        const cam = p.op("Ops.Gl.Matrix.Camera_v2", { Identity: identity, "eye X": 2 - i * 4, "eye Y": 2, "eye Z": 5, tilt: 5 * i, fov: 40 });
        const t = p.op(TRANSFORM, { posX: -1.2 + i * 2.4 });
        const m = material(p, 0.9, 0.5 + i * 0.3, 0.2 + i * 0.6);
        const cube = p.op(CUBE);
        p.link(seq, `trigger ${i}`, cam, "render").link(cam, "trigger", t, "render").link(t, "trigger", m, "render").link(m, "trigger", cube, "Render");
      });
      return p.json();
    },
  },
  // --- gl3 ---
  {
    // VertexDisplacementMap_v4 (same ports as v5; normal is the normalized Sobel gradient added to norm).
    // Left: BasicMaterial, "+" along Y, colourised. Right: LambertMaterial_v2 tilted back, along normals, Calc Normals.
    id: "gl3-vertexdisplacement-v4",
    covers: ["Ops.Gl.ShaderEffects.VertexDisplacementMap_v4", "Ops.Gl.Phong.LambertMaterial_v2", MATERIAL, "Ops.Gl.Texture_v3", RECT, TRANSFORM],
    frames: [2, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.1);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      const photo = p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" });
      p.link(clear, "trigger", seq, "exe");
      const grid = { "num columns": 30, "num rows": 30 };
      const a = gl3Displaced(p, seq, 0, { posX: -0.85, posY: -0.2, scale: 0.9 }, [MATERIAL, "render", "trigger"], { r: 0.9, g: 0.9, b: 1, a: 1 },
        { Mode: "+", Axis: "Y", colorize: true, "Colorize Min": 0.3, "Colorize Max": 1 }, grid);
      p.link(photo, "Texture", a.displace, "Texture");
      materialsTimer(p, timer, 0.4, a.displace, "Extrude");
      const b = gl3Displaced(p, seq, 1, { posX: 0.85, rotX: -55, scale: 0.9 }, ["Ops.Gl.Phong.LambertMaterial_v2", "Execute", "next"], { "Diffuse R": 1, "Diffuse G": 0.7, "Diffuse B": 0.4 },
        { Mode: "Norm", Extrude: 0.25, Channel: "R", "Calc Normals": true, Scale: 1.5 }, grid);
      p.link(photo, "Texture", b.displace, "Texture");
      materialsTimer(p, timer, 30, b.transform, "rotZ");
      return p.json();
    },
  },
  {
    // PerlinAreaDeform_v4 on 40x40 rectangles. Left: BasicMaterial, "Add Z" bump around (0.3, 0.2), Scroll X from
    // the timer, seen tilted back. Right: LambertMaterial_v2, "Add XYZ" with Calc Normals, Strength 0.4.
    id: "gl3-perlinareadeform-v4",
    covers: ["Ops.Gl.ShaderEffects.PerlinAreaDeform_v4", "Ops.Gl.Phong.LambertMaterial_v2", MATERIAL, RECT, TRANSFORM],
    frames: [2, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.1);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const grid = { "num columns": 40, "num rows": 40 };
      const a = gl3Deformed(p, seq, 0, { posX: -0.85, rotX: -50, scale: 0.9 }, [MATERIAL, "render", "trigger"], { r: 0.6, g: 0.9, b: 1, a: 1 },
        { Output: "Add Z", x: 0.3, y: 0.2, Size: 0.8, Strength: 0.5, Scale: 3 }, grid);
      materialsTimer(p, timer, 0.5, a.deform, "Scroll X");
      gl3Deformed(p, seq, 1, { posX: 0.85, rotX: -50, scale: 0.9 }, ["Ops.Gl.Phong.LambertMaterial_v2", "Execute", "next"], { "Diffuse R": 1, "Diffuse G": 0.7, "Diffuse B": 0.4 },
        { Output: "Add XYZ", "Calc Normals": true, Size: 1, Strength: 0.4, Scale: 2, Falloff: 0.8 }, grid);
      return p.json();
    },
  },
  {
    // Line: a static diagonal (white) and one whose end point moves with the timer (yellow, Y 2 linked).
    id: "gl3-line",
    covers: ["Ops.Gl.Meshes.Line", MATERIAL, TRANSFORM],
    frames: [2, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.1);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const m1 = p.op(MATERIAL, { r: 1, g: 1, b: 1, a: 1 });
      const l1 = p.op("Ops.Gl.Meshes.Line", { "X 1": -1.5, "Y 1": -0.8, "X 2": 1.2, "Y 2": 0.9, "Z 2": 0 });
      p.link(seq, "trigger 0", m1, "render").link(m1, "trigger", l1, "Render");
      const m2 = p.op(MATERIAL, { r: 1, g: 0.8, b: 0.1, a: 1 });
      const l2 = p.op("Ops.Gl.Meshes.Line", { "X 1": -1.5, "Y 1": 0.5, "X 2": 1.5, "Z 1": 0, "Z 2": 0 });
      p.link(seq, "trigger 1", m2, "render").link(m2, "trigger", l2, "Render");
      materialsTimer(p, timer, -1, l2, "Y 2");
      return p.json();
    },
  },
  {
    // LinesArray: 12x6 horizontal line rows on xy (left, pivot left), and a logarithmic 8x10 grid on xz tilted (right).
    id: "gl3-linesarray",
    covers: ["Ops.Gl.Meshes.LinesArray", MATERIAL, TRANSFORM],
    frames: [30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.1, 0.1);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const t1 = p.op(TRANSFORM, { posX: -1.6 });
      const m1 = p.op(MATERIAL, { r: 0.4, g: 1, b: 0.6, a: 1 });
      const a1 = p.op("Ops.Gl.Meshes.LinesArray", { width: 1.4, height: 1.2, "pivot x": "left", "num columns": 12, "num rows": 6 });
      p.link(seq, "trigger 0", t1, "render").link(t1, "trigger", m1, "render").link(m1, "trigger", a1, "render");
      const t2 = p.op(TRANSFORM, { posX: 0.9, rotX: 30 });
      const m2 = p.op(MATERIAL, { r: 1, g: 0.5, b: 0.3, a: 1 });
      const a2 = p.op("Ops.Gl.Meshes.LinesArray", { width: 1.4, height: 1.4, axis: "xz", Logarithmic: true, "num columns": 8, "num rows": 10 });
      p.link(seq, "trigger 1", t2, "render").link(t2, "trigger", m2, "render").link(m2, "trigger", a2, "render");
      return p.json();
    },
  },
  {
    // PhongMaterial_v6 under a directional light and a strong green AmbientLight_v4: v6's ambient term is not
    // multiplied by the material colour, so the red cube's shadow side turns green (v7: dark).
    id: "gl3-phong-v6",
    covers: ["Ops.Gl.Phong.PhongMaterial_v6", "Ops.Gl.Phong.DirectionalLight_v5", "Ops.Gl.Phong.AmbientLight_v4", CUBE, RECT, TRANSFORM],
    frames: [2, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.05, 0.05);
      const timer = p.op("Ops.Anim.Timer_v2");
      const dir = p.op("Ops.Gl.Phong.DirectionalLight_v5", { X: 1, Y: 1, Z: 1, R: 1, G: 1, B: 1, "Specular R": 1, "Specular G": 1, "Specular B": 1 });
      const amb = p.op("Ops.Gl.Phong.AmbientLight_v4", { R: 0.1, G: 0.6, B: 0.2, Intensity: 0.6 });
      p.link(clear, "trigger", dir, "Trigger In").link(dir, "Trigger Out", amb, "Trigger In");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(amb, "Trigger Out", seq, "exe");
      const phong: MaterialsOp = ["Ops.Gl.Phong.PhongMaterial_v6", "Trigger In", "Trigger Out"];
      const [, a, b] = lightsObjects(p, seq, [
        [{ posZ: -0.6, scale: 4 }, phong, { R: 0.5, G: 0.5, B: 0.8 }, RECT],
        [{ posX: -0.6, rotX: 25, scale: 0.55 }, phong, { R: 1, G: 0.1, B: 0.1, Shininess: 20, "Specular Amount": 1 }, CUBE],
        [{ posX: 0.6, rotX: 25, scale: 0.55 }, LIGHTS_PHONG, { R: 1, G: 0.1, B: 0.1, Shininess: 20, "Specular Amount": 1 }, CUBE],
      ]);
      materialsTimer(p, timer, 40, a.transform, "rotY");
      materialsTimer(p, timer, -40, b.transform, "rotY");
      return p.json();
    },
  },
  // --- str ---
  {
    // NumberToString_v2 rounding to 2 places, Concat_v2 with a linked number, with new line and
    // inactive, StringEditor passing its value through; each result drawn as a TextMesh row
    id: "str-number-concat",
    covers: ["Ops.String.NumberToString_v2", "Ops.String.Concat_v2", "Ops.String.StringEditor", "Ops.Gl.Meshes.TextMesh_v2"],
    patch: () => {
      const p = new PatchBuilder();
      const num = p.op("Ops.String.NumberToString_v2", { Number: 3.14159, "Decimal Places": 2 });
      const cat = p.op("Ops.String.Concat_v2", { string2: " px" });
      p.link(num, "Result", cat, "string1");
      const ed = p.op("Ops.String.StringEditor", { value: "editor" });
      const cat2 = p.op("Ops.String.Concat_v2", { string1: "top", "New Line": true });
      p.link(ed, "Result", cat2, "string2");
      const off = p.op("Ops.String.Concat_v2", { string1: "only one", Active: false });
      return strRows(p, [[num, "Result"], [cat, "result"], [cat2, "result"], [off, "result"]]);
    },
  },
  {
    // ConcatMulti_v2 with spaces (empty inputs skipped), StringCompose_v3 defaults and with a
    // linked number used twice, legacy StringNew2Old driving the legacy SwitchStringBoolean
    id: "str-multi-compose",
    covers: ["Ops.String.ConcatMulti_v2", "Ops.String.StringCompose_v3", "Ops.String.StringNew2Old", "Ops.String.SwitchStringBoolean", "Ops.Gl.Meshes.TextMesh_v2"],
    patch: () => {
      const p = new PatchBuilder();
      const multi = p.op("Ops.String.ConcatMulti_v2", { "string 0": "a", "string 2": "b", "string 3": "c", "add spaces": true });
      const comp = p.op("Ops.String.StringCompose_v3");
      const num = p.op("Ops.String.NumberToString_v2", { Number: 7.5 });
      const comp2 = p.op("Ops.String.StringCompose_v3", { Format: "$a=$b,$b", "String A": "x" });
      p.link(num, "Result", comp2, "String B");
      const n2o = p.op("Ops.String.StringNew2Old", { String: "on" });
      const sw = p.op("Ops.String.SwitchStringBoolean", { True: "switched" });
      p.link(n2o, "Result", sw, "Boolean");
      const sw2 = p.op("Ops.String.SwitchStringBoolean");
      return strRows(p, [[multi, "concat string"], [comp, "Result"], [comp2, "Result"], [sw, "Result"], [sw2, "Result"]]);
    },
  },
  // --- te ---
  // old-namespace ops (Ops.Gl.TextureEffects.*) aliased to the ImageCompose ports: same cases, renamed
  teOldName(icCase("te-texfx-hue", "photo.jpg", [["Hue", { hue: 0.33 }]]), "Hue"),
  teOldName(imageCase("te-texfx-edges", [["Noise.FBMNoise_v2", { scale: 3 }], ["EdgeDetection_v4", { Strength: 6, Width: 0.3 }], ["BarrelDistortion_v3", { Intensity: 60 }]]), "EdgeDetection_v4"),
  teOldName(imagecompose2Case("te-texfx-drawimage-transform", "photo.jpg", [["DrawImage_v3", { blendMode: "lighten", amount: 0.85, Transform: true, "Scale X": 2, "Scale Y": 2, "Position X": -0.35, "Position Y": 0.1, Rotation: 15, "Clip Repeat": true }]], { textures: [[0, "Image", "testcard.png"]] }), "DrawImage_v3"),
  // Levels v1 writes alpha 1; the waveform chain is opaque, so the pixels equal the Levels_v2 case
  teOldName(imageCase("te-texfx-levels", [["WaveformGradient_v4", { Frequency: 6, Rotate: 0.2, r: 1, g: 0.6, b: 0.2 }], ["Invert_v2", { "Invert G": false }], ["Levels_v2", { "In Min": 0.1, Midpoint: 0.4, "Out Max": 0.9 }]]), "Levels_v2", "Levels"),
  // Kaleidoscope v1 (no aspect correction, mirrored wrap) on fbm noise
  teOldName(imageCase("te-texfx-kaleidoscope", [["Noise.FBMNoise_v2", { scale: 1.5 }], ["Kaleidoscope_v2", { Sides: 6, Angle: 0.2 }]]), "Kaleidoscope_v2", "Kaleidoscope"),
  // --- r5: corpus ops ---
  // Gradient_v2 radial, then a default-colour one (Math.random defaults), Oklab mix; Noise_v2 static
  // multiply and RGB/threshold/normalize (CGL.RANDOM_TEX: the random texture is built on first use
  // from Math.random, so the second gradient's defaults must come from the same stream position)
  imageCase("r5-gradient-noise", [
    ["Gradient_v2", { Type: "Radial", Pos: 0.4, r: 1, g: 0.2, b: 0.1, r2: 0.1, g2: 0.6, b2: 1, r3: 0.05, g3: 0.05, b3: 0.2 }],
    ["Noise.Noise_v2", { "Blend Mode": "multiply", Amount: 0.5, Animated: false }],
    ["Gradient_v2", { Type: "Y", "color space": "OklabG", Smoothstep: false, "Blend Mode": "average", Amount: 0.6, Width: 1.5 }],
    ["Noise.Noise_v2", { "Blend Mode": "add", Amount: 0.3, RGB: true, Threshold: 0.7, Normalize: true }],
  ]),
  {
    // Ops.Math.Math in every mode, each result moves one square (x) and scales it (y = mode result * 0.1)
    id: "r5-math-modes",
    covers: ["Ops.Math.Math", MATERIAL, RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const modes = ["+", "-", "*", "/", "%", "min", "max", "bogus"];
      const timer = p.op("Ops.Anim.Timer_v2");
      modes.forEach((mode, i) => {
        const m = p.op("Ops.Math.Math", { "number 0": 2.5 + i * 0.25, "number 1": 1.5, "math mode": mode });
        if (i === 2) p.link(timer, "Time", m, "number 1");
        const { t } = inputsShape(p, null, i, { posX: -0.85 + i * 0.24, scale: 0.12 }, [0.3 + i * 0.09, 0.8 - i * 0.08, 0.5]);
        p.link(seq, `trigger ${i}`, t, "render");
        inputsScaled(p, m, "result", 0.12, t, "posY");
      });
      return p.json();
    },
  },
  {
    // Mouse_v3 start positions per coordinate mode (as inputs-mouse-v4)
    id: "r5-mouse-v3",
    covers: ["Ops.Devices.Mouse.Mouse_v3", RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const modes: [Record<string, any>, number, number, number[]][] = [
        [{}, 1, 1, [1, 1, 1]],
        [{ Coordinates: "0 to 1" }, 1.6, 1.2, [1, 0.3, 0.3]],
        [{ Coordinates: "Pixel", Area: "Canvas" }, 0.003, 0.004, [0.3, 1, 0.3]],
        [{ Coordinates: "Pixel Display", "flip y": false }, -0.003, -0.004, [0.3, 0.5, 1]],
      ];
      modes.forEach(([values, fx, fy, color], i) => {
        const mouse = p.op("Ops.Devices.Mouse.Mouse_v3", values);
        const { t, m } = inputsShape(p, seq, i, { scale: 0.25 }, color);
        inputsScaled(p, mouse, "x", fx, t, "posX");
        inputsScaled(p, mouse, "y", fy, t, "posY");
        p.link(mouse, "Button is down", t, "posZ").link(mouse, "Mouse is hovering", m, "b");
      });
      return p.json();
    },
  },
  {
    // BasicMaterial_v2: random default colour, plain colour, diffuse texture with repeat/offset +
    // colorize, opacity texture (R channel, discard), opacity texture only (luminance)
    id: "r5-basicmaterial-v2",
    covers: ["Ops.Gl.Shader.BasicMaterial_v2", "Ops.Gl.Meshes.Rectangle_v4", "Ops.Gl.Texture_v3"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.15, 0.1, 0.2);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const photo = p.op("Ops.Gl.Texture_v3", { File: "photo.jpg", Filter: "linear" });
      const card = p.op("Ops.Gl.Texture_v3", { File: "testcard.png", Filter: "nearest" });
      const mats: [Record<string, any>, string[]][] = [
        [{}, []],
        [{ r: 0.9, g: 0.5, b: 0.1, a: 0.8 }, []],
        [{ r: 1, g: 0.6, b: 0.6, colorizeTexture: true, diffuseRepeatX: 2, diffuseRepeatY: 1.5, "Tex Offset X": 0.2, "Tex Offset Y": 0.1 }, ["texture"]],
        [{ r: 0.2, g: 0.9, b: 0.9, "Alpha Mask Source": "R", "Discard Transparent Pixels": true }, ["texture", "textureOpacity"]],
        [{ r: 1, g: 1, b: 0.3 }, ["textureOpacity"]],
        [{ r: 0.5, g: 0.5, b: 1, "Alpha Mask Source": "A", "Opacity TexCoords Transform": true, diffuseRepeatX: 3 }, ["textureOpacity"]],
      ];
      mats.forEach(([values, texs], i) => {
        const t = p.op(TRANSFORM, { posX: -0.66 + (i % 3) * 0.66, posY: i < 3 ? 0.45 : -0.45, scale: 0.38 });
        const m = p.op("Ops.Gl.Shader.BasicMaterial_v2", values);
        const rect = p.op("Ops.Gl.Meshes.Rectangle_v4", { width: 1.6 });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", rect, "render");
        if (texs.includes("texture")) p.link(photo, "Texture", m, "texture");
        if (texs.includes("textureOpacity")) p.link(card, "Texture", m, "textureOpacity");
      });
      return p.json();
    },
  },
  {
    // RandomCluster: seeded positions/rotations (round, scaled area), rnd colours each square,
    // Scroll X driven by the timer wraps x; a second cluster with the default seed and no rotation
    id: "r5-randomcluster",
    covers: ["Ops.Gl.RandomCluster", "Ops.Gl.Shader.BasicMaterial_v2", RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const clusters: Record<string, any>[] = [
        { num: 40, "random seed": 3, round: true, size: 1.8, scaleX: 1, scaleY: 0.8, scaleZ: 0.1, "Rotate X": 0, "Rotate Y": 0, "Rotate Z": 0.5 },
        { num: 12, size: 1.6, scaleZ: 0, "Rotate X": 0, "Rotate Y": 0, "Rotate Z": 0 },
      ];
      clusters.forEach((values, i) => {
        const rc = p.op("Ops.Gl.RandomCluster", values);
        const s = p.op("Ops.Gl.Matrix.Scale", { scale: 0.08 });
        const m = p.op("Ops.Gl.Shader.BasicMaterial_v2", { r: 0.9, g: 0.4 + i * 0.4, b: 0.2 });
        const rect = p.op(RECT);
        p.link(seq, `trigger ${i}`, rc, "exe").link(rc, "trigger", s, "render").link(s, "trigger", m, "render").link(m, "trigger", rect, "render");
        p.link(rc, "rnd", m, "b");
        if (i === 1) p.link(timer, "Time", rc, "Scroll X");
      });
      return p.json();
    },
    frames: [1, 30, 90],
  },
  // ImageCompose_v2 starts on the black texture (Transparent: the empty one), no background pass
  r5ComposeCase("r5-imagecompose-v2", "ImageCompose_v2", {}, [["Gradient_v2", { Type: "XY", Amount: 0.7, r: 1, g: 0.5, b: 0, r2: 0, g2: 0.4, b2: 1, r3: 1, g3: 1, b3: 1 }], ["Noise.Noise_v2", { "Blend Mode": "multiply", Amount: 0.4, Animated: false }]]),
  r5ComposeCase("r5-imagecompose-v2-transparent", "ImageCompose_v2", { Transparent: true, "Use viewport size": false, Width: 200, Height: 120, Filter: "nearest" }, [["Gradient_v2", { Type: "Radial", Amount: 0.8, "Blend Mode": "normal", r: 1, g: 1, b: 0.2, r2: 0.9, g2: 0.1, b2: 0.3, r3: 0.1, g3: 0.1, b3: 0.4 }]]),
  // ImageCompose_v3: background colour (Auto = viewport size), and the photo as base texture
  r5ComposeCase("r5-imagecompose-v3", "ImageCompose_v3", { R: 0.1, G: 0.3, B: 0.5, A: 1 }, [["Gradient_v2", { Type: "Y", "Blend Mode": "screen", Amount: 0.6, r: 0, g: 0, b: 0, r2: 1, g2: 0.3, b2: 0.3, r3: 1, g3: 1, b3: 0.6 }]]),
  r5ComposeCase("r5-imagecompose-v3-base", "ImageCompose_v3", { Wrap: "clamp to edge" }, [["Gradient_v2", { Type: "Radial", "Blend Mode": "multiply", Amount: 1, r: 1, g: 1, b: 1, r2: 0.8, g2: 0.6, b2: 0.4, r3: 0.1, g3: 0.05, b3: 0.1 }]], "photo.jpg"),
  {
    // old mesh versions: Rectangle_v2 (pivots, grid, xz axis) textured with BasicMaterial_v2,
    // Sphere_v2 under MatCap (full, partly filled via Filloffset), spinning from the timer
    id: "r5-meshes-old",
    covers: ["Ops.Gl.Meshes.Rectangle_v2", "Ops.Graphics.Meshes.Sphere_v2", "Ops.Gl.Shader.BasicMaterial_v2", "Ops.Gl.Shader.MatCapMaterial_v3", TRANSFORM],
    frames: [1, 30, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.2, 0.2, 0.25);
      const seq = p.op("Ops.Trigger.Sequence");
      const timer = p.op("Ops.Anim.Timer_v2");
      p.link(clear, "trigger", seq, "exe");
      const photo = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      const rects: [Record<string, number>, Record<string, any>][] = [
        [{ posX: -1.1, posY: 0.45, scale: 0.5 }, { width: 1.6, height: 1, "pivot x": "left", "pivot y": "top" }],
        [{ posX: -0.2, posY: 0.45, scale: 0.5 }, { width: 1.2, height: 0.9, "num columns": 3, "num rows": 2 }],
        [{ posX: -0.65, posY: -0.45, rotX: 60, scale: 0.5 }, { width: 1.4, height: 1.2, axis: "xz", "pivot x": "right" }],
      ];
      rects.forEach(([tr, values], i) => {
        const t = p.op(TRANSFORM, tr);
        const m = p.op("Ops.Gl.Shader.BasicMaterial_v2", { r: 1, g: 1, b: 1 });
        const r = p.op("Ops.Gl.Meshes.Rectangle_v2", values);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(photo, "Texture", m, "texture");
      });
      const spheres: [Record<string, number>, Record<string, any>][] = [
        [{ posX: 0.75, posY: 0.4, rotX: 20 }, { radius: 0.35, stacks: 16, slices: 24 }],
        [{ posX: 0.75, posY: -0.45, rotX: -30 }, { radius: 0.4, Filloffset: 0.6 }],
      ];
      spheres.forEach(([tr, values], i) => {
        const t = p.op(TRANSFORM, tr);
        const m = p.op("Ops.Gl.Shader.MatCapMaterial_v3", { r: 0.9, g: 0.7, b: 0.5 });
        const s = p.op("Ops.Graphics.Meshes.Sphere_v2", values);
        p.link(seq, `trigger ${3 + i}`, t, "render").link(t, "trigger", m, "Render").link(m, "Next", s, "render");
        const mul = p.op("Ops.Math.Multiply", { number2: 60 });
        p.link(timer, "Time", mul, "number1").link(mul, "result", t, "rotY");
      });
      return p.json();
    },
  },
  {
    // MathExpression: the default, corpus-style expressions, ternary/Math functions, an empty
    // expression (0), an invalid one (keeps the previous result, Valid 0) and an unknown name
    id: "r5-mathexpression",
    covers: ["Ops.Math.MathExpression", MATERIAL, RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const exprs: [string, Record<string, number>][] = [
        ["a*(b+c+d)", { A: 0.2 }],
        ["a*5-5", { A: 0.9 }],
        ["sin(a*PI)*b + Math.max(c, d) / 10", { A: 0.25, B: 0.5, C: 1, D: 2 }],
        ["a > 0.5 ? b : -b", { A: 0.7, B: 0.4 }],
        ["2**3**0.5 % 1.5 - abs(-a)", { A: 0.3 }],
        ["", {}],
        ["a +* 2", { A: 1 }],
        ["foo(a)", { A: 1 }],
      ];
      exprs.forEach(([Expression, values], i) => {
        const m = p.op("Ops.Math.MathExpression", { Expression, ...values });
        if (i === 2) p.link(timer, "Time", m, "A");
        const { t, m: mat } = inputsShape(p, null, i, { posX: -0.85 + i * 0.24, scale: 0.12 }, [0.4, 0.6 + i * 0.05, 0.9]);
        p.link(seq, `trigger ${i}`, t, "render");
        inputsScaled(p, m, "Result", 0.1, t, "posY");
        p.link(m, "Expression Valid", mat, "r");
      });
      return p.json();
    },
  },
  {
    // AspectRatio letterboxes the viewport (4:3, then custom 2.5 with a fixed texture size) and sets
    // its own perspective; DepthTest (current and old name) with greater / always and no depth writes
    id: "r5-aspectratio-depthtest",
    covers: ["Ops.Gl.AspectRatio", "Ops.Graphics.DepthTest", MATERIAL, RECT, TRANSFORM],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.05, 0.05, 0.05);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const ar1 = p.op("Ops.Gl.AspectRatio", { "Aspect Ratio": "4:3" });
      const ar2 = p.op("Ops.Gl.AspectRatio", { "Aspect Ratio": "custom", Custom: 2.5, "use viewport size": false, "texture width": 600, "texture height": 300 });
      [ar1, ar2].forEach((ar, i) => {
        const t = p.op(TRANSFORM, { posZ: 0.3 * i });
        const m = material(p, 0.3 + 0.4 * i, 0.4, 0.8 - 0.4 * i);
        const rect = p.op(RECT, { width: 1.6 - 0.6 * i, height: 1.2 - 0.4 * i });
        p.link(seq, `trigger ${i}`, ar, "render").link(ar, "trigger", t, "render").link(t, "trigger", m, "render").link(m, "trigger", rect, "render");
        const w = p.op("Ops.Math.Multiply", { number2: 0.001 });
        p.link(ar, "Width", w, "number1").link(w, "result", t, "posX");
      });
      // depth: a near red square, then a far green one drawn with "greater" (shows only where it is
      // behind), then a blue one with depth writes off and "always"
      const dt1 = p.op("Ops.Graphics.DepthTest", { "Depth Test Method": "greater" });
      const dt2 = p.op("Ops.Graphics.DepthTest", { "Depth Test Method": "always", "Write to depth buffer": false });
      const near = inputsShape(p, seq, 2, { posX: 0.5, posY: -0.3, posZ: 0.3, scale: 0.5 }, [1, 0.2, 0.2]);
      const farT = p.op(TRANSFORM, { posX: 0.7, posY: -0.4, posZ: -0.2, scale: 0.5 });
      const farM = material(p, 0.2, 1, 0.3);
      p.link(seq, "trigger 3", dt1, "Render").link(dt1, "Next", farT, "render").link(farT, "trigger", farM, "render").link(farM, "trigger", p.op(RECT), "render");
      const bT = p.op(TRANSFORM, { posX: 0.9, posY: -0.2, posZ: -0.5, scale: 0.3 });
      const bM = material(p, 0.2, 0.4, 1);
      p.link(seq, "trigger 4", dt2, "Render").link(dt2, "Next", bT, "render").link(bT, "trigger", bM, "render").link(bM, "trigger", p.op(RECT), "render");
      void near;
      return p.json();
    },
  },
  // --- challenges: ops used by cables.gl monthly challenge patches ---
  {
    // Orthogonal_v2 in its three axis modes, one Sequence slot each. X (bounds 2): red square at
    // the left, its scale is the op's Height * 0.25 (= 2 * 2 * 360/640 * 0.25). Y (bounds 1.5):
    // green square in the middle, pushed to z 50 (inside the -100..100 frustum). None (bounds 3,
    // stretched): blue square top right, scaled by Width * 0.1.
    id: "challenges-orthogonal",
    covers: ["Ops.Gl.Orthogonal_v2", "Ops.Math.Multiply", TRANSFORM, MATERIAL, RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const views: [Record<string, any>, Record<string, number>, number[], string, number][] = [
        [{ bounds: 2, Axis: "X" }, { posX: -1.2 }, [1, 0.2, 0.2], "Height", 0.25],
        [{ bounds: 1.5, Axis: "Y" }, { posZ: 50, scale: 0.8 }, [0.2, 1, 0.3], "", 0],
        [{ bounds: 3, Axis: "None" }, { posX: 2, posY: 2 }, [0.2, 0.4, 1], "Width", 0.1],
      ];
      views.forEach(([ortho, tr, [r, g, b], out, f], i) => {
        const o = p.op("Ops.Gl.Orthogonal_v2", ortho);
        const t = p.op(TRANSFORM, tr);
        const m = material(p, r, g, b);
        p.link(seq, `trigger ${i}`, o, "render").link(o, "trigger", t, "render").link(t, "trigger", m, "render").link(m, "trigger", p.op(RECT), "render");
        if (out) {
          const s = p.op("Ops.Math.Multiply", { number2: f });
          p.link(o, out, s, "number1").link(s, "result", t, "scale");
        }
      });
      return p.json();
    },
  },
  {
    // LayerSequence: trigger 0 draws a red square in front (z 0.5), trigger 3 a larger green one
    // behind it (z -0.5). The depth buffer is cleared before each linked trigger, so green covers
    // red; trigger 1, 2 are unlinked (no clear, nothing drawn). Left: the same two squares through a
    // plain Sequence, where red stays in front.
    id: "challenges-layersequence",
    covers: ["Ops.Gl.LayerSequence", "Ops.Trigger.Sequence", TRANSFORM, MATERIAL, RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      const layers = p.op("Ops.Gl.LayerSequence");
      const plain = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe").link(seq, "trigger 0", plain, "exe").link(seq, "trigger 1", layers, "exe");
      for (const [s, x, [a, b]] of [[plain, -0.8, ["trigger 0", "trigger 1"]], [layers, 0.8, ["trigger 0", "trigger 3"]]] as [string, number, string[]][]) {
        const front = logicRect(p, null, 0, { posX: x, posZ: 0.5, scale: 0.6 }, [1, 0.2, 0.2]);
        const back = logicRect(p, null, 0, { posX: x, posZ: -0.5, scale: 1.1 }, [0.2, 0.9, 0.3]);
        p.link(s, a, front.t, "render").link(s, b, back.t, "render");
      }
      return p.json();
    },
  },
  {
    // Pow. Left: base = time * 0.5, exponent 2, as the square's scale (grows quadratically).
    // Middle: (-8)^0.3333 is NaN in JS -> 0, added to posY: the square stays centred.
    // Right: 0.5^3 = 0.125 * 4 = scale 0.5. Top: a Pow left at its defaults never computes
    // (Exponent is set before onChange exists), so its Result 0 + 0.2 is the scale.
    id: "math-pow",
    covers: ["Ops.Math.Pow", "Ops.Anim.Timer_v2", "Ops.Math.Multiply", "Ops.Math.Sum", TRANSFORM, MATERIAL, RECT],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const half = p.op("Ops.Math.Multiply", { number2: 0.5 });
      const sq = p.op("Ops.Math.Pow", { Exponent: 2 });
      p.link(timer, "Time", half, "number1").link(half, "result", sq, "Base");
      const a = logicRect(p, seq, 0, { posX: -1 }, [1, 0.4, 0.2]);
      p.link(sq, "Result", a.t, "scale");
      const nan = p.op("Ops.Math.Pow", { Base: -8, Exponent: 0.3333 });
      const ny = p.op("Ops.Math.Sum", { number2: 0 });
      p.link(nan, "Result", ny, "number1");
      const b = logicRect(p, seq, 1, { scale: 0.3 }, [0.2, 1, 0.4]);
      p.link(ny, "result", b.t, "posY");
      const cube = p.op("Ops.Math.Pow", { Base: 0.5, Exponent: 3 });
      const cs = p.op("Ops.Math.Multiply", { number2: 4 });
      p.link(cube, "Result", cs, "number1");
      const c = logicRect(p, seq, 2, { posX: 1 }, [0.2, 0.5, 1]);
      p.link(cs, "result", c.t, "scale");
      const idle = p.op("Ops.Math.Pow");
      const is = p.op("Ops.Math.Sum", { number2: 0.2 });
      p.link(idle, "Result", is, "number1");
      const d = logicRect(p, seq, 3, { posY: 0.6 }, [1, 1, 0.3]);
      p.link(is, "result", d.t, "scale");
      return p.json();
    },
  },
  {
    // TriggerRandomNumber_v3 on frames 30/60/90/120 like the v2 case. The timer drives "max" of
    // the first one: v2 would draw a new number on every max change, v3 only on Generate.
    id: "math-triggerrandomnumber-v3",
    covers: ["Ops.Math.TriggerRandomNumber_v3", "Ops.Boolean.IfFalseThen", "Ops.Anim.Timer_v2", RECT],
    frames: [1, 15, 30, 60, 90, 120],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const cnt = p.op("Ops.Trigger.TriggerCounter");
      const mod = p.op("Ops.Math.Modulo", { number2: 30 });
      const ift = p.op("Ops.Boolean.IfFalseThen");
      p.link(seq, "trigger 0", cnt, "exe").link(cnt, "timesTriggered", mod, "number1").link(mod, "result", ift, "Boolean").link(seq, "trigger 1", ift, "Exe");
      const t1 = p.op("Ops.Math.TriggerRandomNumber_v3", { min: -1.2, max: 1.2 });
      const t2 = p.op("Ops.Math.TriggerRandomNumber_v3", { min: 0, max: 3, Integer: true, "No consecutive duplicates": true });
      p.link(ift, "then", t1, "Generate").link(ift, "then", t2, "Generate");
      const timer = p.op("Ops.Anim.Timer_v2");
      const mx = p.op("Ops.Math.Sum", { number2: 1.2 });
      p.link(timer, "Time", mx, "number1").link(mx, "result", t1, "max");
      const a = logicRect(p, seq, 2, { posY: 0.5, scale: 0.3 }, [1, 0.4, 0.2]);
      p.link(t1, "result", a.t, "posX");
      const b = logicRect(p, seq, 3, { posX: -1.2, scale: 0.2 }, [0.2, 0.6, 1]);
      const y = p.op("Ops.Math.Multiply", { number2: 0.3 });
      const y0 = p.op("Ops.Math.Sum", { number2: -0.8 });
      p.link(t2, "result", y, "number1").link(y, "result", y0, "number1").link(y0, "result", b.t, "posY");
      return p.json();
    },
  },
  {
    // GradientTexture in a 4x2 grid of textured squares. Top: default (black -> white, X);
    // three keys with alpha, Direction Y, nearest; Radial + Smoothstep; XY in Oklab.
    // Bottom: YX with Step, Flip and sRGB; XX with Dither 0.5 at Size 64 (repeat); YY "combined"
    // alpha; the Alpha Mask output of the three-key gradient. Clear colour = key 1 from "Colors".
    id: "challenges-gradienttexture",
    covers: ["Ops.Gl.GradientTexture", "Ops.Array.Array3GetNumbers", "Ops.Gl.ClearColor", TRANSFORM, MATERIAL, RECT],
    frames: [1, 2, 10],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const key = (pos: number, r: number, g: number, b: number, a?: number) => ({ pos, r, g, b, ...(a === undefined ? {} : { a }) });
      const three = JSON.stringify({ keys: [key(0, 1, 0.2, 0.1, 1), key(0.4, 0.1, 0.8, 0.3, 0.2), key(1, 0.2, 0.3, 1, 0.9)] });
      const two = JSON.stringify({ keys: [key(0, 0.9, 0.1, 0.5), key(1, 0.1, 0.9, 0.8)] });
      const four = JSON.stringify({ keys: [key(0, 0, 0, 0.2), key(0.3, 1, 0.6, 0), key(0.7, 0.1, 0.5, 0.9), key(1, 1, 1, 1)] });
      const grads: [Record<string, any>, string][] = [
        [{}, "Texture"],
        [{ Gradient: three, Direction: "Y", filter: "nearest" }, "Texture"],
        [{ Gradient: four, Direction: "Radial", Smoothstep: true, Size: 128 }, "Texture"],
        [{ Gradient: two, Direction: "XY", Oklab: true, Size: 64 }, "Texture"],
        [{ Gradient: four, Direction: "YX", Step: true, Flip: true, sRGB: true, Size: 32 }, "Texture"],
        [{ Gradient: four, Direction: "XX", Dither: 0.5, Size: 64, wrap: "repeat" }, "Texture"],
        [{ Gradient: three, Direction: "YY", Alpha: "combined", Size: 32 }, "Texture"],
        [{ Gradient: three }, "Alpha Mask"],
      ];
      grads.forEach(([values, out], i) => {
        const g = p.op("Ops.Gl.GradientTexture", values);
        const s = logicRect(p, seq, i, { posX: -1.1 + (i % 4) * 0.733, posY: i < 4 ? 0.4 : -0.4, scale: 0.7 }, [1, 1, 1]);
        p.link(g, out, s.m, "texture");
        if (i === 3) {
          const get = p.op("Ops.Array.Array3GetNumbers", { Index: 0 });
          p.link(g, "Colors", get, "Array").link(get, "X", clear, "r").link(get, "Y", clear, "g").link(get, "Z", clear, "b");
        }
      });
      return p.json();
    },
  },
  {
    // BasicMaterial_v3 with textures, 4x2 grid. Top: photo; photo colorized orange; testcard
    // repeated 2x with offset 0.25; the same with Crop TexCoords. Bottom: alpha.png as opacity
    // texture with mask source Luminance, A, 1-A, 1-R (on the photo, blended over the green clear).
    id: "materials-basicmaterial-v3-texture",
    covers: [MATERIAL, "Ops.Gl.Texture_v3", TRANSFORM, RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.1, 0.5, 0.2);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const photo = p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" });
      const card = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      const alpha = p.op("Ops.Gl.Texture_v3", { File: "alpha.png" });
      const tiles: [Record<string, any>, string, boolean][] = [
        [{ r: 1, g: 1, b: 1 }, photo, false],
        [{ r: 1, g: 0.5, b: 0.1, colorizeTexture: true }, photo, false],
        [{ r: 1, g: 1, b: 1, diffuseRepeatX: 2, diffuseRepeatY: 2, "Tex Offset X": 0.25 }, card, false],
        [{ r: 1, g: 1, b: 1, diffuseRepeatX: 2, diffuseRepeatY: 2, "Tex Offset X": 0.25, "Crop TexCoords": true }, card, false],
        [{ r: 1, g: 1, b: 1, "Alpha Mask Source": "Luminance" }, photo, true],
        [{ r: 1, g: 1, b: 1, "Alpha Mask Source": "A" }, photo, true],
        [{ r: 1, g: 1, b: 1, "Alpha Mask Source": "1-A" }, photo, true],
        [{ r: 1, g: 1, b: 1, "Alpha Mask Source": "1-R" }, photo, true],
      ];
      tiles.forEach(([values, tex, opac], i) => {
        const t = p.op(TRANSFORM, { posX: -1.1 + (i % 4) * 0.733, posY: i < 4 ? 0.4 : -0.4, scale: 0.7 });
        const m = p.op(MATERIAL, { a: 1, ...values });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", p.op(RECT), "render");
        p.link(tex, "Texture", m, "texture");
        if (opac) p.link(alpha, "Texture", m, "textureOpacity");
      });
      return p.json();
    },
  },
  {
    // RouteObject passes the photo texture through to a fullscreen rectangle; VizLogger receives
    // the timer as number and string and draws nothing.
    id: "ui-routeobject-vizlogger",
    covers: ["Ops.Ui.Routing.RouteObject", "Ops.Ui.VizLogger", "Ops.Gl.Texture_v3", FULLSCREEN, "Ops.Anim.Timer_v2", "Ops.String.NumberToString_v2"],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const route = p.op("Ops.Ui.Routing.RouteObject");
      const fs = p.op(FULLSCREEN, { Scale: "Fit" });
      p.link(p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" }), "Texture", route, "Array In").link(route, "Array Out", fs, "Texture").link(clear, "trigger", fs, "render");
      const timer = p.op("Ops.Anim.Timer_v2");
      const log = p.op("Ops.Ui.VizLogger");
      const str = p.op("Ops.String.NumberToString_v2");
      p.link(timer, "Time", log, "Number").link(timer, "Time", str, "Number").link(str, "Result", log, "String");
      return p.json();
    },
  },
  {
    // VizGraph plots an LFO (sine and triangle) in the editor and draws nothing; the same LFOs move a square
    // (posY) and scale it, so the frames show they run.
    id: "ui-vizgraph",
    covers: ["Ops.Ui.VizGraph", "Ops.Anim.LFO_v4", TRANSFORM, MATERIAL, RECT],
    frames: [1, 15, 30, 45],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const t = p.op(TRANSFORM);
      const m = p.op(MATERIAL, { r: 1, g: 0.5, b: 0.2, a: 1 });
      p.link(clear, "trigger", t, "render").link(t, "trigger", m, "render").link(m, "trigger", p.op(RECT, { width: 0.5, height: 0.5 }), "render");
      const sine = p.op("Ops.Anim.LFO_v4", { Frequency: 1, "Range Min": -0.6, "Range Max": 0.6 });
      const tri = p.op("Ops.Anim.LFO_v4", { Frequency: 0.5, Waveform: "triangle", "Range Min": 0.5, "Range Max": 1.5 });
      const graph = p.op("Ops.Ui.VizGraph");
      p.link(sine, "Result", t, "posY").link(tri, "Result", t, "scale").link(sine, "Result", graph, "Number 1").link(tri, "Result", graph, "Number 2");
      return p.json();
    },
  },
  {
    // An index 0..4 (frame / 30, floored) drives:
    // - SwitchString over "#ff0000", "00ff80" (no #), "#3060ffaa", "zz" (not hex: 0) and an empty
    //   String 4, through HexToRGB_v2 into the clear colour;
    // - RouteNumber (Value 0.5, inactive outputs back to Default 0.1): the scales of four squares
    //   along the top;
    // - TriggerOnChangeNumber_v2: its trigger count (left square) and Number (posY of the right one).
    // A HexToRGB_v2 with Bytes on colours the middle square (bytes / 255). TriggerOnCanvasResize counts
    // resize events (bottom right; the native canvas never resizes).
    id: "logic-palette-routing",
    covers: ["Ops.String.SwitchString", "Ops.Color.HexToRGB_v2", "Ops.Number.RouteNumber", "Ops.Number.TriggerOnChangeNumber_v2", "Ops.Gl.TriggerOnCanvasResize", "Ops.Trigger.TriggerCounter", "Ops.Number.Integer", TRANSFORM, MATERIAL, RECT],
    frames: [1, 30, 31, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const cnt = p.op("Ops.Trigger.TriggerCounter");
      const slow = p.op("Ops.Math.Multiply", { number2: 1 / 30 });
      const idx = p.op("Ops.Number.Integer");
      p.link(seq, "trigger 0", cnt, "exe").link(cnt, "timesTriggered", slow, "number1").link(slow, "result", idx, "Integer");
      const sw = p.op("Ops.String.SwitchString", { "String 0": "#ff0000", "String 1": "00ff80", "String 2": "#3060ffaa", "String 3": "zz" });
      const hex = p.op("Ops.Color.HexToRGB_v2");
      p.link(idx, "Number out", sw, "Index").link(sw, "Result", hex, "Hex");
      p.link(hex, "R", clear, "r").link(hex, "G", clear, "g").link(hex, "B", clear, "b");
      const route = p.op("Ops.Number.RouteNumber", { Value: 0.5, "Default Value": 0.1, "Set inactive to default": true });
      p.link(idx, "Number out", route, "Index");
      for (let i = 0; i < 4; i++) {
        const r = logicRect(p, seq, 1 + i, { posX: -1.2 + i * 0.8, posY: 0.55 }, [1, 1, 1]);
        p.link(route, `Index ${i} Value`, r.t, "scale");
      }
      const bytes = p.op("Ops.Color.HexToRGB_v2", { Hex: "#4080c0", Bytes: true });
      const mid = logicRect(p, seq, 5, { scale: 0.3 }, [1, 1, 1]);
      for (const c of ["R", "G", "B"]) {
        const d = p.op("Ops.Math.Multiply", { number2: 1 / 255 });
        p.link(bytes, c, d, "number1").link(d, "result", mid.m, c.toLowerCase());
      }
      const onChange = p.op("Ops.Number.TriggerOnChangeNumber_v2");
      const changes = p.op("Ops.Trigger.TriggerCounter");
      p.link(idx, "Number out", onChange, "Value").link(onChange, "Next", changes, "exe");
      logicCountRect(p, seq, 6, changes, "timesTriggered", -1.2, -0.5, [0.2, 1, 0.4]);
      const right = logicRect(p, seq, 7, { posX: 1.2, scale: 0.2 }, [0.2, 0.5, 1]);
      const ny = p.op("Ops.Math.Multiply", { number2: -0.2 });
      p.link(onChange, "Number", ny, "number1").link(ny, "result", right.t, "posY");
      const resize = p.op("Ops.Gl.TriggerOnCanvasResize");
      const resizes = p.op("Ops.Trigger.TriggerCounter");
      p.link(resize, "Resized", resizes, "exe");
      logicCountRect(p, seq, 8, resizes, "timesTriggered", 0.6, -0.5, [1, 0.6, 0.1]);
      return p.json();
    },
  },
  // MultiDrawImage: testcard lightened at 0.7 (amount follows the timer), slot 2 empty, alpha.png
  // as difference with its own alpha (A inv) as mask and opacity from the previous red
  imagecompose2Case("challenges-multidrawimage", "photo.jpg", [["MultiDrawImage", {
    "Blendmode 1": "lighten", "Amount 1": 0.7,
    "Blendmode 3": "difference", "Opacity 3": "Prev R", "Mask Source 3": "A inv",
  }]], { textures: [[0, "Texture 1", "testcard.png"], [0, "Texture 3", "alpha.png"], [0, "Mask 3", "alpha.png"]], timer: [0, "Amount 1", 0.3] }),
  // MultiDrawImage: four images with screen / softlight / color dodge / multiply invert
  imagecompose2Case("challenges-multidrawimage-blends", "photo.jpg", [["MultiDrawImage", {
    "Blendmode 1": "screen", "Amount 1": 0.6, "Blendmode 2": "softlight", "Blendmode 4": "color dodge", "Amount 4": 0.5,
    "Blendmode 8": "multiply invert", "Amount 8": 0.4,
  }]], { textures: [[0, "Texture 1", "testcard.png"], [0, "Texture 2", "alpha.png"], [0, "Texture 4", "photo.jpg"], [0, "Texture 8", "testcard.png"], [0, "Mask 4", "testcard.png"]] }),
  {
    // Small number/array ops from the challenge patches, each driving a square:
    // - top row: SwitchNumber over 0.2 / 0.5 / 0.8 / 0.35 / 0.6 with the index frame/30 (left), the
    //   same index * 0.5 (only whole indices switch; middle-left), and a constant index 20 (no such
    //   port; the values are set before the index while loading, so it keeps Value 0);
    // - LFO_v3 sine / triangle / ramp up / ramp down / square from the timer as scales (second row);
    // - Multiply3Numbers tints a square with (0.2, 0.5, 1) * the sine LFO;
    // - TriggerIfIncreased on the triangle LFO counts rising steps (count square);
    // - VizNumberBar / VizBool pass values through to scales; String_v3 "#ffcc00" -> HexToRGB_v2 clear;
    // - VarTriggerNumber stores the timer in "lfo" on each frame, VarGetNumber_v2 moves a square;
    // - Array3 (2.5 triplets: floor(7.5) = 7 values, written as 3 whole triplets = 9) ->
    //   Array.Math.ArrayMultiply * 2 -> VizArrayTable_v2 -> ArrayGetNumber 4 and ArrayLength_v2.
    id: "challenges-small-ops",
    covers: ["Ops.Number.SwitchNumber", "Ops.Anim.LFO_v3", "Ops.Math.Multiply3Numbers", "Ops.Trigger.TriggerIfIncreased", "Ops.Ui.VizNumberBar", "Ops.Ui.VizBool", "Ops.String.String_v3", "Ops.Vars.VarTriggerNumber", "Ops.Array.Array3", "Ops.Array.Math.ArrayMultiply", "Ops.Ui.VizArrayTable_v2", "Ops.Array.ArrayLength_v2", "Ops.Color.HexToRGB_v2", "Ops.Vars.VarGetNumber_v2", "Ops.Array.ArrayGetNumber", "Ops.Trigger.TriggerCounter", "Ops.Number.Integer", "Ops.Anim.Timer_v2", TRANSFORM, MATERIAL, RECT],
    frames: [1, 20, 30, 45, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const str = p.op("Ops.String.String_v3", { value: "#ffcc00" });
      const hex = p.op("Ops.Color.HexToRGB_v2");
      for (const c of ["R", "G", "B"]) {
        const d = p.op("Ops.Math.Multiply", { number2: 0.25 });
        p.link(hex, c, d, "number1").link(d, "result", clear, c.toLowerCase());
      }
      p.link(str, "String", hex, "Hex");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const seq2 = p.op("Ops.Trigger.Sequence");
      p.link(seq, "trigger 15", seq2, "exe");
      let slot = 0;
      const next = () => (slot < 15 ? [seq, slot++] as const : [seq2, slot++ - 15] as const);
      const square = (tr: Record<string, number>, rgb: number[]) => {
        const [s, k] = next();
        const r = logicRect(p, null, 0, tr, rgb);
        p.link(s, `trigger ${k}`, r.t, "render");
        return r;
      };
      const cnt = p.op("Ops.Trigger.TriggerCounter");
      const slow = p.op("Ops.Math.Multiply", { number2: 1 / 30 });
      const idx = p.op("Ops.Number.Integer");
      const [s0, k0] = next();
      p.link(s0, `trigger ${k0}`, cnt, "exe").link(cnt, "timesTriggered", slow, "number1").link(slow, "result", idx, "Integer");
      const values = { "Value 0": 0.2, "Value 1": 0.5, "Value 2": 0.8, "Value 3": 0.35, "Value 4": 0.6 };
      const sw = p.op("Ops.Number.SwitchNumber", values);
      p.link(idx, "Number out", sw, "Index").link(sw, "Result", square({ posX: -1.4, posY: 0.6 }, [1, 0.3, 0.2]).t, "scale");
      const half = p.op("Ops.Math.Multiply", { number2: 0.5 });
      const swHalf = p.op("Ops.Number.SwitchNumber", values);
      p.link(idx, "Number out", half, "number1").link(half, "result", swHalf, "Index").link(swHalf, "Result", square({ posX: -0.7, posY: 0.6 }, [0.3, 1, 0.3]).t, "scale");
      const swFar = p.op("Ops.Number.SwitchNumber", { ...values, Index: 20 });
      const farSum = p.op("Ops.Math.Sum", { number2: 0.1 });
      p.link(swFar, "Result", farSum, "number1").link(farSum, "result", square({ posX: 0, posY: 0.6 }, [0.3, 0.5, 1]).t, "scale");

      const timer = p.op("Ops.Anim.Timer_v2");
      const lfos = ["sine", "triangle", "ramp up", "ramp down", "square"].map((Type, i) => {
        const l = p.op("Ops.Anim.LFO_v3", { Type, Frequency: 0.7 + i * 0.2, Phase: i * 0.1, "Range Min": 0.05, "Range Max": 0.35 });
        p.link(timer, "Time", l, "Time").link(l, "Result", square({ posX: -1.4 + i * 0.7, posY: 0 }, [1, 1, 1]).t, "scale");
        return l;
      });
      const unit = p.op("Ops.Anim.LFO_v3", { "Range Min": 0, "Range Max": 1 });
      p.link(timer, "Time", unit, "Time");
      const m3 = p.op("Ops.Math.Multiply3Numbers", { R: 0.2, G: 0.5, B: 1 });
      p.link(unit, "Result", m3, "Multiply");
      const tinted = square({ posX: 0.7, posY: 0.6, scale: 0.3 }, [1, 1, 1]);
      p.link(m3, "ResultR", tinted.m, "r").link(m3, "ResultG", tinted.m, "g").link(m3, "ResultB", tinted.m, "b");

      const inc = p.op("Ops.Trigger.TriggerIfIncreased");
      const incCount = p.op("Ops.Trigger.TriggerCounter");
      const incScale = p.op("Ops.Math.Multiply", { number2: 0.004 });
      p.link(lfos[1], "Result", inc, "Value").link(inc, "Trigger", incCount, "exe").link(incCount, "timesTriggered", incScale, "number1");
      p.link(incScale, "result", square({ posX: 1.4, posY: 0.6 }, [1, 0.6, 0.1]).t, "scale");

      const bar = p.op("Ops.Ui.VizNumberBar");
      const barScale = p.op("Ops.Math.Multiply", { number2: 0.1 });
      p.link(timer, "Time", bar, "Number").link(bar, "Passthrough", barScale, "number1").link(barScale, "result", square({ posX: -1.4, posY: -0.6 }, [0.8, 0.2, 0.8]).t, "scale");
      const vb = p.op("Ops.Ui.VizBool", { Boolean: true });
      const vbScale = p.op("Ops.Math.Multiply", { number2: 0.25 });
      p.link(vb, "Bool", vbScale, "number1").link(vbScale, "result", square({ posX: -0.7, posY: -0.6 }, [0.2, 0.8, 0.8]).t, "scale");

      const [sv, kv] = next();
      const vt = p.op("Ops.Vars.VarTriggerNumber", { Variable: "lfo" });
      p.link(sv, `trigger ${kv}`, vt, "Trigger").link(lfos[0], "Result", vt, "Value");
      const vg = p.op("Ops.Vars.VarGetNumber_v2", { Variable: "lfo" });
      const vgy = p.op("Ops.Math.Multiply", { number2: -2 });
      p.link(vg, "Value", vgy, "number1").link(vgy, "result", square({ posX: 0, posY: -0.6, scale: 0.15 }, [1, 1, 0.2]).t, "posY");

      const a3 = p.op("Ops.Array.Array3", { "Num Triplets": 2.5, X: 0.1, Y: 0.15, Z: 0.05 });
      const am = p.op("Ops.Array.Math.ArrayMultiply", { Value: 2 });
      const tab = p.op("Ops.Ui.VizArrayTable_v2");
      const get = p.op("Ops.Array.ArrayGetNumber", { index: 4 });
      const len = p.op("Ops.Array.ArrayLength_v2");
      p.link(a3, "Array", am, "In").link(am, "Result", tab, "Array").link(tab, "Passthrough Array", get, "array").link(tab, "Passthrough Array", len, "array");
      p.link(get, "value", square({ posX: 0.7, posY: -0.6 }, [0.5, 1, 0.5]).t, "scale");
      const lenScale = p.op("Ops.Math.Multiply", { number2: 0.03 });
      p.link(len, "length", lenScale, "number1").link(lenScale, "result", square({ posX: 1.4, posY: -0.6 }, [1, 0.5, 0.5]).t, "scale");
      const totScale = p.op("Ops.Math.Multiply", { number2: 0.03 });
      p.link(a3, "Array length", totScale, "number1").link(totScale, "result", square({ posX: 1.4, posY: -0.2 }, [0.5, 0.5, 1]).t, "scale");
      return p.json();
    },
  },
  {
    // Sphere_v3 (unit mesh scaled by the model matrix) with a textured BasicMaterial: left the
    // radius follows the timer, middle the geometry output is linked (radius built into the
    // vertices, also following the timer), right Sphere_v2 for comparison; low stacks/slices.
    id: "challenges-sphere-v3",
    covers: ["Ops.Graphics.Meshes.Sphere_v3", "Ops.Graphics.Meshes.Sphere_v2", "Ops.Ui.Routing.RouteObject", "Ops.Gl.Texture_v3", "Ops.Anim.LFO_v3", TRANSFORM, MATERIAL],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      const timer = p.op("Ops.Anim.Timer_v2");
      const lfo = p.op("Ops.Anim.LFO_v3", { Frequency: 0.5, "Range Min": 0.2, "Range Max": 0.6 });
      p.link(timer, "Time", lfo, "Time");
      const spheres: [string, Record<string, number>, Record<string, number>][] = [
        ["Ops.Graphics.Meshes.Sphere_v3", { posX: -1.2, rotY: 30 }, { stacks: 12, slices: 16 }],
        ["Ops.Graphics.Meshes.Sphere_v3", { rotX: 40 }, { stacks: 9, slices: 7 }],
        ["Ops.Graphics.Meshes.Sphere_v2", { posX: 1.2, rotY: 30 }, { stacks: 12, slices: 16 }],
      ];
      spheres.forEach(([name, tr, values], i) => {
        const t = p.op(TRANSFORM, tr);
        const m = p.op(MATERIAL, { r: 1, g: 1, b: 1, a: 1 });
        const s = p.op(name, values);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", s, "render");
        p.link(tex, "Texture", m, "texture").link(lfo, "Result", s, "radius");
        if (i === 1) p.link(s, "geometry", p.op("Ops.Ui.Routing.RouteObject"), "Array In");
      });
      return p.json();
    },
  },
  {
    // PlayButton gates the patch: green square on "Next" (clicked), red on "Not Clicked". The
    // reference clicks the button after loading; "Clicked" scales a third square, "Clicked Trigger"
    // is counted (one click).
    id: "challenges-playbutton",
    covers: ["Ops.Html.Utils.PlayButton", "Ops.Trigger.TriggerCounter", TRANSFORM, MATERIAL, RECT],
    frames: [1, 30],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const play = p.op("Ops.Html.Utils.PlayButton");
      p.link(clear, "trigger", play, "Trigger");
      const yes = logicRect(p, null, 0, { posX: -0.8, scale: 0.4 }, [0.2, 1, 0.3]);
      const no = logicRect(p, null, 0, { posX: 0, scale: 0.4 }, [1, 0.2, 0.2]);
      p.link(play, "Next", yes.t, "render").link(play, "Not Clicked", no.t, "render");
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const c = logicRect(p, seq, 0, { posX: 0.8, posY: 0.5 }, [1, 1, 0.3]);
      const cs = p.op("Ops.Math.Multiply", { number2: 0.3 });
      p.link(play, "Clicked", cs, "number1").link(cs, "result", c.t, "scale");
      const clicks = p.op("Ops.Trigger.TriggerCounter");
      p.link(play, "Clicked Trigger", clicks, "exe");
      logicCountRect(p, seq, 1, clicks, "timesTriggered", 0.8, -0.5, [0.3, 0.6, 1]);
      return p.json();
    },
  },
  {
    // Perspective (fov 60) and LookatCamera (eye circling via two LFOs) around textured spheres and a
    // floor, then the same scene again (one sphere moved) through a Perspective with Axis "Horizontal"
    // (its odd fovx maths), drawn over the first with a shared depth buffer.
    id: "challenges-perspective-lookat",
    covers: ["Ops.Gl.Perspective", "Ops.Gl.Matrix.LookatCamera", "Ops.Graphics.Meshes.Sphere_v3", "Ops.Anim.LFO_v3", "Ops.Gl.Texture_v3", TRANSFORM, MATERIAL, RECT],
    frames: [1, 30, 60, 90],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const ex = p.op("Ops.Anim.LFO_v3", { Frequency: 0.3, "Range Min": -4, "Range Max": 4 });
      const ez = p.op("Ops.Anim.LFO_v3", { Frequency: 0.3, Phase: 0.5, "Range Min": -4, "Range Max": 4 });
      p.link(timer, "Time", ex, "Time").link(timer, "Time", ez, "Time");
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      [["Vertical", -1.5], ["Horizontal", 1.5]].forEach(([Axis, x], i) => {
        const persp = p.op("Ops.Gl.Perspective", { Axis, "fov y": 60, "frustum near": 0.5, "frustum far": 30 });
        const look = p.op("Ops.Gl.Matrix.LookatCamera", { eyeY: 2, centerY: 0.2 });
        p.link(seq, `trigger ${i}`, persp, "render").link(persp, "trigger", look, "render");
        p.link(ex, "Result", look, "eyeX").link(ez, "Result", look, "eyeZ");
        const inner = p.op("Ops.Trigger.Sequence");
        p.link(look, "trigger", inner, "exe");
        [[0, 0, 1], [x as number, 0, 0.6], [0, 1.5, 0.4]].forEach(([px, py, r], k) => {
          const t = p.op(TRANSFORM, { posX: px, posY: py });
          const m = p.op(MATERIAL, { r: 1, g: 1, b: 1, a: 1 });
          const s = p.op("Ops.Graphics.Meshes.Sphere_v3", { radius: r, stacks: 10, slices: 14 });
          p.link(inner, `trigger ${k}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", s, "render").link(tex, "Texture", m, "texture");
        });
        const floor = p.op(TRANSFORM, { posY: -1, rotX: 90 });
        const fm = material(p, 0.3, 0.3, 0.35);
        const fr = p.op(RECT, { width: 6, height: 6 });
        p.link(inner, "trigger 3", floor, "render").link(floor, "trigger", fm, "render").link(fm, "trigger", fr, "render");
      });
      return p.json();
    },
  },
  {
    // A frame/30 index drives RouteTrigger (squares 0..3 on top, the Default Trigger square for
    // index 4+, Switched Value and Highest Index as scales), PreviousNumberStore (posY of a square),
    // and SwitchObject over three textures (a textured square). TriggerIfDecreased counts falling
    // steps of a triangle LFO. WindowHasFocus "has focus" / "Tab Visible" scale two squares.
    // Arrays: Array3 (4 triplets, X from the timer) -> ArrayUnpack3 -> MapRangeArray (Smoothstep,
    // 0..3 -> 0.1..0.4) on X, ArraySum +0.05 on Y, ArrayPack3 with no third array (zeros) ->
    // ArrayGetNumber 0 and 1 as scales; Num Points and Array lengths as scales too.
    id: "challenges-small-ops-2",
    covers: ["Ops.Trigger.RouteTrigger", "Ops.Number.PreviousNumberStore", "Ops.Json.SwitchObject", "Ops.Trigger.TriggerIfDecreased", "Ops.Html.WindowHasFocus", "Ops.Array.Array3", "Ops.Array.ArrayUnpack3", "Ops.Array.MapRangeArray", "Ops.Array.ArraySum", "Ops.Array.ArrayPack3", "Ops.Array.ArrayGetNumber", "Ops.Anim.LFO_v3", "Ops.Gl.Texture_v3", "Ops.Trigger.TriggerCounter", "Ops.Number.Integer", TRANSFORM, MATERIAL, RECT],
    frames: [1, 30, 60, 90, 120, 150],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const seq2 = p.op("Ops.Trigger.Sequence");
      p.link(seq, "trigger 15", seq2, "exe");
      let slot = 0;
      const next = () => (slot < 15 ? [seq, slot++] as const : [seq2, slot++ - 15] as const);
      const square = (tr: Record<string, number>, rgb: number[]) => {
        const [s, k] = next();
        const r = logicRect(p, null, 0, tr, rgb);
        p.link(s, `trigger ${k}`, r.t, "render");
        return r;
      };
      const cnt = p.op("Ops.Trigger.TriggerCounter");
      const slow = p.op("Ops.Math.Multiply", { number2: 1 / 30 });
      const idx = p.op("Ops.Number.Integer");
      const [s0, k0] = next();
      p.link(s0, `trigger ${k0}`, cnt, "exe").link(cnt, "timesTriggered", slow, "number1").link(slow, "result", idx, "Integer");

      const route = p.op("Ops.Trigger.RouteTrigger");
      const [sr, kr] = next();
      p.link(sr, `trigger ${kr}`, route, "Execute").link(idx, "Number out", route, "Switch Value");
      for (let i = 0; i < 4; i++) {
        const r = logicRect(p, null, 0, { posX: -1.4 + i * 0.5, posY: 0.65, scale: 0.3 }, [1, 0.4 + i * 0.15, 0.2]);
        p.link(route, `Trigger ${i}`, r.t, "render");
      }
      const def = logicRect(p, null, 0, { posX: 0.6, posY: 0.65, scale: 0.3 }, [0.6, 0.6, 0.6]);
      p.link(route, "Default Trigger", def.t, "render");
      const sv = p.op("Ops.Math.Multiply", { number2: 0.08 });
      p.link(route, "Switched Value", sv, "number1").link(sv, "result", square({ posX: 1.1, posY: 0.65 }, [0.3, 1, 0.3]).t, "scale");
      const hi = p.op("Ops.Math.Multiply", { number2: 0.08 });
      p.link(route, "Highest Index", hi, "number1").link(hi, "result", square({ posX: 1.5, posY: 0.65 }, [0.3, 0.3, 1]).t, "scale");

      const prev = p.op("Ops.Number.PreviousNumberStore");
      const py = p.op("Ops.Math.Multiply", { number2: 0.15 });
      p.link(idx, "Number out", prev, "Value").link(prev, "Previous Value", py, "number1").link(py, "result", square({ posX: -1.4, posY: 0, scale: 0.15 }, [1, 1, 0.2]).t, "posY");

      const sw = p.op("Ops.Json.SwitchObject");
      ["photo.jpg", "testcard.png", "alpha.png"].forEach((File, i) => p.link(p.op("Ops.Gl.Texture_v3", { File }), "Texture", sw, `object port ${i}`));
      p.link(idx, "Number out", sw, "Object Index");
      const [st, kt] = next();
      const tt = p.op(TRANSFORM, { posX: -0.7, posY: 0, scale: 0.45 });
      const tm = p.op(MATERIAL, { r: 1, g: 1, b: 1, a: 1 });
      const trect = p.op(RECT);
      p.link(st, `trigger ${kt}`, tt, "render").link(tt, "trigger", tm, "render").link(tm, "trigger", trect, "render").link(sw, "object out", tm, "texture");

      const timer = p.op("Ops.Anim.Timer_v2");
      const tri = p.op("Ops.Anim.LFO_v3", { Type: "triangle", Frequency: 1.3 });
      const dec = p.op("Ops.Trigger.TriggerIfDecreased");
      const decs = p.op("Ops.Trigger.TriggerCounter");
      const decScale = p.op("Ops.Math.Multiply", { number2: 0.004 });
      p.link(timer, "Time", tri, "Time").link(tri, "Result", dec, "Value").link(dec, "Trigger", decs, "exe").link(decs, "timesTriggered", decScale, "number1");
      p.link(decScale, "result", square({ posX: 0, posY: 0 }, [1, 0.5, 0.1]).t, "scale");

      const focus = p.op("Ops.Html.WindowHasFocus");
      const fs1 = p.op("Ops.Math.Multiply", { number2: 0.3 });
      const fs2 = p.op("Ops.Math.Multiply", { number2: 0.3 });
      p.link(focus, "has focus", fs1, "number1").link(fs1, "result", square({ posX: 0.7, posY: 0, scale: 0.2 }, [0.8, 0.3, 0.8]).t, "scale");
      p.link(focus, "Tab Visible", fs2, "number1").link(fs2, "result", square({ posX: 1.4, posY: 0, scale: 0.2 }, [0.3, 0.8, 0.8]).t, "scale");

      const xs = p.op("Ops.Math.Multiply", { number2: 0.5 });
      const a3 = p.op("Ops.Array.Array3", { "Num Triplets": 4, Y: 0.2, Z: 0.3 });
      p.link(timer, "Time", xs, "number1").link(xs, "result", a3, "X");
      const un = p.op("Ops.Array.ArrayUnpack3");
      const mr = p.op("Ops.Array.MapRangeArray", { "old min": 0, "old max": 3, "new min": 0.1, "new max": 0.4, Easing: "Smoothstep" });
      const sum = p.op("Ops.Array.ArraySum", { Value: 0.05 });
      const pack = p.op("Ops.Array.ArrayPack3");
      p.link(a3, "Array", un, "Array in xyz").link(un, "Array 1 out", mr, "array").link(un, "Array 2 out", sum, "In");
      p.link(mr, "result", pack, "Array 1").link(sum, "Result", pack, "Array 2");
      const [sp, kp] = next();
      p.link(sp, `trigger ${kp}`, pack, "Trigger in");
      [0, 1, 2].forEach((index, i) => {
        const g = p.op("Ops.Array.ArrayGetNumber", { index });
        const gs = p.op("Ops.Math.Sum", { number2: 0.05 });
        p.link(pack, "Array out", g, "array").link(g, "value", gs, "number1").link(gs, "result", square({ posX: -1.4 + i * 0.5, posY: -0.6 }, [0.5, 1, 0.5]).t, "scale");
      });
      const np = p.op("Ops.Math.Multiply", { number2: 0.06 });
      p.link(pack, "Num Points", np, "number1").link(np, "result", square({ posX: 0.4, posY: -0.6 }, [1, 0.5, 0.5]).t, "scale");
      const ul = p.op("Ops.Math.Multiply", { number2: 0.06 });
      p.link(un, "Array lengths", ul, "number1").link(ul, "result", square({ posX: 0.9, posY: -0.6 }, [0.5, 0.5, 1]).t, "scale");
      return p.json();
    },
  },
  {
    // AudioInput_v3 -> Gain -> AudioAnalyzer_v2 (triggered every frame) -> AudioOutput_v2, all silent:
    // the reference never clicks the microphone's Start, `render` never opens a device. Squares:
    // Array Length (128 bins of the default 256 FFT), Average Volume (0), Average Volume
    // Time-Domain (128 / 256), RMS, FFT bin 3 and waveform sample 5 (128), Listening (0) and the
    // output's Current Volume (0.6); a second analyser with FFT size 64 and Smoothing 0.9 (32 bins).
    id: "webaudio-silent-chain",
    covers: ["Ops.WebAudio.AudioInput_v3", "Ops.WebAudio.Gain", "Ops.WebAudio.AudioAnalyzer_v2", "Ops.WebAudio.AudioOutput_v2", "Ops.Array.ArrayGetNumber", TRANSFORM, MATERIAL, RECT],
    frames: [1, 30],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const mic = p.op("Ops.WebAudio.AudioInput_v3");
      const gain = p.op("Ops.WebAudio.Gain", { gain: 0.5 });
      const an = p.op("Ops.WebAudio.AudioAnalyzer_v2");
      const an2 = p.op("Ops.WebAudio.AudioAnalyzer_v2", { "FFT size": 64, Smoothing: 0.9 });
      const out = p.op("Ops.WebAudio.AudioOutput_v2", { Volume: 0.6 });
      p.link(mic, "Audio Out", gain, "audio in").link(gain, "audio out", an, "Audio In").link(an, "Audio Out", out, "Audio In").link(gain, "audio out", an2, "Audio In");
      p.link(seq, "trigger 0", an, "Trigger In").link(seq, "trigger 1", an2, "Trigger In");
      const show = (op: string, port: string, mul: number, add: number, x: number, y: number, rgb: number[]) => {
        const r = logicRect(p, null, 0, { posX: x, posY: y }, rgb);
        const m = p.op("Ops.Math.Multiply", { number2: mul });
        const s = p.op("Ops.Math.Sum", { number2: add });
        p.link(op, port, m, "number1").link(m, "result", s, "number1").link(s, "result", r.t, "scale");
        return r;
      };
      const rects = [
        show(an, "Array Length", 0.002, 0.1, -1.4, 0.5, [1, 0.4, 0.2]),
        show(an, "Average Volume", 1, 0.1, -0.7, 0.5, [0.2, 1, 0.4]),
        show(an, "Average Volume Time-Domain", 0.5, 0.05, 0, 0.5, [0.3, 0.5, 1]),
        show(an, "RMS Volume", 0.5, 0.05, 0.7, 0.5, [1, 1, 0.3]),
        show(mic, "Listening", 0.3, 0.1, 1.4, 0.5, [1, 0.3, 1]),
        show(out, "Current Volume", 0.5, 0, -1.4, -0.3, [0.3, 1, 1]),
        show(an2, "Array Length", 0.008, 0.05, -0.7, -0.3, [1, 0.6, 0.1]),
      ];
      for (const [arrPort, index, x, rgb] of [["FFT Array", 3, 0, [0.8, 0.8, 0.8]], ["Waveform Array", 5, 0.7, [0.5, 1, 0.5]]] as const) {
        const g = p.op("Ops.Array.ArrayGetNumber", { index });
        p.link(an, arrPort, g, "array");
        const r = logicRect(p, null, 0, { posX: x, posY: -0.3 }, [...rgb]);
        const m = p.op("Ops.Math.Multiply", { number2: 0.002 });
        const s = p.op("Ops.Math.Sum", { number2: 0.1 });
        p.link(g, "value", m, "number1").link(m, "result", s, "number1").link(s, "result", r.t, "scale");
        rects.push(r);
      }
      rects.forEach((r, i) => p.link(seq, `trigger ${2 + i}`, r.t, "render"));
      return p.json();
    },
  },
  probeCase("math-probes-1", [
    { op: "Ops.Math.Ceil", drive: [["Number", 0.5, 0]], out: "Result", scale: [0.1, 0.1] },
    { op: "Ops.Math.Exp", drive: [["number", 0.3, -1]], out: "result", scale: [0.2, 0] },
    { op: "Ops.Math.Log", drive: [["number", 1, 0.5]], out: "result", scale: [0.2, 0.1] },
    { op: "Ops.Math.Sqrt", drive: [["number", 1, -0.5]], out: "result", scale: [0.2, 0.05] },
    { op: "Ops.Math.Fract", drive: [["Value", 0.7, 0]], out: "Result", scale: [0.4, 0.05] },
    { op: "Ops.Math.Degrees", drive: [["Radians", 0.2, 0]], out: "Result", scale: [0.01, 0.05] },
    { op: "Ops.Math.Radians", drive: [["Degrees", 20, 0]], out: "Result", scale: [0.2, 0.05] },
    { op: "Ops.Math.Pi", drive: [["Multiply amount", 0.1, 0]], out: "Pi", scale: [0.1, 0.05] },
    { op: "Ops.Math.NumberDivisible", values: { Number: 6 }, drive: [["Divisor", 1, 1]], out: "Result", scale: [0.3, 0.1] },
    { op: "Ops.Math.IsNumberRising", drive: [["Number", 1, 0]], out: "Rising", scale: [0.3, 0.1] },
    { op: "Ops.Math.Compare.IsEven", drive: [["number1", 3, 0]], out: "result", scale: [0.3, 0.1] },
    { op: "Ops.Math.DegreeToVector", drive: [["degree", 90, 0]], out: "x", scale: [0.3, 0] },
    { op: "Ops.Math.Atan2", values: { Y: 0.5, Phase: 0.1 }, drive: [["X", 1, -1]], out: "Result", scale: [0.1, 0.2] },
    { op: "Ops.Math.Difference", values: { "Number B": 1 }, drive: [["Number A", 1, 0]], out: "Result", scale: [0.2, 0.05] },
    { op: "Ops.Math.Interpolate", values: { "Value 1": 0.1, "Value 2": 0.5 }, drive: [["Percentage", 0.3, 0]], out: "Result", scale: [1, 0] },
    { op: "Ops.Math.Compare.GreaterOrEquals", values: { number2: 1 }, drive: [["number1", 1, 0]], out: "result", scale: [0.3, 0.1] },
    { op: "Ops.Math.Compare.BetweenEquals", drive: [["Value", 2, 0]], out: "Result", scale: [0.3, 0.1] },
    { op: "Ops.Math.IndexFraction", values: { Index: 1 }, drive: [["Number", 2, 0]], out: "Result", scale: [0.3, 0.05] },
    { op: "Ops.Math.VectorLength", values: { Y: 0.2, Z: 0.1 }, drive: [["X", 0.3, 0]], out: "Length", scale: [0.5, 0] },
    { op: "Ops.Math.AddUp", values: { Number: 0.002 }, trigger: "Add", out: "Result", scale: [1, 0.05] },
    { op: "Ops.Math.Distance2d", values: { y2: 0.3 }, drive: [["x1", 0.3, 0]], out: "distance", scale: [0.5, 0.05] },
    { op: "Ops.Math.Normalize", values: { Y: 0.5 }, drive: [["X", 1, -1]], out: "Result X", scale: [0.3, 0.2] },
    { op: "Ops.Math.CircleCoordinates", drive: [["Position", 0.2, 0]], out: "X", scale: [0.3, 0] },
    { op: "Ops.Math.AngleBetweenPoints", values: { "Point 1 Y": 0.5 }, drive: [["Point 1 X", 1, -1]], out: "Angle", scale: [0.002, 0.1] },
    { op: "Ops.Math.PointInRectangle2d", values: { y: 0.5, "rect top": 0, "rect left": 0.2, "rect right": 0.8, "rect bottom": 1 }, drive: [["x", 0.5, 0]], out: "Pos x", scale: [0.3, 0.05] },
    { op: "Ops.Math.Average_v2", drive: [["number", 1, 0]], out: "result", scale: [0.2, 0.05] },
    { op: "Ops.Math.Sign", drive: [["Value", 1, -1]], out: "Result", scale: [0.2, 0.25] },
    { op: "Ops.Math.Tangent", values: { Amplitude: 0.1 }, drive: [["Value", 0.5, 0]], out: "Result", scale: [1, 0.1] },
    { op: "Ops.Math.Cosine", values: { Amplitude: 0.2 }, drive: [["Value", 1, 0]], out: "Result", scale: [1, 0.25] },
    { op: "Ops.Math.RoundEven_v2", values: { Mode: "Floor" }, drive: [["Number", 3, 0]], out: "Result", scale: [0.05, 0.05] },
    { op: "Ops.Math.ButterflyCurve_v2", drive: [["Value", 1, 0]], out: "X", scale: [0.1, 0.2] },
    { op: "Ops.Math.Compare.CompareNumbers", values: { "Comparison mode": ">=<", "Condition value": 0.5, Max: 1.5 }, drive: [["Value in", 1, 0]], out: "Result", scale: [0.3, 0.1] },
  ]),
  probeCase("math-probes-2", [
    { op: "Ops.Math.Compare.IfBetweenThen", trigger: "exe", drive: [["number", 1, 0]], out: "bs between", scale: [0.3, 0.1] },
    { op: "Ops.Math.Cross", values: { Z1: 0.5, Y2: 1 }, trigger: "Exec", drive: [["X1", 1, -1]], out: "Z", scale: [0.3, 0.2] },
    { op: "Ops.Math.Delta", drive: [["Value", 1, 0]], out: "Delta", scale: [-10, 0.1] },
    { op: "Ops.Math.Distance3d_v2", values: { z2: 0.4 }, trigger: "Calc", drive: [["x1", 0.3, 0]], out: "distance", scale: [0.5, 0.05] },
    { op: "Ops.Math.MaxSinceReset_v2", drive: [["Value", 0.2, 0]], out: "Maximum", scale: [1, 0.1] },
    { op: "Ops.Math.MinSinceReset_v2", drive: [["Value", 0.2, 0.1]], out: "Minimum", scale: [1, 0.1] },
    { op: "Ops.Math.MulMatrixXyz", trigger: "Update", arrays: [["Matrix", [2, 0, 0, 0, 0, 2, 0, 0, 0, 0, 2, 0, 0.1, 0, 0, 1]]], drive: [["X", 0.2, 0]], out: "Result X", scale: [0.5, 0.05] },
    { op: "Ops.Math.RandomCounter_v4", trigger: "Count", out: "Result", scale: [0.02, 0.3] },
    { op: "Ops.Math.RotationFromNormal", values: { "Normal Y": 1 }, trigger: "recalculate", drive: [["Normal X", 1, -1]], out: "RotationMatrix", index: 1, scale: [0.3, 0.2] },
    { op: "Ops.Math.SchlickBias", drive: [["Value", 0.4, 0]], out: "Result", scale: [0.4, 0.05] },
    { op: "Ops.Math.SimpleMovingAverage", values: { "Number of Values": 5 }, drive: [["Value", 1, 0]], out: "Result", scale: [0.2, 0.05] },
    { op: "Ops.Math.TriggerRandomNumber_v4", values: { min: 0.1, max: 0.5 }, trigger: "Generate", out: "result", scale: [1, 0] },
    { op: "Ops.Math.MercatorCoord", values: { Longitude: 30 }, drive: [["Latitude", 20, 0]], out: "Y", scale: [0.3, 0.3] },
    { op: "Ops.Math.MapGeoCoordsSpherical", arrays: [["Coordinates", [10, 20, 40, -60]]], drive: [["Radius", 0.2, 0.2]], out: "Result", index: 1, scale: [0.5, 0.1] },
  ]),
  // Array ops on number arrays: static inputs from StringToArray_v2, a timer-driven parameter where the op has one.
  probeCase("array-probes-1", [
    { op: "Ops.Array.ArrayTrigger", trigger: "Exec", arrays: [["Array", [0.2, 0.7, 0.4]]], out: "Result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.CopyArraySimple", arrays: [["Input", [0.3, 0.6]]], out: "Result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.ArrayAbs", arrays: [["In", [-0.5, -0.8]]], out: "Result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.Math.ArraySqrt", arrays: [["In", [0.25, 0.49]]], out: "Result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.Math.ArrayFloor", arrays: [["In", [0.5, 2.7]]], out: "Result", index: 1, scale: [0.3, 0] },
    { op: "Ops.Array.Math.ArrayCeil", arrays: [["In", [0.5, 1.2]]], out: "Result", index: 1, scale: [0.3, 0] },
    { op: "Ops.Array.Math.ArrayFract", arrays: [["In", [0.5, -2.75]]], out: "Result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.Math.ArrayMax", arrays: [["Array In", [0.1, 0.2]]], drive: [["Value", 0.2, 0]], out: "Array Out", index: 1, scale: [0.8, 0] },
    { op: "Ops.Array.Math.ArrayMin", arrays: [["Array In", [0.1, 0.9]]], drive: [["Value", 0.3, 0]], out: "Array Out", index: 1, scale: [0.8, 0.05] },
    { op: "Ops.Array.Math.ArrayClamp", arrays: [["Array In", [0.1, 2]]], drive: [["Max", 0.2, 0.1]], out: "Array Out", index: 1, scale: [0.8, 0] },
    { op: "Ops.Array.ArrayReverse", arrays: [["Input", [0.2, 0.4, 0.9]]], out: "Result", index: 0, scale: [1, 0] },
    { op: "Ops.Array.FlattenArray", arrays: [["Array", [0.2, 0.6]]], out: "Result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.ArrayContains_v2", arrays: [["Array", [1, 2, 3, 4, 5]]], drive: [["SearchValue", 1, 0]], out: "Index", scale: [0.15, 0.2] },
    { op: "Ops.Array.ArrayRemoveFalsy", arrays: [["Array", [0, 0, 0.7, 0, 0.3]]], out: "Result Array", index: 1, scale: [1, 0.05] },
    { op: "Ops.Array.FilterValidArray", arrays: [["Array", [0.6]]], out: "Is Valid", scale: [0.5, 0.1] },
    { op: "Ops.Array.ArraySumPrevious", values: { Padding: 0.1 }, arrays: [["Array", [0.1, 0.2, 0.3]]], out: "Result", index: 2, scale: [1, 0] },
    { op: "Ops.Array.Math.ArraySumUp", arrays: [["Array", [0.1, 0.2, 0.3]]], out: "Sum", scale: [1, 0] },
    { op: "Ops.Array.SetNumberArray", trigger: "exe", values: { index: 4 }, arrays: [["array", [0.1, 0.2]]], drive: [["value", 0.2, 0]], out: "values", index: 4, scale: [0.8, 0.05] },
    { op: "Ops.Array.SetNumbersArray3", trigger: "exe", values: { index: 1, "Value 2": 0.7 }, arrays: [["array", [0.1, 0.2, 0.3]]], out: "values", index: 4, scale: [1, 0] },
    { op: "Ops.Array.Array3To2", arrays: [["Array3x", [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]]], out: "Array2x", index: 3, scale: [1, 0] },
    { op: "Ops.Array.InterpolateNumbersArray", arrays: [["Array", [0.1, 0.9, 0.3]]], drive: [["Index Position", 0.5, 0]], out: "result", scale: [1, 0] },
    { op: "Ops.Array.Math.ArrayModulo", arrays: [["Array In", [0.1, 1.7]]], drive: [["Value", 0.1, 0.3]], out: "Array Out", index: 1, scale: [1, 0.05] },
    { op: "Ops.Array.Math.ArrayPow", arrays: [["Array in", [0.1, 0.8]]], drive: [["Pow factor", 0.5, 0]], out: "Array out", index: 1, scale: [1, 0] },
    { op: "Ops.Array.ArrayIndexBetween", arrays: [["Array", [0, 1, 2, 3, 4]]], drive: [["Value", 1, 0.5]], out: "Index", scale: [0.15, 0.1] },
    { op: "Ops.Array.ArrayMerge_v3", arrays: [["Array 0", [0.1]], ["Array 1", [0.2, 0.7]]], out: "Result", index: 2, scale: [1, 0] },
    { op: "Ops.Array.PointArray.LoopArray3", arrays: [["Array in", [0.6, 0.2, 0.3, 0.4, 0.5, 0.1]]], out: "Array out", index: 6, scale: [1, 0] },
    { op: "Ops.Array.ReverseArray3", arrays: [["Array", [0.1, 0.2, 0.3, 0.7, 0.5, 0.6, 0.9]]], out: "Reversed Array", index: 0, scale: [1, 0] },
    { op: "Ops.Array.Array4toArray3", arrays: [["Array", [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]]], out: "Result", index: 4, scale: [1, 0] },
    { op: "Ops.Array.RotateArray", arrays: [["Array in", [0.1, 0.3, 0.5, 0.7, 0.9]]], drive: [["Rotate amount", 1, 0]], out: "ArrayOut", index: 0, scale: [1, 0] },
    { op: "Ops.Array.Array3Multiply", arrays: [["Array3x", [0.1, 0.2, 0.3]]], drive: [["Mul Y", 1, 1]], out: "Result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.ArraySetNumber_v3", values: { Index: 1 }, arrays: [["Array", [0.1, 0.2]]], drive: [["Number", 0.2, 0]], out: "Result", index: 1, scale: [0.8, 0.05] },
    { op: "Ops.Array.CutArray", values: { "Remove from Start": 1, "Remove From End": 1 }, arrays: [["Source Array", [0.1, 0.6, 0.3, 0.9]]], out: "Cut Array", index: 0, scale: [1, 0] },
    { op: "Ops.Array.ArraySmoothStep", arrays: [["Array In", [0.1, 0.5]]], drive: [["Max", 0.3, 0.6]], out: "Array out", index: 1, scale: [1, 0] },
    { op: "Ops.Array.Array4GetNumbers", arrays: [["Array", [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]]], drive: [["Index", 0.5, 0]], out: "Z", scale: [1, 0] },
    { op: "Ops.Array.ArrayDivide", values: { Mode: "x/Array" }, arrays: [["Array In", [2, 4]]], drive: [["Value", 0.5, 0.5]], out: "Array Out", index: 1, scale: [1, 0.05] },
    { op: "Ops.Array.CopyArray", trigger: "Exec", arrays: [["Array", [0.1, 0.8]], ["Default", [0.3, 0.2]]], out: "Result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.CropArray", values: { "Start Index": 1, "New Length": 2 }, arrays: [["Source Array", [0.1, 0.2, 0.7, 0.9]]], out: "Cropped Array", index: 1, scale: [1, 0] },
  ].map((q): Probe => ({ ...q, scale: [q.scale[0] * 0.45, q.scale[1] * 0.45] })), [], [1, 60, 120]),
  {
    // Small Gl matrix ops, each in its own chain Sequence -> [transforms / matrix ops] -> material ->
    // small rectangle, so a wrong matrix shows as a square in the wrong place or of the wrong size.
    id: "gl-matrix-ops",
    covers: ["Ops.Gl.Matrix.Coordinates", "Ops.Gl.Matrix.TranslateView", "Ops.Gl.ResetTransform", "Ops.Gl.Identity", "Ops.Gl.IdentityViewMatrix", "Ops.Gl.Matrix.InvertMatrix", "Ops.Gl.Matrix.GetViewMatrix", "Ops.Gl.Matrix.GetModelMatrix", "Ops.Gl.Matrix.GetProjectionMatrix", "Ops.Gl.Matrix.TransformMul", "Ops.Gl.Matrix.MultiplyModelMatrix", "Ops.Gl.Matrix.MultiplyViewMatrix", "Ops.Gl.Matrix.CameraPosition", "Ops.Gl.Matrix.GetMatrixTranslation", "Ops.Gl.Matrix.GetMatrixScaling", TRANSFORM, MATERIAL, RECT, "Ops.Math.Multiply"],
    frames: [1, 60],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      let slot = 0;
      // [op, values, in port, out port]; returns the op ids
      const chain = (ops: [string, Record<string, any>, string, string][], rgb: number[], size = 0.25) => {
        const ids = ops.map(([n, v]) => p.op(n, v));
        p.link(seq, `trigger ${slot++}`, ids[0], ops[0][2]);
        for (let i = 1; i < ids.length; i++) p.link(ids[i - 1], ops[i - 1][3], ids[i], ops[i][2]);
        const m = material(p, rgb[0], rgb[1], rgb[2]);
        const r = p.op(RECT, { width: size, height: size });
        p.link(ids[ids.length - 1], ops[ops.length - 1][3], m, "render").link(m, "trigger", r, "render");
        return ids;
      };
      const T = (v: Record<string, number>): [string, Record<string, any>, string, string] => [TRANSFORM, v, "render", "trigger"];
      // TranslateView: the view moves the square up
      chain([T({ posX: -1.2 }), ["Ops.Gl.Matrix.TranslateView", { y: 0.5 }, "render", "trigger"]], [1, 0.3, 0.3]);
      // Coordinates: X of the model origin (0.6) moves a second transform by -2X
      const [, coords, t2] = chain([T({ posX: 0.6, posY: 0.6 }), ["Ops.Gl.Matrix.Coordinates", {}, "render", "trigger"], T({})], [0.3, 1, 0.3]);
      const mx = p.op("Ops.Math.Multiply", { number2: -2 });
      p.link(coords, "X", mx, "number1").link(mx, "result", t2, "posX");
      // Identity: the transform before it is dropped (square at the origin)
      chain([T({ posX: 1.2, posY: -0.5, scale: 3 }), ["Ops.Gl.Identity", {}, "exe", "trigger"]], [0.3, 0.3, 1], 0.15);
      // ResetTransform (model only), then a transform
      chain([T({ posX: 2 }), ["Ops.Gl.ResetTransform", { "Reset View Transform": false }, "exe", "trigger"], T({ posX: 1.2, posY: 0.5 })], [1, 1, 0.3]);
      // ResetTransform (model + default view)
      chain([["Ops.Gl.ResetTransform", {}, "exe", "trigger"], T({ posX: -0.5, posY: -0.4 })], [1, 0.3, 1]);
      // IdentityViewMatrix
      chain([["Ops.Gl.IdentityViewMatrix", {}, "exe", "trigger"], T({ posX: 0.4, posY: 0.4 })], [0.3, 1, 1], 0.1);
      // GetModelMatrix -> MultiplyModelMatrix: the translation twice
      const [, gm, mm] = chain([T({ posX: 0.4, posY: -0.3 }), ["Ops.Gl.Matrix.GetModelMatrix", {}, "render", "trigger"], ["Ops.Gl.Matrix.MultiplyModelMatrix", {}, "render", "trigger"]], [1, 0.6, 0.2]);
      p.link(gm, "matrix", mm, "matrix");
      // InvertMatrix of a model matrix (posX 0.5), applied under posX 1.5 -> at 1.0, lower
      const [gm2] = chain([T({ posX: 0.5 }), ["Ops.Gl.Matrix.GetModelMatrix", {}, "render", "trigger"]], [0.5, 0.5, 0.5], 0.05);
      const inv = p.op("Ops.Gl.Matrix.InvertMatrix");
      const gm2Get = p.op("Ops.Gl.Matrix.GetModelMatrix");
      p.link(gm2, "trigger", gm2Get, "render").link(gm2Get, "matrix", inv, "Matrix");
      const [, mm2] = chain([T({ posX: 1.5, posY: -0.8 }), ["Ops.Gl.Matrix.MultiplyModelMatrix", {}, "render", "trigger"]], [0.2, 0.6, 1]);
      p.link(inv, "Result", mm2, "matrix");
      // GetViewMatrix -> MultiplyViewMatrix (Identity): the same view again
      const [, gv, mv] = chain([T({ posX: -0.6, posY: -0.6 }), ["Ops.Gl.Matrix.GetViewMatrix", {}, "render", "trigger"], ["Ops.Gl.Matrix.MultiplyViewMatrix", { Identity: true }, "render", "trigger"]], [0.8, 0.2, 0.5]);
      p.link(gv, "matrix", mv, "matrix");
      // TransformMul: posX 0.2 moved by 2 * 0.2 more
      chain([T({ posX: 0.2, posY: 0.8 }), ["Ops.Gl.Matrix.TransformMul", { mul: 2 }, "render", "trigger"]], [0.6, 1, 0.6]);
      // CameraPosition Z, GetMatrixTranslation of the view (Z), GetMatrixScaling (model scale 0.5) as sizes
      const show = (op: string, port: string, mul: number, x: number, y: number, rgb: number[]) => {
        const t = p.op(TRANSFORM, { posX: x, posY: y });
        const m = p.op("Ops.Math.Multiply", { number2: mul });
        p.link(op, port, m, "number1").link(m, "result", t, "scale");
        const mat = material(p, rgb[0], rgb[1], rgb[2]);
        const r = p.op(RECT, { width: 0.25, height: 0.25 });
        p.link(seq, `trigger ${slot++}`, t, "render").link(t, "trigger", mat, "render").link(mat, "trigger", r, "render");
      };
      const cam = p.op("Ops.Gl.Matrix.CameraPosition");
      const gv2 = p.op("Ops.Gl.Matrix.GetViewMatrix");
      const gmt = p.op("Ops.Gl.Matrix.GetMatrixTranslation");
      const gp = p.op("Ops.Gl.Matrix.GetProjectionMatrix");
      const ts = p.op(TRANSFORM, { scale: 0.5 });
      const gms = p.op("Ops.Gl.Matrix.GetMatrixScaling");
      p.link(seq, `trigger ${slot++}`, cam, "render").link(cam, "trigger", gv2, "render").link(gv2, "matrix", gmt, "Matrix").link(gv2, "trigger", gmt, "render").link(gmt, "trigger", gp, "render").link(gp, "trigger", ts, "render").link(ts, "trigger", gms, "render").link(gp, "matrix", gms, "Matrix");
      show(cam, "Z", 0.3, -1.5, -0.8, [1, 0.8, 0.3]);
      show(gmt, "Z", -0.3, -1.1, -0.8, [0.3, 0.8, 1]);
      show(gms, "Scaling", 1.5, 0.9, 0.8, [1, 0.5, 0.5]);
      const gpv = p.op("Ops.Array.ArrayGetNumber", { index: 5 });
      p.link(gp, "matrix", gpv, "array");
      show(gpv, "value", 0.5, 1.5, 0.8, [0.5, 1, 0.5]);
      return p.json();
    },
  },
  {
    // GL state ops. Each chain: Sequence -> [state / matrix ops] -> material -> rectangle. Blend modes
    // draw a second square half over a first one inside the op, culling hides squares, the viewport
    // and canvas values drive square sizes.
    id: "gl-state-ops",
    covers: ["Ops.Gl.FaceCulling_v2", "Ops.Gl.BlendMode", "Ops.Gl.GlBlendFunc", "Ops.Gl.ColorMask", "Ops.Gl.ViewPortSize", "Ops.Gl.OverwriteViewportSize", "Ops.Gl.CanvasInfo_v3", "Ops.Gl.Matrix.Shear", "Ops.Gl.Matrix.ScaleXYZViewMatrix", "Ops.Gl.Matrix.Billboard", "Ops.Gl.Matrix.MultiplyProjectionMatrix_v2", TRANSFORM, MATERIAL, RECT, "Ops.Math.Multiply"],
    frames: [1],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.3, 0.3, 0.3);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      let slot = 0;
      let cur = seq;
      // slot 15 chains the next Sequence
      const seqOut = () => {
        if (slot === 15) {
          const s2 = p.op("Ops.Trigger.Sequence");
          p.link(cur, "trigger 15", s2, "exe");
          cur = s2;
          slot = 0;
        }
        return `trigger ${slot++}`;
      };
      const nextSlot = (): [string, string] => { const port = seqOut(); return [cur, port]; };
      const square = (from: string, port: string, t: Record<string, number>, rgb: number[], a = 1, size = 0.3) => {
        const tr = p.op(TRANSFORM, t);
        const m = p.op(MATERIAL, { r: rgb[0], g: rgb[1], b: rgb[2], a });
        const r = p.op(RECT, { width: size, height: size });
        p.link(from, port, tr, "render").link(tr, "trigger", m, "render").link(m, "trigger", r, "render");
        return tr;
      };
      // blend modes: an orange square, then a blue one half over it inside the op
      [["Normal", -1.5], ["Add", -1.0], ["Subtract", -0.5], ["Multiply", 0], ["None", 0.5]].forEach(([mode, x]) => {
        const s2 = p.op("Ops.Trigger.Sequence");
        p.link(...nextSlot(), s2, "exe");
        square(s2, "trigger 0", { posX: x as number, posY: 0.6 }, [1, 0.5, 0.1]);
        const bm = p.op("Ops.Gl.BlendMode", { Blendmode: mode, Premultiplied: mode === "Add" });
        p.link(s2, "trigger 1", bm, "Render");
        square(bm, "Next", { posX: (x as number) + 0.15, posY: 0.45 }, [0.1, 0.4, 1], 0.7);
      });
      // GlBlendFunc ONE / ONE with Max
      {
        const s2 = p.op("Ops.Trigger.Sequence");
        p.link(...nextSlot(), s2, "exe");
        square(s2, "trigger 0", { posX: 1.0, posY: 0.6 }, [1, 0.5, 0.1]);
        const bf = p.op("Ops.Gl.GlBlendFunc", { "Src RGB": "ONE", "Dst RGB": "ONE", "Src Alpha": "ONE", "Dst Alpha": "ONE", "Blend Equation": "Max" });
        p.link(s2, "trigger 1", bf, "Exec");
        square(bf, "Next", { posX: 1.15, posY: 0.45 }, [0.1, 0.4, 1], 0.7);
      }
      // ColorMask without red
      const cm = p.op("Ops.Gl.ColorMask", { Red: false });
      p.link(...nextSlot(), cm, "Execute");
      square(cm, "Next", { posX: 1.5, posY: 0.6 }, [1, 1, 1]);
      // face culling: back sides of a square turned around, front sides, inactive
      [[{ Discard: "Back Sides" }, { posX: -1.5, posY: 0, rotY: 180 }], [{ Discard: "Front Sides" }, { posX: -1.0, posY: 0 }], [{ Discard: "All", Active: false }, { posX: -0.5, posY: 0 }]].forEach(([v, t]) => {
        const fc = p.op("Ops.Gl.FaceCulling_v2", v);
        p.link(...nextSlot(), fc, "render");
        square(fc, "trigger", t as Record<string, number>, [0.2, 1, 0.4]);
      });
      // OverwriteViewportSize: a quarter-size viewport
      const ov = p.op("Ops.Gl.OverwriteViewportSize", { Width: 320, Height: 180 });
      p.link(...nextSlot(), ov, "Exec");
      square(ov, "next", { posX: 0, posY: 0 }, [1, 0.2, 0.2]);
      // ViewPortSize width and CanvasInfo aspect as square sizes
      const vs = p.op("Ops.Gl.ViewPortSize");
      p.link(...nextSlot(), vs, "Exec");
      const tv = square(vs, "Next", { posX: 0.5, posY: 0 }, [1, 1, 0.3]);
      const mv = p.op("Ops.Math.Multiply", { number2: 1 / 640 });
      p.link(vs, "Width", mv, "number1").link(mv, "result", tv, "scale");
      const ci = p.op("Ops.Gl.CanvasInfo_v3");
      const mc = p.op("Ops.Math.Multiply", { number2: 0.4 });
      const tc = square(...nextSlot(), { posX: 1.0, posY: 0 }, [0.3, 1, 1]);
      p.link(ci, "Aspect Ratio", mc, "number1").link(mc, "result", tc, "scale");
      // matrices: Shear, ScaleXYZViewMatrix, Billboard on a rotated transform, MultiplyProjectionMatrix_v2
      const tsh = p.op(TRANSFORM, { posX: -1.4, posY: -0.6 });
      const sh = p.op("Ops.Gl.Matrix.Shear", { shearX: 0.4, shearY: 0.2 });
      p.link(...nextSlot(), tsh, "render").link(tsh, "trigger", sh, "render");
      square(sh, "trigger", {}, [1, 0.6, 1]);
      const sv = p.op("Ops.Gl.Matrix.ScaleXYZViewMatrix", { x: 1.5, y: 0.5 });
      p.link(...nextSlot(), sv, "render");
      square(sv, "trigger", { posX: -0.6, posY: -0.6 }, [0.6, 0.6, 1]);
      const tb = p.op(TRANSFORM, { posX: 0.2, posY: -0.6, rotY: 60, rotX: 30 });
      const bb = p.op("Ops.Gl.Matrix.Billboard");
      p.link(...nextSlot(), tb, "render").link(tb, "trigger", bb, "Exec");
      square(bb, "Next", {}, [1, 1, 1]);
      const mp = p.op("Ops.Gl.Matrix.MultiplyProjectionMatrix_v2");
      const pm = p.op("Ops.Array.StringToArray_v2", { text: "0.5,0,0,0,0,0.5,0,0,0,0,1,0,0,0,0,1", Numbers: true });
      p.link(pm, "array", mp, "matrix");
      p.link(...nextSlot(), mp, "render");
      square(mp, "trigger", { posX: 2.0, posY: -1.2 }, [1, 0.8, 0.4]);
      return p.json();
    },
  },
  {
    // Grid (XY centred, XZ not centred, both as lines) and RenderGeometry_v2 drawing Cube_v2's geometry
    // output (Render Mesh off on the cube itself), once with Render Mesh off.
    id: "gl-grid-rendergeometry",
    covers: ["Ops.Gl.Meshes.Grid", "Ops.Gl.RenderGeometry_v2", CUBE, TRANSFORM, MATERIAL, "Ops.Trigger.Sequence"],
    frames: [1],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const chain = (slot: number, t: Record<string, number>, rgb: number[], op: string, values: Record<string, any>, inPort: string) => {
        const tr = p.op(TRANSFORM, t);
        const m = material(p, rgb[0], rgb[1], rgb[2]);
        const o = p.op(op, values);
        p.link(seq, `trigger ${slot}`, tr, "render").link(tr, "trigger", m, "render").link(m, "trigger", o, inPort);
        return o;
      };
      chain(0, { posX: -0.9, scale: 0.08 }, [1, 1, 1], "Ops.Gl.Meshes.Grid", {}, "Render");
      chain(1, { posX: 0.2, posY: -0.5, rotX: 20, scale: 0.1 }, [1, 0.6, 0.2], "Ops.Gl.Meshes.Grid", { Axis: "XZ", Center: false, Num: 6, Spacing: 1.5 }, "Render");
      const cube = chain(2, { posX: 1.2, posY: 0.4, rotY: 30, rotX: 20 }, [0.3, 0.6, 1], CUBE, { "Render Mesh": false, Width: 0.5, Height: 0.5, Length: 0.5 }, "Render");
      const rg = p.op("Ops.Gl.RenderGeometry_v2");
      p.link(cube, "Next", rg, "render").link(cube, "geometry", rg, "Geometry");
      const cube2 = chain(3, { posX: 1.2, posY: -0.6 }, [1, 0.3, 0.3], CUBE, { "Render Mesh": false, Width: 0.5, Height: 0.5, Length: 0.5 }, "Render");
      const rg2 = p.op("Ops.Gl.RenderGeometry_v2", { "Render Mesh": false });
      p.link(cube2, "Next", rg2, "render").link(cube2, "geometry", rg2, "Geometry");
      return p.json();
    },
  },
  {
    // ScaleGeometry on Cube_v2's geometry (cube not drawn), drawn by RenderGeometry_v2: factor with per-axis
    // multipliers, and "Target Size Y" (a 0.5 x 1 x 0.5 box scaled to height 0.6)
    id: "geometry-scale",
    covers: ["Ops.Graphics.Geometry.ScaleGeometry", "Ops.Gl.RenderGeometry_v2", CUBE, TRANSFORM, MATERIAL, "Ops.Trigger.Sequence"],
    frames: [1],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const variants: [Record<string, any>, number][] = [
        [{ Scale: 0.5, "Multiply X": 2, "Multiply Y": 0.5 }, -0.9],
        [{ Method: "Target Size Y", Scale: 0.6 }, 0.9],
      ];
      variants.forEach(([values, x], i) => {
        const t = p.op(TRANSFORM, { posX: x, rotY: 30, rotX: 20 });
        const m = material(p, 0.3 + i * 0.6, 0.6, 1 - i * 0.6);
        const cube = p.op(CUBE, { "Render Mesh": false, Width: 0.5, Height: 1, Length: 0.5 });
        const sg = p.op("Ops.Graphics.Geometry.ScaleGeometry", values);
        const rg = p.op("Ops.Gl.RenderGeometry_v2");
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", cube, "Render");
        p.link(cube, "Next", rg, "render").link(cube, "geometry", sg, "Geometry").link(sg, "Result", rg, "Geometry");
      });
      return p.json();
    },
  },
  // TriggerLimiter fires on frame 1 and then every 300 ms; MonoFlop stays on (100 s); LoadingStatus_v2
  // has finished after its first exe; GaussianRandomArray is seeded; DateAndTime's Timestamp follows the
  // virtual clock in steps of the update rate.
  probeCase("patch-misc-ops", [
    // durations off the 60 fps grid: at an exact multiple, whether it fires depends on performance.now's epsilon
    { op: "Ops.Trigger.TriggerLimiter", trigger: "In Trigger", values: { Milliseconds: 310 }, out: "Progress", scale: [1, 0] },
    { op: "Ops.Trigger.TriggerLimiter", trigger: "In Trigger", values: { Milliseconds: 1010 }, out: "Progress", scale: [1, 0] },
    { op: "Ops.Boolean.MonoFlop", trigger: "Trigger", values: { Duration: 100, "Value True": 0.7 }, out: "Result", scale: [1, 0.1] },
    { op: "Ops.Boolean.MonoFlop", values: { "Value False": 0.5 }, out: "Result", scale: [1, 0.1] },
    { op: "Ops.Cables.LoadingStatus_v2", trigger: "exe", out: "Finished Initial Loading", scale: [0.5, 0.3] },
    { op: "Ops.Cables.LoadingStatus_v2", trigger: "exe", out: "Loading", scale: [0.5, 0.3] },
    { op: "Ops.Cables.UIMode", out: "UI", scale: [0.5, 0.3] },
    { op: "Ops.Math.GaussianRandomArray", values: { Num: 10, "Random Seed": 5, Deviation: 0.3 }, out: "Array", index: 3, scale: [1, 0.5] },
    { op: "Ops.Math.GaussianRandomArray", values: { Num: 10, "Random Seed": 5, Deviation: 0.3 }, out: "Array", index: 8, scale: [1, 0.5] },
    { op: "Ops.Math.GaussianRandomArray", values: { Num: 7, "Random Seed": 2 }, out: "Array", index: 6, scale: [0.3, 0.5] },
  ]),
  {
    // FPS Limit: cables' render loop skips whole frames (60 fps steps, limit 30: frames 1, 2, 4, 6, ...; limit 5
    // in the second loop of a separate case would conflict, so one loop). Bars: rendered-frame count (TriggerCounter on
    // the loop) and the timer, which also only advances in rendered frames. Skipped frames keep the last image.
    id: "mainloop-fps-limit",
    covers: [MAINLOOP, "Ops.Trigger.TriggerCounter", "Ops.Anim.Timer_v2", "Ops.Math.Multiply", "Ops.Gl.ClearColor", "Ops.Trigger.Sequence", TRANSFORM, MATERIAL, RECT],
    frames: [1, 2, 3, 4, 5, 30, 31, 60],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP, { "FPS Limit": 30 });
      const clear = p.op("Ops.Gl.ClearColor", { r: 0.1, g: 0.1, b: 0.1, a: 1 });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(loop, "trigger", clear, "render").link(clear, "trigger", seq, "exe");
      const count = p.op("Ops.Trigger.TriggerCounter");
      p.link(seq, "trigger 0", count, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      [[count, "timesTriggered", 0.06, -0.4, [1, 0.5, 0.2]], [timer, "Time", 3, 0.4, [0.3, 0.7, 1]]].forEach(([src, port, mul, y, col]: any, i) => {
        const t = p.op(TRANSFORM, { posY: y, posX: -1.5 });
        const m = material(p, col[0], col[1], col[2]);
        const r = p.op(RECT, { width: 1, height: 0.3, "pivot x": "left" });
        const sc = p.op("Ops.Math.Multiply", { number2: mul });
        p.link(seq, `trigger ${i + 1}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(src, port, sc, "number1").link(sc, "result", r, "width");
      });
      return p.json();
    },
  },
  probeCase("patch-ops-probes-4", [
    { op: "Ops.Ui.Routing.RouteArray", arrays: [["Array In", [0.3, 0.6]]], out: "Array Out", index: 1, scale: [1, 0] },
    { op: "Ops.String.LeftPad_v2", values: { Value: "7", Char: "1", Num: 3 }, out: "String", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [0.005, 0] },
    { op: "Ops.String.LeftPad_v2", values: { Value: "12345", Num: 3 }, out: "String", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [0.00002, 0] },
    { op: "Ops.String.GateString", values: { "String In": "0.4", "Pass Through": true }, out: "String Out", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [1, 0.1] },
    { op: "Ops.String.GateString", values: { "When False": "custom", "Custom Value": "0.25" }, out: "String Out", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [1, 0.1] },
    { op: "Ops.Array.Math.ArrayMathArray", values: { "Math function": "max" }, arrays: [["array 0", [0.2, 0.1]], ["array 1", [0.5, 0.6]]], out: "Array result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.Math.ArrayMathArray", values: { "Math function": "%" }, arrays: [["array 0", [0.7, 0.9]], ["array 1", [0.5, 0.4]]], out: "Array result", index: 1, scale: [1, 0.1] },
    { op: "Ops.Array.Math.ArrayMathArray", arrays: [["array 0", [0.2, 0.1, 0.3]], ["array 1", [0.5]]], out: "Array length", scale: [0.2, 0] },
    { op: "Ops.Date.DateDifference", values: { "Timestamp 1": 90061001, "Timestamp 2": 0 }, out: "Hours", scale: [0.3, 0.1] },
    { op: "Ops.Date.DateDifference", values: { "Timestamp 1": 90061001, "Timestamp 2": 0 }, out: "Milliseconds", scale: [0.3, 0.1] },
    { op: "Ops.Date.DateDifference", values: { "Timestamp 1": 40000000000, "Timestamp 2": 0 }, out: "Month", scale: [0.08, 0.1] },
    { op: "Ops.Date.DateDifference", values: { "Timestamp 1": 40000000000, "Timestamp 2": 0 }, out: "Day", scale: [0.03, 0.1] },
    { op: "Ops.Date.DateDifference", values: { "Timestamp 1": 0, "Timestamp 2": 5000, "Stop at 0": true }, out: "Seconds", scale: [0.01, 0.1] }, // Stop at 0 is set after the timestamps and does not update: 55,
    { op: "Ops.Number.DelayedNumber", trigger: "Update", drive: [["Value", 0.4, 0.1]], values: { Delay: 0.5 }, out: "Result", scale: [1, 0] },
    { op: "Ops.Number.DelayedNumber", trigger: "Update", drive: [["Value", 0.4, 0.1]], values: { Delay: 0.3, "Clear on Change": true }, out: "Result", scale: [1, 0] },
  ], [], [1, 20, 40, 80, 120]),
  probeCase("patch-ops-probes-5", [
    { op: "Ops.Array.StringToArray_v3", values: { text: "1;2;x;4", Separator: ";", Type: "Numbers" }, out: "array", index: 2, scale: [-0.4, 0] },
    { op: "Ops.Array.StringToArray_v3", values: { text: "1,2\n3,4\n", Separator: "," }, out: "length", scale: [0.15, 0.1] },
    { op: "Ops.Array.StringToArray_v3", values: { text: " 0.3, 0.5 " }, out: "array", index: 1, scale: [1, 0] },
    { op: "Ops.Array.StringToArray_v3", values: { text: "0.2|0.7", Separator: "Custom", "Custom Separator": "|", Type: "Strings" }, out: "array", index: 1, scale: [1, 0] },
    { op: "Ops.Array.Array1toX_v2", arrays: [["Array1x", [0.1, 0.5, 0.9]]], out: "Array3x", index: 3, scale: [1, 0] },
    { op: "Ops.Array.Array1toX_v2", arrays: [["Array1x", [0.1, 0.5, 0.9]]], out: "Array3x", index: 4, scale: [1, 0.1] },
    { op: "Ops.Array.Array1toX_v2", values: { Format: "ABCD", D: "index" }, arrays: [["Array1x", [0.1, 0.5, 0.9]]], out: "Array3x", index: 11, scale: [0.3, 0.1] },
    { op: "Ops.Array.Array1toX_v2", values: { Format: "AB", B: "-1-1" }, arrays: [["Array1x", [0.1, 0.5, 0.9]]], out: "Array3x", index: 5, scale: [1, 0.3] },
    { op: "Ops.Array.Array1toX_v2", values: { Format: "AB" }, arrays: [["Array1x", [0.1, 0.5, 0.9]]], out: "Total points", scale: [0.2, 0] },
    { op: "Ops.Math.DeltaSum", drive: [["Delta Value", 0.01, 0]], out: "Absolute Value", scale: [0.5, 0.1] },
    { op: "Ops.Math.DeltaSum", drive: [["Delta Value", 0.001, 0.02]], values: { Limit: true, Max: 0.6, Rubberband: 0.2, "Default Value": 0.1 }, out: "Absolute Value", scale: [1, 0] },
    { op: "Ops.Math.PerlinNoise_v2", drive: [["X", 0.3, 0.1]], values: { Seed: 5 }, out: "Result", scale: [1, 0] },
    { op: "Ops.Math.PerlinNoise_v2", drive: [["Y", 0.2, 0.3]], values: { X: 0.7, Scale: 2 }, out: "Result", scale: [1, 0] },
  ]),
  {
    // SwitchTrigger passes only "Trigger in <index>"; RouteTrigger passes through; IfFalseThen_v2 picks then/else
    id: "trigger-routing-2",
    covers: ["Ops.Trigger.SwitchTrigger", "Ops.Ui.Routing.RouteTrigger", "Ops.Boolean.IfFalseThen_v2", "Ops.Trigger.Sequence", TRANSFORM, MATERIAL, RECT],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      const square = (x: number, y: number, col: number[]) => {
        const t = p.op(TRANSFORM, { posX: x, posY: y, scale: 0.4 });
        const m = material(p, col[0], col[1], col[2]);
        const r = p.op(RECT);
        p.link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        return t;
      };
      // index 2: of three inputs only the third passes (drawn once at x=-1 + 0.5 * 2)
      const sw = p.op("Ops.Trigger.SwitchTrigger", { "Trigger Index": 2 });
      [0, 1, 2].forEach((i) => p.link(seq, `trigger ${i}`, sw, `Trigger in ${i}`));
      const route = p.op("Ops.Ui.Routing.RouteTrigger");
      p.link(sw, "Trigger out", route, "Trigger").link(route, "Next", square(-1, 0.5, [1, 0.5, 0.2]), "render");
      // out of range index 20 -> 15: nothing from input 0
      const sw2 = p.op("Ops.Trigger.SwitchTrigger", { "Trigger Index": 20 });
      p.link(seq, "trigger 3", sw2, "Trigger in 0").link(sw2, "Trigger out", square(0, 0.5, [1, 0, 0]), "render");
      [false, true].forEach((v, i) => {
        const iff = p.op("Ops.Boolean.IfFalseThen_v2", { Boolean: v });
        p.link(seq, `trigger ${4 + i}`, iff, "Exe");
        p.link(iff, "then", square(-1 + i, -0.5, [0.3, 0.8, 0.3]), "render");
        p.link(iff, "else", square(-0.5 + i, -0.5, [0.3, 0.5, 1]), "render");
      });
      return p.json();
    },
  },
  {
    // FresnelGlow on spheres (random colour: Math.random at construction; set colour; inactive) and
    // TransformTextureCoordinates on a textured rectangle (translate/repeat/rotate from the timer; flipped)
    id: "shadereffects-fresnel-texcoords",
    covers: ["Ops.Gl.ShaderEffects.FresnelGlow", "Ops.Gl.ShaderEffects.TransformTextureCoordinates", "Ops.Graphics.Meshes.Sphere_v2", "Ops.Gl.Texture_v3", "Ops.Anim.Timer_v2", "Ops.Math.Multiply", TRANSFORM, MATERIAL, RECT, "Ops.Trigger.Sequence"],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p), "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const fresnel = (slot: number, x: number, values: Record<string, any>) => {
        const tr = p.op(TRANSFORM, { posX: x, posY: 0.5, scale: 0.45 });
        const m = material(p, 0.2, 0.25, 0.4);
        const fx = p.op("Ops.Gl.ShaderEffects.FresnelGlow", values);
        const s = p.op("Ops.Graphics.Meshes.Sphere_v2");
        p.link(seq, `trigger ${slot}`, tr, "render").link(tr, "trigger", m, "render").link(m, "trigger", fx, "Trigger In").link(fx, "Trigger Out", s, "render");
        return fx;
      };
      fresnel(0, -1.2, {});
      const f2 = fresnel(1, 0, { R: 1, G: 0.6, B: 0.1, "Fresnel Exponent": 1.5 });
      const ex = p.op("Ops.Math.Multiply", { number2: 2 });
      p.link(timer, "Time", ex, "number1").link(ex, "result", f2, "Fresnel Intensity");
      fresnel(2, 1.2, { R: 0, G: 1, B: 0, Active: false });
      const tex = p.op("Ops.Gl.Texture_v3", { File: "testcard.png" });
      const panel = (slot: number, x: number, values: Record<string, any>) => {
        const tr = p.op(TRANSFORM, { posX: x, posY: -0.5 });
        const m = material(p, 1, 1, 1);
        const fx = p.op("Ops.Gl.ShaderEffects.TransformTextureCoordinates", values);
        const r = p.op(RECT, { width: 0.8, height: 0.8 });
        p.link(tex, "Texture", m, "texture");
        p.link(seq, `trigger ${slot}`, tr, "render").link(tr, "trigger", m, "render").link(m, "trigger", fx, "render").link(fx, "Trigger", r, "render");
        return fx;
      };
      const t1 = panel(3, -1.1, { "Repeat X": 2, "Repeat Y": 1.5 });
      const tx = p.op("Ops.Math.Multiply", { number2: 0.3 });
      p.link(timer, "Time", tx, "number1").link(tx, "result", t1, "Translate X").link(tx, "result", t1, "Rotation");
      panel(4, 0, { "Flip X": true, "Translate Y": 0.25 });
      panel(5, 1.1, { "Flip Y": true, Rotation: 0.125, "Repeat X": 0.5 });
      return p.json();
    },
  },
  {
    // ForceCanvasSize (aspect ratio 1:1, fill height): the canvas becomes 360x360 (frame 1 is skipped: cables resizes
    // in the middle of it). Bars: its Width output, a VizTrigger count; VizGraph only shows values in the editor.
    id: "force-canvas-size",
    covers: ["Ops.Gl.ForceCanvasSize", "Ops.Ui.VizTrigger", "Ops.Ui.VizGraph", MAINLOOP, "Ops.Gl.ClearColor", "Ops.Trigger.Sequence", "Ops.Math.Multiply", TRANSFORM, MATERIAL, RECT],
    frames: [2, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const force = p.op("Ops.Gl.ForceCanvasSize", { Force: "Aspect Ratio", "Aspect Ratio": "1:1", "Fill Parent": "Height" });
      const viz = p.op("Ops.Ui.VizTrigger");
      const clear = p.op("Ops.Gl.ClearColor", { r: 0.1, g: 0.15, b: 0.2, a: 1 });
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(loop, "trigger", force, "Trigger").link(force, "Next", viz, "Trigger").link(viz, "Next", clear, "render").link(clear, "trigger", seq, "exe");
      const graph = p.op("Ops.Ui.VizGraph");
      p.link(force, "Width", graph, "Number 1");
      [[force, "Width", 0.004, 0.4, [1, 0.6, 0.2]], [viz, "Count", 0.02, -0.4, [0.3, 0.7, 1]]].forEach(([src, port, mul, y, col]: any, i) => {
        const t = p.op(TRANSFORM, { posY: y, posX: -0.9 });
        const m = material(p, col[0], col[1], col[2]);
        const r = p.op(RECT, { width: 1, height: 0.3, "pivot x": "left" });
        const sc = p.op("Ops.Math.Multiply", { number2: mul });
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(src, port, sc, "number1").link(sc, "result", r, "width");
      });
      return p.json();
    },
  },
  // DateAndTime: Timestamp (virtual Date.now) updates every 500 / 200 ms on the virtual timer clock
  probeCase("date-and-time", [
    { op: "Ops.Date.DateAndTime", out: "Timestamp", via: ["Ops.Math.Modulo", "number1", "result", { number2: 2000 }], scale: [0.0005, 0.1] },
    { op: "Ops.Date.DateAndTime", values: { "Update Rate": 200 }, out: "Timestamp", via: ["Ops.Math.Modulo", "number1", "result", { number2: 2000 }], scale: [0.0005, 0.1] },
  ], [], [1, 29, 31, 60, 90, 120]),
  {
    // SimpleSpline_v2: a line strip, the same points as LINES limited to 4 points, and a strip whose
    // points come from ArraySin of a timer (rebuilt every frame).
    id: "gl-simplespline-v2",
    covers: ["Ops.Gl.Meshes.SimpleSpline_v2", "Ops.Array.StringToArray_v2", "Ops.Array.Math.ArraySin", "Ops.Anim.Timer_v2", TRANSFORM, MATERIAL, "Ops.Trigger.Sequence"],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p), "trigger", seq, "exe");
      const pts = p.op("Ops.Array.StringToArray_v2", { text: "-0.5,-0.4,0, -0.3,0.4,0, 0,-0.2,0, 0.2,0.5,0, 0.4,-0.4,0, 0.6,0.3,0", Numbers: true });
      const spline = (slot: number, t: Record<string, number>, rgb: number[], values: Record<string, any>) => {
        const tr = p.op(TRANSFORM, t);
        const m = material(p, rgb[0], rgb[1], rgb[2]);
        const sp = p.op("Ops.Gl.Meshes.SimpleSpline_v2", values);
        p.link(seq, `trigger ${slot}`, tr, "render").link(tr, "trigger", m, "render").link(m, "trigger", sp, "Render");
        return sp;
      };
      p.link(pts, "array", spline(0, { posX: -1.2, posY: 0.3 }, [1, 1, 1], {}), "Points");
      p.link(pts, "array", spline(1, { posX: 0, posY: 0.3 }, [1, 0.6, 0.2], { "Line Strip": false, "Num Points": 4 }), "Points");
      const timer = p.op("Ops.Anim.Timer_v2");
      const base = p.op("Ops.Array.StringToArray_v2", { text: "0,0,0, 0.3,0.3,0, 0.6,0.6,0, 0.9,0.9,0, 1.2,1.2,0, 1.5,1.5,0", Numbers: true });
      const sin = p.op("Ops.Array.Math.ArraySin", { Amplitude: 0.4 });
      p.link(base, "array", sin, "array in").link(timer, "Time", sin, "Phase");
      p.link(sin, "Array result", spline(2, { posX: 0.9, posY: -0.5 }, [0.3, 0.7, 1], { TexCoords: "0-1" }), "Points");
      return p.json();
    },
  },
  {
    // ArrayToTexture_v2 in several structures / formats / sizes, each drawn on a rectangle (nearest);
    // TextureColorPick reads pixels of two of them (the value arrives a frame later) and scales squares.
    id: "gl-arraytotexture-colorpick",
    covers: ["Ops.Gl.ArrayToTexture_v2", "Ops.Gl.TextureColorPick", "Ops.Array.StringToArray_v2", TRANSFORM, MATERIAL, RECT, "Ops.Trigger.Sequence"],
    frames: [1, 2, 30],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p), "trigger", seq, "exe");
      let slot = 0;
      const rgba = "1,0,0,1, 0,1,0,1, 0,0,1,1, 1,1,0,1, 0,1,1,0.5, 1,0,1,1";
      const show = (x: number, y: number, tex: [string, string]) => {
        const t = p.op(TRANSFORM, { posX: x, posY: y });
        const m = p.op(MATERIAL, { r: 1, g: 1, b: 1 });
        const r = p.op(RECT, { width: 0.5, height: 0.5 });
        p.link(seq, `trigger ${slot++}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(tex[0], tex[1], m, "texture");
      };
      const a2t = (text: string, values: Record<string, any>) => {
        const a = p.op("Ops.Array.StringToArray_v2", { text, Numbers: true });
        const o = p.op("Ops.Gl.ArrayToTexture_v2", values);
        p.link(seq, `trigger ${slot++}`, o, "Update").link(a, "array", o, "array");
        return o;
      };
      const t1 = a2t(rgba, { width: 3, height: 2 });
      show(-1.4, 0.5, [t1, "Texture out"]);
      const t2 = a2t(rgba, { width: 3, height: 2, "Pixel Format": "RGBA 8bit ubyte" });
      show(-0.8, 0.5, [t2, "Texture out"]);
      const t3 = a2t("0,0.25,0.5,0.75,1,0.5,0.2,0.9,0.1", { "Source Structure": "MONO", Size: "Square" });
      show(-0.2, 0.5, [t3, "Texture out"]);
      const t4 = a2t("1,0.5,0, 0,0.5,1, 0.3,0.3,0.3", { "Source Structure": "RGB", Size: "Row", Flip: true });
      show(0.4, 0.5, [t4, "Texture out"]);
      const t5 = a2t("1,0,0,1, 0,0,1,1", { width: 4, height: 4, "Fill Up": true, Wrap: "clamp to edge" });
      show(1.0, 0.5, [t5, "Texture out"]);
      const t6 = a2t("0.2,0.9,0.4,1, 0.9,0.2,0.4,1", { Size: "Column", Filter: "linear" });
      show(1.6, 0.5, [t6, "Texture out"]);
      // colour picks: pixel (1,0) of the 3x2 float texture and 0-1 coordinates in the ubyte one
      const pick = (tex: number, values: Record<string, any>, x: number) => {
        const cp = p.op("Ops.Gl.TextureColorPick", values);
        p.link(seq, `trigger ${slot++}`, cp, "update").link(tex, "Texture out", cp, "texture");
        const tr = p.op(TRANSFORM, { posX: x, posY: -0.5 });
        const m = p.op(MATERIAL, {});
        const r = p.op(RECT, { width: 0.4, height: 0.4 });
        p.link(cp, "trigger", tr, "render").link(tr, "trigger", m, "render").link(m, "trigger", r, "render");
        p.link(cp, "Red", m, "r").link(cp, "Green", m, "g").link(cp, "Blue", m, "b").link(cp, "Alpha", tr, "scale");
      };
      pick(t1 as any, { X: 1, Y: 0 }, -1.0);
      pick(t1 as any, { X: 2, Y: 1 }, -0.4);
      pick(t2 as any, { Coordinates: "0-1", X: 0.5, Y: 0.9 }, 0.2);
      pick(t3 as any, { X: 2, Y: 2 }, 0.8);
      return p.json();
    },
  },
  {
    // ColorArea_v5 between material and mesh: a sphere area moving over a rectangle (world space,
    // falloff), a box area (multiply, smoothstep), an infinite X axis area (add, inverted), a UV-space
    // area (pow2) and one with the default (random) colour.
    id: "shadereffects-colorarea-v5",
    covers: ["Ops.Gl.ShaderEffects.ColorArea_v5", "Ops.Anim.Timer_v2", "Ops.Math.Sine", "Ops.Math.Sum", TRANSFORM, MATERIAL, RECT, "Ops.Trigger.Sequence"],
    frames: [1, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p), "trigger", seq, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const sine = p.op("Ops.Math.Sine", { amplitude: 0.3 });
      p.link(timer, "Time", sine, "value");
      const panel = (slot: number, x: number, y: number, values: Record<string, any>) => {
        const tr = p.op(TRANSFORM, { posX: x, posY: y });
        const m = material(p, 0.5, 0.5, 0.5);
        const ca = p.op("Ops.Gl.ShaderEffects.ColorArea_v5", values);
        const r = p.op(RECT, { width: 0.9, height: 0.9 });
        p.link(seq, `trigger ${slot}`, tr, "render").link(tr, "trigger", m, "render").link(m, "trigger", ca, "Render").link(ca, "Next", r, "render");
        return ca;
      };
      const a = panel(0, -1.1, 0.5, { Size: 0.2, Falloff: 0.15, Amount: 1, r: 1, g: 0.2, b: 0.1 });
      const sx = p.op("Ops.Math.Sum", { number2: -1.1 });
      p.link(sine, "result", sx, "number1").link(sx, "result", a, "x");
      panel(1, 0, 0.5, { Area: "Box", Size: 0.2, Falloff: 0.1, "Falloff Curve": "Smoothstep", "Blend ": "Multiply", Amount: 1, r: 0.2, g: 1, b: 0.3, x: 0.1, y: 0.6, Roundness: 0.3 });
      panel(2, 1.1, 0.5, { Area: "Axis X Infinite", Size: 0.1, Falloff: 0.4, Invert: true, "Blend ": "Add", Amount: 0.7, r: 0.1, g: 0.3, b: 1, x: 1.1 });
      panel(3, -0.55, -0.5, { Space: "UV", Size: 0.3, Falloff: 0.2, "Falloff Curve": "pow2", Amount: 1, r: 1, g: 1, b: 0, x: 0.5, y: 0.5 });
      panel(4, 0.55, -0.5, { Size: 0.3, Amount: 0.8, x: 0.55, y: -0.5 });
      return p.json();
    },
  },
  {
    // CustomShader_v2: uniforms of the fragment code become ports (values from the patch file, one
    // driven by a timer); "tex" is linked to an image, "stripes" stays on the temp texture. Right:
    // the same op with "Use As Material" off leaves the basic material in place.
    id: "shader-customshader-v2",
    covers: ["Ops.Gl.Shader.CustomShader_v2", "Ops.Gl.Texture_v3", "Ops.Anim.Timer_v2", "Ops.Math.Sine", TRANSFORM, MATERIAL, RECT, "Ops.Trigger.Sequence"],
    frames: [1, 30],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p), "trigger", seq, "exe");
      const frag = [
        "IN vec2 texCoord;",
        "UNI float amount;",
        "UNI vec3 tint;",
        "UNI sampler2D tex;",
        "UNI sampler2D stripes;",
        "UNI bool useStripes;",
        "UNI int steps;",
        "{{MODULES_HEAD}}",
        "void main()",
        "{",
        "    vec4 col=texture(tex,texCoord);",
        "    if(useStripes) col.rgb=mix(col.rgb,texture(stripes,texCoord*0.5).rgb,0.5);",
        "    col.rgb=floor(col.rgb*float(steps))/float(steps);",
        "    col.rgb=mix(col.rgb,tint,amount);",
        "    {{MODULE_COLOR}}",
        "    outColor=col;",
        "}",
      ].join("\n");
      const values = { "Fragment Code": frag, amount: 0.3, "tint X": 1, "tint Y": 0.2, "tint Z": 0.1, useStripes: true, steps: 4 };
      const img = p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" });
      const cs = p.op("Ops.Gl.Shader.CustomShader_v2", values);
      const t1 = p.op(TRANSFORM, { posX: -0.6 });
      const r1 = p.op(RECT, { width: 1.1, height: 1.1 });
      p.link(seq, "trigger 0", t1, "render").link(t1, "trigger", cs, "render").link(cs, "trigger", r1, "render").link(img, "Texture", cs, "tex");
      const timer = p.op("Ops.Anim.Timer_v2");
      const sine = p.op("Ops.Math.Sine", { amplitude: 0.5 });
      p.link(timer, "Time", sine, "value").link(sine, "result", cs, "tint Y");
      const t2 = p.op(TRANSFORM, { posX: 0.8 });
      const m2 = material(p, 0.3, 0.8, 0.4);
      const cs2 = p.op("Ops.Gl.Shader.CustomShader_v2", { ...values, "Use As Material": false });
      const r2 = p.op(RECT, { width: 1.1, height: 1.1 });
      p.link(seq, "trigger 1", t2, "render").link(t2, "trigger", m2, "render").link(m2, "trigger", cs2, "render").link(cs2, "trigger", r2, "render");
      return p.json();
    },
  },
  {
    // ArrayToTexture_v2 from number arrays, each texture on a square (2x2 grid). Top left: MONO 4x2 float, linear,
    // from ArrayMerge_v3 of a 0..1 array and a byte array mapped to 0..1 (the audio texture of the neoscon Shadertoy
    // scenes). Top right: RGB "Square" 8 bit, values past 0..1 wrap like a Uint8Array store. Bottom left: RGBA "Row"
    // with alpha. Bottom right: MONO Fill Up 4x4 float, flipped, mirrored repeat.
    id: "array-to-texture-v2",
    covers: ["Ops.Gl.ArrayToTexture_v2", "Ops.Array.ArrayMerge_v3", "Ops.Array.MapRangeArray", "Ops.Array.StringToArray_v3", MATERIAL, TRANSFORM, RECT, "Ops.Trigger.Sequence"],
    frames: [1, 3],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p), "trigger", seq, "exe");
      const arr = (text: string) => p.op("Ops.Array.StringToArray_v3", { text });
      const panel = (slot: number, x: number, y: number, tex: Record<string, any>, src: [string, string]) => {
        const t = p.op(TRANSFORM, { posX: x, posY: y });
        const a2t = p.op("Ops.Gl.ArrayToTexture_v2", tex);
        const m = material(p, 1, 1, 1);
        const r = p.op(RECT, { width: 0.9, height: 0.9 });
        p.link(seq, "trigger " + slot, t, "render").link(t, "trigger", a2t, "Update").link(a2t, "Next", m, "render").link(m, "trigger", r, "render");
        p.link(src[0], src[1], a2t, "array").link(a2t, "Texture out", m, "texture");
      };
      const bytes = p.op("Ops.Array.MapRangeArray", { "old min": 0, "old max": 255, "new min": 0, "new max": 1 });
      p.link(arr("0,64,128,255"), "array", bytes, "array");
      const merge = p.op("Ops.Array.ArrayMerge_v3");
      p.link(arr("0,0.25,0.5,1"), "array", merge, "Array 0").link(bytes, "result", merge, "Array 2");
      panel(0, -0.5, 0.5, { "Source Structure": "MONO", width: 4, height: 2, Filter: "linear", Wrap: "clamp to edge" }, [merge, "Result"]);
      panel(1, 0.5, 0.5, { "Source Structure": "RGB", Size: "Square", "Pixel Format": "RGBA 8bit ubyte" }, [arr("1,0,0,0,1,0,1.5,-0.2,0.5,0.2,0.4"), "array"]);
      panel(2, -0.5, -0.5, { Size: "Row", "Pixel Format": "RGBA 8bit ubyte" }, [arr("1,0.5,0,1,0,0.5,1,0.4,1,1,1,0"), "array"]);
      panel(3, 0.5, -0.5, { "Source Structure": "MONO", width: 4, height: 4, "Fill Up": true, Flip: true, Wrap: "mirrored repeat" }, [arr("0.1,0.9,0.4"), "array"]);
      return p.json();
    },
  },
  {
    // ValidTexture: unlinked with the "Stripes" default (cables' temp texture), unlinked with "Empty",
    // linked to an image; "Is Valid" adds to the scale of each square.
    id: "gl-validtexture",
    covers: ["Ops.Gl.ValidTexture", "Ops.Gl.Texture_v3", "Ops.Math.Sum", TRANSFORM, MATERIAL, RECT, "Ops.Trigger.Sequence"],
    frames: [1],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p), "trigger", seq, "exe");
      const img = p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" });
      [[{ Default: "Stripes" }, false, -1.1], [{}, false, 0], [{ Default: "Stripes" }, true, 1.1]].forEach(([values, linked, x], i) => {
        const vt = p.op("Ops.Gl.ValidTexture", values as Record<string, any>);
        if (linked) p.link(img, "Texture", vt, "Texture");
        const sum = p.op("Ops.Math.Sum", { number2: 0.6 });
        const t = p.op(TRANSFORM, { posX: x as number });
        const m = p.op(MATERIAL, { r: 1, g: 1, b: 1 });
        const r = p.op(RECT, { width: 1, height: 1 });
        p.link(vt, "Is Valid", sum, "number1").link(sum, "result", t, "scale");
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render").link(vt, "Result", m, "texture");
      });
      return p.json();
    },
  },
  // Multi-port ops: sub-port values from the file ("<name>_<i>"), multiPortNum counts the add port.
  {
    // Trigger multi-ports: SequenceMultiPort_v2 (input 1 linked, outputs 0-2 each draw a square in
    // order, output 3 runs the route), RouteTrigger_v2 (switch 1 of 3: only the middle square of the bottom row draws).
    id: "multiport-triggers",
    covers: ["Ops.Trigger.SequenceMultiPort_v2", "Ops.Trigger.RouteTrigger_v2", TRANSFORM, MATERIAL, RECT],
    frames: [1],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const seq = p.op("Ops.Trigger.SequenceMultiPort_v2");
      p.multiPort(seq, "Input", 4).multiPort(seq, "Output", 5, "out");
      p.link(clear, "trigger", seq, "Input_1");
      const square = (from: string, port: string, x: number, y: number, rgb: number[]) => {
        const t = p.op(TRANSFORM, { posX: x, posY: y });
        const m = material(p, rgb[0], rgb[1], rgb[2]);
        const r = p.op(RECT, { width: 0.6, height: 0.6 });
        p.link(from, port, t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
      };
      // later squares overlap earlier ones: the drawing order shows
      square(seq, "Output_0", -0.4, 0.4, [1, 0.3, 0.2]);
      square(seq, "Output_1", -0.1, 0.5, [0.2, 1, 0.3]);
      square(seq, "Output_2", 0.2, 0.4, [0.2, 0.4, 1]);
      const route = p.op("Ops.Trigger.RouteTrigger_v2", { "Switch Value": 1 });
      p.multiPort(route, "Trigger", 4, "out");
      // (a second link on one sub-port would be moved to the next sub-port by cables)
      p.link(seq, "Output_3", route, "Execute");
      [-0.8, 0, 0.8].forEach((x, i) => square(route, `Trigger_${i}`, x, -0.5, [1, 1, 0.3]));
      return p.json();
    },
  },
  {
    // TransformGeometry v1 / v2 on a cube's geometry (drawn by RenderGeometry_v2), RectangleFrame_v2
    // (pivots, thickness, sides), SubdivideArray3_v2 (linear, bezier, loop) drawn as splines.
    id: "geometry-ops-2",
    covers: ["Ops.Graphics.Geometry.TransformGeometry", "Ops.Graphics.Geometry.TransformGeometry_v2", "Ops.Gl.Meshes.RectangleFrame_v2", "Ops.Array.PointArray.SubdivideArray3_v2", "Ops.Gl.RenderGeometry_v2", "Ops.Gl.Meshes.SimpleSpline_v2", "Ops.Array.StringToArray_v2", CUBE, TRANSFORM, MATERIAL, "Ops.Trigger.Sequence"],
    frames: [1],
    patch: () => {
      const p = new PatchBuilder();
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(stage(p), "trigger", seq, "exe");
      let slot = 0;
      const chain = (t: Record<string, number>, rgb: number[]) => {
        const tr = p.op(TRANSFORM, t);
        const m = material(p, rgb[0], rgb[1], rgb[2]);
        p.link(seq, `trigger ${slot++}`, tr, "render").link(tr, "trigger", m, "render");
        return m;
      };
      const cube = p.op(CUBE, { "Render Mesh": false, Width: 0.4, Height: 0.4, Length: 0.4 });
      p.link(chain({ posX: 5 }, [0, 0, 0]), "trigger", cube, "Render");
      [["Ops.Graphics.Geometry.TransformGeometry", { "Scale X": 2, "Translate Y": 0.2, "Rotation Z": 30, "Rotation X": 20 }, -1.3], ["Ops.Graphics.Geometry.TransformGeometry_v2", { "Scale X": 2, "Translate Y": 0.2, "Rotation Z": 30, "Rotation X": 20 }, -0.4]].forEach(([op, v, x]) => {
        const tg = p.op(op as string, v as Record<string, number>);
        const rg = p.op("Ops.Gl.RenderGeometry_v2");
        p.link(cube, "geometry", tg, "Geometry").link(tg, "Result", rg, "Geometry");
        p.link(chain({ posX: x as number, posY: 0.4 }, [0.3, 0.6, 1]), "trigger", rg, "render");
      });
      [[{}, 0.5, 0.5], [{ "pivot x": "left", "pivot y": "top", Thickness: 0.1, Width: 0.5 }, 1.0, 0.5], [{ "Draw Top": false, "Draw Left": false, Thickness: -0.2 }, 0.5, -0.6], [{ "pivot y": "bottom", Active: false }, 1.4, -0.6]].forEach(([v, x, y]) => {
        const rf = p.op("Ops.Gl.Meshes.RectangleFrame_v2", { Width: 0.6, Height: 0.6, ...(v as object) });
        p.link(chain({ posX: x as number, posY: y as number }, [1, 0.7, 0.2]), "trigger", rf, "Render");
      });
      const pts = p.op("Ops.Array.StringToArray_v2", { text: "0,0,0, 0.3,0.4,0, 0.6,-0.1,0, 0.9,0.3,0", Numbers: true });
      [[{ Smooth: false, "Num Subdivs": 3 }, -1.6], [{}, -0.9], [{ Loop: true, "Bezier Start/End Points": false }, -0.2]].forEach(([v, x]) => {
        const sd = p.op("Ops.Array.PointArray.SubdivideArray3_v2", v as Record<string, any>);
        const sp = p.op("Ops.Gl.Meshes.SimpleSpline_v2");
        p.link(pts, "array", sd, "Points").link(sd, "Result", sp, "Points");
        p.link(chain({ posX: x as number, posY: -0.7 }, [1, 1, 1]), "trigger", sp, "Render");
      });
      return p.json();
    },
  },
  probeCase("multiport-probes", [
    { op: "Ops.Boolean.And_v2", multi: [["Booleans", 3]], values: { Booleans_0: 1, Booleans_1: 1 }, out: "Result", scale: [0.25, 0.1] },
    { op: "Ops.Boolean.And_v2", multi: [["Booleans", 3]], values: { Booleans_0: 1, Booleans_1: 0 }, out: "Result", scale: [0.25, 0.1] },
    { op: "Ops.Boolean.Or_v2", values: { Booleans_3: 1 }, out: "Result", scale: [0.25, 0.1] },
    { op: "Ops.Boolean.OrNumber_v3", values: { "Number 0": 0, "Number 1": 0.7 }, multi: [["Number ", 3]], out: "Result", scale: [0.5, 0] },
    { op: "Ops.String.OrString_v2", values: { "String 0": "", "String 1": "0.3" }, multi: [["String ", 3]], out: "Result", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [0.5, 0.05] },
    { op: "Ops.Number.SumMultiPort_v2", multi: [["Numbers", 4]], values: { Numbers_0: 0.1, Numbers_1: 0.2, Numbers_2: 0.3 }, out: "Num Values", scale: [0.5, 0] },
    { op: "Ops.Number.SwitchNumberMultiPort_v2", multi: [["Numbers", 3]], values: { Numbers_0: 0.2, Numbers_1: 0.9 }, drive: [["Index", 1, 0]], out: "Number", scale: [0.5, 0] },
    { op: "Ops.Number.SwitchNumberMultiPort_v2", multi: [["Numbers", 5]], values: { Index: 9 }, out: "Num Values", scale: [0.1, 0] },
    { op: "Ops.String.SwitchStringMultiPort_v2", multi: [["Strings", 3]], values: { Index: 1, Strings_0: "0.1", Strings_1: "0.8" }, out: "String", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [0.5, 0] },
    { op: "Ops.Array.SwitchArrayMultiPort_v2", multi: [["Arrays", 3]], values: { Index: 1 }, arrays: [["Arrays_0", [0.1, 0.2]], ["Arrays_1", [0.3, 0.9]]], out: "Number", index: 1, scale: [0.5, 0] },
    { op: "Ops.String.Concat_v3", multi: [["Strings", 4]], values: { Strings_0: "0", Strings_1: ".", Strings_2: "45" }, out: "String", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [0.5, 0.05] },
    { op: "Ops.String.Concat_v3", values: { Seperator: ",", Strings_0: "0.6", Strings_1: "7" }, out: "String", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [0.5, 0] },
    { op: "Ops.Array.NumbersToArrayMultiPort_v2", multi: [["Numbers", 4]], values: { Numbers_0: 0.3, Numbers_2: 0.5 }, out: "Result", index: 2, scale: [0.5, 0.05] },
    { op: "Ops.Array.ArrayMergeMultiPort", multi: [["Arrays", 3]], arrays: [["Arrays_0", [0.1, 0.2]], ["Arrays_1", [0.3, 0.7]]], out: "Result", index: 3, scale: [0.5, 0] },
    { op: "Ops.Array.ArrayMergeMultiPort", multi: [["Arrays", 3]], arrays: [["Arrays_0", [0.1, 0.2]], ["Arrays_1", [0.3, 0.7]]], out: "Groups", index: 2, scale: [0.25, 0.1] },
    { op: "Ops.Math.RandomNumbers_v4", values: { Seed: 3 }, out: "Random_2", scale: [0.4, 0.05] },
    { op: "Ops.Math.RandomNumbers_v4", multi: [["Random", 6, "out"]], values: { Seed: 5, Min: 0.2, Max: 0.9 }, out: "Random_4", scale: [0.5, 0] },
    { op: "Ops.Trigger.NumberByTriggerMultiPort_v2", trigger: "Trigger_1", multi: [["Trigger", 3]], out: "Number Triggered", scale: [0.2, 0.1] },
  ]),
  // Small Boolean / String / Math / Array ops.
  probeCase("logic-probes-3", [
    { op: "Ops.Boolean.BoolToNumber_v2", values: { "Use Value 1": true, "Value 1": 0.6 }, out: "Out Value", scale: [0.5, 0] },
    { op: "Ops.Boolean.BoolToString", values: { Boolean: true, True: "0.7" }, out: "String", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [0.5, 0] },
    { op: "Ops.Boolean.BoolByTrigger", trigger: "True", out: "Result", scale: [0.25, 0.1] },
    { op: "Ops.Boolean.OrNumber", values: { Number: 0, Or: 0.4 }, out: "Result", scale: [0.5, 0] },
    { op: "Ops.Boolean.OrNumber", drive: [["Number", 0.3, 0]], out: "Result", scale: [0.5, 0] },
    { op: "Ops.Math.Accumulator", trigger: "Trigger in", values: { "Add to number": 0.02 }, out: "Current value", scale: [0.5, 0.05] },
    { op: "Ops.String.StringToNumber", values: { String: "0.55abc" }, out: "Number", scale: [0.5, 0] },
    { op: "Ops.String.StringToNumber", values: { String: "abc" }, out: "Not a number", scale: [0.25, 0.1] },
    { op: "Ops.String.Uppercase_v2", values: { String: "5e-1" }, out: "Result", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [0.5, 0] },
    { op: "Ops.Array.ArrayLength", arrays: [["array", [1, 2, 3]]], out: "length", scale: [0.1, 0] },
    { op: "Ops.Array.ArrayUnique", arrays: [["array", [0.1, 0.1, 0.5, 0.3, 0.5]]], out: "arrayOut", index: 2, scale: [0.5, 0] },
    { op: "Ops.Array.ArrayUnique", values: { Format: "XY" }, arrays: [["array", [1, 2, 1, 2, 3, 4]]], out: "Array Length Out", scale: [0.1, 0] },
    { op: "Ops.Array.ArrayPack", arrays: [["Array 0", [0.1, 0.2]], ["Array 1", [0.3, 0.4]]], out: "Result", index: 1, scale: [0.5, 0.1] },
    { op: "Ops.Array.ArrayPack4", trigger: "Trigger in", arrays: [["Array 1", [0.1, 0.2]], ["Array 3", [0.5, 0.6]]], out: "Array out", index: 6, scale: [0.5, 0] },
    { op: "Ops.Array.SmoothArray", trigger: "Execute", arrays: [["Array In", [0.8, 0.3]]], out: "Array Out", index: 0, scale: [0.5, 0] },
    { op: "Ops.Trigger.TriggerCounterLoop", trigger: "trigger in", out: "current count", scale: [0.05, 0.05] },
    { op: "Ops.Trigger.TriggerCounterLoop", trigger: "trigger in", values: { "Loop min": 6, "Loop max": 2 }, out: "current count", scale: [0.05, 0.05] },
    { op: "Ops.Trigger.TriggerOnChangeArray", arrays: [["Array", [0.25, 0.4]]], out: "Result", index: 1, scale: [0.5, 0] },
    { op: "Ops.String.RandomString_v2", trigger: "Generate", values: { chars: "123456789", Length: 1 }, out: "Result", via: ["Ops.String.StringToNumber", "String", "Number"], scale: [0.04, 0.05] },
    { op: "Ops.String.UUID", out: "Id", via: ["Ops.String.StringLength_v2", "String", "Result"], scale: [0.01, 0] },
    { op: "Ops.String.StringLength_v2", values: { String: "äöü€x" }, out: "Result", scale: [0.07, 0] },
    { op: "Ops.Array.ArrayRandomSelection", values: { Elements: 4, Seed: 3 }, arrays: [["Array", [0.1, 0.2, 0.3, 0.4, 0.5]]], out: "Result", index: 2, scale: [0.6, 0.05] },
    { op: "Ops.Array.Array3RandomSelection", values: { Elements: 3, Seed: 2 }, arrays: [["Array", [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]]], out: "Result", index: 7, scale: [0.6, 0.05] },
    { op: "Ops.Array.Array3Iterator", trigger: "Execute", arrays: [["Array", [0.1, 0.2, 0.3, 0.4, 0.5, 0.6]]], out: "Value 2", scale: [0.6, 0.05] },
    { op: "Ops.Array.RandomNumbersArray_v3", values: { numValues: 5, "random seed": 4 }, out: "values", index: 3, scale: [0.5, 0.05] },
    { op: "Ops.Array.RandomNumbersArray_v3", values: { numValues: 5, Integer: true, Max: 6 }, out: "values", index: 1, scale: [0.06, 0.05] },
    { op: "Ops.Array.InterpolateArrays", trigger: "Exe", values: { perc: 0.25 }, arrays: [["Array 1", [0, 0.2]], ["Array 2", [0.8, 1]]], out: "Result", index: 1, scale: [0.5, 0] },
  ]),
  probeCase("array-probes-2", [
    { op: "Ops.Array.Array4", values: { "Num Quadruplets": 3, Z: 0.4 }, drive: [["Y", 0.2, 0.1]], out: "Array", index: 9, scale: [1, 0] },
    { op: "Ops.Array.Array4", values: { "Num Quadruplets": 2.6 }, out: "Total Quadruplets", scale: [0.2, 0] },
    { op: "Ops.Array.ArrayContains", values: { SearchValue: "3" }, arrays: [["Array", [1, 2, 3]]], out: "Index", scale: [0.2, 0.3] },
    { op: "Ops.Array.ArraySetNumber", trigger: "Execute", values: { Index: 2 }, arrays: [["Array", [0.1, 0.2, 0.3]]], drive: [["Number", 0.3, 0]], out: "Result", index: 2, scale: [1, 0.05] },
    { op: "Ops.Array.ArraySetNumber", arrays: [["Array", [0.1, 0.6, 0.3]]], out: "Result", index: 1, scale: [1, 0] },
    { op: "Ops.Array.GateArray_v2", arrays: [["Array in", [0.2, 0.5]]], out: "Array Out", index: 1, scale: [1, 0] },
    { op: "Ops.Array.Math.ArraySin", values: { Amplitude: 0.4 }, arrays: [["array in", [0, 1, 2]]], drive: [["Phase", 1, 0]], out: "Array result", index: 1, scale: [1, 0.45] },
    { op: "Ops.Array.Math.ArraySin", values: { "Math function": "Cos", Frequency: 2 }, arrays: [["array in", [0, 1, 2]]], drive: [["Phase", 1, 0]], out: "Array result", index: 2, scale: [0.4, 0.45] },
    { op: "Ops.Array.ArrayPack3Simple", arrays: [["Array 1", [0.1, 0.2]], ["Array 3", [0.5, 0.7]]], out: "Array out", index: 5, scale: [1, 0] },
    { op: "Ops.Array.ArrayPack3Simple", arrays: [["Array 1", [0.1, 0.2]], ["Array 2", [0.3, 0.4]], ["Array 3", [0.5, 0.7]]], out: "Num Points", scale: [0.3, 0] },
    { op: "Ops.Array.Array2To3", arrays: [["Array2x", [0.1, 0.2, 0.3, 0.6]]], out: "Array3x", index: 4, scale: [1, 0] },
    { op: "Ops.Array.Array2To3", arrays: [["Array2x", [0.1, 0.2, 0.3, 0.6]]], out: "Total points", scale: [0.3, 0] },
    { op: "Ops.Array.Array4SetNumber", values: { Index: 1, "Value Z": 0.8 }, arrays: [["Array", [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]]], out: "Result", index: 6, scale: [1, 0] },
    { op: "Ops.Array.InterpolateNumbersArray3", arrays: [["Array", [0, 0, 0, 1, 0.5, 0.2, 0.3, 1, 0.9]]], drive: [["Index Position", 1, 0]], out: "X", scale: [1, 0.05] },
    { op: "Ops.Array.InterpolateNumbersArray3", arrays: [["Array", [0, 0, 0, 1, 0.5, 0.2, 0.3, 1, 0.9]]], drive: [["Index Position", 1, 0]], out: "Z", scale: [1, 0.05] },
    { op: "Ops.Array.Math.Array3Sum", values: { "Add Y": 0.3 }, arrays: [["Array3x", [0.1, 0.2, 0.3]]], drive: [["Add X", 0.2, 0]], out: "Result", index: 0, scale: [1, 0.05] },
    { op: "Ops.Array.Math.Array3Sum", values: { "Add Y": 0.3 }, arrays: [["Array3x", [0.1, 0.2, 0.3]]], out: "Result", index: 1, scale: [1, 0] },
    { op: "Ops.Math.RandomNumbers_v3", values: { Seed: 3 }, out: "X", scale: [1, 0] },
    { op: "Ops.Math.RandomNumbers_v3", drive: [["Seed", 1, 0]], out: "W", scale: [1, 0] },
  ].map((q): Probe => ({ ...q, scale: [q.scale[0] * 0.45, q.scale[1] * 0.45] })), [], [1, 60, 120]),
];
/** MainLoop -> Sequence -> [old ImageCompose version -> effects] then FullscreenRectangle showing it. */
function r5ComposeCase(id: string, version: string, compose: Record<string, any>, effects: [string, Record<string, any>][], baseTexture?: string): OpCase {
  return {
    id,
    covers: [IC + version, FULLSCREEN, ...effects.map(([n]) => IC + n)],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const seq = p.op("Ops.Trigger.Sequence");
      const ic = p.op(IC + version, compose);
      const fs = p.op(FULLSCREEN);
      p.link(loop, "trigger", seq, "exe").link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", fs, "render");
      if (baseTexture) p.link(p.op("Ops.Gl.Texture_v3", { File: baseTexture }), "Texture", ic, "Base Texture");
      let prev = ic;
      for (const [name, values] of effects) {
        const id2 = p.op(IC + name, values);
        p.link(prev, "Next", id2, TRIGGER_IN[name] ?? "render");
        prev = id2;
      }
      p.link(ic, "texture_out", fs, "Texture");
      return p.json();
    },
  };
}

// --- fxkey ---
const FXKEY_IN: Record<string, string> = { ChromaKeyAlpha: "Render", Mix: "Render", "Math.TexMathCompare": "Render" };
const FXKEY_OUT: Record<string, string> = { ChromaKeyAlpha: "Next", "TextureDifference_v2": "Next" };
/** ImageCompose_v4 over a texture file with a chain of effects; the third tuple entry links texture files to ports. */
function fxkeyCase(id: string, base: string, effects: [string, Record<string, any>, Record<string, string>?][]): OpCase {
  return {
    id,
    covers: [COMPOSE, FULLSCREEN, "Ops.Gl.Texture_v3", ...effects.map(([n]) => IC + n)],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(loop, "trigger", seq, "exe");
      const ic = p.op(COMPOSE);
      const fs = p.op(FULLSCREEN, { Scale: "Stretch" });
      p.link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", fs, "render").link(ic, "texture_out", fs, "Texture");
      p.link(p.op("Ops.Gl.Texture_v3", { File: base }), "Texture", ic, "Base Texture");
      let prev = ic, prevOut = "Next";
      for (const [name, values, textures] of effects) {
        const op = p.op(IC + name, values);
        p.link(prev, prevOut, op, FXKEY_IN[name] ?? "render");
        for (const [port, file] of Object.entries(textures ?? {})) p.link(p.op("Ops.Gl.Texture_v3", { File: file }), "Texture", op, port);
        prev = op;
        prevOut = FXKEY_OUT[name] ?? "trigger";
      }
      return p.json();
    },
  };
}

function gl2DepthPair(p: PatchBuilder, seq: string, slot: number, x: number, clearDepth: boolean) {
  const front = p.op(TRANSFORM, { posX: x, posZ: 0.5, scale: 0.5 });
  const red = material(p, 1, 0.2, 0.2);
  const cubeFront = p.op(CUBE);
  p.link(seq, `trigger ${slot}`, front, "render").link(front, "trigger", red, "render").link(red, "trigger", cubeFront, "Render");
  const back = p.op(TRANSFORM, { posX: x, posZ: -0.5, scale: 0.8, rotY: 30, rotX: 20 });
  const green = material(p, 0.2, 0.9, 0.3);
  const cubeBack = p.op(CUBE);
  let from = seq, port = `trigger ${slot + 1}`;
  if (clearDepth) {
    const cd = p.op("Ops.Gl.ClearDepth");
    p.link(seq, port, cd, "render");
    from = cd;
    port = "trigger";
  }
  p.link(from, port, back, "render").link(back, "trigger", green, "render").link(green, "trigger", cubeBack, "Render");
}

/** str: one left-aligned TextMesh_v2 row per [op, out port], top to bottom */
function strRows(p: PatchBuilder, rows: [string, string][]) {
  const clear = stage(p);
  const seq = p.op("Ops.Trigger.Sequence");
  p.link(clear, "trigger", seq, "exe");
  rows.forEach(([src, port], i) => {
    const t = p.op(TRANSFORM, { posX: -0.9, posY: 0.75 - i * 0.38, scale: 0.16 });
    const text = p.op("Ops.Gl.Meshes.TextMesh_v2", { align: "left", r: 1, g: 0.9 - i * 0.15, b: 0.3 + i * 0.15 });
    p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", text, "Render");
    p.link(src, port, text, "Text");
  });
  return p.json();
}

// --- text ---
/** A texture-only op (values) shown by a FullscreenRectangle (Fit). */
function textFullscreenCase(id: string, op: string, values: Record<string, any>): OpCase {
  return {
    id,
    covers: [op, FULLSCREEN],
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p, 0.25, 0.1, 0.1);
      const t = p.op(op, values);
      const fs = p.op(FULLSCREEN, { Scale: "Fit" });
      p.link(clear, "trigger", fs, "render").link(t, "texture", fs, "Texture");
      return p.json();
    },
  };
}

// --- timeline ---
/** `to`.`port` = `from`.`out` * mul + add */
function timelineLinear(p: PatchBuilder, from: string, out: string, to: string, port: string, mul: number, add: number) {
  const m = p.op("Ops.Math.Multiply", { number2: mul });
  const s = p.op("Ops.Math.Sum", { number2: add });
  p.link(from, out, m, "number1").link(m, "result", s, "number1").link(s, "result", to, port);
}

/** A keyframe with EASING_CLIP (28) that plays the Anim in patch variable `clipId` until the next key. */
function timelineClipKey(t: number, v: number, clipId: string) {
  const key = { t, v, e: 28, clipId };
  return key;
}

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

/** RandomNumbersArray_v4 in ABC mode: `n` points with a fixed seed in +-extent. */
function pointsRandom(p: PatchBuilder, n: number, seed: number, [x, y, z]: number[]) {
  return p.op("Ops.Array.RandomNumbersArray_v4", {
    "Num Values": n, Mode: "ABC", "Random Seed ": seed, "Min A": -x, "Max A": x, "Min B": -y, "Max B": y, "Min C": -z, "Max C": z,
  });
}

// --- legacy ---
function legacyTe(name: string) { return "Ops.Gl.TextureEffects." + name; }

/**
 * Old image composition: MainLoop -> Ops.Sequence -> [TextureEffects.ImageCompose -> effect chain]
 * then [Meshes.FullscreenRectangle showing it]. Effect port values that name an image file
 * ("photo.jpg") are linked from an Ops.Gl.Texture_v3 instead.
 */
function legacyTexCase(id: string, effects: [string, Record<string, any>][], compose: Record<string, any> = {}): OpCase {
  return {
    id,
    covers: [legacyTe("ImageCompose"), "Ops.Gl.Meshes.FullscreenRectangle", "Ops.Sequence", ...effects.map(([n]) => legacyTe(n))],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const seq = p.op("Ops.Sequence");
      const ic = p.op(legacyTe("ImageCompose"), { "Background Alpha": 1, ...compose });
      const fs = p.op("Ops.Gl.Meshes.FullscreenRectangle", { Scale: "Stretch" });
      p.link(loop, "trigger", seq, "exe").link(seq, "trigger 0", ic, "render").link(seq, "trigger 1", fs, "render").link(ic, "texture_out", fs, "Texture");
      let prev = ic;
      for (const [name, values] of effects) {
        const plain = Object.fromEntries(Object.entries(values).filter(([, v]) => !(typeof v === "string" && /\.(png|jpg)$/.test(v))));
        const op = p.op(legacyTe(name), plain);
        for (const [port, v] of Object.entries(values)) {
          if (typeof v === "string" && /\.(png|jpg)$/.test(v)) p.link(p.op("Ops.Gl.Texture_v3", { File: v }), "Texture", op, port);
        }
        p.link(prev, "trigger", op, "render");
        prev = op;
      }
      return p.json();
    },
  };
}

/** Orbit controls (no pointer input: the initial view) over a few cubes and a floor; Rot X / Rot Y / radius tint the clear colour. */
function legacyOrbitCase(id: string, orbit: string, values: Record<string, any>): OpCase {
  return {
    id,
    covers: [orbit],
    frames: [1, 2, 30, 60],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const clear = p.op("Ops.Gl.ClearColor", { g: 0.1, a: 1 });
      const o = p.op(orbit, values);
      const seq = p.op("Ops.Sequence");
      p.link(loop, "trigger", clear, "render").link(clear, "trigger", o, "render").link(o, "trigger", seq, "exe");
      for (const [port, out, k] of [["r", "Rot X", 1 / 360], ["b", "Rot Y", 1 / 180], ["g", "radius", 0.1]] as const) {
        const m = p.op("Ops.Math.Multiply", { number2: k });
        p.link(o, out, m, "number1").link(m, "result", clear, port);
      }
      const shapes: [number, number, number, number][] = [[0, 0, 0, 0.5], [0.8, 0, 0, 0.3], [0, 0.8, 0, 0.3], [0, 0, 0.8, 0.3]];
      shapes.forEach(([x, y, z, s], i) => {
        const t = p.op(TRANSFORM, { posX: x, posY: y, posZ: z, scale: s });
        const m = material(p, x ? 1 : 0.3, y ? 1 : 0.3, z ? 1 : 0.3);
        const c = p.op(CUBE);
        p.link(seq, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", c, "Render");
      });
      const floor = p.op(TRANSFORM, { posY: -0.3, rotX: 90, scale: 3 });
      const fm = material(p, 0.4, 0.4, 0.45);
      const rect = p.op(RECT);
      p.link(seq, "trigger 4", floor, "render").link(floor, "trigger", fm, "render").link(fm, "trigger", rect, "render");
      return p.json();
    },
  };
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

// --- inputs ---
/** Transform -> BasicMaterial -> Rectangle, rendered from `seq`/`slot` (not linked when seq is null). */
function inputsShape(p: PatchBuilder, seq: string | null, slot: number, transform: Record<string, number>, [r, g, b]: number[]) {
  const t = p.op(TRANSFORM, transform);
  const m = material(p, r, g, b);
  const rect = p.op(RECT);
  if (seq) p.link(seq, `trigger ${slot}`, t, "render");
  p.link(t, "trigger", m, "render").link(m, "trigger", rect, "render");
  return { t, m };
}

/** from.port * factor -> to.inPort */
function inputsScaled(p: PatchBuilder, from: string, port: string, factor: number, to: string, inPort: string) {
  const mul = p.op("Ops.Math.Multiply", { number2: factor });
  p.link(from, port, mul, "number1").link(mul, "result", to, inPort);
}

// --- vars ---
/** Transform -> BasicMaterial -> Rectangle, rendered from Sequence `seq` slot `slot` (unlinked when seq is null). */
function varsRect(p: PatchBuilder, seq: string | null, slot: number, transform: Record<string, number>, [r, g, b]: number[]) {
  const t = p.op(TRANSFORM, transform);
  const m = material(p, r, g, b);
  const rect = p.op(RECT);
  if (seq) p.link(seq, `trigger ${slot}`, t, "render");
  p.link(t, "trigger", m, "render").link(m, "trigger", rect, "render");
  return { transform: t, material: m };
}

/** Bind an input port to a patch variable, as cables saves it (port.useVariable). */
function varsUseVariable(p: PatchBuilder, opId: string, port: string, varName: string) {
  const op = p.ops.find((o) => o.id === opId)!;
  let entry: any = op.portsIn.find((x) => x.name === port);
  if (!entry) op.portsIn.push((entry = { name: port }));
  entry.useVariable = varName;
}

// --- logic ---
/** [Sequence `slot` ->] Transform -> BasicMaterial -> Rectangle; seq null leaves the Transform unlinked. */
function logicRect(p: PatchBuilder, seq: string | null, slot: number, transform: Record<string, number>, [r, g, b]: number[]) {
  const t = p.op(TRANSFORM, transform);
  const m = material(p, r, g, b);
  const rect = p.op(RECT);
  if (seq) p.link(seq, `trigger ${slot}`, t, "render");
  p.link(t, "trigger", m, "render").link(m, "trigger", rect, "render");
  return { t, m };
}

/** A square at (x, y) whose size shows a count: scale = 0.05 + 0.1 * op.port. */
function logicCountRect(p: PatchBuilder, seq: string, slot: number, op: string, port: string, x: number, y: number, rgb: number[]) {
  const { t } = logicRect(p, seq, slot, { posX: x, posY: y }, rgb);
  const mul = p.op("Ops.Math.Multiply", { number2: 0.1 });
  const sum = p.op("Ops.Math.Sum", { number2: 0.05 });
  p.link(op, port, mul, "number1").link(mul, "result", sum, "number1").link(sum, "result", t, "scale");
}

// --- materials ---
/** [objName, trigger in, trigger out] of a material op */
type MaterialsOp = [string, string, string];

/** Sequence `slot` -> Transform -> material -> mesh. Returns the Transform and material ids. */
function materialsObject(p: PatchBuilder, seq: string, slot: number, transform: Record<string, number>, [name, inPort, outPort]: MaterialsOp, values: Record<string, any>, mesh: string, meshValues: Record<string, any> = {}) {
  const t = p.op(TRANSFORM, transform);
  const m = p.op(name, values);
  const g = p.op(mesh, meshValues);
  p.link(seq, `trigger ${slot}`, t, "render").link(t, "trigger", m, inPort).link(m, outPort, g, mesh === CUBE ? "Render" : "render");
  return { transform: t, material: m };
}

/** Sequence `slot` -> Transform -> material -> VertexDisplacementMap_v5 -> Rectangle. */
function materialsDisplaced(p: PatchBuilder, seq: string, slot: number, transform: Record<string, number>, [name, inPort, outPort]: MaterialsOp, values: Record<string, any>, displace: Record<string, any>, rect: Record<string, any>) {
  const t = p.op(TRANSFORM, transform);
  const m = p.op(name, values);
  const d = p.op("Ops.Gl.ShaderEffects.VertexDisplacementMap_v5", displace);
  const g = p.op(RECT, rect);
  p.link(seq, `trigger ${slot}`, t, "render").link(t, "trigger", m, inPort).link(m, outPort, d, "Render").link(d, "trigger", g, "render");
  return { transform: t, material: m, displace: d };
}

/** Timer -> Multiply(factor) -> op.port */
function materialsTimer(p: PatchBuilder, timer: string, factor: number, op: string, port: string) {
  const m = p.op("Ops.Math.Multiply", { number2: factor });
  p.link(timer, "Time", m, "number1").link(m, "result", op, port);
}

// --- imagecompose2 ---
const IMAGECOMPOSE2_IN: Record<string, string> = { Clarity: "Render", ImageComposeSnapshot: "Update" };
const IMAGECOMPOSE2_OUT: Record<string, string> = { Clarity: "Trigger" };

/**
 * MainLoop -> Sequence -> [ImageCompose on `base` (Texture_v3) -> effect chain] -> FullscreenRectangle.
 * `textures` links image files to [effect index, port]; `timer` drives [effect index, port, multiplier].
 */
function imagecompose2Case(id: string, base: string, effects: [string, Record<string, any>][], extra: {
  textures?: [number, string, string][]; timer?: [number, string, number];
} = {}): OpCase {
  return {
    id,
    covers: [COMPOSE, FULLSCREEN, "Ops.Gl.Texture_v3", ...effects.map(([n]) => IC + n)],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(loop, "trigger", seq, "exe");
      const ic = p.op(COMPOSE);
      const fs = p.op(FULLSCREEN, { Scale: "Stretch" });
      p.link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", fs, "render").link(ic, "texture_out", fs, "Texture");
      p.link(p.op("Ops.Gl.Texture_v3", { File: base }), "Texture", ic, "Base Texture");
      const ids = imagecompose2Chain(p, ic, "Next", effects);
      for (const [i, port, file] of extra.textures ?? []) p.link(p.op("Ops.Gl.Texture_v3", { File: file }), "Texture", ids[i], port);
      if (extra.timer) {
        const t = p.op("Ops.Anim.Timer_v2");
        const m = p.op("Ops.Math.Multiply", { number2: extra.timer[2] });
        p.link(t, "Time", m, "number1").link(m, "result", ids[extra.timer[0]], extra.timer[1]);
      }
      return p.json();
    },
  };
}

function imagecompose2Chain(p: PatchBuilder, prev: string, prevOut: string, effects: [string, Record<string, any>][]) {
  return effects.map(([name, values]) => {
    const op = p.op(IC + name, values);
    p.link(prev, prevOut, op, IMAGECOMPOSE2_IN[name] ?? "render");
    prev = op;
    prevOut = IMAGECOMPOSE2_OUT[name] ?? "trigger";
    return op;
  });
}

/**
 * Three cubes at different depths rendered into a RenderToTexture_v3 (with depth); an ImageCompose
 * on its colour texture runs Fog_v4 with the depth texture. `gradient` links an image as Gradient Texture.
 * The cubes rotate and Fog End follows the timer, so the fog changes per frame.
 */
function imagecompose2FogCase(id: string, fog: Record<string, any>, gradient?: string): OpCase {
  return {
    id,
    covers: [COMPOSE, FULLSCREEN, IC + "Fog_v4", "Ops.Gl.RenderToTexture_v3", CUBE, TRANSFORM, MATERIAL],
    frames: [1, 60],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(loop, "trigger", seq, "exe");
      const rtt = p.op("Ops.Gl.RenderToTexture_v3");
      const clear = p.op("Ops.Gl.ClearColor", { r: 0.8, g: 0.5, b: 0.3, a: 1 });
      const inner = p.op("Ops.Trigger.Sequence");
      p.link(seq, "trigger 0", rtt, "render").link(rtt, "trigger", clear, "render").link(clear, "trigger", inner, "exe");
      const timer = p.op("Ops.Anim.Timer_v2");
      const rot = p.op("Ops.Math.Multiply", { number2: 40 });
      p.link(timer, "Time", rot, "number1");
      const cubes: [number, number, [number, number, number]][] = [[-0.9, 0.5, [1, 0.2, 0.2]], [0, -1.5, [0.2, 1, 0.3]], [0.9, -3.5, [0.9, 0.9, 1]]];
      cubes.forEach(([x, z, rgb], i) => {
        const t = p.op(TRANSFORM, { posX: x * (2 - z) / 2, posZ: z, rotX: 20 });
        const m = material(p, ...rgb);
        const c = p.op(CUBE, { Width: 0.8, Height: 0.8, Length: 0.8 });
        p.link(inner, `trigger ${i}`, t, "render").link(t, "trigger", m, "render").link(m, "trigger", c, "Render");
        p.link(rot, "result", t, "rotY");
      });
      const ic = p.op(COMPOSE);
      const fs = p.op(FULLSCREEN, { Scale: "Stretch" });
      p.link(seq, "trigger 1", ic, "Render").link(seq, "trigger 2", fs, "render").link(ic, "texture_out", fs, "Texture");
      p.link(rtt, "texture", ic, "Base Texture");
      const fogOp = p.op(IC + "Fog_v4", fog);
      p.link(ic, "Next", fogOp, "render").link(rtt, "textureDepth", fogOp, "Depth Texture");
      if (gradient) p.link(p.op("Ops.Gl.Texture_v3", { File: gradient }), "Texture", fogOp, "Gradient Texture");
      const end = p.op("Ops.Math.Sum", { number2: fog["Fog End"] ?? 8 });
      p.link(timer, "Time", end, "number1").link(end, "result", fogOp, "Fog End");
      return p.json();
    },
  };
}

/**
 * ImageCompose A (photo -> Invert -> ImageComposeSnapshot -> RgbMultiply red) and ImageCompose B on
 * A's result, which draws the snapshot (the untinted inverted photo) at half size with DrawImage_v3.
 */
function imagecompose2SnapshotCase(id: string): OpCase {
  return {
    id,
    covers: [COMPOSE, FULLSCREEN, IC + "ImageComposeSnapshot", IC + "Invert_v2", IC + "RgbMultiply", IC + "DrawImage_v3"],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(loop, "trigger", seq, "exe");
      const a = p.op(COMPOSE);
      p.link(seq, "trigger 0", a, "Render");
      p.link(p.op("Ops.Gl.Texture_v3", { File: "photo.jpg" }), "Texture", a, "Base Texture");
      const [, snap] = imagecompose2Chain(p, a, "Next", [["Invert_v2", {}], ["ImageComposeSnapshot", {}], ["RgbMultiply", { r: 1, g: 0.25, b: 0.25 }]]);
      const b = p.op(COMPOSE);
      p.link(seq, "trigger 1", b, "Render").link(a, "texture_out", b, "Base Texture");
      const [draw] = imagecompose2Chain(p, b, "Next", [["DrawImage_v3", { Transform: true, "Scale X": 2, "Scale Y": 2, "Position X": -0.25, "Position Y": -0.25, "Clip Repeat": true }]]);
      p.link(snap, "Texture", draw, "Image");
      const fs = p.op(FULLSCREEN, { Scale: "Stretch" });
      p.link(seq, "trigger 2", fs, "render").link(b, "texture_out", fs, "Texture");
      return p.json();
    },
  };
}

// --- geomtex ---
/** Ops.Math.Multiply + Ops.Math.Sum: src * mul + add; returns the Sum op (port "result"). */
function geomtexLin(p: PatchBuilder, [op, port]: [string, string], mul: number, add: number) {
  const m = p.op("Ops.Math.Multiply", { number2: mul });
  const s = p.op("Ops.Math.Sum", { number2: add });
  p.link(op, port, m, "number1").link(m, "result", s, "number1");
  return s;
}

// --- gltf ---
/** the self-made scene of the gltf-* cases (tools/gltf-test-asset.ts) */
const GLTF_FILE = "gltf-test.glb";

/** MainLoop -> ClearColor -> Sequence, plus a Timer for the cases' animation */
function gltfStage(p: PatchBuilder) {
  const clear = stage(p, 0.12, 0.12, 0.16);
  const seq = p.op("Ops.Trigger.Sequence");
  p.link(clear, "trigger", seq, "exe");
  return { seq, timer: p.op("Ops.Anim.Timer_v2") };
}

/** port <- timer * factor */
function gltfTimer(p: PatchBuilder, timer: string, factor: number, op: string, port: string) {
  const m = p.op("Ops.Math.Multiply", { number2: factor });
  p.link(timer, "Time", m, "number1").link(m, "result", op, port);
}

/** a small white cube on sequence slot `slot`, `port` of its Transform <- out * mul + add */
function gltfMarker(p: PatchBuilder, seq: string, slot: number, from: string, out: string, port: string, mul: number, add: number, values: Record<string, number>) {
  const m = p.op("Ops.Math.Multiply", { number2: mul });
  const s = p.op("Ops.Math.Sum", { number2: add });
  const t = p.op("Ops.Graphics.Transform", values);
  const mat = p.op("Ops.Gl.Shader.BasicMaterial_v3", { r: 1, g: 1, b: 1, a: 1 });
  const c = p.op("Ops.Graphics.Meshes.Cube_v2", { Width: 0.15, Height: 0.15, Length: 0.15 });
  p.link(from, out, m, "number1").link(m, "result", s, "number1").link(s, "result", t, port);
  p.link(seq, `trigger ${slot}`, t, "render").link(t, "trigger", mat, "render").link(mat, "trigger", c, "Render");
}

// --- lights ---
const LIGHTS_PHONG: MaterialsOp = ["Ops.Gl.Phong.PhongMaterial_v7", "Trigger In", "Trigger Out"];
const LIGHTS_LAMBERT: MaterialsOp = ["Ops.Gl.Phong.LambertMaterial_v2", "Execute", "next"];

/** One materialsObject per entry, on Sequence slots 0.. of `seq`. */
function lightsObjects(p: PatchBuilder, seq: string, objects: [Record<string, number>, MaterialsOp, Record<string, any>, string][]) {
  return objects.map(([transform, mat, values, mesh], i) => materialsObject(p, seq, i, transform, mat, values, mesh));
}

/** Timer -> Sine(frequency, amplitude) -> op.port */
function lightsSine(p: PatchBuilder, timer: string, amplitude: number, frequency: number, op: string, port: string) {
  const s = p.op("Ops.Math.Sine", { amplitude, frequency });
  p.link(timer, "Time", s, "value").link(s, "result", op, port);
}

/** A small BasicMaterial square at a light's World Position X/Y/Z, drawn from `seq` "trigger 1". */
function lightsMarker(p: PatchBuilder, seq: string, light: string, [r, g, b]: number[]) {
  const t = p.op(TRANSFORM);
  for (const a of ["X", "Y", "Z"]) p.link(light, `World Position ${a}`, t, `pos${a}`);
  const m = material(p, r, g, b);
  const rect = p.op(RECT, { width: 0.06, height: 0.06 });
  p.link(seq, "trigger 1", t, "render").link(t, "trigger", m, "render").link(m, "trigger", rect, "render");
}


// --- fxfilter ---
function fxfilterCases(): OpCase[] {
  Object.assign(TRIGGER_IN, { Sharpen: "Render", Dither_v2: "Render", Vignette_v3: "Render" });
  Object.assign(TRIGGER_OUT, { Sharpen: "Trigger", Dither_v2: "Trigger", RoundCorners: "next", OnePassBlur: "Next", Vignette_v3: "Trigger" });
  return [
    icCase("fxfilter-sharpen-denoise", "photo.jpg", [["Sharpen", { amount: 1 }], ["Denoise", { Exponent: 0.3 }]]),
    icCase("fxfilter-onepassblur", "photo.jpg", [["OnePassBlur", { Radius: 12, "Blend Mode": "normal", Amount: 0.9 }]]),
    icCase("fxfilter-emboss", "testcard.png", [["Emboss", { Strength: 2, Clear: false }]]),
    icCase("fxfilter-tonormalmap", "photo.jpg", [["ToNormalMap_v2", { Strength: 2, "Step Multiplier": 2 }]]),
    icCase("fxfilter-fxaa-dither-roundcorners", "testcard.png", [["FXAA", { span: "16" }], ["Dither_v2", { threshold: 0.5, strength: 3, Amount: 0.8 }], ["RoundCorners", { radius: 0.3, r: 1, g: 0.2, b: 0.1 }]]),
    icCase("fxfilter-flares-border", "photo.jpg", [["PseudoLensFlares", { "Num Ghosts": 5, Dispersal: 0.4 }], ["Border_v2", { width: 0.08, r: 1, g: 0.5, b: 0, Smooth: true, "Side B": 0.5 }]]),
    // a coloured soft vignette (wide, aspect 0.5) and a hard alpha one after it
    icCase("fxfilter-vignette", "photo.jpg", [["Vignette_v3", { Radius: 0.2, Sharp: 0.6, Strength: 0.9, Aspect: 0.5, r: 0.1, g: 0.05, b: 0.3, "Blend Mode": "multiply", Amount: 0.8 }], ["Vignette_v3", { Radius: 0.4, Sharp: 0.9, Alpha: true }]]),
    icCase("fxfilter-lens-scratches-dirt", "photo.jpg", [["LensScratches_v2", { scale: 6, Layers: 3, "Blend Mode": "add", Amount: 0.7 }], ["LensDirt_v2", { Zoom: 4, Iterations: 40, Seed: 3, "Blend Mode": "screen", Amount: 0.6 }]]),
  ];
}

// --- fxnoise ---
/** MainLoop -> Sequence -> [ImageCompose on `base` -> chain of Noise.* effects ([name, values, in, out])] -> FullscreenRectangle. */
function fxnoiseCase(id: string, base: string, effects: [string, Record<string, any>, string, string][]): OpCase {
  return {
    id,
    covers: [COMPOSE, FULLSCREEN, "Ops.Gl.Texture_v3", ...effects.map(([n]) => IC + "Noise." + n)],
    frames: [1, 60],
    patch: () => {
      const p = new PatchBuilder();
      const loop = p.op(MAINLOOP);
      const seq = p.op("Ops.Trigger.Sequence");
      p.link(loop, "trigger", seq, "exe");
      const ic = p.op(COMPOSE);
      const fs = p.op(FULLSCREEN, { Scale: "Stretch" });
      p.link(seq, "trigger 0", ic, "Render").link(seq, "trigger 1", fs, "render").link(ic, "texture_out", fs, "Texture");
      p.link(p.op("Ops.Gl.Texture_v3", { File: base }), "Texture", ic, "Base Texture");
      let prev = ic, prevOut = "Next";
      for (const [name, values, inp, out] of effects) {
        const op = p.op(IC + "Noise." + name, values);
        p.link(prev, prevOut, op, inp);
        prev = op;
        prevOut = out;
      }
      return p.json();
    },
  };
}

// --- gl3 ---
/** Sequence `slot` -> Transform -> material -> VertexDisplacementMap_v4 -> Rectangle. */
function gl3Displaced(p: PatchBuilder, seq: string, slot: number, transform: Record<string, number>, [name, inPort, outPort]: MaterialsOp, values: Record<string, any>, displace: Record<string, any>, rect: Record<string, any>) {
  const t = p.op(TRANSFORM, transform);
  const m = p.op(name, values);
  const d = p.op("Ops.Gl.ShaderEffects.VertexDisplacementMap_v4", displace);
  const g = p.op(RECT, rect);
  p.link(seq, `trigger ${slot}`, t, "render").link(t, "trigger", m, inPort).link(m, outPort, d, "Render").link(d, "trigger", g, "render");
  return { transform: t, material: m, displace: d };
}

/** Sequence `slot` -> Transform -> material -> PerlinAreaDeform_v4 -> Rectangle. */
function gl3Deformed(p: PatchBuilder, seq: string, slot: number, transform: Record<string, number>, [name, inPort, outPort]: MaterialsOp, values: Record<string, any>, deform: Record<string, any>, rect: Record<string, any>) {
  const t = p.op(TRANSFORM, transform);
  const m = p.op(name, values);
  const d = p.op("Ops.Gl.ShaderEffects.PerlinAreaDeform_v4", deform);
  const g = p.op(RECT, rect);
  p.link(seq, `trigger ${slot}`, t, "render").link(t, "trigger", m, inPort).link(m, outPort, d, "render").link(d, "trigger", g, "render");
  return { transform: t, material: m, deform: d };
}

// --- te ---
// a case with the ImageCompose op `name` replaced by its old Ops.Gl.TextureEffects namespace twin
function teOldName(c: OpCase, name: string, oldName = name): OpCase {
  const swap = (v: string) => (v === IC + name ? "Ops.Gl.TextureEffects." + oldName : v);
  return { ...c, covers: c.covers.map(swap), patch: () => JSON.parse(JSON.stringify(c.patch()).replaceAll(JSON.stringify(IC + name), JSON.stringify("Ops.Gl.TextureEffects." + oldName))) };
}

// --- probes ---
/** One op under test: `drive` links timer * mul + add to an input port each frame, `trigger` fires an
 *  input trigger every frame, and the square's scale shows `out` * scale[0] + scale[1]. */
type Probe = {
  op: string; values?: Record<string, any>; drive?: [string, number, number][]; trigger?: string; out: string; scale: [number, number]; arrays?: [string, number[]][]; index?: number;
  /** multi-port sizes: [port, multiPortNum (counting the add port), "in" | "out"] */
  multi?: [string, number, ("in" | "out")?][];
  /** pass the output through another op first: [objName, in port, out port] */
  via?: [string, string, string] | [string, string, string, Record<string, number>];
};

/** A grid of squares (8 per row), one per probe. Input arrays come from StringToArray_v2; an array
 *  output is read at `index` with ArrayGetNumber. */
function probeCase(id: string, probes: Probe[], extraCovers: string[] = [], frames = [1, 30, 60, 90, 120]): OpCase {
  return {
    id,
    covers: [...new Set([...probes.map((q) => q.op), ...probes.flatMap((q) => (q.via ? [q.via[0]] : []))]), "Ops.Array.StringToArray_v2", "Ops.Array.ArrayGetNumber", "Ops.Anim.Timer_v2", "Ops.Math.Multiply", "Ops.Math.Sum", "Ops.Trigger.Sequence", TRANSFORM, MATERIAL, RECT, ...extraCovers],
    frames,
    patch: () => {
      const p = new PatchBuilder();
      const clear = stage(p);
      const timer = p.op("Ops.Anim.Timer_v2");
      let seq = p.op("Ops.Trigger.Sequence");
      p.link(clear, "trigger", seq, "exe");
      let slot = 0;
      const next = () => {
        if (slot === 15) {
          const s2 = p.op("Ops.Trigger.Sequence");
          p.link(seq, "trigger 15", s2, "exe");
          seq = s2;
          slot = 0;
        }
        return `trigger ${slot++}`;
      };
      probes.forEach((q, i) => {
        const op = p.op(q.op, q.values ?? {});
        for (const [name, num, dir] of q.multi ?? []) p.multiPort(op, name, num, dir ?? "in");
        for (const [port, mul, add] of q.drive ?? []) {
          const m = p.op("Ops.Math.Multiply", { number2: mul });
          const s = p.op("Ops.Math.Sum", { number2: add });
          p.link(timer, "Time", m, "number1").link(m, "result", s, "number1").link(s, "result", op, port);
        }
        for (const [port, values] of q.arrays ?? []) {
          const a = p.op("Ops.Array.StringToArray_v2", { text: values.join(","), Numbers: true });
          p.link(a, "array", op, port);
        }
        if (q.trigger) p.link(seq, next(), op, q.trigger);
        const col = i % 8, row = Math.floor(i / 8);
        const t = p.op(TRANSFORM, { posX: -1.5 + col * (3 / 7), posY: 0.8 - row * 0.4 });
        const m = material(p, 0.4 + 0.6 * ((i * 37) % 10) / 10, 0.4 + 0.6 * ((i * 53) % 10) / 10, 0.4 + 0.6 * ((i * 71) % 10) / 10);
        const r = p.op(RECT, { width: 0.8, height: 0.8 });
        p.link(seq, next(), t, "render").link(t, "trigger", m, "render").link(m, "trigger", r, "render");
        const sm = p.op("Ops.Math.Multiply", { number2: q.scale[0] });
        const sa = p.op("Ops.Math.Sum", { number2: q.scale[1] });
        let src = op, srcPort = q.out;
        if (q.via) {
          const v = p.op(q.via[0], q.via[3] ?? {});
          p.link(op, q.out, v, q.via[1]);
          src = v;
          srcPort = q.via[2];
        }
        if (q.index === undefined) p.link(src, srcPort, sm, "number1");
        else {
          const g = p.op("Ops.Array.ArrayGetNumber", { index: q.index });
          p.link(src, srcPort, g, "array").link(g, "value", sm, "number1");
        }
        p.link(sm, "result", sa, "number1").link(sa, "result", t, "scale");
      });
      return p.json();
    },
  };
}
