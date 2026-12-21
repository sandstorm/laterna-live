import type { Group, Me, Scene } from "../../../generated/index.ts";
import { isDskRow, isVisible, rowLabel, rowsOf } from "../../../core/arrangement/arrangement.ts";
import { setVisible } from "../../../core/banks/banks.ts";
import { saveLook } from "../../../core/scenes/scenes.ts";
import type { Show } from "../../../core/show/show.ts";
import { classes, html } from "../../../hosts/dom/dom.ts";
import { nameField } from "../../../hosts/widgets/widgets.ts";
import { changedSettings, lookNamed, settingsOf, type Setting } from "../model/settings.ts";
import "./scene-settings.css";

/** The ⚙ that opens the panel with the settings, and the settings that are not as usual. */
export function settingsLine({ scene, group }: { scene: Scene; group?: Group }, isOpen: boolean, toggle: () => void): HTMLElement {
  const texts = changedSettings(scene, group).map(({ title, hint, choices, chosen }) => html`<span class="scene-settings__item scene-settings__item--changed" title=${hint ?? null}>${title}<b>${choices[chosen]?.label ?? ""}</b></span>`);
  return html`<div class="scene-settings">
    <button class=${classes("scene-settings__gear", isOpen && "scene-settings__gear--on")} title="change its name, the rows it is on, restart on take, automix, frame rate, resolution" onclick=${toggle}>⚙</button>
    ${texts}
  </div>`;
}

/** The settings to change: the name, the rows the scene is on, and a menu for each of the others. */
export function settingsPanel(show: Show, scene: Scene): HTMLElement {
  const me = show.activeMe;
  const name = nameField(scene.look.name ?? "", scene.name, (name) => saveLook(show, scene, lookNamed(scene, name)));
  name.classList.add("scene-settings__name");
  return html`<div class="scene-settings scene-settings--panel">
    <label class="scene-settings__item">name${name}</label>
    <span class="scene-settings__item">on ${me.name} as${rowButtons(show, me, scene)}</span>
    ${settingsOf(scene, show.state.show.groups[scene.group]).map((setting) => menu(show, scene, setting))}
  </div>`;
}

function menu(show: Show, scene: Scene, { title, hint, choices, chosen }: Setting): HTMLElement {
  const choose = (event: Event) => saveLook(show, scene, choices[(event.target as HTMLSelectElement).selectedIndex].look);
  const options = choices.map(({ label }, k) => html`<option selected=${k === chosen}>${label}</option>`);
  return html`<label class="scene-settings__item" title=${hint ?? null}>${title}<select class="scene-settings__menu" onchange=${choose}>${options}</select></label>`;
}

/** The rows of the ME on which the scene has a button (PGM and PVW are one). */
function rowButtons(show: Show, me: Me, scene: Scene): HTMLElement[] {
  return ["pvw", ...rowsOf(me).filter(isDskRow)].map((row) => {
    const visible = isVisible(show.state.show.arrangement, me, row, scene);
    const flip = () => setVisible(show, me, { row, scene, visible: !visible });
    return html`<button class=${classes("scene-settings__row", visible && "scene-settings__row--on")} onclick=${flip}>${row === "pvw" ? "PGM / PVW" : rowLabel(row)}</button>`;
  });
}
