import type { Harmony, Param, ParamValue, Scene } from "../../generated/index.ts";
import { Disposable } from "../../core/disposable/disposable.ts";
import { EventEmitter, type Event } from "../../core/event-emitter/event-emitter.ts";
import { isRanged, type ParamOf } from "../../core/params/params.ts";
import type { Fader } from "../fader/fader.ts";
import { colorControl } from "./color-control.ts";
import { choiceControl, eventControl, switchControl } from "./button-controls.ts";
import { faderControl } from "./fader-control.ts";
import { numberControl, textControl } from "./field-controls.ts";
import { pointControl } from "./point-control.ts";
import { cameraParams } from "../../core/camera/camera.ts";
import { cameraPad } from "./camera-pad.ts";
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
  /** Several values set as one change (a camera's eight); without it each is `set`. */
  setGroup?(values: readonly (readonly [Param, ParamValue])[]): void;
  /** The control is touched (true) or let go: what is set between is one change. */
  hold?(param: Param, held: boolean): void;
  /** Something else moves the value (or it cannot be set now): its control shows it and does not set it. */
  isMoved(param: Param): boolean;
  /** Why a moved value is not set here, and where it is: said in the colour picker. */
  readonly movedNote?: string;
  /** False once other controls are shown instead of these: what is open for one of them closes. Left out: always shown. */
  isShown?(): boolean;
  /** After something that is not in the show's state changed the values (what the page itself holds of a timeline). */
  readonly onDidChange?: Event<void>;
  /** Text goes out with Enter only, not with each key (what is half typed would be on air). */
  waitsForEnter?(): boolean;
  /** A colour's hue fader: where it is (0..1), and moved there. Without it a colour has only the picker. */
  readonly hue?: { of(param: Param): number | undefined; turn(param: Param, position: number): void };
  /** How the scene's colours are connected, and connected so; without it each is on its own. */
  readonly harmony?: ColorHarmony;
}

/** How the colours of a scene are connected (one turned turns all of them; the show does that). */
export interface ColorHarmony {
  now(): Harmony | null;
  choose(harmony: Harmony | null): void;
  /** Said beside the colour's name (f.e. that an ME keeps its colours); empty: nothing. */
  note?(): string;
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

/** Something an extension adds to what is there for a scene. */
export interface Addition {
  readonly element: HTMLElement;
  /** Shows what is now: called after every change of the show. */
  sync(): void;
}

/** What makes a control: `extras` go between its name and its input. */
export type ControlFactory<P extends Param = Param> = (param: P, target: ControlTarget, extras: readonly HTMLElement[]) => Control;
/** Opens the picker of a colour beside its button. */
export type OpenColorPicker = (param: Param, target: ControlTarget, anchor: HTMLElement) => void;

/** Adds something to the live control of `param`, between its name and its input; null: nothing to this one. */
export type ControlExtra = (scene: Scene, param: Param) => Addition | null;
/** An entry of the menu a live control's name opens: on or off, and what a tap on it does. */
export interface ControlMenuItem {
  readonly label: string;
  readonly isOn: boolean;
  act(): void;
}

/** Adds an entry to the menu of the live control of `param`, as things are now; null: nothing for this one. */
export type ControlMenu = (scene: Scene, param: Param) => ControlMenuItem | null;
/** Adds something under the live controls of `scene` (what plays a timeline); null: nothing to this one. */
export type SceneExtra = (scene: Scene) => Addition | null;

/**
 * Makes the controls of the scenes' values. Extensions add kinds of controls, the colour picker, and what else a running
 * scene has: beside a control, and under all of them.
 */
export class Controls {
  readonly #kinds = new Map<Param["kind"], ControlFactory>();
  readonly #controlExtras = new Set<ControlExtra>();
  readonly #sceneExtras = new Set<SceneExtra>();
  readonly #menus = new Set<ControlMenu>();
  readonly #registered = new EventEmitter<void>();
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

  /** After an extension added something: controls made before do not have it. */
  readonly onDidRegister = this.#registered.event;

  /** Controls of `kind` are made by `factory` (an image needs files, which this host knows nothing of). */
  registerKind<K extends Param["kind"]>(kind: K, factory: ControlFactory<ParamOf<K>>): Disposable {
    this.#kinds.set(kind, factory as ControlFactory);
    this.#registered.fire();
    return new Disposable(() => this.#kinds.delete(kind));
  }

  registerControlExtra(extra: ControlExtra): Disposable {
    return this.#add(this.#controlExtras, extra);
  }

  registerControlMenu(menu: ControlMenu): Disposable {
    return this.#add(this.#menus, menu);
  }

  /** The entries of the menu the live control of `param` opens, as things are now (none: it opens none). */
  menuOf(scene: Scene, param: Param): ControlMenuItem[] {
    return [...this.#menus].flatMap((menu) => menu(scene, param) ?? []);
  }

  registerSceneExtra(extra: SceneExtra): Disposable {
    return this.#add(this.#sceneExtras, extra);
  }

  registerColorPicker(open: OpenColorPicker): Disposable {
    this.#openPicker = open;
    return new Disposable(() => (this.#openPicker = () => {}));
  }

  /** The control of `param` for `target`, by the kind of its value; null: nothing here makes one of that kind. */
  create(param: Param, target: ControlTarget, extras: readonly HTMLElement[] = []): Control | null {
    return this.#kinds.get(param.kind)?.(param, target, extras) ?? null;
  }

  /** The camera pad of a scene with the laterna camera v1, in place of its eight controls (`names`); null: it has none. */
  createCamera(scene: Scene, target: ControlTarget): { control: Control; names: ReadonlySet<string> } | null {
    const params = scene.camera ? cameraParams(scene.params) : null;
    return params && { control: cameraPad(params, target), names: new Set(params.map((param) => param.name)) };
  }

  /** What the live control of `param` has besides: its elements are `create`'s `extras`. */
  extrasOfControl(scene: Scene, param: Param): Addition[] {
    return [...this.#controlExtras].flatMap((extra) => extra(scene, param) ?? []);
  }

  /** What `scene` has under its live controls. */
  extrasOfScene(scene: Scene): Addition[] {
    return [...this.#sceneExtras].flatMap((extra) => extra(scene) ?? []);
  }

  #add<T>(extras: Set<T>, extra: T): Disposable {
    extras.add(extra);
    this.#registered.fire();
    return new Disposable(() => extras.delete(extra));
  }
}
