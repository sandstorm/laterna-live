// Tiny builder for cables patch JSON, used by the generated op test cases.
// Output matches what cables itself saves: ops with portsIn/portsOut, links stored on the in-port.

export type PortValue = number | string | boolean | null | unknown[] | object;

type Op = { opId?: string; objName: string; id: string; portsIn: { name: string; value?: PortValue; links?: Link[]; animated?: boolean; anim?: AnimJson }[]; portsOut: { name: string }[] };
/** A keyframe as cables saves it: time (s), value, easing id (Anim.EASING_*), optional bezier handles. */
export type AnimKeyJson = { t: number; v: number; e?: number; cp1?: [number, number]; cp2?: [number, number] };
type AnimJson = { keys: AnimKeyJson[]; loop?: number };

/** Anim.EASING_* ids */
export const EASE = {
  linear: 0, absolute: 1, smoothstep: 2, smootherstep: 3, spline: 4, cubicIn: 5, cubicOut: 6, cubicInOut: 7,
  expoIn: 8, expoOut: 9, expoInOut: 10, sinIn: 11, sinOut: 12, sinInOut: 13, backIn: 14, backOut: 15, backInOut: 16,
  elasticIn: 17, elasticOut: 18, bounceIn: 19, bounceOut: 21, quartIn: 22, quartOut: 23, quartInOut: 24,
  quintIn: 25, quintOut: 26, quintInOut: 27,
} as const;
/** Anim.LOOP_* */
export const LOOP = { off: 0, repeat: 1, mirror: 2, offset: 3 } as const;
type Link = { portIn: string; portOut: string; objIn: string; objOut: string };

export class PatchBuilder {
  ops: Op[] = [];
  #n = 0;

  op(objName: string, values: Record<string, PortValue> = {}): string {
    const id = `op${++this.#n}`;
    this.ops.push({ objName, id, portsIn: Object.entries(values).map(([name, value]) => ({ name, value })), portsOut: [] });
    return id;
  }

  link(from: string, outPort: string, to: string, inPort: string): this {
    const target = this.ops.find((o) => o.id === to)!;
    let port = target.portsIn.find((p) => p.name === inPort);
    if (!port) target.portsIn.push((port = { name: inPort }));
    (port.links ??= []).push({ portIn: inPort, portOut: outPort, objIn: to, objOut: from });
    return this;
  }

  /** Set the number of sub-ports of a multi-port (inMultiPort2/outMultiPort2), counting the "add port", as the editor saves it. */
  multiPort(opId: string, name: string, num: number, dir: "in" | "out" = "in"): this {
    const target = this.ops.find((o) => o.id === opId)!;
    const list = (dir === "in" ? target.portsIn : target.portsOut) as any[];
    let port = list.find((p) => p.name === name);
    if (!port) list.push((port = { name }));
    port.multiPortNum = num;
    port.multiPortManual = true;
    return this;
  }

  /** Keyframe-animate an input port (the timeline). Keys are [time, value, easing?]. */
  animate(opId: string, portName: string, keys: ([number, number] | [number, number, number] | AnimKeyJson)[], loop = 0): this {
    const target = this.ops.find((o) => o.id === opId)!;
    let port = target.portsIn.find((p) => p.name === portName);
    if (!port) target.portsIn.push((port = { name: portName }));
    port.animated = true;
    port.anim = { keys: keys.map((k) => (Array.isArray(k) ? { t: k[0], v: k[1], e: k[2] ?? 0 } : { e: 0, ...k })), loop };
    return this;
  }

  json() {
    return { ops: this.ops, settings: {} };
  }
}

/** Every op name used by a saved patch, including ops inside subpatches. */
export function opsInPatch(patch: { ops: { objName?: string }[] }): string[] {
  return patch.ops.map((o) => o.objName ?? "?");
}
