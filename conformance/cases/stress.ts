// Scalable stress patches for benchmarks: `shapes` animated rectangles, each driven by its own
// small chain of math ops, fanned out from the main loop through a tree of Sequence ops.
// About 7 ops per shape, so stressPatch(2000) has ~14,000 ops.
import { PatchBuilder } from "../lib/patch.ts";

export function stressPatch(shapes: number) {
  const p = new PatchBuilder();
  const loop = p.op("Ops.Gl.MainLoop_v2");
  const clear = p.op("Ops.Gl.ClearColor", { r: 0.08, g: 0.08, b: 0.1, a: 1 });
  p.link(loop, "trigger", clear, "render");
  const timer = p.op("Ops.Anim.Timer_v2", { Speed: 1 });

  const outlets = fanout(p, clear, "trigger", shapes);
  const cols = Math.ceil(Math.sqrt((shapes * 16) / 9));
  const rows = Math.ceil(shapes / cols);
  const cell = Math.min(3.6 / cols, 2.0 / rows);
  for (let i = 0; i < shapes; i++) {
    const [src, port] = outlets[i];
    const x = ((i % cols) - (cols - 1) / 2) * cell;
    const y = (Math.floor(i / cols) - (rows - 1) / 2) * cell;
    const spin = p.op("Ops.Math.Multiply", { number2: 30 + (i % 7) * 20 });
    const pulse = p.op("Ops.Math.Sine", { frequency: 1 + (i % 5) * 0.3, phase: i * 0.37, amplitude: 0.25 });
    const size = p.op("Ops.Math.Sum", { number2: 0.75 });
    const scale = p.op("Ops.Math.Multiply", { number2: cell * 0.8 });
    const tr = p.op("Ops.Graphics.Transform", { posX: x, posY: y });
    const mat = p.op("Ops.Gl.Shader.BasicMaterial_v3", { r: (i * 0.137) % 1, g: (i * 0.271) % 1, b: 0.6, a: 1 });
    const rect = p.op("Ops.Graphics.Meshes.Rectangle_v4");
    p.link(timer, "Time", spin, "number1").link(spin, "result", tr, "rotZ");
    p.link(timer, "Time", pulse, "value").link(pulse, "result", size, "number1").link(size, "result", scale, "number1").link(scale, "result", tr, "scale");
    p.link(src, port, tr, "render").link(tr, "trigger", mat, "render").link(mat, "trigger", rect, "render");
  }
  return p.json();
}

/** Trigger outlets for `n` consumers, using Sequence ops (16 outputs each) as a tree. */
function fanout(p: PatchBuilder, op: string, port: string, n: number): [string, string][] {
  if (n <= 1) return [[op, port]];
  const groups = Math.ceil(n / 16);
  const parents = groups === 1 ? [[op, port] as [string, string]] : fanout(p, op, port, groups);
  const outlets: [string, string][] = [];
  for (const [pop, pport] of parents) {
    const seq = p.op("Ops.Trigger.Sequence");
    p.link(pop, pport, seq, "exe");
    for (let k = 0; k < 16 && outlets.length < n; k++) outlets.push([seq, `trigger ${k}`]);
  }
  return outlets;
}

export const STRESS_SIZES = [100, 500, 2000];
