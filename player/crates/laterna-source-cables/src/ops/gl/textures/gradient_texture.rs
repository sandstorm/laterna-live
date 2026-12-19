//! Ops.Gl.GradientTexture: a gradient (JSON keys) rendered into a 1D or 2D texture plus an alpha mask.
//! The JS op fills Uint8Arrays (writes wrap modulo 256, out-of-range indices are dropped) and uploads
//! them with initFromData, which flips rows (UNPACK_FLIP_Y). It builds on the next frame
//! (addNextFrameOnceCallback), here in Op::before_frame.

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::js::round_half_up;
use crate::texture::{Filter, PixelFormat, Texture, Wrap};
use std::rc::Rc;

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

fn rgb_to_oklab(r: f64, g: f64, b: f64) -> [f64; 3] {
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        l * 0.2104542553 + m * 0.7936177850 + s * -0.0040720468,
        l * 1.9779984951 + m * -2.4285922050 + s * 0.4505937099,
        l * 0.0259040371 + m * 0.7827717662 + s * -0.8086757660,
    ]
}

fn oklab_to_rgb(ll: f64, a: f64, b: f64) -> [f64; 3] {
    let l = (ll + a * 0.3963377774 + b * 0.2158037573).powi(3);
    let m = (ll + a * -0.1055613458 + b * -0.0638541728).powi(3);
    let s = (ll + a * -0.0894841775 + b * -1.2914855480).powi(3);
    let c = |v: f64| v.max(0.0).min(1.0);
    [
        c(l * 4.0767416621 + m * -3.3077115913 + s * 0.2309699292),
        c(l * -1.2684380046 + m * 2.6097574011 + s * -0.3413193965),
        c(l * -0.0041960863 + m * -0.7034186147 + s * 1.7076147010),
    ]
}

fn lin2srgb(v: u8) -> f64 {
    let r = v as f64 / 255.0;
    (if r < 0.0031308 { 12.92 * r } else { 1.055 * r.powf(0.41666) - 0.055 }) * 255.0
}

static BLUENOISE: [u8; 1024] = [221, 125, 40, 94, 163, 50, 214, 174, 69, 229, 135, 79, 25, 92, 217, 129, 103, 155, 16, 237, 168, 75, 212, 126, 203, 157, 104, 223, 50, 96, 115, 189, 0, 104, 199, 16, 185, 242, 83, 26, 123, 95, 191, 175, 247, 159, 32, 170, 0, 88, 203, 133, 106, 46, 227, 14, 35, 246, 66, 20, 240, 205, 36, 159, 74, 252, 148, 231, 132, 117, 6, 145, 254, 39, 222, 5, 111, 46, 67, 197, 228, 116, 181, 66, 25, 245, 98, 139, 172, 89, 190, 149, 127, 177, 64, 138, 210, 169, 58, 28, 70, 100, 206, 188, 164, 107, 60, 150, 203, 126, 235, 142, 56, 249, 38, 222, 148, 178, 195, 56, 115, 230, 45, 108, 7, 84, 234, 21, 44, 90, 110, 216, 178, 37, 226, 53, 14, 77, 212, 31, 86, 180, 100, 23, 82, 14, 162, 93, 122, 6, 81, 156, 24, 209, 75, 255, 163, 218, 196, 121, 237, 187, 9, 152, 247, 136, 158, 91, 128, 232, 169, 137, 251, 10, 216, 154, 188, 131, 211, 71, 200, 34, 236, 216, 129, 13, 179, 136, 32, 54, 99, 146, 33, 131, 202, 49, 84, 18, 64, 197, 245, 114, 21, 193, 52, 74, 118, 44, 243, 105, 173, 50, 252, 110, 63, 166, 41, 102, 199, 62, 117, 184, 15, 77, 250, 162, 69, 120, 231, 107, 213, 2, 177, 43, 67, 102, 159, 238, 171, 206, 64, 29, 233, 10, 151, 135, 185, 87, 247, 147, 223, 91, 241, 152, 225, 175, 3, 102, 220, 25, 191, 170, 36, 143, 81, 152, 209, 224, 133, 35, 93, 2, 145, 87, 124, 193, 97, 22, 228, 1, 120, 51, 171, 8, 26, 210, 108, 48, 205, 59, 179, 92, 147, 253, 124, 99, 237, 186, 11, 120, 19, 181, 229, 112, 198, 160, 220, 76, 42, 210, 160, 71, 202, 31, 78, 190, 130, 67, 86, 138, 115, 156, 243, 14, 46, 74, 57, 219, 28, 51, 90, 250, 59, 81, 140, 47, 255, 17, 58, 181, 243, 114, 56, 178, 239, 139, 228, 156, 251, 40, 167, 232, 28, 38, 82, 136, 206, 161, 9, 196, 106, 139, 167, 204, 150, 195, 218, 70, 172, 35, 132, 103, 146, 27, 89, 128, 16, 107, 96, 57, 119, 201, 15, 187, 239, 126, 194, 225, 112, 182, 234, 131, 174, 240, 72, 39, 109, 29, 8, 100, 122, 207, 231, 4, 166, 224, 198, 153, 217, 44, 183, 212, 4, 93, 143, 72, 99, 172, 64, 0, 97, 34, 85, 66, 20, 208, 3, 125, 243, 164, 186, 235, 156, 82, 191, 67, 248, 49, 80, 10, 253, 68, 23, 162, 244, 179, 49, 215, 24, 151, 246, 51, 214, 153, 251, 118, 45, 157, 98, 224, 53, 88, 134, 62, 42, 23, 116, 94, 140, 33, 121, 188, 169, 141, 113, 76, 33, 131, 227, 110, 11, 202, 78, 122, 168, 18, 141, 194, 221, 80, 187, 142, 177, 210, 18, 249, 144, 221, 180, 12, 201, 215, 106, 60, 91, 226, 200, 236, 150, 85, 61, 164, 185, 133, 42, 229, 187, 73, 55, 101, 27, 235, 59, 12, 35, 75, 113, 199, 101, 163, 237, 57, 152, 174, 234, 134, 1, 37, 53, 123, 193, 6, 208, 253, 34, 91, 145, 104, 8, 240, 211, 175, 129, 164, 109, 253, 123, 230, 171, 6, 50, 79, 27, 127, 73, 43, 19, 246, 161, 211, 103, 17, 172, 96, 46, 117, 70, 241, 219, 27, 162, 115, 88, 38, 4, 148, 204, 92, 189, 154, 63, 130, 217, 188, 111, 254, 208, 101, 86, 191, 144, 75, 180, 249, 65, 137, 233, 157, 18, 171, 192, 49, 66, 201, 137, 246, 218, 51, 71, 15, 43, 214, 29, 95, 239, 38, 139, 165, 7, 225, 124, 30, 59, 112, 221, 154, 28, 197, 217, 106, 58, 85, 209, 128, 232, 151, 15, 79, 182, 120, 238, 168, 134, 81, 248, 146, 173, 16, 88, 195, 65, 150, 183, 205, 242, 11, 41, 89, 126, 80, 8, 183, 121, 141, 3, 98, 180, 31, 108, 58, 196, 97, 24, 222, 107, 198, 2, 116, 70, 207, 52, 230, 22, 109, 47, 80, 165, 132, 199, 235, 170, 52, 148, 247, 165, 23, 242, 74, 45, 254, 170, 226, 155, 36, 142, 179, 60, 158, 48, 182, 223, 154, 124, 98, 178, 250, 140, 5, 231, 96, 68, 19, 116, 204, 32, 227, 43, 200, 113, 161, 213, 122, 87, 0, 130, 248, 77, 13, 241, 92, 229, 30, 102, 13, 244, 77, 160, 33, 209, 119, 55, 176, 143, 190, 255, 103, 71, 93, 186, 62, 223, 145, 12, 189, 68, 202, 47, 211, 114, 192, 41, 127, 203, 141, 65, 189, 40, 135, 198, 61, 89, 222, 158, 24, 216, 45, 1, 157, 213, 130, 239, 83, 104, 26, 55, 134, 238, 29, 159, 95, 63, 167, 149, 7, 78, 255, 119, 166, 212, 1, 233, 19, 105, 186, 37, 244, 110, 86, 135, 56, 173, 11, 151, 36, 176, 196, 230, 94, 149, 109, 184, 226, 20, 236, 215, 105, 175, 22, 219, 52, 87, 111, 174, 128, 248, 149, 78, 125, 63, 184, 227, 242, 118, 22, 220, 138, 252, 119, 76, 168, 39, 250, 10, 136, 84, 123, 54, 69, 194, 37, 95, 147, 241, 73, 153, 48, 68, 7, 194, 17, 207, 161, 31, 76, 201, 90, 166, 69, 4, 48, 215, 21, 204, 57, 73, 176, 200, 30, 249, 155, 133, 233, 163, 9, 197, 32, 183, 220, 205, 137, 232, 167, 94, 144, 9, 105, 181, 44, 111, 207, 99, 132, 155, 182, 85, 127, 219, 147, 42, 97, 184, 5, 83, 208, 108, 61, 125, 228, 21, 100, 39, 90, 114, 53, 218, 41, 252, 129, 61, 234, 143, 30, 192, 245, 12, 112, 236, 101, 2, 244, 113, 165, 225, 118, 47, 20, 176, 251, 142, 84, 117, 160, 254, 177, 26, 238, 121, 72, 193, 213, 153, 13, 55, 173, 79, 224, 65, 140, 34, 195, 158, 54, 17, 206, 62, 144, 240, 190, 72, 40, 214, 54, 192, 5, 146, 60, 82, 185, 3, 138, 169, 25, 83, 245];

const BLUENOISE_SIZE: usize = 32;

fn noise(x: usize, y: usize) -> f64 {
    BLUENOISE[x % BLUENOISE_SIZE + (y % BLUENOISE_SIZE) * BLUENOISE_SIZE] as f64 / 255.0 - 0.5
}

/// addNoise: swaps each pixel's rgb with a blue-noise-offset neighbour, in place
fn add_noise(px: &mut [u8], w: usize, h: usize, amount: f64) {
    if amount == 0.0 {
        return;
    }
    for x in 0..w {
        for y in 0..h {
            let i = (x + y * w) * 4;
            let c1 = [px[i], px[i + 1], px[i + 2]];
            let mut off_x = (w as f64 / 8.0) * amount * noise(x, y);
            let mut off_y = (h as f64 / 8.0) * amount * noise(x + BLUENOISE_SIZE / 2, y + BLUENOISE_SIZE / 2);
            if h == 1 {
                off_y = 0.0;
            }
            if w == 1 {
                off_x = 0.0;
            }
            let yy = (y as f64 + round_half_up(off_y)).max(0.0).min(h as f64 - 1.0) as usize;
            let xx = (x as f64 + round_half_up(off_x)).max(0.0).min(w as f64 - 1.0) as usize;
            let j = (xx + yy * w) * 4;
            let c2 = [px[j], px[j + 1], px[j + 2]];
            px[i..i + 3].copy_from_slice(&c2);
            px[j..j + 3].copy_from_slice(&c1);
        }
    }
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

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.GradientTexture", gradient_texture);
}
