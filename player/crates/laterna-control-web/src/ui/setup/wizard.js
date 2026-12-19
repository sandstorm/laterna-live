// The DeckLink wizard: one question at a time (which connector is which, format, fill + key), run by the show; any
// device that has Setup open shows it.
import { $, el, button, buttons, getJson, post } from "../common.js";
import { feedsOf } from "./model.js";
import { info, applied, title, load } from "./state.js";

let setupTimer = null, setupShown = "";
const simulate = new URLSearchParams(location.search).has("simulate");   // /setup?simulate: a made-up card

function setupApi(body) {
  return (body ? post("/api/setup", body).then((r) => r.json()) : getJson("/api/setup")).then((s) => { renderSetup(s); return s; })
    .catch(() => { $("msg").textContent = "switcher not reachable"; });
}

export function openSetup() {
  const box = $("setup"), cards = applied.filter((r) => r.decklink !== undefined);
  setupShown = "";
  box.replaceChildren(el("h3", "", "DeckLink setup"),
    el("p", "", "Every connector of the card shows a test picture with its name. You say what each monitor shows, then choose the format and what should come out."));
  if (simulate) box.append(el("p", "warn", "A simulated card: nothing of the show changes."));
  else if (cards.length) box.append(el("p", "warn", `Off air until it ends: ${cards.map((r) => `${title(r)[1]} (${r.me})`).join(", ")}. If you cancel, they come back as they are now.`));
  box.append(buttons(button("cancel", "", () => box.close()), button(cards.length && !simulate ? "take them off air and start" : "start", "go", () => setupApi({ start: true, simulate }).then((s) => { if (s && !s.error) showSetup(); }))));
  box.showModal();
}

/** the wizard runs (perhaps started on another device): show it, and tell the show that someone is there */
export function showSetup() {
  if (!$("setup").open) $("setup").showModal();
  if (!setupTimer) setupTimer = setInterval(setupApi, 500);
  setupApi();
}
function closeSetup() {
  clearInterval(setupTimer);
  setupTimer = null;
  setupShown = "";
  $("setup").close();
  load();
}
// Esc must not hide a running wizard
$("setup").addEventListener("cancel", (ev) => { if (setupTimer) ev.preventDefault(); });

function cardPic(p) {
  const d = el("div", "card");
  const plug = (label, below, cls) => { const c = el("div", cls); c.append(el("i", "plug"), el("b", "", label), el("span", "", below)); c.children[0].style.display = "block"; return c; };
  p.labels.forEach((l, k) => d.append(plug(l, p.below[k] || "", p.current === k ? "now" : "")));
  if (p.clock) d.append(plug("clock", "", "clock"));
  return d;
}

function renderSetup(s) {
  if (!s || !$("setup").open) return;
  if (s.error) { $("setup").append(el("p", "warn", s.error)); return; }
  // rebuilt only when it changes: a tap must not lose its button, a list not its place
  const shown = JSON.stringify([s.running, s.question ? s.n : null, s.ended]);
  if (shown === setupShown) return;
  setupShown = shown;
  const box = $("setup"), q = s.question;
  const cancel = button("cancel", "", () => { cancel.disabled = true; setupApi({ cancel: true }); });
  if (!s.running) {
    box.replaceChildren(el("h3", "", s.ended?.ok ? "Done" : "DeckLink setup ended"), el("p", s.ended?.ok ? "" : "warn", s.ended?.text ?? ""), buttons(button("close", "", closeSetup)));
    return;
  }
  if (!q) { box.replaceChildren(el("h3", "", "One moment…"), buttons(cancel)); return; }
  const answer = (a) => { for (const b of box.querySelectorAll("button")) b.disabled = true; setupApi({ n: s.n, answer: a }); };
  if (q.result) return renderSetupResult(q.result, answer, cancel);
  box.replaceChildren(el("div", "step", q.step), ...q.text.filter(Boolean).map((t) => el("p", "", t)), ...q.notes.map((t) => el("p", "warn", t)));
  if (q.pic) box.append(cardPic(q.pic));
  const list = el("div", "choices");
  q.items.forEach((it, k) => {
    const b = button(it.label, k === q.initial ? "likely" : "", () => answer({ pick: k }));
    if (it.disabled || it.hint) b.append(el("small", "", it.disabled ?? it.hint));
    b.disabled = !!it.disabled;
    list.append(b);
  });
  box.append(el("h3", "", q.prompt), list);
  const go = q.arrows ? [button("← connector", "", () => answer({ go: "left" })), button("connector →", "", () => answer({ go: "right" }))] : [];
  box.append(buttons(...go, cancel));
  // (not scrollIntoView: it would move the page too)
  const likely = list.children[q.initial];
  if (likely) list.scrollTop = likely.offsetTop - list.offsetTop - 60;
}

/** the cabling, and what the new outputs show */
function renderSetupResult(r, answer, cancel) {
  const box = $("setup"), me = el("select"), feed = el("select"), fit = el("p", "warn");
  for (const m of info.mes) me.append(new Option(m.name, m.name));
  const follow = () => {
    const m = info.mes.find((x) => x.name === me.value), was = feed.value || (r.goal === "fill" ? "program" : "keys");
    feed.replaceChildren(...feedsOf(m.keys ?? 2).map((f) => new Option(`${f.label}: ${f.desc}`, f.id, false, f.id === was)));
    fit.textContent = new RegExp(`^${m.size[1]}[pi]`).test(r.mode) ? "" : `${m.name} is ${m.size[0]}×${m.size[1]}: ${r.mode} may not fit`;
  };
  me.onchange = follow;
  follow();
  const where = el("div", "where");
  where.append("The new outputs show", me, feed);
  box.replaceChildren(el("div", "step", "Your cables"), el("h3", "", r.mode), cardPic(r.cables), ...r.lines.map((l) => el("p", "", l)));
  if (!r.checked) box.append(el("p", "warn", "The connectors are the expected ones, not checked with the test picture."));
  if (r.goal !== "fill") box.append(el("p", "", "Set the keyer or mixer to premultiplied (“shaped”) fill."));
  box.append(where, fit);
  if (r.replaces.length && !r.simulated) box.append(el("p", "warn", `Goes from the show: ${r.replaces.join(", ")}`));
  box.append(buttons(cancel, button(r.simulated ? "finish" : "put on air", "go", () => answer({ me: me.value, feed: feed.value }))));
}
