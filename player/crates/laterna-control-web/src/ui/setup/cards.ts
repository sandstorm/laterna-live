// The cards: an output (what it shows, its settings, IDENTIFY, ON / OFF, its brightness) and an ME with its feeds to tap.
import { byId, html, classes, postJson } from "../common.ts";
import type { SetupRoute, RoutingReply, SetupMe } from "../generated/index.ts";
import { feedsOf, feedLabel, parseDeckLink, outputKey, sameRoute, type Feed } from "./model.ts";
import { setup, info, selectOutput, meColor, downOf, refreshDown } from "./state.ts";
import { title, displayName } from "./words.ts";
import { render } from "./board.ts";
import { identify, testingAll } from "./identify.ts";
import { openMeSettings } from "./me.ts";
import { connectors, deckLinkMenus, deckLinkNotes } from "./decklink.ts";
import { brightnessControl } from "./trim.ts";

/** a tap inside the card that is not one on the card (a menu, a slider: tapping the card draws the cards again) */
const notOnTheCard = (ev: Event) => ev.stopPropagation();

/** Draws again after `change` changed the draft. */
export function edit(change: () => void): void {
  change();
  render();
}

/** Tries the failed outputs now, not after the wait; refreshDown shows what came of it. */
async function retryNow(button: HTMLButtonElement): Promise<void> {
  button.disabled = true;
  byId("msg").textContent = "trying…";
  try {
    const answer = await postJson<RoutingReply>("/api/outputs", { retry: true });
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

/** An HDMI output's display menu: the displays no other HDMI output uses. */
function displayMenu(r: SetupRoute, i: number): HTMLElement {
  const displays = info().displays ?? [];
  const free = (k: number) => !setup.draft.some((x) => x !== r && x.window && x.open && x.display === k);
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
export function outputCard(output: SetupRoute, i: number): HTMLElement {
  const [icon, name, sub] = title(output);
  const selected = setup.selected === i;
  const was = setup.applied.find((a) => outputKey(a) === outputKey(output));
  const changed = !was || !sameRoute(was, output);
  const down = downOf(output);
  const spec = output.decklink !== undefined ? parseDeckLink(output.decklink) : null;
  // (without windows there is nothing to open)
  const switchable = !output.window || info().windows;
  const settings = [...(spec ? deckLinkMenus(i, spec) : []), ...(output.window && info().displays?.length ? [displayMenu(output, i)] : [])];

  /** A tap on the card: selected for routing (the next feed tapped), or not any more. */
  function toggleRouting(): void {
    edit(() => selectOutput(selected ? null : i));
  }
  /** Its "route" button: as a tap on the card. */
  function routeButton(ev: Event): void {
    ev.stopPropagation();
    toggleRouting();
  }
  /** ✕ remove: out of the routing. */
  function remove(ev: Event): void {
    ev.stopPropagation();
    edit(() => {
      setup.draft.splice(i, 1);
      selectOutput(null);
    });
  }
  /** ON / OFF: its settings stay. */
  function switchOnOff(ev: Event): void {
    ev.stopPropagation();
    edit(() => {
      setup.draft[i].open = !output.open;
      selectOutput(null);
    });
  }
  /** IDENTIFY held: the output flashes its test image until it is let go. */
  function holdIdentify(ev: PointerEvent): void {
    ev.preventDefault();
    identify(testingAll(), outputKey(output));
  }
  /** "fades with FTB" ticked or not. */
  function setFtb(ev: Event): void {
    edit(() => (setup.draft[i].ftb = (ev.target as HTMLInputElement).checked));
  }
  /** "try now" on an output that is down. */
  function retry(ev: Event): void {
    ev.stopPropagation();
    retryNow(ev.currentTarget as HTMLButtonElement);
  }

  return html`<div class=${classes("out", selected && "sel", !output.open && "off", changed && "changed", down && "down")}
      style=${{ "--mec": meColor(output.me) }} data-i=${i} onclick=${toggleRouting}>
    <div class="row">
      <div class="icon">${icon}</div>
      <div class="title">${name}<small>${sub}</small></div>
      <span class="src"><span class="dot"></span>${output.me} · ${feedLabel(output.feed)}${output.ftb ? "" : " · no FTB"}</span>
      <button class="route" onclick=${routeButton}>${selected ? "tap a feed…" : "route"}</button>
      <button class="id" title="hold: this output flashes a test image with its name, connection, size and frame rate"
        disabled=${!output.open || !!down} onpointerdown=${holdIdentify} onclick=${notOnTheCard} oncontextmenu=${(ev: Event) => ev.preventDefault()}>IDENTIFY</button>
      <button class="rm" onclick=${remove}>✕ remove</button>
      ${switchable
        ? html`<button class=${classes("sw", output.open && "on")} title=${output.open ? "switch it off; its settings stay" : "switch it on"} onclick=${switchOnOff}>${output.open ? "ON" : "OFF"}</button>`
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
      <label><input type="checkbox" checked=${output.ftb} onchange=${setFtb}>fades with FTB</label>
      ${brightnessControl(output, i)}
    </div>
    ${spec ? connectors(spec) : null}
    ${spec ? deckLinkNotes(output, spec) : null}
  </div>`;
}

/** A feed's button on an ME's card: tapped, the selected output shows it. */
function feedButton(me: SetupMe, feed: Feed): HTMLElement {
  const used = setup.draft.some((r) => r.open && r.me === me.name && r.feed === feed.id);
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
    <div class="feeds">${feedsOf(me.dsks ?? 2).map((feed) => feedButton(me, feed))}</div>
  </div>`;
}
