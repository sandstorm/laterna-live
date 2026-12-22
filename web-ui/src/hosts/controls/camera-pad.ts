import type { Param } from "../../generated/index.ts";
import { CAMERA_NAMES, cameraOf, cameraValues, dragged, twoFingered, viewOf, wheeled, type Camera, type Steering, type Vec3 } from "../../core/camera/camera.ts";
import { formatValue } from "../../core/values/values.ts";
import { cameraGestures } from "../camera-gestures/camera-gestures.ts";
import { html, svg } from "../dom/dom.ts";
import { fillTrack, numberInput, segmented } from "../widgets/widgets.ts";
import { controlBox } from "./control-box.ts";
import type { Control, ControlTarget } from "./controls.ts";
import "./camera-pad.css";

/** The sketch shows at least this far round the origin (units). */
const SEEN = 3;
/** How long the sketch's view line is, beyond the target (a part of the distance). */
const RAY = 0.35;

/**
 * The camera of a scene with the laterna camera v1 (its eight controls `params`, in the order of CAMERA_NAMES): a pad seen from above
 * with the camera and the point it looks at. Drag: orbit round the target; Shift or two fingers: pan; wheel or pinch: nearer. Fly: drag
 * looks round, two fingers move. Roll and fov are small sliders. It sets the eight values together, as the sliders would.
 */
export function cameraPad(params: readonly Param[], target: ControlTarget): Control {
  const pad = new CameraPad(params, target);
  return { element: pad.element, param: params[0], fader: null, sync: () => pad.sync() };
}

class CameraPad {
  readonly element: HTMLElement;
  readonly #params: readonly Param[];
  readonly #target: ControlTarget;
  readonly #surface = html`<div class="camera-pad__surface"></div>`;
  readonly #steering = html`<div class="camera-pad__steering"></div>`;
  readonly #roll: HTMLInputElement;
  readonly #fov: HTMLInputElement;
  readonly #text = html`<span class="camera-pad__where"></span>`;
  #steeringNow: Steering = "orbit";
  /** The camera while a hand moves it: the values in the show may lag behind. */
  #held: Camera | null = null;

  constructor(params: readonly Param[], target: ControlTarget) {
    this.#params = params;
    this.#target = target;
    this.#roll = this.#slider(6, (roll) => this.#setNow({ ...this.#camera(), roll }));
    this.#fov = this.#slider(7, (fov) => this.#setNow({ ...this.#camera(), fov }));
    const sliders = html`<div class="camera-pad__sliders">
      <label class="camera-pad__slider">roll${this.#roll}</label><label class="camera-pad__slider">fov${this.#fov}</label>
    </div>`;
    const body = html`<div class="camera-pad">${this.#steering}${this.#surface}${sliders}${this.#text}</div>`;
    this.element = controlBox({ ...params[0], label: "camera" }, body, { extras: [], more: "control--wide control--camera" });
    this.#surface.ondblclick = () => this.#set(cameraOf((name) => Number(this.#param(name).default)));
    cameraGestures(this.#surface, {
      begin: () => this.#begin(),
      drag: (move) => this.#move((camera) => dragged(camera, this.#steeringNow, move)),
      twoFingers: (move) => this.#move((camera) => twoFingered(camera, this.#steeringNow, move)),
      wheel: (steps) => this.#move((camera) => wheeled(camera, this.#steeringNow, steps)),
      end: () => this.#end(),
    });
    this.#drawSteering();
  }

  sync(): void {
    this.element.classList.toggle("control--moved", this.#isMoved());
    if (this.#held) return;
    this.#draw(this.#camera());
  }

  #slider(index: number, onValue: (value: number) => void): HTMLInputElement {
    const param = this.#params[index];
    const range = param.kind === "float" ? param : { min: null, max: null };
    const slider = numberInput(range, Number(param.default), onValue);
    slider.onpointerdown = () => this.#begin();
    slider.onpointerup = slider.onpointercancel = () => this.#end();
    return slider;
  }

  #drawSteering(): void {
    const choose = (steering: Steering) => {
      this.#steeringNow = steering;
      this.#drawSteering();
    };
    this.#steering.replaceChildren(segmented([["orbit", "Orbit", "turn round the target"], ["fly", "Fly", "look and move"]], this.#steeringNow, choose));
  }

  #camera(): Camera {
    return this.#held ?? cameraOf((name) => Number(this.#target.valueOf(this.#param(name))));
  }

  #param(name: string): Param {
    return this.#params[CAMERA_NAMES.indexOf(name as (typeof CAMERA_NAMES)[number])];
  }

  #isMoved(): boolean {
    return this.#params.some((param) => this.#target.isMoved(param));
  }

  #begin(): void {
    if (this.#isMoved() || this.#held) return;
    this.#held = this.#camera();
    this.#target.hold?.(this.#params[0], true);
  }

  #move(how: (camera: Camera) => Camera): void {
    if (!this.#held) return;
    this.#setNow(how(this.#held));
  }

  /** While in hand: the camera from now on. */
  #setNow(camera: Camera): void {
    if (!this.#held) return;
    this.#held = this.#within(camera);
    this.#set(this.#held);
  }

  #end(): void {
    if (!this.#held) return;
    this.#held = null;
    this.#target.hold?.(this.#params[0], false);
    this.sync();
  }

  #set(camera: Camera): void {
    if (this.#isMoved()) return;
    this.#draw(camera);
    const values = cameraValues(camera).map(([name, value]) => [this.#param(name), value] as const);
    if (this.#target.setGroup) return this.#target.setGroup(values);
    for (const [param, value] of values) this.#target.set(param, value);
  }

  /** Each value within its control's range. */
  #within(camera: Camera): Camera {
    const clamped = cameraValues(camera).map(([name, value]) => {
      const param = this.#param(name);
      const [min, max] = param.kind === "float" ? [param.min ?? -Infinity, param.max ?? Infinity] : [-Infinity, Infinity];
      return [name, Math.min(max, Math.max(min, value))] as const;
    });
    const byName = new Map(clamped);
    return cameraOf((name) => byName.get(name) ?? 0);
  }

  #draw(camera: Camera): void {
    this.#text.textContent = `${camera.pos.map(formatValue).join(" ")} → ${camera.target.map(formatValue).join(" ")}`;
    for (const [slider, value] of [[this.#roll, camera.roll], [this.#fov, camera.fov]] as const) {
      if (document.activeElement !== slider) slider.value = String(value);
      fillTrack(slider);
    }
    this.#surface.replaceChildren(sketch(camera));
  }
}

/** The camera from above: x to the right, z down; the grid a unit a line, the target, the camera and what it sees. */
function sketch(camera: Camera): SVGElement {
  const reach = Math.max(SEEN, ...[...camera.pos, ...camera.target].map(Math.abs)) * 1.15;
  const at = ([x, , z]: Vec3) => [x, z].map((v) => v.toFixed(3)).join(",");
  const view = viewOf(camera);
  const distance = Math.hypot(...camera.target.map((v, k) => v - camera.pos[k]));
  const wing = (side: number) => {
    const ray = view.fwd.map((v, k) => camera.pos[k] + (v + side * view.right[k] * view.tan) * distance * (1 + RAY)) as unknown as Vec3;
    return at(ray);
  };
  const lines = Array.from({ length: Math.floor(reach) * 2 + 1 }, (_, k) => k - Math.floor(reach));
  return svg`<svg class="camera-pad__sketch" viewBox="${-reach} ${-reach} ${2 * reach} ${2 * reach}" preserveAspectRatio="xMidYMid meet">
    ${lines.map((v) => svg`<path class=${v === 0 ? "camera-pad__axis" : "camera-pad__grid"} d="M${v},${-reach}V${reach}M${-reach},${v}H${reach}"/>`)}
    <polygon class="camera-pad__seen" points="${at(camera.pos)} ${wing(-1)} ${wing(1)}"/>
    <path class="camera-pad__ray" d="M${at(camera.pos)}L${at(camera.target)}"/>
    <circle class="camera-pad__target" cx=${camera.target[0]} cy=${camera.target[2]} r=${reach * 0.03}/>
    <circle class="camera-pad__camera" cx=${camera.pos[0]} cy=${camera.pos[2]} r=${reach * 0.045}/>
  </svg>`;
}

/** Whether `params` make the laterna camera v1; then its eight, in order. */
export function cameraParams(params: readonly Param[]): Param[] | null {
  const found = CAMERA_NAMES.map((name) => params.find((param) => param.name === name && param.kind === "float"));
  return found.every(Boolean) ? (found as Param[]) : null;
}
