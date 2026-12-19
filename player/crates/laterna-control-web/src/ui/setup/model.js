// Outputs and feeds as the routing names them: an ME's feeds, DeckLink specs, an output's key.

/** an ME's feeds (route.rs): program, clean, one per key layer, all keys */
export function feedsOf(keys) {
  const pic = (k) => (k % 2 ? "k2" : "k1");
  return [
    { id: "program", label: "PROGRAM", desc: "everything on air", pic: ["bg", "k1", "k2"] },
    { id: "clean", label: "CLEAN", desc: "without the keys", pic: ["bg"] },
    ...Array.from({ length: keys }, (_, k) => ({ id: `key${k + 1}`, label: `KEY ${k + 1}`, desc: `key ${k + 1} alone, on transparent`, pic: [pic(k)] })),
    { id: "keys", label: "KEYS", desc: keys === 2 ? "both keys, on transparent" : "all keys, on transparent", pic: ["k1", "k2"] },
  ];
}
/** every feed name the routing may use (for labels): up to 8 keys */
export const FEEDS = feedsOf(8);
export const SIGNALS = {
  fill: "Fill (picture)",
  key: "Key (alpha as grey)",
  fillkey: "Fill + Key (2 connectors)",
  internal: "Card keys it over its input",
};

export const copy = (rs) => rs.map((r) => ({ ...r }));
export const key = (r) => r.window ? "window:" + r.me : r.decklink !== undefined ? "decklink:" + r.decklink.split(":")[0] : r.syphon !== undefined ? "syphon:" + r.syphon : "png:" + r.png;
export const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

export function parseDl(spec) {
  const [dev, ...rest] = spec.split(":");
  let mode = "1080p50", signal = "fill", psf = false;
  for (const p of rest) { if (SIGNALS[p]) signal = p; else if (p === "psf") psf = true; else if (p) mode = p; }
  return { dev, mode, signal, psf };
}
export const dlSpec = (d) => [d.dev, d.mode, d.signal].join(":") + (d.psf ? ":psf" : "");
/** frames per second of a DeckLink mode (1080i50: 25) */
export function modeFps(mode) { const m = mode.match(/^\d+([ip])([\d.]+)$/); return m ? +m[2] / (m[1] === "i" ? 2 : 1) : null; }
