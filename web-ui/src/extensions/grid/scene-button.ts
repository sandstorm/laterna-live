import type { Command, Scene } from "../../generated/index.ts";
import { dskIndex, isDskRow, type Row } from "../../core/arrangement/arrangement.ts";
import { nameOf, selectScene } from "../../core/scenes/scenes.ts";
import type { Show } from "../../core/show/show.ts";
import { classes, html } from "../../hosts/dom/dom.ts";
import "./scene-button.css";

/** Where a scene's button is. */
export interface ButtonPlace {
  readonly scene: Scene;
  readonly row: Row;
}

/**
 * A scene's button on a row: PVW cues it, PGM takes it, a DSK row arms it. Its picture and name are on PVW, the name on the
 * keys too; PGM, right above PVW, is plain. A press also selects the scene.
 */
export function sceneButton(show: Show, { scene, row }: ButtonPlace): HTMLElement {
  const name = nameOf(show.state, scene.id);
  const picture = row === "pvw" ? scene.thumbnail : null;
  const press = () => {
    if (isDskRow(row)) show.send(armed(show, dskIndex(row), scene.id));
    else show.sendToMe({ do: row === "pgm" ? "program" : "cue", scene: scene.id });
    selectPressed(show, scene.id);
  };
  const look = isDskRow(row) ? "key" : row;
  return html`<button class=${classes("scene-button", `scene-button--${look}`, picture && "scene-button--picture")} style=${picture ? `background-image: url("${picture}");` : null}
      title=${name} data-id=${scene.id} data-row=${row} onclick=${press}>
    ${topLine(scene)}
    ${scene.kind === "timeline" ? timelineSign() : null}
    ${row !== "pgm" ? html`<span class="scene-button__name">${name}</span>` : null}
    ${isDskRow(row) ? halves(show, scene, dskIndex(row)) : null}
  </button>`;
}

/** The SEL button over a scene's column, with what the scene costs. */
export function selButton(show: Show, scene: Scene): HTMLElement {
  const select = () => selectScene(show, show.state.show.selected === scene.id ? null : scene.id);
  return html`<button class="sel-button" title=${nameOf(show.state, scene.id)} data-id=${scene.id} onclick=${select}>
    SEL<span class="sel-button__cost"></span><i class="sel-button__share"></i>
  </button>`;
}

/** Tells a timeline from the scenes: clips on three tracks and the playhead, and the word. */
function timelineSign(): HTMLElement {
  return html`<span class="timeline-sign">
    <svg class="timeline-sign__tracks" viewBox="0 0 32 16" aria-hidden="true"><path d="M0 0h12v4H0zM14 0h18v4H14zM5 6h16v4H5zM0 12h9v4H0zM11 12h15v4H11z"/><path class="timeline-sign__playhead" d="M17-2h2v20h-2z"/></svg>
    TIMELINE
  </span>`;
}

/** A note, its frame rate cap and resolution. */
function topLine(scene: Scene): HTMLElement {
  const { frameRateCap: cap, renderScale: scale } = scene.look;
  return html`<span class="scene-button__top">
    ${scene.note ? html`<i class="scene-button__note" title=${scene.note}></i>` : null}
    ${cap ? html`<span class="scene-button__badge">${cap.fps}/s${cap.blend ? " ⇢" : ""}</span>` : null}
    ${scale ? html`<span class="scene-button__badge">${scale.div === 2 ? "½" : "¼"}</span>` : null}
  </span>`;
}

/** The two halves of a DSK's current source: arm or disarm it, and fade it in or out now. (Their texts come with the
 *  tally.) */
function halves(show: Show, scene: Scene, dsk: number): HTMLElement {
  const half = (cls: string, act: () => void) => {
    const press = (event: Event) => {
      event.stopPropagation();
      act();
      selectPressed(show, scene.id);
    };
    return html`<span class=${classes("scene-button__half", cls)} onclick=${press}></span>`;
  };
  return html`<div class="scene-button__halves">
    ${half("scene-button__half--arm", () => show.send(armed(show, dsk, scene.id)))}
    ${half("scene-button__half--go", () => show.sendToDsk(dsk, { do: "auto", onAir: !show.activeMe.dsks[dsk]?.onAir }))}
  </div>`;
}

/** The DSK armed with the scene, or disarmed when it is armed with it already. */
function armed(show: Show, dsk: number, scene: string): Command {
  const now = show.activeMe.dsks[dsk];
  return { me: show.state.show.activeMe, dsk, do: "arm", scene, armed: !(now?.tie && now.source === scene) };
}

function selectPressed(show: Show, id: string): void {
  if (show.state.show.selected !== id) selectScene(show, id);
}
