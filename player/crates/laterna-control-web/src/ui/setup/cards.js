// The cards: an output (what it shows, its settings, IDENTIFY, ON / OFF, its brightness) and an ME with its feeds to tap.
import { $, el, post } from "../common.js";
import { FEEDS, SIGNALS, feedsOf, parseDl, dlSpec, key, same, copy, modeFps } from "./model.js";
import { info, applied, draft, sel, setSel, showFps, undo, title, meColor, displayName, downOf, ownFps, refreshDown } from "./state.js";
import { render } from "./board.js";
import { test, testAll } from "./identify.js";
import { openMe } from "./me.js";
import { openSetup } from "./wizard.js";

/** tries the failed outputs now, not after the wait; refreshDown shows what came of it */
function retry(b) {
  b.disabled = true;
  $("msg").textContent = "trying…";
  post("/api/outputs", { retry: true })
    .then((r) => r.json())
    .then((r) => { if (!r.ok) $("msg").textContent = "not tried: " + r.error; setTimeout(() => { b.disabled = false; refreshDown(); }, 1500); })
    .catch(() => { b.disabled = false; $("msg").textContent = "switcher not reachable"; });
}

function connectors(r) {
  const c = el("div", "conn");
  if (r.decklink === undefined) return null;
  const d = parseDl(r.decklink);
  if (d.signal === "fillkey") c.append(el("span", "fill", "SDI A: FILL"), el("span", "key", "SDI B: KEY"));
  else if (d.signal === "key") c.append(el("span", "key", "SDI: KEY (alpha)"));
  else if (d.signal === "internal") c.append(el("span", "fill", "SDI: KEYED OVER INPUT"));
  else c.append(el("span", "fill", "SDI: FILL"));
  return c;
}

export function outCard(r, i) {
  const [icon, name, sub] = title(r);
  const d = el("div", "out" + (sel === i ? " sel" : "") + (r.on ? "" : " off"));
  d.style.setProperty("--mec", meColor(r.me));
  const was = applied.find((a) => key(a) === key(r));
  if (!was || !same(was, r)) d.classList.add("changed");
  d.dataset.i = i;
  const row = el("div", "row");
  const t = el("div", "title", name); t.append(el("small", "", sub));
  const src = el("span", "src"); src.append(el("span", "dot"), `${r.me} · ${FEEDS.find((f) => f.id === r.feed)?.label ?? r.feed}${r.ftb ? "" : " · no FTB"}`);
  const route = el("button", "route", sel === i ? "tap a feed…" : "route");
  route.onclick = (ev) => { ev.stopPropagation(); setSel(sel === i ? null : i); render(); };
  row.append(el("div", "icon", icon), t, src);
  row.append(route);
  const id = el("button", "id", "IDENTIFY");
  id.title = "hold: this output flashes a test image with its name, connection, size and frame rate";
  id.disabled = !r.on || !!downOf(r);
  id.onpointerdown = (ev) => { ev.preventDefault(); test(testAll, key(r)); };
  id.onclick = (ev) => ev.stopPropagation();
  id.oncontextmenu = (ev) => ev.preventDefault();
  row.append(id);
  {
    const rm = el("button", "rm", "✕ remove");
    rm.onclick = (ev) => { ev.stopPropagation(); draft.splice(i, 1); setSel(null); render(); };
    row.append(rm);
  }
  // (without windows there is nothing to open)
  if (!r.window || info.windows) {
    const sw = el("button", "sw" + (r.on ? " on" : ""), r.on ? "ON" : "OFF");
    sw.title = r.on ? "switch it off; its settings stay" : "switch it on";
    sw.onclick = (ev) => { ev.stopPropagation(); draft[i].on = !r.on; setSel(null); render(); };
    row.append(sw);
  }
  d.append(row);
  const down = downOf(r);
  if (down) {
    d.classList.add("down");
    const box = el("div", "downbox");
    const again = el("button", "", "try now");
    again.title = "an ME's DeckLink outputs restart together: black for about a second";
    again.onclick = (ev) => { ev.stopPropagation(); retry(again); };
    box.append(el("span", "", "OUTPUT DOWN: " + down.error + " · tried again every few seconds"), again);
    d.append(box);
  }
  const ctl = el("div", "ctl");
  // a tap on a menu or slider is not one on the card: that draws the cards again, and the open menu is gone
  ctl.onclick = (ev) => ev.stopPropagation();
  if (r.decklink !== undefined) {
    const dl = parseDl(r.decklink);
    const dev = info.devices.find((x) => x.id === dl.dev);
    const mode = el("select");
    const modes = dev?.modes?.length ? dev.modes : [dl.mode];
    for (const m of modes) mode.append(new Option(m, m, false, m === dl.mode));
    mode.onchange = () => { draft[i].decklink = dlSpec({ ...dl, mode: mode.value }); render(); };
    const sig = el("select");
    for (const [k, v] of Object.entries(SIGNALS)) sig.append(new Option(v, k, false, k === dl.signal));
    sig.onchange = () => { draft[i].decklink = dlSpec({ ...dl, signal: sig.value }); render(); };
    ctl.append(mode, sig);
  }
  if (r.window && info.displays?.length) {
    const on = el("select");
    const free = (k) => !draft.some((x) => x !== r && x.window && x.on && x.display === k);
    if (r.display === null || r.display === undefined || !info.displays[r.display]) on.append(new Option(displayName(r.display), "", false, true));
    info.displays.forEach((d, k) => { if (free(k)) on.append(new Option(d, k, false, r.display === k)); });
    on.onchange = () => { if (on.value !== "") draft[i].display = +on.value; render(); };
    ctl.append(on);
  }
  const ftbl = el("label");
  const ftb = el("input"); ftb.type = "checkbox"; ftb.checked = r.ftb;
  ftb.onchange = () => { draft[i].ftb = ftb.checked; render(); };
  ftbl.append(ftb, "fades with FTB");
  // the same line on every card
  const same2 = el("div", "ctl both");
  same2.onclick = ctl.onclick;
  same2.append(ftbl, trimControl(r, i));
  if (ctl.children.length) d.append(ctl);
  d.append(same2);
  const c = connectors(r);
  if (c) d.append(c);
  if (r.decklink !== undefined) {
    const dl = parseDl(r.decklink);
    const me = info.mes.find((m) => m.name === r.me);
    if ((dl.signal === "fillkey" || dl.signal === "key" || dl.signal === "internal") && (r.feed === "program" || r.feed === "clean"))
      d.append(el("div", "note", "a key signal carries the feed's alpha: with program / clean that is solid where the background is"));
    if ((dl.signal === "fill") && (/^key\d+$/.test(r.feed) || r.feed === "keys"))
      d.append(el("div", "note", "a key feed as fill only: the keys show on black (use Fill + Key for a keyer)"));
    const rate = modeFps(dl.mode), show = ownFps(r.me) ?? showFps.draft;
    if (rate !== null && rate !== show) d.append(el("div", "note", `runs at ${rate} fps, and ${r.me} with it; the show is at ${show}`));
    if (me && !dl.mode.startsWith(String(me.size[1])))
      d.append(el("div", "err", `the mode may not fit: ${r.me} is ${me.size[0]}×${me.size[1]}`));
  }
  d.onclick = () => { setSel(sel === i ? null : i); render(); };
  return d;
}

export function meCard(m) {
  const d = el("div", "me");
  d.style.setProperty("--mec", meColor(m.name));
  const h = el("div", "head"), n = el("div"); n.append(el("span", "name", m.name), el("span", "meta", `${m.size[0]}×${m.size[1]}`));
  h.append(n);
  if (info.show) { const b = el("button", "", "settings"); b.onclick = () => openMe(m); h.append(b); }
  d.append(h);
  const fs = el("div", "feeds");
  for (const f of feedsOf(m.keys ?? 2)) {
    const b = el("button", "feed");
    b.dataset.me = m.name; b.dataset.feed = f.id;
    if (draft.some((r) => r.on && r.me === m.name && r.feed === f.id)) b.classList.add("used");
    if (sel !== null) b.classList.add("target");
    const txt = el("div"); txt.append(el("b", "", f.label), el("br"), el("small", "", f.desc));
    const pic = el("div", "pic" + (f.pic.includes("bg") ? "" : " checker"));
    for (const p of f.pic) pic.append(el("i", p));
    b.append(txt, pic);
    b.onclick = () => {
      if (sel === null) { $("msg").textContent = "first tap an output (or its “route” button), then the feed"; return; }
      const r = draft[sel];
      if (r.window && r.me !== m.name && draft.some((x) => x.window && x.me === m.name)) { $("msg").textContent = `${m.name} has an HDMI output already (one per ME)`; return; }
      r.me = m.name; r.feed = f.id; setSel(null); render();
    };
    fs.append(b);
  }
  d.append(fs);
  return d;
}

export function addButtons() {
  const box = $("add");
  box.replaceChildren();
  const used = new Set(draft.filter((r) => r.decklink !== undefined).map((r) => parseDl(r.decklink).dev));
  const me = info.mes[0]?.name;
  for (const d of info.devices) {
    if (used.has(d.id)) continue;
    const b = el("button", "", `+ DeckLink ${d.id}: ${d.name}`);
    b.onclick = () => {
      const mode = d.modes.find((m) => m === "1080p50") ?? d.modes[0] ?? "1080p50";
      draft.push({ decklink: `${d.id}:${mode}:fill`, me, feed: "program", ftb: true, on: true });
      setSel(draft.length - 1); render();
    };
    box.append(b);
  }
  // one HDMI output per ME, on a display no other one uses
  const without = info.mes.find((m) => !draft.some((r) => r.window && r.me === m.name))?.name;
  if (info.windows && without !== undefined) (info.displays ?? []).forEach((d, k) => {
    if (draft.some((r) => r.window && r.on && r.display === k)) return;
    const b = el("button", "", `+ HDMI: ${d}`);
    b.onclick = () => { draft.push({ window: true, me: without, feed: "program", ftb: true, on: true, display: k }); setSel(draft.length - 1); render(); };
    box.append(b);
  });
  if (info.syphon) {
    const b = el("button", "", "+ Syphon");
    b.onclick = () => {
      let n = "Laterna", k = 2;
      while (draft.some((r) => r.syphon === n)) n = `Laterna ${k++}`;
      draft.push({ syphon: n, me, feed: "program", ftb: true, on: true }); setSel(draft.length - 1); render();
    };
    box.append(b);
  }
  if (info.setup) {
    const b = el("button", "", "DeckLink setup…");
    b.title = "step by step: which connector is which, format, fill + key";
    b.onclick = openSetup;
    box.append(b);
  }
  if (!info.devices.length) box.append(el("span", "note", "no DeckLink devices found (driver installed? card connected?)"));
}

/** The output's brightness (trim, after the ME's): in effect at once, while dragging too (no apply needed). */
let trimSent = 0, trimTimer = null;
function trimControl(r, i) {
  const l = el("label", "trim");
  const v = el("b");
  const range = el("input");
  range.type = "range"; range.min = "0"; range.max = "1"; range.step = "0.01";
  range.value = r.trim ?? 1;
  let dragged = false;
  const show = () => { v.textContent = `${Math.round(range.value * 100)}%`; l.classList.toggle("low", +range.value < 0.995); };
  show();
  const push = () => {
    trimSent = Date.now();
    // the routing in effect with this trim (other edits stay a draft)
    const routes = applied.map((a) => ({ ...a }));
    post("/api/outputs", { routes, trim: true })
      .then((x) => x.json())
      .then((x) => { $("msg").textContent = x.ok ? "" : "brightness not applied: " + x.error; })
      .catch(() => { $("msg").textContent = "switcher not reachable"; });
  };
  range.oninput = () => {
    const t = +range.value;
    if (!dragged) { dragged = true; undo.push({ routes: copy(applied), what: `${title(r)[1]}: brightness` }); $("undo").disabled = false; }
    draft[i].trim = t;
    const a = applied.find((x) => key(x) === key(r));
    if (a) a.trim = t;
    show();
    clearTimeout(trimTimer);
    const wait = 150 - (Date.now() - trimSent);
    if (wait <= 0) push();
    else trimTimer = setTimeout(push, wait);
  };
  range.onchange = () => { clearTimeout(trimTimer); dragged = false; push(); };
  l.append("brightness", range, v);
  return l;
}
