import { html } from "../../hosts/dom/dom.ts";
import type { HelpEntry } from "./model/apc-map.ts";

/** A device's help: its drawing, and what its parts do. A part pointed at or tapped in the one is marked in the other too. */
export function devicePage({ drawing, entries, head }: { drawing: SVGElement; entries: readonly HelpEntry[]; head?: Node }): HTMLElement {
  const list = html`<dl class="help-list">${entries.map(({ id, title, text }) => html`<div class="help-list__entry" data-part=${id}>
      <dt class="help-list__title">${title}</dt>
      <dd class="help-list__text">${text}</dd>
    </div>`)}</dl>`;
  const page = html`<div class="help-page">
    <div class="help-page__drawing">${drawing}</div>
    <div class="help-page__text">${head ?? null}${list}</div>
  </div>`;
  page.addEventListener("pointerover", (event) => {
    if (event.pointerType === "mouse") mark(page, partAt(event.target));
  });
  page.addEventListener("pointerleave", () => mark(page, null));
  page.addEventListener("click", (event) => {
    const part = partAt(event.target);
    mark(page, part);
    if (part && drawing.contains(event.target as Node)) list.querySelector(`[data-part="${part}"]`)?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  });
  return page;
}

function partAt(target: EventTarget | null): string | null {
  const part = target instanceof Element ? target.closest("[data-part]")?.getAttribute("data-part") : null;
  return part && part !== "none" ? part : null;
}

/** Marks what belongs to `part` in the drawing and the list. */
function mark(page: HTMLElement, part: string | null): void {
  for (const element of page.querySelectorAll("[data-part]")) {
    const block = element.classList.contains("help-list__entry") ? "help-list__entry" : "device__part";
    element.classList.toggle(`${block}--marked`, element.getAttribute("data-part") === part);
  }
}
