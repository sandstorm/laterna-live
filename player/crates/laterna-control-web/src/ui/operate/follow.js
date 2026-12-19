// What a value follows: fixed, the beat (a curve over some beats) or the sound (a band's level or its hits); chosen in a flyout.
import { $, el } from "../common.js";
import { state, message } from "./link.js";
import { fly, placeFly } from "./flyout.js";
import { numberInput, toHex, fromHex, fmt } from "./widgets.js";

const CURVE_NAMES = [["sine", "sine"], ["triangle", "triangle"], ["square", "on / off"], ["up", "ramp up"], ["down", "ramp down"], ["hit", "hit"], ["random", "random value"], ["randomCurve", "random curve"]];
const BEAT_STEPS = [[0.25, "1/4"], [0.5, "1/2"], [1, "1"], [2, "2"], [4, "4"], [8, "8"], [16, "16"]];
const BAND_NAMES = [["bass", "bass"], ["mid", "mid"], ["high", "high"], ["all", "all"]];

// sent at most once a frame per value
const pendingAnims = new Map();
let animFrame = 0;
function setAnim(id, name, anim) {
  pendingAnims.set(id + "\n" + name, { id, name, anim });
  if (!animFrame) animFrame = requestAnimationFrame(() => {
    animFrame = 0;
    for (const a of pendingAnims.values()) message({ anim: a });
    pendingAnims.clear();
  });
}

/** what a value follows, short, for its button */
export function followText(a) {
  if (!a) return "♩";
  const name = (list, v) => list.find(([x]) => x === v)?.[1] ?? v;
  if (a.mode === "beat") return `♩ ${a.curve === "randomColor" ? "any colour" : name(CURVE_NAMES, a.curve)} · ${name(BEAT_STEPS, a.beats)}`;
  return `≋ ${a.band}${!a.each || a.each === "level" ? "" : a.each === "switch" ? " · switch" : " · random"}`;
}

/** opens the choice of what the value follows */
export function followButton(e, p) {
  const b = el("button", "fb", followText(e.anims?.[p.name]));
  b.title = "fixed, or follow the beat or the sound";
  b.onclick = () => {
    // (the strip is rebuilt with each choice: the flyout stays where its button was)
    if (fly($("flyfollow"), b)) followEditor(e.id, p, b.getBoundingClientRect());
  };
  return b;
}

/** fixed / beat / audio; curve and beats, or band and what a hit does; hard or soft; the two ends */
function followEditor(id, p, at) {
  const panel = $("flyfollow"), color = p.kind === "color";
  const entry = () => state.entries.find((x) => x.id === id);
  const a0 = entry()?.anims?.[p.name];
  let a = a0 ? { ...a0 } : null;
  const save = () => setAnim(id, p.name, a ? { ...a } : null);
  const seg = (list, value, pick) => {
    const d = el("div", "mseg");
    for (const [v, text] of list) {
      const b = el("button", v === value ? "on" : "", text);
      b.onclick = () => { pick(v); save(); draw(); };
      d.append(b);
    }
    return d;
  };
  /** the ends at first: from where it stands to the farther end; for a colour to its opposite */
  const ends = () => {
    const now = entry()?.values?.[p.name] ?? p.default;
    if (color) { const c = [0, 1, 2].map((k) => +(now?.[k] ?? 0)), alpha = now?.[3] ?? 1; return { from: [...c, alpha], to: [...c.map((x) => 1 - x), alpha] }; }
    const cur = +now || 0, min = p.min ?? Math.min(0, cur), max = p.max ?? (Math.max(cur * 2, 0) || 1);
    return { from: cur, to: max - cur >= cur - min ? max : min };
  };
  const draw = () => {
    const title = (t) => el("h4", "", t);
    const parts = [title(p.label), seg([["fixed", "fixed"], ["beat", "♩ beat"], ["audio", "≋ audio"]], a?.mode ?? "fixed", (mode) => {
      const keep = a ? { from: a.from, to: a.to, soft: !!a.soft } : { ...ends(), soft: false };
      a = mode === "fixed" ? null : mode === "beat" ? { mode, curve: color ? "randomColor" : "sine", beats: color ? 1 : 4, ...keep } : { mode, band: "bass", each: color ? "randomColor" : "level", ...keep };
    })];
    if (a) {
      const any = color ? [["randomColor", "any colour"]] : [];
      let steps;
      if (a.mode === "beat") {
        steps = a.curve === "random" || a.curve === "randomColor";
        parts.push(title("curve"), seg([...CURVE_NAMES.map(([v, t]) => [v, v === "random" && color ? "random between" : t]), ...any], a.curve, (v) => { a.curve = v; }),
          title("beats"), seg(BEAT_STEPS, a.beats, (v) => { a.beats = v; }));
      } else {
        steps = !!a.each && a.each !== "level";
        parts.push(title("sound"), seg(BAND_NAMES, a.band, (v) => { a.band = v; }),
          title("it moves"), seg([["level", "with the level"], ["switch", "hit: switch"], ["random", color ? "hit: random between" : "hit: random"], ...(color ? [["randomColor", "hit: any colour"]] : [])], a.each ?? "level", (v) => { a.each = v; }));
      }
      if (steps) parts.push(title("change"), seg([[false, "hard"], [true, "soft"]], !!a.soft, (v) => { a.soft = v; }));
      if ((a.curve ?? a.each) !== "randomColor" || !steps) {
        const box = el("div", "ends");
        for (const k of ["from", "to"]) {
          const t = el("span");
          if (color) {
            const inp = el("input");
            inp.type = "color";
            inp.value = toHex(a[k]);
            t.textContent = k;
            inp.oninput = () => { a[k] = fromHex(inp.value, a[k][3]); save(); };
            box.append(t, inp);
          } else {
            const name = (v) => { t.textContent = `${k} ${fmt(v)}`; };
            name(a[k]);
            box.append(t, numberInput(p.min, p.max, a[k], (v) => { name(v); a[k] = v; save(); }));
          }
        }
        parts.push(title("between"), box);
      }
    }
    panel.replaceChildren(...parts);
    placeFly(panel, at);
  };
  draw();
}
