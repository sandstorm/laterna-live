use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::js::round_half_up;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use std::rc::Rc;
use super::blue_noise::add_noise;
use super::oklab::{lin2srgb, oklab_to_rgb, rgb_to_oklab};

const DEFAULT_GRADIENT: &str = "{\"keys\" : [{\"pos\":0,\"r\":0,\"g\":0,\"b\":0},{\"pos\":1,\"r\":1,\"g\":1,\"b\":1}]}";

struct GradientTexture {
    grad: PortId,
    dir: PortId,
    smoothstep: PortId,
    step: PortId,
    flip: PortId,
    srgb: PortId,
    oklab: PortId,
    size: PortId,
    filter: PortId,
    wrap: PortId,
    noise: PortId,
    random: PortId,
    alpha: PortId,
    tex: PortId,
    tex_mask: PortId,
    colors: PortId,
    colors_pos: PortId,
    pending: bool,
}

pub fn gradient_texture(b: &mut Builder) -> Box<dyn Op> {
    let op = GradientTexture {
        grad: b.in_string("Gradient", DEFAULT_GRADIENT),
        dir: b.in_string("Direction", "X"),
        smoothstep: b.in_bool("Smoothstep", false),
        step: b.in_bool("Step", false),
        flip: b.in_bool("Flip", false),
        srgb: b.in_bool("sRGB", false),
        oklab: b.in_bool("Oklab", false),
        size: b.in_float("Size", 256.0),
        filter: b.in_string("filter", "linear"),
        wrap: b.in_string("wrap", "clamp to edge"),
        noise: b.in_float("Dither", 0.0),
        random: {
            b.in_array("Gradient Array");
            b.in_trigger("Randomize Colors")
        },
        alpha: b.in_string("Alpha", "Mask"),
        tex: b.out_texture("Texture"),
        tex_mask: b.out_texture("Alpha Mask"),
        colors: b.out_array("Colors"),
        colors_pos: b.out_array("Colors Pos"),
        pending: true,
    };
    b.before_frame();
    Box::new(op)
}

#[derive(Clone, Copy)]
struct Key {
    pos: f64,
    r: f64,
    g: f64,
    b: f64,
    a: Option<f64>,
}

/// assignment to a Uint8Array element (ToUint8)
fn u8js(v: f64) -> u8 {
    if !v.is_finite() { 0 } else { (v.trunc() as i64).rem_euclid(256) as u8 }
}

fn smooth_step(p: f64) -> f64 {
    let x = p.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// CABLES.map(x, a, b, 0, 1) with clamping (a <= b here)
fn map01(x: f64, a: f64, b: f64) -> f64 {
    if x >= b {
        return 1.0;
    }
    if x <= a {
        return 0.0;
    }
    (x - a) / (b - a)
}

fn parse_keys(s: &str) -> Option<Vec<Key>> {
    let v: serde_json::Value = serde_json::from_str(s).ok()?;
    let keys = v.get("keys")?.as_array()?;
    let num = |k: &serde_json::Value, n: &str| k.get(n).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
    Some(
        keys.iter()
            .map(|k| Key { pos: num(k, "pos"), r: num(k, "r"), g: num(k, "g"), b: num(k, "b"), a: k.get("a").and_then(|v| v.as_f64()) })
            .collect(),
    )
}

impl GradientTexture {
    fn keys(&self, e: &Engine) -> Option<Vec<Key>> {
        let s = e.get(self.grad).as_str();
        if s.is_empty() {
            return None;
        }
        parse_keys(&s)
    }

    fn build(&mut self, e: &mut Engine) {
        let Some(keys) = self.keys(e) else { return };
        let width = e.limit("GradientTexture size", round_half_up(e.num(self.size)), e.cgl.max_tex_size as f64);
        let width = if width < 4.0 || width.is_nan() { 4usize } else { width as usize };
        let filter = match e.get(self.filter).as_str().as_str() { "nearest" => Filter::Nearest, "mipmap" => Filter::Mipmap, _ => Filter::Linear };
        let wrap = match e.get(self.wrap).as_str().as_str() { "repeat" => Wrap::Repeat, "mirrored repeat" => Wrap::MirroredRepeat, _ => Wrap::ClampToEdge };
        let (step, smooth, flip, oklab) = (e.bool(self.step), e.bool(self.smoothstep), e.bool(self.flip), e.bool(self.oklab));
        let alpha_in_col = e.get(self.alpha).as_str() == "combined";

        let mut pixels = vec![0u8; width * 4];
        let mut pixels_alpha = vec![0u8; width * 4];
        let wf = width as f64;
        for i in 0..keys.len().saturating_sub(1) {
            let (ka, kb) = (keys[i], keys[i + 1]);
            let mut x = ka.pos * wf;
            while x < kb.pos * wf {
                let mut p = map01(x, ka.pos * wf, kb.pos * wf);
                if step {
                    p = round_half_up(p);
                }
                if smooth {
                    p = smooth_step(p);
                }
                x = round_half_up(x);
                let xx = if flip { wf - x - 1.0 } else { x };
                if xx >= 0.0 && xx < wf {
                    let o = xx as usize * 4;
                    let rgb = if oklab {
                        let la = rgb_to_oklab(ka.r, ka.g, ka.b);
                        let lb = rgb_to_oklab(kb.r, kb.g, kb.b);
                        oklab_to_rgb(p * lb[0] + (1.0 - p) * la[0], p * lb[1] + (1.0 - p) * la[1], p * lb[2] + (1.0 - p) * la[2])
                    } else {
                        [p * kb.r + (1.0 - p) * ka.r, p * kb.g + (1.0 - p) * ka.g, p * kb.b + (1.0 - p) * ka.b]
                    };
                    for c in 0..3 {
                        pixels[o + c] = u8js(round_half_up(rgb[c] * 255.0));
                    }
                    if let (Some(aa), Some(ab)) = (ka.a, kb.a) {
                        let alpha = round_half_up((p * ab + (1.0 - p) * aa) * 255.0);
                        pixels[o + 3] = if alpha_in_col { u8js(alpha) } else { 255 };
                        let m = u8js(round_half_up(alpha * 255.0));
                        pixels_alpha[o..o + 3].fill(m);
                        pixels_alpha[o + 3] = 255;
                    } else {
                        pixels[o + 3] = 255;
                    }
                }
                x += 1.0;
            }
        }
        if e.bool(self.srgb) {
            for px in pixels.chunks_mut(4) {
                for c in &mut px[..3] {
                    *c = u8js(lin2srgb(*c));
                }
            }
        }

        let amount = e.num(self.noise);
        let dir = e.get(self.dir).as_str();
        let (w, h, mut rgba, mask) = match dir.as_str() {
            "X" => (width, 1, pixels, pixels_alpha),
            "Y" => (1, width, pixels, pixels_alpha),
            "Radial" | "XX" | "YY" | "XY" | "YX" => {
                let mut rp = vec![0u8; width * width * 4];
                let mut ra = vec![0u8; width * width * 4];
                for x in 0..width {
                    for y in 0..width {
                        let (dst, src) = match dir.as_str() {
                            "Radial" => {
                                let dx = x as f64 - (wf - 1.0) / 2.0;
                                let dy = y as f64 - (wf - 1.0) / 2.0;
                                let mut pos = (dx * dx + dy * dy).sqrt() / wf * 2.0;
                                if smooth {
                                    pos = smooth_step(pos);
                                }
                                let aa = (round_half_up(pos * wf) as usize * 4).min(width * 4 - 4);
                                ((x + y * width) * 4, aa)
                            }
                            "XX" => ((x + y * width) * 4, x * 4),
                            "YY" => ((y + x * width) * 4, x * 4),
                            _ => {
                                let xx = if dir == "YX" { width - x - 1 } else { x };
                                ((x + y * width) * 4, round_half_up((xx + y) as f64 / 2.0) as usize * 4)
                            }
                        };
                        rp[dst..dst + 4].copy_from_slice(&pixels[src..src + 4]);
                        ra[dst..dst + 3].copy_from_slice(&pixels_alpha[src..src + 3]);
                        ra[dst + 3] = 255;
                    }
                }
                (width, width, rp, ra)
            }
            _ => return,
        };
        add_noise(&mut rgba, w, h, amount);

        // initFromData flips rows
        let flip_rows = |d: &[u8]| -> Vec<u8> { d.chunks(w * 4).rev().flatten().copied().collect() };
        let tex = Texture::new(&e.cgl.gl, w as i32, h as i32, filter, wrap, PixelFormat::Rgba8, Some(&flip_rows(&rgba)));
        let tex_alpha = Texture::new(&e.cgl.gl, w as i32, h as i32, filter, wrap, PixelFormat::Rgba8, Some(&flip_rows(&mask)));

        let n = keys.len().saturating_sub(1);
        let colors: Vec<f64> = keys[..n].iter().flat_map(|k| [k.r, k.g, k.b]).collect();
        let pos: Vec<f64> = keys[..n].iter().map(|k| k.pos).collect();
        e.set(self.colors, Value::Arr(Rc::new(colors)));
        e.set(self.colors_pos, Value::Arr(Rc::new(pos)));
        e.set_texture(self.tex, Some(tex));
        e.set_texture(self.tex_mask, Some(tex_alpha));
    }

    /// Randomize Colors: new random rgb per key, written back to the Gradient port
    fn randomize(&mut self, e: &mut Engine) {
        let Some(keys) = self.keys(e) else { return };
        let mut out = vec![];
        for k in keys {
            let (r, g, b) = (e.random.next(), e.random.next(), e.random.next());
            let mut o = serde_json::json!({ "pos": k.pos, "r": r, "g": g, "b": b });
            if let Some(a) = k.a {
                o["a"] = serde_json::json!(a);
            }
            out.push(o);
        }
        let s = serde_json::json!({ "keys": out }).to_string();
        e.set(self.grad, Value::Str(s.into()));
        self.pending = true;
    }
}

impl Op for GradientTexture {
    fn changed(&mut self, _e: &mut Engine, _p: PortId) {
        self.pending = true;
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p == self.random {
            self.randomize(e);
        }
    }
    fn before_frame(&mut self, e: &mut Engine, _now: f64) {
        if self.pending {
            self.pending = false;
            self.build(e);
        }
    }
}
