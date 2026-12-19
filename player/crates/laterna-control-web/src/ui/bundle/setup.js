// src/ui/common.ts
var $ = (id) => document.getElementById(id);
function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== void 0) e.textContent = text;
  return e;
}
var button = (text, cls, onclick) => {
  const b = el("button", cls, text);
  b.onclick = onclick;
  return b;
};
var buttons = (...b) => {
  const d = el("div", "btns");
  d.append(...b);
  return d;
};
var post = (url, body) => fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
var getJson = (url) => fetch(url, { cache: "no-store" }).then((r) => r.json());

// src/ui/setup/model.js
function feedsOf(keys) {
  const pic = (k) => k % 2 ? "k2" : "k1";
  return [
    { id: "program", label: "PROGRAM", desc: "everything on air", pic: ["bg", "k1", "k2"] },
    { id: "clean", label: "CLEAN", desc: "without the keys", pic: ["bg"] },
    ...Array.from({ length: keys }, (_, k) => ({ id: `key${k + 1}`, label: `KEY ${k + 1}`, desc: `key ${k + 1} alone, on transparent`, pic: [pic(k)] })),
    { id: "keys", label: "KEYS", desc: keys === 2 ? "both keys, on transparent" : "all keys, on transparent", pic: ["k1", "k2"] }
  ];
}
var FEEDS = feedsOf(8);
var SIGNALS = {
  fill: "Fill (picture)",
  key: "Key (alpha as grey)",
  fillkey: "Fill + Key (2 connectors)",
  internal: "Card keys it over its input"
};
var copy = (rs) => rs.map((r) => ({ ...r }));
var key = (r) => r.window ? "window:" + r.me : r.decklink !== void 0 ? "decklink:" + r.decklink.split(":")[0] : r.syphon !== void 0 ? "syphon:" + r.syphon : "png:" + r.png;
var same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
function parseDl(spec) {
  const [dev, ...rest] = spec.split(":");
  let mode = "1080p50", signal = "fill", psf = false;
  for (const p of rest) {
    if (SIGNALS[p]) signal = p;
    else if (p === "psf") psf = true;
    else if (p) mode = p;
  }
  return { dev, mode, signal, psf };
}
var dlSpec = (d) => [d.dev, d.mode, d.signal].join(":") + (d.psf ? ":psf" : "");
function modeFps(mode) {
  const m = mode.match(/^\d+([ip])([\d.]+)$/);
  return m ? +m[2] / (m[1] === "i" ? 2 : 1) : null;
}

// src/ui/setup/identify.js
var testAll = false;
var held = null;
var testTimer = null;
function ask() {
  const rs = draft.filter((r) => r.on && (testAll || key(r) === held));
  const outputs = rs.map((r) => {
    const [, name, sub] = title(r);
    return { output: r, lines: [name, r.decklink !== void 0 ? `${sub} ${r.decklink.split(":").slice(1).join(" ")}` : sub], flash: key(r) === held };
  });
  post("/api/identify", { outputs }).catch(() => {
  });
}
function test(all, hold) {
  testAll = all;
  held = hold;
  clearInterval(testTimer);
  if (all || hold !== null) testTimer = setInterval(ask, 600);
  ask();
  $("testall").classList.toggle("on", all);
}
$("testall").onclick = () => test(!testAll, null);
for (const n of ["pointerup", "pointercancel", "blur"]) window.addEventListener(n, () => {
  if (held !== null) test(testAll, null);
});

// src/ui/setup/me.js
function meList() {
  return info.mes.map((m) => {
    const c = info.show.mes.find((x) => x.name === m.name);
    return { was: m.name, name: m.name, width: m.size[0], height: m.size[1], keys: c?.keys ?? null, fps: c?.fps ?? null };
  });
}
function openMe(m) {
  if (sending) return;
  const box = $("me"), list = meList(), k = m ? info.mes.indexOf(m) : -1;
  const now = m ? list[k] : { was: null, name: `ME ${list.length + 1}`, width: 1920, height: 1080, keys: null, fps: null };
  const field = (label, value, number) => {
    const l = el("label", "", label), i = el("input");
    if (number) {
      i.type = "number";
      i.inputMode = "decimal";
    }
    i.value = value ?? "";
    l.append(i);
    return [l, i];
  };
  const [nl, name] = field("Name", now.name), [wl, width] = field("Width", now.width, true), [hl, height] = field("Height", now.height, true);
  const [kl, keys] = field("Keys", now.keys ?? 2, true), [fl, fps] = field("Frames per second", now.fps, true);
  name.maxLength = 24;
  fps.placeholder = `show: ${showFps.applied}`;
  const sizes = el("div", "sizes");
  for (const [w, h] of [[1920, 1080], [3840, 2160], [1280, 720], [1080, 1920]]) sizes.append(button(`${w}×${h}`, "", () => {
    width.value = w;
    height.value = h;
  }));
  const err = el("div", "err");
  const send2 = (mes) => {
    err.textContent = "";
    for (const b of box.querySelectorAll("button")) b.disabled = true;
    const again = (t) => {
      err.textContent = t;
      for (const b of box.querySelectorAll("button")) b.disabled = false;
    };
    post("/api/mes", { mes }).then((r) => r.json()).then((r) => {
      if (!r.ok) return again(r.error);
      box.close();
      waitForStart();
    }).catch(() => again("switcher not reachable"));
  };
  const num = (i) => i.value === "" ? null : +i.value;
  const save = () => {
    const me = { was: now.was, name: name.value.trim(), width: num(width), height: num(height), keys: num(keys), fps: num(fps) };
    send2(m ? list.map((x, j) => j === k ? me : x) : [...list, me]);
  };
  const btns = buttons(button("cancel", "", () => box.close()), button("save", "go", save));
  if (m && list.length > 1) {
    const rm = button("remove ME", "rmme", () => {
      if (rm.textContent === "remove ME") {
        rm.textContent = `really remove ${m.name} and its outputs?`;
        return;
      }
      send2(list.filter((_, j) => j !== k));
    });
    btns.prepend(rm);
  }
  box.replaceChildren(
    el("h3", "", m ? `Settings of ${m.name}` : "New ME"),
    nl,
    wl,
    hl,
    sizes,
    kl,
    fl,
    el("p", "", "An ME whose settings change starts again: its outputs are black for a moment. Adding or removing an ME restarts the switcher: every output is black for some seconds. Program and preview come back, keys start off."),
    err,
    btns
  );
  box.showModal();
}
function waitForStart() {
  const run = info.run, since = Date.now();
  const look = () => getJson("/api/outputs").then((s) => {
    if (s.run === run) throw 0;
    setStatus("started again");
    load();
  }).catch(() => {
    $("msg").textContent = Date.now() - since < 6e4 ? "the switcher starts again…" : "the switcher does not come back: look at the computer";
    setTimeout(look, 700);
  });
  look();
}

// src/ui/setup/wizard.js
var setupTimer = null;
var setupShown = "";
var simulate = new URLSearchParams(location.search).has("simulate");
function setupApi(body) {
  return (body ? post("/api/setup", body).then((r) => r.json()) : getJson("/api/setup")).then((s) => {
    renderSetup(s);
    return s;
  }).catch(() => {
    $("msg").textContent = "switcher not reachable";
  });
}
function openSetup() {
  const box = $("setup"), cards = applied.filter((r) => r.decklink !== void 0);
  setupShown = "";
  box.replaceChildren(
    el("h3", "", "DeckLink setup"),
    el("p", "", "Every connector of the card shows a test picture with its name. You say what each monitor shows, then choose the format and what should come out.")
  );
  if (simulate) box.append(el("p", "warn", "A simulated card: nothing of the show changes."));
  else if (cards.length) box.append(el("p", "warn", `Off air until it ends: ${cards.map((r) => `${title(r)[1]} (${r.me})`).join(", ")}. If you cancel, they come back as they are now.`));
  box.append(buttons(button("cancel", "", () => box.close()), button(cards.length && !simulate ? "take them off air and start" : "start", "go", () => setupApi({ start: true, simulate }).then((s) => {
    if (s && !s.error) showSetup();
  }))));
  box.showModal();
}
function showSetup() {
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
$("setup").addEventListener("cancel", (ev) => {
  if (setupTimer) ev.preventDefault();
});
function cardPic(p) {
  const d = el("div", "card");
  const plug = (label, below, cls) => {
    const c = el("div", cls);
    c.append(el("i", "plug"), el("b", "", label), el("span", "", below));
    c.children[0].style.display = "block";
    return c;
  };
  p.labels.forEach((l, k) => d.append(plug(l, p.below[k] || "", p.current === k ? "now" : "")));
  if (p.clock) d.append(plug("clock", "", "clock"));
  return d;
}
function renderSetup(s) {
  if (!s || !$("setup").open) return;
  if (s.error) {
    $("setup").append(el("p", "warn", s.error));
    return;
  }
  const shown = JSON.stringify([s.running, s.question ? s.n : null, s.ended]);
  if (shown === setupShown) return;
  setupShown = shown;
  const box = $("setup"), q = s.question;
  const cancel = button("cancel", "", () => {
    cancel.disabled = true;
    setupApi({ cancel: true });
  });
  if (!s.running) {
    box.replaceChildren(el("h3", "", s.ended?.ok ? "Done" : "DeckLink setup ended"), el("p", s.ended?.ok ? "" : "warn", s.ended?.text ?? ""), buttons(button("close", "", closeSetup)));
    return;
  }
  if (!q) {
    box.replaceChildren(el("h3", "", "One moment…"), buttons(cancel));
    return;
  }
  const answer = (a) => {
    for (const b of box.querySelectorAll("button")) b.disabled = true;
    setupApi({ n: s.n, answer: a });
  };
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
  const likely = list.children[q.initial];
  if (likely) list.scrollTop = likely.offsetTop - list.offsetTop - 60;
}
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

// src/ui/setup/cards.js
function retry(b) {
  b.disabled = true;
  $("msg").textContent = "trying…";
  post("/api/outputs", { retry: true }).then((r) => r.json()).then((r) => {
    if (!r.ok) $("msg").textContent = "not tried: " + r.error;
    setTimeout(() => {
      b.disabled = false;
      refreshDown();
    }, 1500);
  }).catch(() => {
    b.disabled = false;
    $("msg").textContent = "switcher not reachable";
  });
}
function connectors(r) {
  const c = el("div", "conn");
  if (r.decklink === void 0) return null;
  const d = parseDl(r.decklink);
  if (d.signal === "fillkey") c.append(el("span", "fill", "SDI A: FILL"), el("span", "key", "SDI B: KEY"));
  else if (d.signal === "key") c.append(el("span", "key", "SDI: KEY (alpha)"));
  else if (d.signal === "internal") c.append(el("span", "fill", "SDI: KEYED OVER INPUT"));
  else c.append(el("span", "fill", "SDI: FILL"));
  return c;
}
function outCard(r, i) {
  const [icon, name, sub] = title(r);
  const d = el("div", "out" + (sel === i ? " sel" : "") + (r.on ? "" : " off"));
  d.style.setProperty("--mec", meColor(r.me));
  const was = applied.find((a) => key(a) === key(r));
  if (!was || !same(was, r)) d.classList.add("changed");
  d.dataset.i = i;
  const row = el("div", "row");
  const t = el("div", "title", name);
  t.append(el("small", "", sub));
  const src = el("span", "src");
  src.append(el("span", "dot"), `${r.me} · ${FEEDS.find((f) => f.id === r.feed)?.label ?? r.feed}${r.ftb ? "" : " · no FTB"}`);
  const route = el("button", "route", sel === i ? "tap a feed…" : "route");
  route.onclick = (ev) => {
    ev.stopPropagation();
    setSel(sel === i ? null : i);
    render();
  };
  row.append(el("div", "icon", icon), t, src);
  row.append(route);
  const id = el("button", "id", "IDENTIFY");
  id.title = "hold: this output flashes a test image with its name, connection, size and frame rate";
  id.disabled = !r.on || !!downOf(r);
  id.onpointerdown = (ev) => {
    ev.preventDefault();
    test(testAll, key(r));
  };
  id.onclick = (ev) => ev.stopPropagation();
  id.oncontextmenu = (ev) => ev.preventDefault();
  row.append(id);
  {
    const rm = el("button", "rm", "✕ remove");
    rm.onclick = (ev) => {
      ev.stopPropagation();
      draft.splice(i, 1);
      setSel(null);
      render();
    };
    row.append(rm);
  }
  if (!r.window || info.windows) {
    const sw = el("button", "sw" + (r.on ? " on" : ""), r.on ? "ON" : "OFF");
    sw.title = r.on ? "switch it off; its settings stay" : "switch it on";
    sw.onclick = (ev) => {
      ev.stopPropagation();
      draft[i].on = !r.on;
      setSel(null);
      render();
    };
    row.append(sw);
  }
  d.append(row);
  const down = downOf(r);
  if (down) {
    d.classList.add("down");
    const box = el("div", "downbox");
    const again = el("button", "", "try now");
    again.title = "an ME's DeckLink outputs restart together: black for about a second";
    again.onclick = (ev) => {
      ev.stopPropagation();
      retry(again);
    };
    box.append(el("span", "", "OUTPUT DOWN: " + down.error + " · tried again every few seconds"), again);
    d.append(box);
  }
  const ctl = el("div", "ctl");
  ctl.onclick = (ev) => ev.stopPropagation();
  if (r.decklink !== void 0) {
    const dl = parseDl(r.decklink);
    const dev = info.devices.find((x) => x.id === dl.dev);
    const mode = el("select");
    const modes = dev?.modes?.length ? dev.modes : [dl.mode];
    for (const m of modes) mode.append(new Option(m, m, false, m === dl.mode));
    mode.onchange = () => {
      draft[i].decklink = dlSpec({ ...dl, mode: mode.value });
      render();
    };
    const sig = el("select");
    for (const [k, v] of Object.entries(SIGNALS)) sig.append(new Option(v, k, false, k === dl.signal));
    sig.onchange = () => {
      draft[i].decklink = dlSpec({ ...dl, signal: sig.value });
      render();
    };
    ctl.append(mode, sig);
  }
  if (r.window && info.displays?.length) {
    const on = el("select");
    const free = (k) => !draft.some((x) => x !== r && x.window && x.on && x.display === k);
    if (r.display === null || r.display === void 0 || !info.displays[r.display]) on.append(new Option(displayName(r.display), "", false, true));
    info.displays.forEach((d2, k) => {
      if (free(k)) on.append(new Option(d2, k, false, r.display === k));
    });
    on.onchange = () => {
      if (on.value !== "") draft[i].display = +on.value;
      render();
    };
    ctl.append(on);
  }
  const ftbl = el("label");
  const ftb = el("input");
  ftb.type = "checkbox";
  ftb.checked = r.ftb;
  ftb.onchange = () => {
    draft[i].ftb = ftb.checked;
    render();
  };
  ftbl.append(ftb, "fades with FTB");
  const same2 = el("div", "ctl both");
  same2.onclick = ctl.onclick;
  same2.append(ftbl, trimControl(r, i));
  if (ctl.children.length) d.append(ctl);
  d.append(same2);
  const c = connectors(r);
  if (c) d.append(c);
  if (r.decklink !== void 0) {
    const dl = parseDl(r.decklink);
    const me = info.mes.find((m) => m.name === r.me);
    if ((dl.signal === "fillkey" || dl.signal === "key" || dl.signal === "internal") && (r.feed === "program" || r.feed === "clean"))
      d.append(el("div", "note", "a key signal carries the feed's alpha: with program / clean that is solid where the background is"));
    if (dl.signal === "fill" && (/^key\d+$/.test(r.feed) || r.feed === "keys"))
      d.append(el("div", "note", "a key feed as fill only: the keys show on black (use Fill + Key for a keyer)"));
    const rate = modeFps(dl.mode), show = ownFps(r.me) ?? showFps.draft;
    if (rate !== null && rate !== show) d.append(el("div", "note", `runs at ${rate} fps, and ${r.me} with it; the show is at ${show}`));
    if (me && !dl.mode.startsWith(String(me.size[1])))
      d.append(el("div", "err", `the mode may not fit: ${r.me} is ${me.size[0]}×${me.size[1]}`));
  }
  d.onclick = () => {
    setSel(sel === i ? null : i);
    render();
  };
  return d;
}
function meCard(m) {
  const d = el("div", "me");
  d.style.setProperty("--mec", meColor(m.name));
  const h = el("div", "head"), n = el("div");
  n.append(el("span", "name", m.name), el("span", "meta", `${m.size[0]}×${m.size[1]}`));
  h.append(n);
  if (info.show) {
    const b = el("button", "", "settings");
    b.onclick = () => openMe(m);
    h.append(b);
  }
  d.append(h);
  const fs = el("div", "feeds");
  for (const f of feedsOf(m.keys ?? 2)) {
    const b = el("button", "feed");
    b.dataset.me = m.name;
    b.dataset.feed = f.id;
    if (draft.some((r) => r.on && r.me === m.name && r.feed === f.id)) b.classList.add("used");
    if (sel !== null) b.classList.add("target");
    const txt = el("div");
    txt.append(el("b", "", f.label), el("br"), el("small", "", f.desc));
    const pic = el("div", "pic" + (f.pic.includes("bg") ? "" : " checker"));
    for (const p of f.pic) pic.append(el("i", p));
    b.append(txt, pic);
    b.onclick = () => {
      if (sel === null) {
        $("msg").textContent = "first tap an output (or its “route” button), then the feed";
        return;
      }
      const r = draft[sel];
      if (r.window && r.me !== m.name && draft.some((x) => x.window && x.me === m.name)) {
        $("msg").textContent = `${m.name} has an HDMI output already (one per ME)`;
        return;
      }
      r.me = m.name;
      r.feed = f.id;
      setSel(null);
      render();
    };
    fs.append(b);
  }
  d.append(fs);
  return d;
}
function addButtons() {
  const box = $("add");
  box.replaceChildren();
  const used = new Set(draft.filter((r) => r.decklink !== void 0).map((r) => parseDl(r.decklink).dev));
  const me = info.mes[0]?.name;
  for (const d of info.devices) {
    if (used.has(d.id)) continue;
    const b = el("button", "", `+ DeckLink ${d.id}: ${d.name}`);
    b.onclick = () => {
      const mode = d.modes.find((m) => m === "1080p50") ?? d.modes[0] ?? "1080p50";
      draft.push({ decklink: `${d.id}:${mode}:fill`, me, feed: "program", ftb: true, on: true });
      setSel(draft.length - 1);
      render();
    };
    box.append(b);
  }
  const without = info.mes.find((m) => !draft.some((r) => r.window && r.me === m.name))?.name;
  if (info.windows && without !== void 0) (info.displays ?? []).forEach((d, k) => {
    if (draft.some((r) => r.window && r.on && r.display === k)) return;
    const b = el("button", "", `+ HDMI: ${d}`);
    b.onclick = () => {
      draft.push({ window: true, me: without, feed: "program", ftb: true, on: true, display: k });
      setSel(draft.length - 1);
      render();
    };
    box.append(b);
  });
  if (info.syphon) {
    const b = el("button", "", "+ Syphon");
    b.onclick = () => {
      let n = "Laterna", k = 2;
      while (draft.some((r) => r.syphon === n)) n = `Laterna ${k++}`;
      draft.push({ syphon: n, me, feed: "program", ftb: true, on: true });
      setSel(draft.length - 1);
      render();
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
var trimSent = 0;
var trimTimer = null;
function trimControl(r, i) {
  const l = el("label", "trim");
  const v = el("b");
  const range = el("input");
  range.type = "range";
  range.min = "0";
  range.max = "1";
  range.step = "0.01";
  range.value = r.trim ?? 1;
  let dragged = false;
  const show = () => {
    v.textContent = `${Math.round(range.value * 100)}%`;
    l.classList.toggle("low", +range.value < 0.995);
  };
  show();
  const push = () => {
    trimSent = Date.now();
    const routes = applied.map((a) => ({ ...a }));
    post("/api/outputs", { routes, trim: true }).then((x) => x.json()).then((x) => {
      $("msg").textContent = x.ok ? "" : "brightness not applied: " + x.error;
    }).catch(() => {
      $("msg").textContent = "switcher not reachable";
    });
  };
  range.oninput = () => {
    const t = +range.value;
    if (!dragged) {
      dragged = true;
      undo.push({ routes: copy(applied), what: `${title(r)[1]}: brightness` });
      $("undo").disabled = false;
    }
    draft[i].trim = t;
    const a = applied.find((x) => key(x) === key(r));
    if (a) a.trim = t;
    show();
    clearTimeout(trimTimer);
    const wait = 150 - (Date.now() - trimSent);
    if (wait <= 0) push();
    else trimTimer = setTimeout(push, wait);
  };
  range.onchange = () => {
    clearTimeout(trimTimer);
    dragged = false;
    push();
  };
  l.append("brightness", range, v);
  return l;
}

// src/ui/setup/board.js
function drawFps() {
  const now = showFps.draft, all = [23.98, 24, 25, 29.97, 30, 50, 59.94, 60];
  if (!all.includes(now)) all.push(now);
  $("fps").replaceChildren(...all.sort((a, b) => a - b).map((f) => new Option(`${f} fps`, f, false, f === now)));
}
function drawWires() {
  const svg = $("wires");
  const box = $("board").getBoundingClientRect();
  svg.replaceChildren();
  const wires = [];
  for (const o of document.querySelectorAll(".out")) {
    const r = draft[+o.dataset.i], was = oldWire(r);
    if (was) wires.unshift([o, was, true]);
    if (r.on) wires.push([o, r, false]);
  }
  for (const [o, r, old] of wires) {
    const f = document.querySelector(`.feed[data-me="${CSS.escape(r.me)}"][data-feed="${r.feed}"]`);
    if (!f) continue;
    const a = f.getBoundingClientRect(), b = o.getBoundingClientRect();
    const color = old ? "#777" : getComputedStyle(o).getPropertyValue("--mec");
    const x1 = a.right - box.left, y1 = a.top + a.height / 2 - box.top;
    const x2 = b.left - box.left, y2 = b.top + 24 - box.top;
    const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
    const dx = Math.max(40, (x2 - x1) / 2);
    p.setAttribute("d", `M${x1},${y1} C${x1 + dx},${y1} ${x2 - dx},${y2} ${x2},${y2}`);
    p.setAttribute("fill", "none");
    p.setAttribute("stroke", color);
    p.setAttribute("stroke-width", old ? "2" : sel === +o.dataset.i ? "4" : "2.5");
    if (old) p.setAttribute("opacity", "0.6");
    if (old || !r.ftb) p.setAttribute("stroke-dasharray", old ? "3 5" : "6 5");
    svg.append(p);
    const dot = document.createElementNS("http://www.w3.org/2000/svg", "circle");
    dot.setAttribute("cx", x2);
    dot.setAttribute("cy", y2);
    dot.setAttribute("r", 4);
    dot.setAttribute("fill", color);
    svg.append(dot);
  }
}
var menuAt = 0;
var stale = false;
function menuClosed() {
  menuAt = 0;
  if (stale) setTimeout(() => {
    if (stale && !menuAt) render();
  }, 300);
}
document.addEventListener("pointerdown", (ev) => {
  if (ev.target.tagName === "SELECT") menuAt = Date.now();
  else menuClosed();
}, true);
document.addEventListener("keydown", (ev) => {
  if (ev.target.tagName === "SELECT" && ev.key !== "Tab" && ev.key !== "Escape") menuAt = Date.now();
}, true);
document.addEventListener("change", menuClosed, true);
document.addEventListener("focusout", menuClosed, true);
document.addEventListener("pointermove", () => {
  if (menuAt && Date.now() - menuAt > 500) menuClosed();
}, true);
function render() {
  if (!info) return;
  if (menuAt) {
    stale = true;
    return;
  }
  stale = false;
  drawFps();
  $("mes").replaceChildren(...info.mes.map(meCard));
  if (info.show) {
    const b = el("button", "", "+ ME");
    b.id = "addme";
    b.onclick = () => openMe(null);
    $("mes").append(b);
  }
  const order = draft.map((r, i) => i).sort((a, b) => (draft[b].window ? 1 : 0) - (draft[a].window ? 1 : 0) || a - b);
  $("outs").replaceChildren(...order.map((i) => outCard(draft[i], i)));
  addButtons();
  if (!sending && changes().length) send();
  const last = undo.at(-1);
  $("undo").disabled = !last;
  $("undo").textContent = undo.length > 1 ? `undo (${undo.length})` : "undo";
  const said = takeStatus();
  $("msg").textContent = sel !== null ? `now tap the feed for ${title(draft[sel])[1]}` : said || (last ? last.what : info.saves ? "every change is live at once and saved in show.json" : "every change is live at once (no show.json: until the switcher quits)");
  requestAnimationFrame(drawWires);
}

// src/ui/setup/state.js
var info = null;
var applied = [];
var draft = [];
var showFps = { applied: 0, draft: 0 };
var sel = null;
var status = "";
var undo = [];
var undoing = null;
var sending = false;
var sends = 0;
function setSel(i) {
  sel = i;
}
function setStatus(text) {
  status = text;
}
function takeStatus() {
  const s = status;
  status = "";
  return s;
}
var meColor = (name) => `var(--me${Math.max(0, info.mes.findIndex((m) => m.name === name)) % 4})`;
var devName = (id) => info.devices.find((d) => d.id === id)?.name ?? `device ${id} (not found now)`;
var windowRoute = (me) => ({ window: true, me, feed: "program", ftb: true, on: info.windows[me].open, display: info.windows[me].display });
function withWindows(routes) {
  const w = info.windows ?? {};
  const out = routes.map((r) => ({ ...r, on: r.window ? !!w[r.me]?.open : r.on !== false, ...r.window ? { display: w[r.me]?.display ?? null } : {} }));
  for (const m of info.mes) if (w[m.name]?.has && !out.some((r) => r.window && r.me === m.name)) out.push(windowRoute(m.name));
  return out;
}
var displayName = (d) => d === null || d === void 0 ? "a window on the main display" : info.displays?.[d] ?? `display ${d} (not connected now)`;
var downOf = (r) => (info.down ?? []).find((d) => key(d.output) === key(r));
function title(r) {
  if (r.window) return ["HDMI", `HDMI ${r.me}`, displayName(r.display)];
  if (r.decklink !== void 0) {
    const d = parseDl(r.decklink);
    return ["SDI", `DeckLink ${d.dev}`, devName(d.dev)];
  }
  if (r.syphon !== void 0) return ["SY", `Syphon “${r.syphon}”`, "for other apps on this Mac"];
  return ["PNG", "PNG frames", r.png];
}
function refreshDown(force) {
  if (!info || sending) return;
  const before = sends;
  getJson("/api/outputs").then((s) => {
    if (sending || sends !== before) return;
    const changed = JSON.stringify(s.down) !== JSON.stringify(info.down);
    info.down = s.down;
    info.windows = s.windows;
    info.displays = s.displays;
    for (const m of info.mes) if (s.windows?.[m.name]?.open && !applied.some((r) => r.window && r.me === m.name)) {
      applied.push(windowRoute(m.name));
      if (!draft.some((r) => r.window && r.me === m.name)) draft.push(windowRoute(m.name));
      force = true;
    }
    for (const a of applied.filter((r) => r.window)) {
      const is = s.windows?.[a.me]?.open ?? false, d = draft.find((r) => key(r) === key(a));
      if (a.on === is) continue;
      if (d && d.on === a.on) d.on = is;
      a.on = is;
      force = true;
    }
    if (s.setup?.running && !$("setup").open) showSetup();
    if (changed || force === true) render();
  }).catch(() => {
  });
}
function load() {
  getJson("/api/outputs").then((s) => {
    info = s;
    applied = withWindows(s.routes);
    draft = copy(applied);
    showFps = { applied: s.fps, draft: s.fps };
    undo = [];
    sel = null;
    render();
    if (s.setup?.running) showSetup();
  }).catch(() => {
    $("msg").textContent = "switcher not reachable";
  });
}
function setFps(fps) {
  showFps.draft = fps;
  for (const r of draft) {
    if (r.decklink === void 0 || ownFps(r.me)) continue;
    const d = parseDl(r.decklink), size = d.mode.match(/^(\d+p)[\d.]+$/)?.[1];
    const mode = size && info.devices.find((x) => x.id === d.dev)?.modes?.find((m) => m === size + fps);
    if (mode) r.decklink = dlSpec({ ...d, mode });
  }
  sel = null;
  render();
}
var ownFps = (me) => info.show?.mes.find((m) => m.name === me)?.fps ?? null;
function changes() {
  const out = [];
  if (showFps.draft !== showFps.applied) out.push({ text: `show: ${showFps.applied} → ${showFps.draft} fps`, warn: false });
  const name = (r) => title(r)[1];
  const what = (r) => `${r.me} ${FEEDS.find((f) => f.id === r.feed)?.label ?? r.feed}${r.window ? ` on ${displayName(r.display)}` : ""}${r.ftb ? "" : " (no FTB)"}`;
  const dl = (d) => d.signal ? `${d.signal} ${d.mode}` : "";
  for (const r of draft) {
    const a = applied.find((x) => key(x) === key(r));
    if (!a) out.push({ text: `${name(r)}: new, shows ${what(r)}`, warn: false });
    else if (a.on !== r.on) out.push({ text: `${name(r)}: ${r.on ? `on, shows ${what(r)}` : "off"}`, warn: !r.on });
    else if (!same(a, r)) {
      const sig = r.decklink !== void 0 && a.decklink !== r.decklink ? ` (${dl(parseDl(a.decklink))} → ${dl(parseDl(r.decklink))})` : "";
      out.push({ text: `${name(r)}: ${what(a)} → ${what(r)}${sig}`, warn: false });
    }
  }
  for (const a of applied) if (!draft.some((r) => key(r) === key(a))) out.push({ text: `${name(a)}: removed (stops sending)`, warn: false });
  const set = (rs, me) => rs.filter((r) => r.me === me && r.on && r.decklink !== void 0).map((r) => r.decklink).sort().join("|");
  for (const m of info.mes) {
    if (set(applied, m.name) !== set(draft, m.name) && set(applied, m.name) !== "")
      out.push({ text: `the DeckLink outputs of ${m.name} restart: black for about a second`, warn: true });
  }
  return out;
}
function oldWire(r) {
  const was = undo.at(-1)?.routes.find((a) => key(a) === key(r));
  return was?.on && (!r.on || was.me !== r.me || was.feed !== r.feed) ? was : null;
}
function undoLast() {
  const u = undo.pop();
  if (!u) return;
  draft = u.routes.map((r) => ({ ...r }));
  showFps.draft = u.fps;
  sel = null;
  undoing = u.what;
  render();
}
function send() {
  const from = applied, want = copy(draft), fromFps = showFps.applied, fps = showFps.draft, what = changes().map((c) => c.text).join(" · "), back = undoing;
  undoing = null;
  sending = true;
  post("/api/outputs", { routes: want, ...fps !== fromFps ? { fps } : {} }).then((r) => r.json()).then((r) => {
    if (!r.ok && !r.partly) throw r.error;
    applied = want;
    showFps.applied = fps;
    if (back === null) {
      undo.push({ routes: from, fps: fromFps, what });
      undo.splice(0, undo.length - 50);
    }
    status = (back !== null ? "undone: " + back : what) + (r.ok ? "" : " · in part: " + r.error);
  }).catch((e) => {
    draft = copy(from);
    showFps.draft = fromFps;
    sel = null;
    status = "not changed: " + (typeof e === "string" ? e : "switcher not reachable");
  }).then(() => {
    sending = false;
    sends++;
    render();
  });
}

// src/ui/setup/main.js
$("fps").onchange = () => setFps(+$("fps").value);
$("undo").onclick = undoLast;
setInterval(refreshDown, 2e3);
window.addEventListener("resize", () => requestAnimationFrame(drawWires));
load();
