// Reference renderer for the "shaders" conformance suite (conformance/shaders): an ISF 2 shader (or Shadertoy
// Image-tab code, wrapped like ISF) in WebGL2, written from the ISF spec (isf.video), stepped by the frame
// protocol (lib/protocol.ts: __conf.step runs the rAF callbacks on the virtual clock; frame k at k / 60 s).
//
// The page: /shaderref/index.html?file=<shader file>&w=<width>&h=<height>; the case folder is mounted at /case
// (pictures for image inputs: <input name>.png|jpg|webp; IMPORTED: their PATH; Shadertoy: iChannel0..3.png),
// /case/case.json may hold {"params": {name: value}}. Audio inputs are silent (no audio input in a render).
"use strict";
(async () => {
  const conf = window.__conf;
  const fail = (m) => { conf.errors.push(String(m)); };
  let ready = false;
  conf.progress = () => (ready ? 1 : 0);
  conf.patch = () => null;

  const q = new URLSearchParams(location.search);
  const file = q.get("file");
  const W = +q.get("w"), H = +q.get("h");
  const canvas = document.getElementById("c");
  canvas.width = W; canvas.height = H;
  canvas.style.width = W + "px"; canvas.style.height = H + "px";
  const gl = canvas.getContext("webgl2", { alpha: true, premultipliedAlpha: false, antialias: false, preserveDrawingBuffer: true });
  if (!gl) return fail("no WebGL2");
  const floatTargets = !!gl.getExtension("EXT_color_buffer_float");

  const text = async (p) => { const r = await fetch(p); if (!r.ok) throw new Error(p + ": " + r.status); return r.text(); };
  const exists = async (p) => (await fetch(p, { method: "HEAD" })).ok;
  let src = await text("/case/" + file);
  let caseJson = {};
  try { caseJson = JSON.parse(await text("/case/case.json")); } catch (e) {}

  // Shadertoy: the Image tab as an ISF document (the channels are image inputs)
  const shadertoy = file.endsWith("image.glsl");
  if (shadertoy) {
    src = "/*" + JSON.stringify({ ISFVSN: "2", INPUTS: [0, 1, 2, 3].map((k) => ({ NAME: "iChannel" + k, TYPE: "image" })) }) + "*/\n" +
      "#define iResolution vec3(RENDERSIZE, 1.0)\n#define iTime TIME\n#define iGlobalTime TIME\n#define iTimeDelta TIMEDELTA\n" +
      "#define iFrame FRAMEINDEX\n#define iFrameRate (TIMEDELTA > 0.0 ? 1.0 / TIMEDELTA : 60.0)\n#define iDate DATE\n#define iMouse vec4(0.0)\n" +
      "#define iChannelTime float[4](TIME, TIME, TIME, TIME)\n" +
      "#define iChannelResolution vec3[4](vec3(IMG_SIZE(iChannel0), 1.0), vec3(IMG_SIZE(iChannel1), 1.0), vec3(IMG_SIZE(iChannel2), 1.0), vec3(IMG_SIZE(iChannel3), 1.0))\n" +
      src + "\nvoid main() {\n  vec4 c = vec4(0.0, 0.0, 0.0, 1.0);\n  mainImage(c, gl_FragCoord.xy);\n  gl_FragColor = vec4(c.rgb, 1.0);\n}\n";
  }

  // ---- the header
  const open = src.indexOf("/*"), close = src.indexOf("*/", open);
  if (open < 0 || close < 0) return fail("no ISF header");
  let header;
  const raw = src.slice(open + 2, close);
  try { header = JSON.parse(raw); } catch (e) {
    try { header = JSON.parse(raw.replace(/,(\s*[\]}])/g, "$1")); } catch (e2) { return fail("ISF header: " + e2); }
  }
  const body = src.slice(close + 2).split("\n").map((l) => (l.trim().startsWith("#version") ? "" : l)).join("\n");
  const inputs = header.INPUTS || [];
  const isImage = (i) => i.TYPE === "image" || i.TYPE === "audio" || i.TYPE === "audioFFT";
  const persistentV1 = Array.isArray(header.PERSISTENT_BUFFERS) ? header.PERSISTENT_BUFFERS : Object.keys(header.PERSISTENT_BUFFERS || {});
  const truthy = (v) => v === true || v === 1;
  let passes = (header.PASSES || []).map((p) => ({
    target: p.TARGET || null,
    persistent: truthy(p.PERSISTENT) || (!!p.TARGET && persistentV1.includes(p.TARGET)),
    float: truthy(p.FLOAT),
    width: p.WIDTH === undefined ? null : String(p.WIDTH),
    height: p.HEIGHT === undefined ? null : String(p.HEIGHT),
  }));
  if (!passes.length) passes = [{ target: null, persistent: false, float: false, width: null, height: null }];
  const imported = Array.isArray(header.IMPORTED) ? header.IMPORTED.map((v) => [v.NAME, v.PATH || ""])
    : Object.entries(header.IMPORTED || {}).map(([k, v]) => [v.NAME || k, v.PATH || ""]);

  // ---- values: DEFAULT (or IDENTITY), else the type's start; then the case's params
  const values = {};
  for (const i of inputs) {
    if (isImage(i)) continue;
    let d = i.DEFAULT !== undefined ? i.DEFAULT : i.IDENTITY;
    if (d === undefined) d = { event: false, bool: false, long: (i.VALUES || [0])[0], float: typeof i.MIN === "number" ? i.MIN : 0, point2D: [0, 0], color: [0, 0, 0, 1] }[i.TYPE];
    values[i.NAME] = d;
  }
  Object.assign(values, caseJson.params || {});

  // ---- GLSL ES 3.00
  const samplers = [];
  for (const i of inputs) if (isImage(i)) samplers.push(i.NAME);
  for (const [n] of imported) samplers.push(n);
  for (const p of passes) if (p.target && !samplers.includes(p.target)) samplers.push(p.target);
  const glslType = { event: "bool", bool: "bool", long: "int", float: "float", point2D: "vec2", color: "vec4" };
  let common = "precision highp float;\nprecision highp int;\nuniform int PASSINDEX;\nuniform vec2 RENDERSIZE;\nuniform float TIME;\nuniform float TIMEDELTA;\nuniform vec4 DATE;\nuniform int FRAMEINDEX;\n";
  for (const i of inputs) if (!isImage(i)) common += `uniform ${glslType[i.TYPE]} ${i.NAME};\n`;
  for (const n of samplers) common += `uniform sampler2D ${n};\n`;
  common += "#define IMG_SIZE(i) vec2(textureSize(i, 0))\n#define IMG_NORM_PIXEL(i, c) texture(i, c)\n#define IMG_PIXEL(i, c) texture(i, (c) / IMG_SIZE(i))\n" +
    "#define IMG_THIS_PIXEL(i) texture(i, isf_FragNormCoord)\n#define IMG_THIS_NORM_PIXEL(i) texture(i, isf_FragNormCoord)\n" +
    "#define texture2D texture\n#define texture2DRect texture\n#define texture2DProj textureProj\n#define vv_FragNormCoord isf_FragNormCoord\n";
  const fs = "#version 300 es\n" + common + "out vec4 isf_FragColor;\n#define gl_FragColor isf_FragColor\n#define varying in\nin vec2 isf_FragNormCoord;\n#line 1\n" + body;
  let vsBody = "void main() { isf_vertShaderInit(); }\n";
  if (!shadertoy) {
    const vsFile = file.replace(/\.fs$/, ".vs");
    if (vsFile !== file && (await exists("/case/" + vsFile))) vsBody = (await text("/case/" + vsFile)).split("\n").map((l) => (l.trim().startsWith("#version") ? "" : l)).join("\n");
  }
  const vs = "#version 300 es\n" + common + "#define varying out\n#define attribute in\nout vec2 isf_FragNormCoord;\n" +
    "void isf_vertShaderInit() {\n  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));\n  isf_FragNormCoord = p;\n  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);\n}\n#line 1\n" + vsBody;
  const shader = (type, s) => {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, s); gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh));
    return sh;
  };
  const prog = gl.createProgram();
  try {
    gl.attachShader(prog, shader(gl.VERTEX_SHADER, vs));
    gl.attachShader(prog, shader(gl.FRAGMENT_SHADER, fs));
  } catch (e) { return fail(e); }
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return fail(gl.getProgramInfoLog(prog));
  const loc = (n) => gl.getUniformLocation(prog, n);

  // ---- textures
  const newTex = (w, h, float, pixels) => {
    const t = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, t);
    if (float) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, w, h, 0, gl.RGBA, gl.HALF_FLOAT, null);
    else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels || null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return t;
  };
  const black = () => newTex(1, 1, false, new Uint8Array([0, 0, 0, 255]));
  /** a picture, bottom row first (as ISF samples it), straight alpha */
  const picture = async (path) => {
    const r = await fetch(path);
    if (!r.ok) { fail(path + ": " + r.status + " (black instead)"); return black(); }
    const bmp = await createImageBitmap(await r.blob(), { imageOrientation: "flipY", premultiplyAlpha: "none", colorSpaceConversion: "none" });
    const t = newTex(1, 1, false, null);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, bmp);
    return t;
  };
  const findPicture = async (name) => {
    for (const x of ["png", "jpg", "jpeg", "webp"]) if (await exists(`/case/${name}.${x}`)) return `/case/${name}.${x}`;
    return null;
  };
  const images = {};
  for (const [n, p] of imported) images[n] = p ? await picture("/case/" + p) : black();
  for (const i of inputs) {
    if (i.TYPE === "image") { const p = await findPicture(i.NAME); images[i.NAME] = p ? await picture(p) : black(); }
    else if (isImage(i)) {
      // silence: the waveform at the middle (0.5 -> 127), the spectrum at 0
      const n = Math.min(4096, Math.max(16, i.MAX || (i.TYPE === "audio" ? 512 : 256)));
      const v = i.TYPE === "audio" ? 127 : 0;
      const px = new Uint8Array(n * 4);
      for (let k = 0; k < n; k++) px.set([v, v, v, 255], k * 4);
      images[i.NAME] = newTex(n, 1, false, px);
    }
  }

  // ---- pass sizes: numbers, $WIDTH, $HEIGHT, $<input>, + - * / ( ), floor ceil round abs sqrt min max pow
  const evalSize = (expr, full) => {
    if (expr === null) return full;
    const vars = { WIDTH: W, HEIGHT: H };
    for (const [k, v] of Object.entries(values)) vars[k] = typeof v === "boolean" ? +v : v;
    const js = expr.replace(/\$([A-Za-z_][A-Za-z0-9_]*)/g, (_, n) => `(${vars[n] ?? NaN})`)
      .replace(/\b(floor|ceil|round|abs|sqrt|min|max|pow)\s*\(/g, "Math.$1(");
    if (/[^0-9+\-*/().,\sA-Za-z]/.test(js)) return full;
    let v;
    try { v = Function(`"use strict"; return (${js});`)(); } catch (e) { return full; }
    return Number.isFinite(v) ? Math.min(8192, Math.max(1, Math.round(v))) : full;
  };

  // ---- targets: two textures each (read, write), swapped after drawing
  const targets = {};
  const fbo = gl.createFramebuffer();
  const target = (p, w, h) => {
    let t = targets[p.target];
    if (t && t.w === w && t.h === h) return t;
    const float = p.float && floatTargets;
    t = { read: newTex(w, h, float), write: newTex(w, h, float), w, h, persistent: p.persistent };
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    for (const x of [t.read, t.write]) {
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, x, 0);
      gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
    }
    return (targets[p.target] = t);
  };

  const vao = gl.createVertexArray();
  let frameIndex = 0, lastTime = null;
  const fired = new Set();
  const draw = (time) => {
    const dt = lastTime === null ? 0 : Math.max(0, time - lastTime);
    lastTime = time;
    gl.useProgram(prog);
    gl.bindVertexArray(vao);
    gl.disable(gl.BLEND); gl.disable(gl.DEPTH_TEST); gl.disable(gl.CULL_FACE);
    gl.uniform1f(loc("TIME"), time);
    gl.uniform1f(loc("TIMEDELTA"), dt);
    const d = new Date();
    gl.uniform4f(loc("DATE"), d.getUTCFullYear(), d.getUTCMonth() + 1, d.getUTCDate(), d.getUTCHours() * 3600 + d.getUTCMinutes() * 60 + d.getUTCSeconds() + d.getUTCMilliseconds() / 1000);
    gl.uniform1i(loc("FRAMEINDEX"), frameIndex);
    for (const i of inputs) {
      if (isImage(i)) continue;
      const l = loc(i.NAME), v = values[i.NAME];
      if (!l) continue;
      const num = typeof v === "boolean" ? +v : +v || 0;
      switch (i.TYPE) {
        case "event": gl.uniform1i(l, fired.has(i.NAME) ? 1 : 0); break;
        case "bool": gl.uniform1i(l, num !== 0 ? 1 : 0); break;
        case "long": gl.uniform1i(l, Math.round(num)); break;
        case "float": gl.uniform1f(l, num); break;
        case "point2D": gl.uniform2f(l, +v[0] || 0, +v[1] || 0); break;
        case "color": gl.uniform4f(l, +v[0] || 0, +v[1] || 0, +v[2] || 0, v.length > 3 ? +v[3] : 1); break;
      }
    }
    let last = null;
    passes.forEach((p, k) => {
      const w = evalSize(p.width, W), h = evalSize(p.height, H);
      const t = p.target ? target(p, w, h) : null;
      // every sampler: pictures, the targets as the passes so far left them
      samplers.forEach((n, unit) => {
        const tex = images[n] || (targets[n] && targets[n].read);
        gl.activeTexture(gl.TEXTURE0 + unit);
        gl.bindTexture(gl.TEXTURE_2D, tex || null);
        gl.uniform1i(loc(n), unit);
      });
      gl.uniform1i(loc("PASSINDEX"), k);
      gl.uniform2f(loc("RENDERSIZE"), w, h);
      if (t) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
        gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t.write, 0);
        gl.viewport(0, 0, t.w, t.h);
        if (!t.persistent) { gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT); }
      } else {
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.viewport(0, 0, W, H);
        gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
      }
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      if (t) {
        [t.read, t.write] = [t.write, t.read];
        // a persistent buffer keeps its picture: the next frame draws over a copy of it
        if (t.persistent) {
          const r = gl.createFramebuffer();
          gl.bindFramebuffer(gl.READ_FRAMEBUFFER, r);
          gl.framebufferTexture2D(gl.READ_FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t.read, 0);
          gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, fbo);
          gl.framebufferTexture2D(gl.DRAW_FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t.write, 0);
          gl.blitFramebuffer(0, 0, t.w, t.h, 0, 0, t.w, t.h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
          gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
          gl.deleteFramebuffer(r);
        }
        last = t;
      } else last = null;
    });
    // the last pass drew into a buffer: that is the picture
    if (last) {
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, fbo);
      gl.framebufferTexture2D(gl.READ_FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, last.read, 0);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, null);
      gl.blitFramebuffer(0, 0, last.w, last.h, 0, 0, W, H, gl.COLOR_BUFFER_BIT, gl.LINEAR);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
    }
    fired.clear();
    frameIndex++;
  };
  const loop = (vt) => {
    try { draw((vt - 10000) / 1000); } catch (e) { fail(e && e.stack || e); }
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
  ready = true;
})().catch((e) => window.__conf.errors.push(String(e && e.stack || e)));
