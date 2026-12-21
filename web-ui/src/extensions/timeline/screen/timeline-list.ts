import { nameOf } from "../../../core/scenes/scenes.ts";
import { classes, html, morphChildren } from "../../../hosts/dom/dom.ts";
import type { AppWindow } from "../../../hosts/window/window.ts";
import { BuiltFrom } from "../built-from.ts";
import type { Editor } from "../editor/editor.ts";
import "./timeline-list.css";

/** How long the show has to make a new timeline (ms). */
const MADE_WITHIN_MS = 3000;

/** A new timeline: the name of its folder, and the group that is in. */
interface NewTimeline {
  readonly group: string;
  readonly name: string;
}

/** The show's timelines as tabs, and the button for a new one. */
export class TimelineList {
  readonly element = html`<div class="timeline-list"></div>`;
  readonly #editor: Editor;
  readonly #window: AppWindow;
  readonly #from = new BuiltFrom();
  /** Just made here: opened once the show has it. */
  #awaited: NewTimeline | null = null;

  constructor(editor: Editor, window: AppWindow) {
    this.#editor = editor;
    this.#window = window;
  }

  /** Opens the one that was open last on this device, else the first there is; one just made here at once. */
  choose(): void {
    const { show, view } = this.#editor;
    const { timelines } = show.state;
    const made = this.#madeScene();
    if (made) {
      this.#awaited = null;
      view.open(made, true);
    } else if (!timelines.some(({ scene }) => scene === view.now.scene)) view.open(timelines[0]?.scene ?? null, false);
  }

  draw(): void {
    const { show, view } = this.#editor;
    const { timelines } = show.state;
    if (!this.#from.isOutdated(view.now.scene, JSON.stringify(timelines.map(({ scene, onAir }) => [scene, onAir, nameOf(show.state, scene)])))) return;
    const tabs = timelines.map(({ scene, onAir }) => {
      const look = classes("timeline-list__tab", scene === view.now.scene && "timeline-list__tab--open", onAir && "timeline-list__tab--live");
      return html`<button class=${look} onclick=${() => view.open(scene, true)}>${nameOf(show.state, scene)}</button>`;
    });
    const create = html`<button class="timeline-list__new opens" onclick=${(event: Event) => this.#openPanel(event.currentTarget as HTMLElement)}>New timeline</button>`;
    const explanation = html`<p class="timeline-list__explanation">A timeline plays scenes at set times, on one ME or on several together. It is a scene itself: cue and take it like any other.</p>`;
    morphChildren(this.element, [...tabs, create, ...(tabs.length ? [] : [explanation])]);
  }

  /** The scene of the timeline just made, once the show has it. */
  #madeScene(): string | undefined {
    const awaited = this.#awaited;
    if (!awaited) return undefined;
    const { show, timelines } = this.#editor.show.state;
    const made = show.scenes.find(({ kind, name, group }) => kind === "timeline" && name === awaited.name && show.groups[group]?.name === awaited.group);
    return timelines.find(({ scene }) => scene === made?.id)?.scene;
  }

  /** The panel for a new one: its name, and its group (first the one of the timeline that is open). */
  #openPanel(anchor: HTMLElement): void {
    const { groups, scenes } = this.#editor.show.state.show;
    const usual = scenes.find(({ id }) => id === this.#editor.view.now.scene)?.group ?? 0;
    const create = () => {
      if (!name.value.trim()) return name.focus();
      this.#window.closeFlyout();
      this.#create({ group: group.value, name: name.value.trim() });
    };
    const createOnEnter = (event: KeyboardEvent) => {
      if (event.key === "Enter") create();
    };
    const name = html<HTMLInputElement>`<input class="field name-field new-timeline__name" type="text" maxlength="60" placeholder="name" enterkeyhint="done" onkeydown=${createOnEnter}>`;
    const group = html<HTMLSelectElement>`<select class="new-timeline__groups">${groups.map((each, k) => html`<option value=${each.name} selected=${k === usual}>${each.name}</option>`)}</select>`;
    const panel = html`<div><h4>New timeline</h4><div class="new-timeline">
      ${name}<label class="new-timeline__group">in the group ${group}</label><button class="new-timeline__create" onclick=${create}>Create</button>
    </div></div>`;
    if (this.#window.openFlyout(anchor, panel)) name.focus();
  }

  #create(wanted: NewTimeline): void {
    const { show } = this.#editor;
    this.#awaited = wanted;
    show.send({ do: "newTimeline", ...wanted });
    setTimeout(() => {
      if (this.#awaited !== wanted) return;
      this.#awaited = null;
      // (the show says why in its log)
      this.#window.showMessage(show.state.log.findLast((line) => line.includes("new timeline")) ?? `${wanted.name}: not made`);
    }, MADE_WITHIN_MS);
  }
}
