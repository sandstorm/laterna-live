// What Operate and Setup both use: templates for elements, morphing a view into the page, JSON over HTTP.
import { html as htl, svg as htlSvg } from "htl";
import { Idiomorph } from "idiomorph";

/** The page's element with this id (the pages' HTML has them all). */
export function byId<T extends HTMLElement = HTMLElement>(id: string): T {
  const element = document.getElementById(id);
  if (!element) throw new Error(`the page has no #${id}`);
  return element as T;
}

/** A line break with the indentation after it: left out next to a tag and between two values, so that a template may
 *  span lines without spaces between its elements; elsewhere (between attributes) one space. */
function withoutLineBreak(s: string): string {
  if (/^\s*$/.test(s)) return s.includes("\n") ? "" : s;
  return s
    .replace(/>\n\s*/g, ">")
    .replace(/\n\s*</g, "<")
    .replace(/\n\s*/g, " ");
}
const compactedStrings = new WeakMap<TemplateStringsArray, TemplateStringsArray>();
function compact(strings: TemplateStringsArray): TemplateStringsArray {
  let compacted = compactedStrings.get(strings);
  if (!compacted) {
    const raw = strings.raw.map(withoutLineBreak);
    compacted = Object.assign([...raw], { raw }) as unknown as TemplateStringsArray;
    compactedStrings.set(strings, compacted);
  }
  return compacted;
}

/**
 * An element from HTML with values in it (Observable's Hypertext Literal): `html`<b class=${cls}>${text}</b>``.
 * Text is escaped; an attribute that is null or false is left out; `onclick=${f}` sets the handler; an element or a
 * list of them is put in place. Line breaks (with the indentation after them) are left out.
 */
export function html<T extends Element = HTMLElement>(strings: TemplateStringsArray, ...values: unknown[]): T {
  return htl(compact(strings), ...values) as T;
}

/** Several elements (or none) from HTML, as `html`. */
export function fragment(strings: TemplateStringsArray, ...values: unknown[]): DocumentFragment {
  return htl.fragment(compact(strings), ...values);
}

/** An SVG element, as `html`. */
export function svg<T extends SVGElement = SVGElement>(strings: TemplateStringsArray, ...values: unknown[]): T {
  return htlSvg(compact(strings), ...values) as T;
}

/** A class attribute of the names that are given (the others false, null or undefined). */
export function classes(...names: (string | false | null | undefined)[]): string {
  return names.filter(Boolean).join(" ");
}

/** the event handlers views set */
const HANDLERS = ["onclick", "onpointerdown", "onpointerup", "onpointercancel", "onpointerleave", "onchange", "oninput", "onkeydown", "oncontextmenu"] as const;
type Handlers = Partial<Record<(typeof HANDLERS)[number], unknown>>;
/** the attribute that carries an element's handlers through a morph (idiomorph copies attributes, and clones the
 *  elements it adds: handlers set as properties would stay behind) */
const HANDLERS_ATTRIBUTE = "data-handlers";

/** Takes the handlers off `roots` and everything in them, numbered in an attribute. */
function labelHandlers(roots: Node[]): Map<string, Handlers> {
  const byLabel = new Map<string, Handlers>();
  const label = (element: HTMLElement) => {
    const handlers: Handlers = {};
    for (const name of HANDLERS) if (element[name]) handlers[name] = element[name];
    if (Object.keys(handlers).length === 0) return;
    const n = String(byLabel.size);
    byLabel.set(n, handlers);
    element.setAttribute(HANDLERS_ATTRIBUTE, n);
  };
  for (const root of roots) {
    if (root instanceof HTMLElement) label(root);
    if (root instanceof Element || root instanceof DocumentFragment) root.querySelectorAll<HTMLElement>("*").forEach(label);
  }
  return byLabel;
}

/**
 * `live`'s children become `next` (elements, or a fragment), changing only what differs: an element that stays keeps
 * its focus, an open menu, its scroll position and a value being typed or dragged; the handlers are the new ones. For
 * views drawn again whole from the state; not for ones that change many times a second.
 */
export function morphChildren(live: Element, next: Node | Node[]): void {
  const roots = Array.isArray(next) ? next : next instanceof DocumentFragment ? [...next.childNodes] : [next];
  const byLabel = labelHandlers(roots);
  Idiomorph.morph(live, roots, {
    morphStyle: "innerHTML",
    ignoreActiveValue: true,
    callbacks: {
      // an element that stays loses its handlers: those it should have now come with the attribute
      beforeNodeMorphed: (old) => {
        if (old instanceof HTMLElement) for (const name of HANDLERS) old[name] = null;
        return true;
      },
    },
  });
  for (const element of live.querySelectorAll<HTMLElement>(`[${HANDLERS_ATTRIBUTE}]`)) {
    Object.assign(element, byLabel.get(element.getAttribute(HANDLERS_ATTRIBUTE)!));
    element.removeAttribute(HANDLERS_ATTRIBUTE);
  }
}

/** POST `body` as JSON; the response as it comes. */
export function post(url: string, body: unknown): Promise<Response> {
  return fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
}

/** POST `body` as JSON; the answer as JSON. */
export async function postJson<T>(url: string, body: unknown): Promise<T> {
  const response = await post(url, body);
  return (await response.json()) as T;
}

/** GET past the browser's cache, as JSON. */
export async function getJson<T>(url: string): Promise<T> {
  const response = await fetch(url, { cache: "no-store" });
  return (await response.json()) as T;
}

/** A value as JSON with every object's keys sorted: two values that differ only in the order of keys give the same text. */
export function sortedJson(value: unknown): string {
  const sorted = (v: unknown): unknown => {
    if (!v || typeof v !== "object") return v;
    if (Array.isArray(v)) return v.map(sorted);
    return Object.fromEntries(Object.keys(v).sort().map((k) => [k, sorted((v as Record<string, unknown>)[k])]));
  };
  return JSON.stringify(sorted(value));
}
