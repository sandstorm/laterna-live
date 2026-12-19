// What Operate and Setup both use: elements and JSON over HTTP.

export const $ = (id) => document.getElementById(id);

export function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

/** a button that calls `onclick` */
export const button = (text, cls, onclick) => { const b = el("button", cls, text); b.onclick = onclick; return b; };
/** a dialog's row of buttons */
export const buttons = (...b) => { const d = el("div", "btns"); d.append(...b); return d; };

/** POST `body` as JSON; the response as it comes */
export const post = (url, body) => fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });

/** GET past the browser's cache, as JSON */
export const getJson = (url) => fetch(url, { cache: "no-store" }).then((r) => r.json());
