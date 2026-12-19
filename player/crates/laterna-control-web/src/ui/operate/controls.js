// A scene's controls in the SEL strip: a fader, a hue fader, a switch, a choice, a point pad, images, text or an event.
import { $, el } from "../common.js";
import { state, message } from "./link.js";
import { followButton } from "./follow.js";
import { fader, numberInput, toHex, fromHex, fmt, percent } from "./widgets.js";

// the control being dragged or typed in: state updates leave it alone
export let editing = null;
export function stopEditing() {
  editing = null;
}

// values sent at most once a frame per control
const pendingParams = new Map();
let paramFrame = 0;
function setParam(id, name, value) {
  sendSoon(id + "\n" + name, { param: { id, name, value } });
}
function sendSoon(key, m) {
  pendingParams.set(key, m);
  if (!paramFrame) paramFrame = requestAnimationFrame(() => {
    paramFrame = 0;
    for (const m of pendingParams.values()) message(m);
    pendingParams.clear();
  });
}

/** every patch's first control: how strongly the beat and the sound move it */
export const AUDIO = "@audio";
const ranged = (p) => p.kind === "float" && p.min != null && p.max != null && p.max > p.min;
/** it has a vertical fader, on the page and on the APC */
export const hasFader = (p) => ranged(p) || p.kind === "color";

/** a point's range: its own, else 0..1, or 0..the ME's size for one in pixels (an ISF point2D without MIN / MAX) */
function pointRange(p) {
  if (Array.isArray(p.min) && Array.isArray(p.max) && p.max[0] > p.min[0] && p.max[1] > p.min[1]) return { min: p.min, max: p.max };
  const big = (p.default ?? []).some((v) => Math.abs(v) > 1);
  const size = state?.mes?.[state.active]?.size ?? [1920, 1080];
  return { min: [0, 0], max: big ? size : [1, 1] };
}

/** whether patch `id` is on air on any ME: on PGM (or mixing into it) or in a key that is on */
function onAir(id) {
  return (state?.mes ?? []).some((b) => b.pgm?.name === id || (b.mix != null && b.pvw?.name === id) || (b.keys ?? []).some((k) => k.src === id && k.level > 0));
}

/** one control; .sync(value, hue) shows a value from the show (a colour: with where its fader is) */
export function control(e, p) {
  const box = el("div", "ctrl");
  const head = el("div", "cl");
  const val = el("span");
  head.append(el("b", "", p.label), val);
  box.append(head);
  const send = (v) => setParam(e.id, p.name, v);
  const hold = (inp) => {
    inp.addEventListener("pointerdown", () => { editing = p.name; });
    inp.addEventListener("focus", () => { editing = p.name; });
    const done = () => { if (editing === p.name) editing = null; };
    inp.addEventListener("pointerup", done);
    inp.addEventListener("pointercancel", done);
    inp.addEventListener("blur", done);
  };
  let sync = () => {};
  switch (p.kind) {
    case "float": {
      const follows = !!e.anims?.[p.name];
      val.className = "v";
      if (ranged(p)) {
        const f = fader(p.min, p.max, p.default, (v) => { show(v); send(v); }, (on) => { editing = on ? p.name : null; });
        f.classList.toggle("off", follows);
        box.className = "ctrl vert" + (follows ? " follows" : "");
        const name = el("b", "", p.label);
        name.title = p.label;
        // over the fader as on the APC, red while it follows: what and how in the flyout
        const audio = p.name === AUDIO, beat = audio ? el("span", "nobeat", "intensity") : followButton(e, p);
        if (!audio) {
          beat.className = "fb beatb" + (follows ? " on" : "");
          if (!follows) beat.textContent = "♩ beat";
        }
        const show = (v) => { val.textContent = audio ? percent(v) : fmt(v); };
        box.replaceChildren(name, val, beat, f, el("span", "fn"));
        sync = (v) => { if (typeof v === "number") { f.show(v); show(v); } };
        break;
      }
      head.append(followButton(e, p));
      box.classList.toggle("follows", follows);
      const inp = numberInput(p.min, p.max, p.default, (v) => { val.textContent = fmt(v); send(v); });
      hold(inp);
      inp.disabled = follows;
      box.append(inp);
      sync = (v) => { if (typeof v === "number") { inp.value = v; val.textContent = fmt(v); } };
      break;
    }
    case "bool": {
      const bt = el("button", "toggle");
      bt.onclick = () => { const on = !bt.classList.contains("on"); sync(on); send(on); };
      box.append(bt);
      sync = (v) => { bt.classList.toggle("on", !!v); bt.textContent = v ? "on" : "off"; };
      break;
    }
    case "choice": {
      const seg = el("div", "mseg");
      const bts = p.values.map((v, k) => {
        const bt = el("button", "", p.labels[k] ?? String(v));
        bt.onclick = () => { sync(v); send(v); };
        return bt;
      });
      seg.append(...bts);
      box.append(seg);
      sync = (v) => bts.forEach((bt, k) => bt.classList.toggle("on", p.values[k] === v));
      break;
    }
    case "color": {
      // the fader turns the hue, white at the top, black at the bottom; any other colour: a tap on the field below it
      const follows = !!e.anims?.[p.name];
      const inp = el("input");
      inp.type = "color";
      inp.title = "any colour";
      inp.disabled = follows;
      val.className = "v";
      let alpha = 1, dragging = false;
      inp.oninput = () => { val.textContent = inp.value; send(fromHex(inp.value, alpha)); };
      hold(inp);
      const f = fader(0, 1, 0, (pos) => sendSoon(e.id + "\n" + p.name, { hue: { id: e.id, name: p.name, pos } }), (on) => { dragging = on; });
      f.classList.add("hue");
      f.classList.toggle("off", follows);
      box.className = "ctrl vert" + (follows ? " follows" : "");
      const name = el("b", "", p.label), beat = followButton(e, p);
      name.title = p.label;
      beat.className = "fb beatb" + (follows ? " on" : "");
      if (!follows) beat.textContent = "♩ beat";
      box.replaceChildren(name, val, beat, f, el("span", "fn"), inp);
      sync = (v, hue) => {
        if (!Array.isArray(v)) return;
        alpha = v[3] ?? 1;
        inp.value = toHex(v);
        val.textContent = inp.value;
        if (!dragging && hue != null) f.show(hue);
      };
      break;
    }
    case "point": {
      // a pad in the ME's aspect: x to the right, y up (as in a shader); drag the dot, double-tap for the default
      const range = pointRange(p);
      const pad = el("div", "pad");
      const size = state?.mes?.[state.active]?.size ?? [16, 9];
      pad.style.aspectRatio = `${size[0]} / ${size[1]}`;
      const hx = el("div", "hx"), hy = el("div", "hy"), dot = el("div", "dot");
      pad.append(hx, hy, dot);
      let cur = [0, 0];
      const show = () => {
        const fx = (cur[0] - range.min[0]) / (range.max[0] - range.min[0]), fy = (cur[1] - range.min[1]) / (range.max[1] - range.min[1]);
        const l = Math.max(0, Math.min(1, fx)) * 100 + "%", t = (1 - Math.max(0, Math.min(1, fy))) * 100 + "%";
        dot.style.left = hy.style.left = l;
        dot.style.top = hx.style.top = t;
        val.textContent = cur.map(fmt).join(", ");
      };
      const at = (ev) => {
        const r = pad.getBoundingClientRect();
        const fx = Math.max(0, Math.min(1, (ev.clientX - r.left) / r.width)), fy = Math.max(0, Math.min(1, 1 - (ev.clientY - r.top) / r.height));
        cur = [range.min[0] + fx * (range.max[0] - range.min[0]), range.min[1] + fy * (range.max[1] - range.min[1])];
        show();
        send(cur);
      };
      pad.addEventListener("pointerdown", (ev) => { editing = p.name; pad.setPointerCapture(ev.pointerId); at(ev); });
      pad.addEventListener("pointermove", (ev) => { if (pad.hasPointerCapture(ev.pointerId)) at(ev); });
      const done = () => { if (editing === p.name) editing = null; };
      pad.addEventListener("pointerup", done);
      pad.addEventListener("pointercancel", done);
      pad.addEventListener("dblclick", () => { cur = [...p.default]; show(); send(cur); });
      box.append(pad);
      sync = (v) => { if (Array.isArray(v)) { cur = [+v[0] || 0, +v[1] || 0]; show(); } };
      break;
    }
    case "image": {
      // the patch folder's images and the show's (images/), as thumbnails; an upload goes to the show's images/
      box.classList.add("wide");
      const row = el("div", "imgs");
      const name = (c) => c.replace(/^show:images\//, "");
      const bts = (e.images ?? []).map((c) => {
        const bt = el("button");
        bt.title = c;
        const img = el("img");
        img.loading = "lazy";
        img.src = `/api/image?id=${encodeURIComponent(e.id)}&f=${encodeURIComponent(c)}`;
        bt.append(img, el("span", "", name(c)));
        bt.onclick = () => { sync(c); send(c); };
        bt.dataset.choice = c;
        return bt;
      });
      const up = el("label");
      const file = el("input");
      file.type = "file";
      file.accept = "image/png,image/jpeg,image/webp";
      up.append("＋ upload", file);
      file.onchange = () => {
        const f = file.files?.[0];
        if (!f) return;
        up.firstChild.textContent = "uploading…";
        fetch(`/api/upload?name=${encodeURIComponent(f.name)}`, { method: "POST", body: f })
          .then((r) => r.json())
          .then((r) => { if (r.ok) { sync(r.value); send(r.value); } else $("hint").textContent = r.error; })
          .catch((err) => { $("hint").textContent = "upload: " + err; })
          .finally(() => { up.firstChild.textContent = "＋ upload"; file.value = ""; });
      };
      row.append(...bts, up);
      box.append(row);
      sync = (v) => { val.textContent = name(String(v ?? "")); bts.forEach((b) => b.classList.toggle("on", b.dataset.choice === v)); };
      break;
    }
    case "text": {
      // live while typing (a lower third on PVW follows each key); on air (PGM, a key on) on Enter / leaving the
      // field, so half-typed names never go out
      const inp = el("input");
      inp.type = "text";
      inp.oninput = () => { if (!onAir(e.id)) send(inp.value); };
      inp.onchange = () => send(inp.value);
      hold(inp);
      box.append(inp);
      sync = (v) => { inp.value = v ?? ""; };
      break;
    }
    case "event": {
      const bt = el("button", "fire", "fire");
      bt.onclick = () => send(true);
      box.append(bt);
      break;
    }
  }
  box.sync = sync;
  return box;
}
