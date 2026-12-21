import type { Device, Outputs } from "../../../generated/index.ts";
import { html } from "../../../hosts/dom/dom.ts";
import { parseDeckLink } from "../model/outputs/decklink.ts";
import { displayName, sourceName } from "../model/outputs/names.ts";
import type { Source } from "../model/outputs/output.ts";
import { freeDisplays, freeSyphonName, sourceOfNewWindow, type Plan } from "../model/plan/plan.ts";
import type { RoutingModel } from "../model/routing-model.ts";
import type { BoardContext } from "./board.ts";

/** The mode a new output gets, if the card has it. */
const USUAL_MODE = "1080p50";

/** The buttons for a new output: a window, or one that fills a free display, each DeckLink device not used yet, Syphon, the wizard. */
export function addButtons({ model, openWizard }: BoardContext, info: Outputs): HTMLElement[] {
  const buttons = [...deckLinkButtons(model, info), ...windowButtons(model, info)];
  const program = firstProgram(model.draft);
  if (info.syphon) buttons.push(addButton("+ Syphon", null, () => model.add({ syphon: freeSyphonName([model.applied, model.draft]) }, program)));
  if (info.setup) buttons.push(addButton("DeckLink setup…", "step by step: which connector is which, format, fill + key", openWizard));
  if (!info.devices.length) buttons.push(html`<span class="board__note">no DeckLink devices found (driver installed? card connected?)</span>`);
  return buttons;
}

function deckLinkButtons(model: RoutingModel, info: Outputs): HTMLElement[] {
  const used = model.draft.routes.flatMap(({ decklink }) => (decklink === undefined ? [] : [parseDeckLink(decklink).device]));
  const mode = ({ modes }: Device) => modes.find((each) => each === USUAL_MODE) ?? modes[0] ?? USUAL_MODE;
  return info.devices
    .filter(({ id }) => !used.includes(id))
    .map((device) => addButton(`+ DeckLink ${device.id}: ${device.name}`, null, () => model.add({ decklink: `${device.id}:${mode(device)}:fill` }, firstProgram(model.draft))));
}

/** A new window on the main display, and one that fills each display no other does. */
function windowButtons(model: RoutingModel, info: Outputs): HTMLElement[] {
  if (info.windowMode === "headless") return [];
  const source = sourceOfNewWindow(model.draft);
  const hint = `shows ${sourceName(source)} (another feed: route it)`;
  const windowed = { fullScreen: false, keepAfloat: !!source.multiview };
  const fill = (display: number) => addButton(`+ Full screen: ${displayName(display, info)}`, hint, () => model.addWindow({ display, fullScreen: true, keepAfloat: false }, source));
  return [addButton("+ Window", hint, () => model.addWindow(windowed, source)), ...freeDisplays([model.applied, model.draft], info).map(fill)];
}

function firstProgram({ mes }: Plan): Source {
  return { me: mes[0]?.name ?? "", feed: "program" };
}

function addButton(label: string, hint: string | null, add: () => void): HTMLElement {
  return html`<button class="board__add-button" title=${hint} onclick=${add}>${label}</button>`;
}
