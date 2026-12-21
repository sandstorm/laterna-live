import type { Param, ParamValue, Scene } from "../../generated/index.ts";
import { Disposable } from "../../core/disposable/disposable.ts";
import { isRanged, type ParamOf } from "../../core/params/params.ts";
import type { Fader } from "../fader/fader.ts";
import { colorControl } from "./color-control.ts";
import { choiceControl, eventControl, switchControl } from "./button-controls.ts";
import { faderControl } from "./fader-control.ts";
import { numberControl, textControl } from "./field-controls.ts";
import { pointControl } from "./point-control.ts";
import "./controls.css";

/**
 * What the controls of a scene change: the scene as it runs, or a clip of a timeline. The controls are the same for both;
 * what a value is now and where a new one goes is up to the target.
 */
export interface ControlTarget {
  /** Whose controls they are. */
  readonly scene: Scene;
  /** The size it is shown at (a point's pad has this shape). */
  readonly size: readonly [number, number];
  valueOf(param: Param): ParamValue;
  set(param: Param, value: ParamValue): void;
  /** The control is touched (true) or let go: what is set between is one change. */
  hold?(param: Param, held: boolean): void;
  /** Something else moves the value: its control shows it and does not move it. */
  isMoved(param: Param): boolean;
  /** Text goes out with Enter only, not with each key (what is half typed would be on air). */
  waitsForEnter?(): boolean;
  /** A colour's hue fader: where it is (0..1), and moved there. Without it a colour has only the picker. */
  readonly hue?: { of(param: Param): number | undefined; turn(param: Param, position: number): void };
  /** How the scene's colours are connected, and connected so; without it each is on its own. */
  readonly harmony?: ColorHarmony;
}

/** How the colours of a scene are connected (one turned turns all of them; the show does that). */
export interface ColorHarmony {
  now(): string | null;
  choose(harmony: string | null): void;
}

/** One control on the page. */
export interface Control {
  readonly element: HTMLElement;
  readonly param: Param;
  /** Its vertical fader, as on the APC; null: it has none. */
  readonly fader: Fader | null;
  /** Shows what the target has now; not while it is in hand. */
  sync(): void;
}

/** What makes a control: `extras` go between its name and its input. */
export type ControlFactory<P extends Param = Param> = (param: P, target: ControlTarget, extras: readonly HTMLElement[]) => Control;
/** Opens the picker of a colour beside its button. */
export type OpenColorPicker = (param: Param, target: ControlTarget, anchor: HTMLElement) => void;

/** Makes the controls of the scenes' values; extensions add kinds of controls, and the colour picker. */
export class Controls {
  readonly #kinds = new Map<Param["kind"], ControlFactory>();
  #openPicker: OpenColorPicker = () => {};

  constructor() {
    this.registerKind("float", (param, target, extras) => (isRanged(param) ? faderControl(param, target, extras) : numberControl(param, target, extras)));
    this.registerKind("color", (param, target, extras) => colorControl(param, target, { extras, openPicker: (anchor) => this.#openPicker(param, target, anchor) }));
    this.registerKind("bool", switchControl);
    this.registerKind("choice", choiceControl);
    this.registerKind("point", pointControl);
    this.registerKind("text", textControl);
    this.registerKind("event", eventControl);
  }

  /** Controls of `kind` are made by `factory` (an image needs files, which this host knows nothing of). */
  registerKind<K extends Param["kind"]>(kind: K, factory: ControlFactory<ParamOf<K>>): Disposable {
    this.#kinds.set(kind, factory as ControlFactory);
    return new Disposable(() => this.#kinds.delete(kind));
  }

  registerColorPicker(open: OpenColorPicker): Disposable {
    this.#openPicker = open;
    return new Disposable(() => (this.#openPicker = () => {}));
  }

  /** The control of `param` for `target`, by the kind of its value; null: nothing here makes one of that kind. */
  create(param: Param, target: ControlTarget, extras: readonly HTMLElement[] = []): Control | null {
    return this.#kinds.get(param.kind)?.(param, target, extras) ?? null;
  }
}
