import type { Me, OnPreview, OnProgram, UiState } from "../../generated/index.ts";
import { nameOf } from "../../core/scenes/scenes.ts";
import { percent } from "../../core/values/values.ts";
import { classes, html } from "../../hosts/dom/dom.ts";
import "./me-card.css";

export interface MeCardOptions {
  readonly isActive: boolean;
  choose(): void;
  /** Shows how it played in the last minute. */
  showHealth(): void;
}

/** An ME: its name, PGM and PVW (a tap makes it the active one), and how it plays. */
export function meCard(state: UiState, me: Me, options: MeCardOptions): HTMLElement {
  const mixing = me.transitionPosition;
  return html`<div class=${classes("me-card", options.isActive && "me-card--active")}>
    <button class="me-card__choose" onclick=${options.choose}>
      <span class="me-card__name">${me.name}</span>
      ${onBus(state, "program", mixing == null ? "PGM" : percent(mixing).replace(" ", ""), me.program)}
      ${onBus(state, mixing == null ? "preview" : "program", "PVW", me.preview)}
      ${me.dsks.map((dsk, n) => (dsk.level > 0 ? tag("program", `DSK ${n + 1}`) : null))}
      ${me.automix ? tag("runs", "AUTOMIX") : null}
      ${me.loading.length ? tag("loads", "loading") : null}
    </button>
    ${healthButton(me, options.showHealth)}
  </div>`;
}

type TagLook = "program" | "preview" | "runs" | "loads";

function tag(look: TagLook, text: string): HTMLElement {
  return html`<span class=${`me-card__tag me-card__tag--${look}`}>${text}</span>`;
}

/** What is on a bus: "PGM" and the scene's name. */
function onBus(state: UiState, look: TagLook, label: string, bus: OnProgram | OnPreview | null): HTMLElement {
  return html`<span class="me-card__bus">${tag(look, label)}${` ${bus ? nameOf(state, bus.scene) : "black"}`}</span>`;
}

/** Dropped frames and load; always the same width. */
function healthButton({ health }: Me, open: () => void): HTMLElement {
  const load = health.headroom == null ? "–" : percent(1 - health.headroom);
  const look = !health.smooth ? "me-card__health--bad" : health.dropped > 0 && "me-card__health--dropped";
  return html`<button class=${classes("me-card__health", look)} title="dropped frames in the last minute (red: it stutters now) · load. Tap: the last minute" onclick=${open}>
    <b class="me-card__drops">${health.dropped} dropped</b>${` · ${load}`}
  </button>`;
}
