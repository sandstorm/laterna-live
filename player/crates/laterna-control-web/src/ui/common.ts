// What Operate and Setup both use: elements and JSON over HTTP.

export const $ = <T extends HTMLElement = HTMLElement>(id: string): T => document.getElementById(id) as T;

export function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

/** a button that calls `onclick` */
export const button = (text: string, cls: string, onclick: (ev: MouseEvent) => void): HTMLButtonElement => {
  const b = el("button", cls, text);
  b.onclick = onclick;
  return b;
};
/** a dialog's row of buttons */
export const buttons = (...b: HTMLElement[]): HTMLDivElement => {
  const d = el("div", "btns");
  d.append(...b);
  return d;
};

/** POST `body` as JSON; the response as it comes */
export const post = (url: string, body: unknown): Promise<Response> =>
  fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

/** GET past the browser's cache, as JSON */
export const getJson = <T>(url: string): Promise<T> => fetch(url, { cache: "no-store" }).then((r) => r.json() as Promise<T>);
