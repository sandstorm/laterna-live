import type { Param, Scene, SurfaceView } from "../../generated/index.ts";
import { sortedJson } from "../../core/json/json.ts";
import { hasFader, INTENSITY } from "../../core/params/params.ts";
import { selectedScene } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";
import type { Addition, Control, Controls } from "../../hosts/controls/controls.ts";
import { html } from "../../hosts/dom/dom.ts";
import { StripHead } from "./head/strip-head.ts";
import { liveTarget } from "./live-target.ts";
import "./scene-strip.css";

/** The APC's faders that play the SEL scene; its last one is the brightness. */
const APC_FADERS = 8;

/** The strip: all controls of the selected scene side by side, right of them its head. Hidden while none is selected. */
export class StripView {
  readonly element = html`<div class="scene-strip" hidden></div>`;
  readonly #show: Show;
  readonly #controls: Controls;
  readonly #head: StripHead;
  readonly #body = html`<div class="scene-strip__body"></div>`;
  #shown: Control[] = [];
  #additions: Addition[] = [];
  #builtFrom = "";

  constructor(show: Show, controls: Controls) {
    this.#show = show;
    this.#controls = controls;
    this.#head = new StripHead(show);
    this.element.append(this.#head.element, this.#body);
  }

  /** Shows the state; true: the controls were made again. */
  draw(): boolean {
    const scene = selectedScene(this.#show.state);
    this.element.hidden = !scene;
    if (!scene) {
      this.#builtFrom = "";
      return false;
    }
    this.#head.draw(scene);
    const from = sortedJson([scene.id, scene.kind, scene.params, scene.paramsKnown, scene.images, this.#show.activeMe.size]);
    const isNew = from !== this.#builtFrom;
    if (isNew) {
      this.#builtFrom = from;
      this.#build(scene);
    }
    for (const shown of [...this.#shown, ...this.#additions]) shown.sync();
    this.#markFaders(scene, this.#show.state.live.surface);
    return isNew;
  }

  /** Makes the controls again with the next `draw`: there are more kinds of them, or extras. */
  forget(): void {
    this.#builtFrom = "";
  }

  /** The faders in the scene's order, as on the APC, then the others. */
  #build(scene: Scene): void {
    const target = liveTarget(this.#show, scene);
    this.#shown = [];
    this.#additions = this.#controls.extrasOfScene(scene);
    const make = (param: Param) => {
      const extras = this.#controls.extrasOfControl(scene, param);
      const control = this.#controls.create(param, target, extras.map(({ element }) => element));
      if (!control) return [];
      this.#shown.push(control);
      this.#additions.push(...extras);
      return [control.element];
    };
    // (the scene's own additions, before those of its controls join them)
    const under = this.#additions.map(({ element }) => element);
    const faders = scene.params.filter(hasFader).flatMap(make);
    // (switches, fields, pads: in the column at the right, so that the faders have all the height)
    const others = scene.params.filter((param) => !hasFader(param)).flatMap(make);
    const isEmpty = !under.length && scene.params.every((param) => param.name === INTENSITY);
    this.#body.replaceChildren(html`<div class="controls scene-strip__controls">${faders}</div>`, ...under, ...(isEmpty ? [html`<p class="scene-strip__note">${whyEmpty(scene)}</p>`] : []));
    this.#head.showOthers(others);
  }

  /** Eight of the scene's faders are the APC's, while that plays this scene: the first, or the next while its Shift is
   *  held. */
  #markFaders(scene: Scene, surface: SurfaceView): void {
    const plays = !!surface.device && surface.selected === scene.id;
    const faders = this.#shown.flatMap(({ fader }) => fader ?? []);
    faders.forEach((fader, k) => {
      const onApc = k - surface.firstColumn;
      const isOnApc = plays && onApc >= 0 && onApc < APC_FADERS;
      fader.mark((isOnApc && surface.faders[onApc]) || null, onApc + 1);
    });
  }
}

/** What the strip says of a scene without controls. */
function whyEmpty(scene: Scene): string {
  if (scene.kind !== "cables") return "No controls.";
  if (!scene.paramsKnown) return "Its variables show here once it has loaded (cue it).";
  return "No controls: this patch has no variables. Add them in the editor (Ops.Vars.VarSetNumber / Bool / String) and read them where needed.";
}
