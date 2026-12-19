// An ME's settings (name, size, keys, frame rate), a new ME, removing one: the show starts again with them.
import { $, el, button, buttons, getJson, post } from "../common.js";
import { info, showFps, sending, load, setStatus } from "./state.js";

/** the MEs as they are, to send back with one changed */
function meList() {
  return info.mes.map((m) => {
    const c = info.show.mes.find((x) => x.name === m.name);
    return { was: m.name, name: m.name, width: m.size[0], height: m.size[1], keys: c?.keys ?? null, fps: c?.fps ?? null };
  });
}

/** m: the ME, or null for a new one */
export function openMe(m) {
  if (sending) return;
  const box = $("me"), list = meList(), k = m ? info.mes.indexOf(m) : -1;
  const now = m ? list[k] : { was: null, name: `ME ${list.length + 1}`, width: 1920, height: 1080, keys: null, fps: null };
  const field = (label, value, number) => {
    const l = el("label", "", label), i = el("input");
    if (number) { i.type = "number"; i.inputMode = "decimal"; }
    i.value = value ?? ""; l.append(i); return [l, i];
  };
  const [nl, name] = field("Name", now.name), [wl, width] = field("Width", now.width, true), [hl, height] = field("Height", now.height, true);
  const [kl, keys] = field("Keys", now.keys ?? 2, true), [fl, fps] = field("Frames per second", now.fps, true);
  name.maxLength = 24; fps.placeholder = `show: ${showFps.applied}`;
  const sizes = el("div", "sizes");
  for (const [w, h] of [[1920, 1080], [3840, 2160], [1280, 720], [1080, 1920]]) sizes.append(button(`${w}×${h}`, "", () => { width.value = w; height.value = h; }));
  const err = el("div", "err");
  const send = (mes) => {
    err.textContent = "";
    for (const b of box.querySelectorAll("button")) b.disabled = true;
    const again = (t) => { err.textContent = t; for (const b of box.querySelectorAll("button")) b.disabled = false; };
    post("/api/mes", { mes })
      .then((r) => r.json()).then((r) => { if (!r.ok) return again(r.error); box.close(); waitForStart(); }).catch(() => again("switcher not reachable"));
  };
  const num = (i) => i.value === "" ? null : +i.value;
  const save = () => {
    const me = { was: now.was, name: name.value.trim(), width: num(width), height: num(height), keys: num(keys), fps: num(fps) };
    send(m ? list.map((x, j) => j === k ? me : x) : [...list, me]);
  };
  const btns = buttons(button("cancel", "", () => box.close()), button("save", "go", save));
  if (m && list.length > 1) {
    const rm = button("remove ME", "rmme", () => {
      if (rm.textContent === "remove ME") { rm.textContent = `really remove ${m.name} and its outputs?`; return; }
      send(list.filter((_, j) => j !== k));
    });
    btns.prepend(rm);
  }
  box.replaceChildren(el("h3", "", m ? `Settings of ${m.name}` : "New ME"), nl, wl, hl, sizes, kl, fl,
    el("p", "", "An ME whose settings change starts again: its outputs are black for a moment. Adding or removing an ME restarts the switcher: every output is black for some seconds. Program and preview come back, keys start off."), err, btns);
  box.showModal();
}

/** the show starts again: the page goes on with the new one */
function waitForStart() {
  const run = info.run, since = Date.now();
  const look = () => getJson("/api/outputs").then((s) => {
    if (s.run === run) throw 0;
    setStatus("started again"); load();
  }).catch(() => {
    $("msg").textContent = Date.now() - since < 60000 ? "the switcher starts again…" : "the switcher does not come back: look at the computer";
    setTimeout(look, 700);
  });
  look();
}
