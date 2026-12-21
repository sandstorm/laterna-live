import { html as htl, svg as htlSvg } from "htl";
import { Idiomorph } from "idiomorph";

/**
 * An element from HTML with values in it (Observable's Hypertext Literal): `html`<b class=${name}>${text}</b>``.
 * Text is escaped; an attribute that is null or false is left out; `onclick=${f}` sets the handler; an element or a
 * list of them is put in place. Line breaks (with the indentation after them) are left out.
 */
export function html<T extends Element = HTMLElement>(strings: TemplateStringsArray, ...values: unknown[]): T {
  return htl(compact(strings), ...values) as T;
}

/** Several elements (or none), as `html`. */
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

/**
 * `live`'s children become `next`, changing only what differs: an element that stays keeps its focus, its scroll
 * position and a value being typed or dragged; the handlers are the new ones. For views drawn again whole; not for ones
 * that change many times a second.
 */
export function morphChildren(live: Element, next: Node | Node[]): void {
  const roots = Array.isArray(next) ? next : next instanceof DocumentFragment ? [...next.childNodes] : [next];
  const byLabel = takeHandlersOff(roots);
  const callbacks = {
    // an element that stays loses its handlers: those it should have now come with the attribute
    beforeNodeMorphed: (old: Node) => {
      if (old instanceof HTMLElement) for (const name of HANDLERS) old[name] = null;
      return true;
    },
  };
  Idiomorph.morph(live, roots, { morphStyle: "innerHTML", ignoreActiveValue: true, callbacks });
  for (const element of live.querySelectorAll<HTMLElement>(`[${LABEL}]`)) {
    Object.assign(element, byLabel.get(element.getAttribute(LABEL)!));
    element.removeAttribute(LABEL);
  }
}

/** The event handlers views set. */
const HANDLERS = ["onclick", "ondblclick", "onpointerdown", "onpointermove", "onpointerup", "onpointercancel", "onpointerleave", "onchange", "oninput", "onkeydown", "oncontextmenu"] as const;
type Handlers = Partial<Record<(typeof HANDLERS)[number], unknown>>;
/** Carries an element's handlers through a morph: idiomorph copies attributes and clones what it adds, and handlers set as
 *  properties would stay behind. */
const LABEL = "data-handlers";

/** Takes the handlers off `roots` and everything in them, numbered in an attribute. */
function takeHandlersOff(roots: Node[]): Map<string, Handlers> {
  const byLabel = new Map<string, Handlers>();
  for (const root of roots) {
    if (!(root instanceof Element)) continue;
    for (const element of [root, ...root.querySelectorAll("*")]) {
      const handlers = handlersOf(element as HTMLElement);
      if (!Object.keys(handlers).length) continue;
      element.setAttribute(LABEL, String(byLabel.size));
      byLabel.set(String(byLabel.size), handlers);
    }
  }
  return byLabel;
}

function handlersOf(element: HTMLElement): Handlers {
  return Object.fromEntries(HANDLERS.flatMap((name) => (element[name] ? [[name, element[name]]] : [])));
}

const compacted = new WeakMap<TemplateStringsArray, TemplateStringsArray>();

function compact(strings: TemplateStringsArray): TemplateStringsArray {
  const known = compacted.get(strings);
  if (known) return known;
  const raw = strings.raw.map(withoutLineBreaks);
  const made = Object.assign([...raw], { raw }) as unknown as TemplateStringsArray;
  compacted.set(strings, made);
  return made;
}

/** A line break with the indentation after it is left out next to a tag and between two values, so that a template may
 *  span lines without spaces between its elements; elsewhere (between attributes) it is one space. */
function withoutLineBreaks(text: string): string {
  if (/^\s*$/.test(text)) return text.includes("\n") ? "" : text;
  return text.replace(/>\n\s*/g, ">").replace(/\n\s*</g, "<").replace(/\n\s*/g, " ");
}
