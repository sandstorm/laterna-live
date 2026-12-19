// The cards: an output (what it shows, its settings, IDENTIFY, ON / OFF, its brightness) and an ME with its feeds to tap.
import { byId, html, classes, postJson } from "../common.ts";
import type { Device, Route, RoutingAnswer, SetupMe } from "../types.ts";
import { SIGNALS, feedsOf, feedLabel, parseDeckLink, deckLinkSpec, outputKey, sameRoute, copyRoutes, modeFps, type DeckLinkSpec, type Feed } from "./model.ts";
import { setup, info, selectOutput, title, meColor, displayName, downOf, ownFps, refreshDown } from "./state.ts";
import { render } from "./board.ts";
import { identify, testingAll } from "./identify.ts";
import { openMeSettings } from "./me.ts";
import { openWizard } from "./wizard.ts";

/** a tap inside the card that is not one on the card (a menu, a slider: tapping the card draws the cards again) */
const notOnTheCard = (ev: Event) => ev.stopPropagation();

/** Draws again after `change` changed the draft. */
function edit(change: () => void): void {
  change();
  render();
}

/** Tries the failed outputs now, not after the wait; refreshDown shows what came of it. */
async function retryNow(button: HTMLButtonElement): Promise<void> {
  button.disabled = true;
  byId("msg").textContent = "trying…";
  try {
    const answer = await postJson<RoutingAnswer>("/api/outputs", { retry: true });
    if (!answer.ok) byId("msg").textContent = "not tried: " + answer.error;
    setTimeout(() => {
      button.disabled = false;
      refreshDown();
    }, 1500);
  } catch {
    button.disabled = false;
    byId("msg").textContent = "switcher not reachable";
  }
}

/** The connectors of a DeckLink output and what each carries. */
function connectors(spec: DeckLinkSpec): HTMLElement {
  switch (spec.signal) {
    case "fillkey":
      return html`<div class="conn"><span class="fill">SDI A: FILL</span><span class="key">SDI B: KEY</span></div>`;
    case "key":
      return html`<div class="conn"><span class="key">SDI: KEY (alpha)</span></div>`;
    case "internal":
      return html`<div class="conn"><span class="fill">SDI: KEYED OVER INPUT</span></div>`;
    default:
      return html`<div class="conn"><span class="fill">SDI: FILL</span></div>`;
  }
}

/** What may be wrong with a DeckLink output's settings: the key signal of a feed without alpha, a mode that is not
 *  the ME's frame rate or size. */
function deckLinkNotes(r: Route, spec: DeckLinkSpec): HTMLElement[] {
  const notes: HTMLElement[] = [];
  const keySignal = spec.signal === "fillkey" || spec.signal === "key" || spec.signal === "internal";
  if (keySignal && (r.feed === "program" || r.feed === "clean")) {
    notes.push(html`<div class="note">a key signal carries the feed's alpha: with program / clean that is solid where the background is</div>`);
  }
  if (spec.signal === "fill" && (/^key\d+$/.test(r.feed) || r.feed === "keys")) {
    notes.push(html`<div class="note">a key feed as fill only: the keys show on black (use Fill + Key for a keyer)</div>`);
  }
  const rate = modeFps(spec.mode);
  const showRate = ownFps(r.me) ?? setup.fps.draft;
  if (rate !== null && rate !== showRate) notes.push(html`<div class="note">runs at ${rate} fps, and ${r.me} with it; the show is at ${showRate}</div>`);
  const me = info().mes.find((m) => m.name === r.me);
  if (me && !spec.mode.startsWith(String(me.size[1]))) {
    notes.push(html`<div class="err">the mode may not fit: ${r.me} is ${me.size[0]}×${me.size[1]}</div>`);
  }
  return notes;
}

/** A DeckLink output's mode and signal menus. */
function deckLinkMenus(i: number, spec: DeckLinkSpec): HTMLElement[] {
  const device = info().devices.find((d) => d.id === spec.dev);
  const modes = device?.modes?.length ? device.modes : [spec.mode];
  const setMode = (ev: Event) => edit(() => (setup.draft[i].decklink = deckLinkSpec({ ...spec, mode: (ev.target as HTMLSelectElement).value })));
  const setSignal = (ev: Event) => edit(() => (setup.draft[i].decklink = deckLinkSpec({ ...spec, signal: (ev.target as HTMLSelectElement).value })));
  return [
    html`<select onchange=${setMode}>${modes.map((m) => html`<option value=${m} selected=${m === spec.mode}>${m}</option>`)}</select>`,
    html`<select onchange=${setSignal}>
      ${Object.entries(SIGNALS).map(([signal, label]) => html`<option value=${signal} selected=${signal === spec.signal}>${label}</option>`)}
    </select>`,
  ];
}

/** An HDMI output's display menu: the displays no other HDMI output uses. */
function displayMenu(r: Route, i: number): HTMLElement {
  const displays = info().displays ?? [];
  const free = (k: number) => !setup.draft.some((x) => x !== r && x.window && x.on && x.display === k);
  const unknown = r.display === null || r.display === undefined || !displays[r.display];
  const setDisplay = (ev: Event) => {
    const value = (ev.target as HTMLSelectElement).value;
    edit(() => {
      if (value !== "") setup.draft[i].display = Number(value);
    });
  };
  return html`<select onchange=${setDisplay}>
    ${unknown ? html`<option value="" selected>${displayName(r.display)}</option>` : null}
    ${displays.map((name, k) => (free(k) ? html`<option value=${k} selected=${r.display === k}>${name}</option>` : null))}
  </select>`;
}

/** An output's card: what it shows, IDENTIFY, remove, ON / OFF, whether it is down, its settings and brightness.
 *  A tap on it selects it for routing (the next feed tapped). Reads the draft and what is applied. */
export function outputCard(r: Route, i: number): HTMLElement {
  const [icon, name, sub] = title(r);
  const selected = setup.selected === i;
  const was = setup.applied.find((a) => outputKey(a) === outputKey(r));
  const changed = !was || !sameRoute(was, r);
  const down = downOf(r);
  const spec = r.decklink !== undefined ? parseDeckLink(r.decklink) : null;
  // (without windows there is nothing to open)
  const switchable = !r.window || info().windows;
  const settings = [...(spec ? deckLinkMenus(i, spec) : []), ...(r.window && info().displays?.length ? [displayMenu(r, i)] : [])];

  const toggleRouting = (ev: Event) => {
    ev.stopPropagation();
    edit(() => selectOutput(selected ? null : i));
  };
  const remove = (ev: Event) => {
    ev.stopPropagation();
    edit(() => {
      setup.draft.splice(i, 1);
      selectOutput(null);
    });
  };
  const switchOnOff = (ev: Event) => {
    ev.stopPropagation();
    edit(() => {
      setup.draft[i].on = !r.on;
      selectOutput(null);
    });
  };
  const holdIdentify = (ev: PointerEvent) => {
    ev.preventDefault();
    identify(testingAll(), outputKey(r));
  };
  const setFtb = (ev: Event) => edit(() => (setup.draft[i].ftb = (ev.target as HTMLInputElement).checked));
  const retry = (ev: Event) => {
    ev.stopPropagation();
    retryNow(ev.currentTarget as HTMLButtonElement);
  };

  const card = html`<div class=${classes("out", selected && "sel", !r.on && "off", changed && "changed", down && "down")}
      style=${{ "--mec": meColor(r.me) }} data-i=${i} onclick=${() => edit(() => selectOutput(selected ? null : i))}>
    <div class="row">
      <div class="icon">${icon}</div>
      <div class="title">${name}<small>${sub}</small></div>
      <span class="src"><span class="dot"></span>${r.me} · ${feedLabel(r.feed)}${r.ftb ? "" : " · no FTB"}</span>
      <button class="route" onclick=${toggleRouting}>${selected ? "tap a feed…" : "route"}</button>
      <button class="id" title="hold: this output flashes a test image with its name, connection, size and frame rate"
        disabled=${!r.on || !!down} onpointerdown=${holdIdentify} onclick=${notOnTheCard} oncontextmenu=${(ev: Event) => ev.preventDefault()}>IDENTIFY</button>
      <button class="rm" onclick=${remove}>✕ remove</button>
      ${switchable
        ? html`<button class=${classes("sw", r.on && "on")} title=${r.on ? "switch it off; its settings stay" : "switch it on"} onclick=${switchOnOff}>${r.on ? "ON" : "OFF"}</button>`
        : null}
    </div>
    ${down
      ? html`<div class="downbox">
          <span>OUTPUT DOWN: ${down} · tried again every few seconds</span>
          <button title="an ME's DeckLink outputs restart together: black for about a second" onclick=${retry}>try now</button>
        </div>`
      : null}
    ${settings.length ? html`<div class="ctl" onclick=${notOnTheCard}>${settings}</div>` : null}
    <div class="ctl both" onclick=${notOnTheCard}>
      <label><input type="checkbox" checked=${r.ftb} onchange=${setFtb}>fades with FTB</label>
      ${brightnessControl(r, i)}
    </div>
    ${spec ? connectors(spec) : null}
    ${spec ? deckLinkNotes(r, spec) : null}
  </div>`;
  return card;
}

/** A feed's button on an ME's card: tapped, the selected output shows it. */
function feedButton(me: SetupMe, feed: Feed): HTMLElement {
  const used = setup.draft.some((r) => r.on && r.me === me.name && r.feed === feed.id);
  const routeHere = () => {
    if (setup.selected === null) {
      byId("msg").textContent = "first tap an output (or its “route” button), then the feed";
      return;
    }
    const r = setup.draft[setup.selected];
    const hasWindowAlready = setup.draft.some((x) => x.window && x.me === me.name);
    if (r.window && r.me !== me.name && hasWindowAlready) {
      byId("msg").textContent = `${me.name} has an HDMI output already (one per ME)`;
      return;
    }
    edit(() => {
      r.me = me.name;
      r.feed = feed.id;
      selectOutput(null);
    });
  };
  return html`<button class=${classes("feed", used && "used", setup.selected !== null && "target")} data-me=${me.name} data-feed=${feed.id} onclick=${routeHere}>
    <div><b>${feed.label}</b><br><small>${feed.desc}</small></div>
    <div class=${classes("pic", !feed.pic.includes("bg") && "checker")}>${feed.pic.map((layer) => html`<i class=${layer}></i>`)}</div>
  </button>`;
}

/** An ME's card: its name and size, its settings, its feeds to tap. */
export function meCard(me: SetupMe): HTMLElement {
  return html`<div class="me" style=${{ "--mec": meColor(me.name) }}>
    <div class="head">
      <div><span class="name">${me.name}</span><span class="meta">${me.size[0]}×${me.size[1]}</span></div>
      ${info().show ? html`<button onclick=${() => openMeSettings(me)}>settings</button>` : null}
    </div>
    <div class="feeds">${feedsOf(me.keys ?? 2).map((feed) => feedButton(me, feed))}</div>
  </div>`;
}

/** A new output's routing: on, the program of `me`, fading with FTB. */
function newOutput(sink: Partial<Route>, me: string): void {
  edit(() => {
    setup.draft.push({ ...sink, me, feed: "program", ftb: true, on: true } as Route);
    selectOutput(setup.draft.length - 1);
  });
}

/** A Syphon name no other output has. */
function freeSyphonName(): string {
  let name = "Laterna";
  for (let k = 2; setup.draft.some((r) => r.syphon === name); k++) name = `Laterna ${k}`;
  return name;
}

/** The buttons for a new output: each DeckLink device not used yet, an HDMI output per free display (for an ME
 *  without one), Syphon, the DeckLink wizard. */
export function addButtons(): HTMLElement[] {
  const firstMe = info().mes[0]?.name;
  const usedDevices = new Set(setup.draft.filter((r) => r.decklink !== undefined).map((r) => parseDeckLink(r.decklink!).dev));
  const addDeckLink = (d: Device) => {
    const mode = d.modes.find((m) => m === "1080p50") ?? d.modes[0] ?? "1080p50";
    newOutput({ decklink: `${d.id}:${mode}:fill` }, firstMe);
  };
  const buttons = info()
    .devices.filter((d) => !usedDevices.has(d.id))
    .map((d) => html`<button onclick=${() => addDeckLink(d)}>+ DeckLink ${d.id}: ${d.name}</button>`);
  // one HDMI output per ME, on a display no other one uses
  const meWithoutWindow = info().mes.find((m) => !setup.draft.some((r) => r.window && r.me === m.name))?.name;
  if (info().windows && meWithoutWindow !== undefined) {
    (info().displays ?? []).forEach((name, k) => {
      if (setup.draft.some((r) => r.window && r.on && r.display === k)) return;
      buttons.push(html`<button onclick=${() => newOutput({ window: true, display: k }, meWithoutWindow)}>+ HDMI: ${name}</button>`);
    });
  }
  if (info().syphon) buttons.push(html`<button onclick=${() => newOutput({ syphon: freeSyphonName() }, firstMe)}>+ Syphon</button>`);
  if (info().setup) {
    buttons.push(html`<button title="step by step: which connector is which, format, fill + key" onclick=${openWizard}>DeckLink setup…</button>`);
  }
  if (!info().devices.length) buttons.push(html`<span class="note">no DeckLink devices found (driver installed? card connected?)</span>`);
  return buttons;
}

// The output's brightness (trim, after the ME's): in effect at once, while dragging too (no apply needed), at most
// every 150 ms.
/** the output whose brightness is being dragged (its key): the drag is one step to undo */
let trimDragged: string | null = null;
let trimSentAt = 0;
let trimTimer: ReturnType<typeof setTimeout> | undefined;

/** Sends the routing in effect with this trim (other edits stay a draft). */
async function sendTrim(): Promise<void> {
  trimSentAt = Date.now();
  try {
    const answer = await postJson<RoutingAnswer>("/api/outputs", { routes: setup.applied.map((a) => ({ ...a })), trim: true });
    byId("msg").textContent = answer.ok ? "" : "brightness not applied: " + answer.error;
  } catch {
    byId("msg").textContent = "switcher not reachable";
  }
}

/** A new brightness of output `i` while it is dragged. */
function setTrim(r: Route, i: number, trim: number): void {
  if (trimDragged !== outputKey(r)) {
    trimDragged = outputKey(r);
    setup.undo.push({ routes: copyRoutes(setup.applied), what: `${title(r)[1]}: brightness` });
    byId<HTMLButtonElement>("undo").disabled = false;
  }
  setup.draft[i].trim = trim;
  const applied = setup.applied.find((x) => outputKey(x) === outputKey(r));
  if (applied) applied.trim = trim;
  clearTimeout(trimTimer);
  const wait = 150 - (Date.now() - trimSentAt);
  if (wait <= 0) sendTrim();
  else trimTimer = setTimeout(sendTrim, wait);
}

/** An output's brightness slider. (Its handlers find the label through the event: a morph keeps the element that is
 *  in the page, not this one.) */
function brightnessControl(r: Route, i: number): HTMLElement {
  const trim = r.trim ?? 1;
  const shown = (t: number) => `${Math.round(t * 100)}%`;
  const drag = (ev: Event) => {
    const range = ev.currentTarget as HTMLInputElement;
    const t = Number(range.value);
    range.nextElementSibling!.textContent = shown(t);
    range.parentElement!.classList.toggle("low", t < 0.995);
    setTrim(r, i, t);
  };
  const release = () => {
    clearTimeout(trimTimer);
    trimDragged = null;
    sendTrim();
  };
  return html`<label class=${classes("trim", trim < 0.995 && "low")}>brightness<input type="range" min="0" max="1" step="0.01"
    value=${trim} oninput=${drag} onchange=${release}><b>${shown(trim)}</b></label>`;
}
