//! Ops.Gl.ArrayToTexture_v2: an array's numbers as pixels.

use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;

// Ops.Gl.ArrayToTexture_v2 ---------------------------------------------------------------------------

struct ArrayToTexture {
    arr: PortId,
    stride: PortId,
    size_type: PortId,
    width: PortId,
    height: PortId,
    fill_up: PortId,
    flip: PortId,
    pixel: PortId,
    filter: PortId,
    wrap: PortId,
    next: PortId,
    tex_out: PortId,
    out_w: PortId,
    out_h: PortId,
    needs_update: bool,
    /// the pixels buffer survives updates until the array or a setting changes (arrayResized)
    pixels: Vec<f64>,
    resized: bool,
}

pub fn array_to_texture_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("Update");
    let arr = b.in_array("array");
    let stride = b.in_string("Source Structure", "RGBA");
    let size_type = b.in_string("Size", "Manual");
    let width = b.in_float("width", 32.0);
    let height = b.in_float("height", 32.0);
    let fill_up = b.in_bool("Fill Up", false);
    let flip = b.in_bool("Flip", false);
    let pixel = b.in_string("Pixel Format", "RGBA 32bit float");
    let filter = b.in_string("Filter", "nearest");
    let wrap = b.in_string("Wrap", "repeat");
    let next = b.out_trigger("Next");
    let tex_out = b.out_texture("Texture out");
    let out_w = b.out_number("Tex Width");
    let out_h = b.out_number("Tex Height");
    Box::new(ArrayToTexture { arr, stride, size_type, width, height, fill_up, flip, pixel, filter, wrap, next, tex_out, out_w, out_h, needs_update: true, pixels: vec![0.0; 8], resized: true })
}

impl Op for ArrayToTexture {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if [self.flip, self.stride, self.size_type, self.arr, self.filter, self.pixel, self.wrap, self.width, self.fill_up, self.height].contains(&p) {
            self.needs_update = true;
            self.resized = true;
        }
    }
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        use crate::texture::{Filter, PixelFormat, Texture, Wrap};
        if !self.needs_update {
            return e.trigger(self.next);
        }
        let max = e.cgl.max_tex_size as f64;
        let mut w = e.limit("ArrayToTexture width", e.num(self.width), max);
        let mut h = e.limit("ArrayToTexture height", e.num(self.height), max);
        let stride = match e.get(self.stride).as_str().as_str() {
            "RGBA" => 4usize,
            "MONO" => 1,
            _ => 3,
        };
        let pf = e.get(self.pixel).as_str().to_string();
        let is_fp = pf.contains("float");
        let data = match e.get(self.arr) {
            Value::Arr(a) => Some(a.clone()),
            _ => None,
        };
        let Some(data) = data.filter(|_| w > 0.0 && h > 0.0) else {
            let empty = e.cgl.empty_texture();
            e.set_texture(self.tex_out, Some(empty));
            return;
        };
        let len = data.len() as f64;
        match e.get(self.size_type).as_str().as_str() {
            "Square" => {
                w = (len / stride as f64).sqrt().ceil();
                h = w;
            }
            "Row" => {
                w = len / stride as f64;
                h = 1.0;
            }
            "Column" => {
                h = len / stride as f64;
                w = 1.0;
            }
            _ => {}
        }
        let (wi, hi) = (w.max(0.0) as usize, h.max(0.0) as usize);
        if self.resized {
            self.pixels = vec![0.0; wi * hi * 4];
            self.resized = false;
        }
        let mut num = len / stride as f64;
        if e.bool(self.fill_up) {
            num = w * h;
        }
        // typed array stores: out of range writes are dropped, Uint8Array keeps v mod 256 (NaN -> 0)
        let store = |px: &mut Vec<f64>, i: usize, v: f64| {
            if i < px.len() {
                px[i] = if is_fp { v as f32 as f64 } else if v.is_finite() { (v.trunc() as i64).rem_euclid(256) as f64 } else { 0.0 };
            }
        };
        let mut i = 0usize;
        while (i as f64) < num {
            for j in 0..stride {
                let mut v = if data.is_empty() { f64::NAN } else { data[(i * stride + j) % data.len()] };
                if !is_fp {
                    v *= 255.0;
                }
                store(&mut self.pixels, i * 4 + j, v);
            }
            let one = if is_fp { 1.0 } else { 255.0 };
            if stride == 1 {
                let v = self.pixels.get(i * 4).copied().unwrap_or(f64::NAN);
                store(&mut self.pixels, i * 4 + 1, v);
                store(&mut self.pixels, i * 4 + 2, v);
                store(&mut self.pixels, i * 4 + 3, one);
            }
            if stride == 3 {
                store(&mut self.pixels, i * 4 + 3, one);
            }
            i += 1;
        }
        let mut px = self.pixels.clone();
        let flipped = e.bool(self.flip);
        if flipped {
            // reversed pixel order (a Float32Array from here on)
            let n = px.len();
            let mut f = vec![0.0; n];
            for k in (0..n.saturating_sub(3)).step_by(4) {
                f[n - k - 4..n - k].copy_from_slice(&px[k..k + 4]);
            }
            px = f;
            self.pixels = px.clone();
        }
        let filter = match e.get(self.filter).as_str().as_str() {
            "linear" => Filter::Linear,
            "mipmap" => Filter::Mipmap,
            _ => Filter::Nearest,
        };
        let wrap = match e.get(self.wrap).as_str().as_str() {
            "mirrored repeat" => Wrap::MirroredRepeat,
            "clamp to edge" => Wrap::ClampToEdge,
            _ => Wrap::Repeat,
        };
        let format = PixelFormat::from_str(&pf);
        // UNPACK_FLIP_Y: the first row of the data ends up at the top
        let row = wi * 4;
        let rows: Vec<f64> = if row == 0 { vec![] } else { px.chunks(row).rev().flatten().copied().collect() };
        let tex = if is_fp {
            let f: Vec<f32> = rows.iter().map(|v| *v as f32).collect();
            Texture::from_f32(&e.cgl.gl, wi as i32, hi as i32, filter, wrap, format, &f)
        } else if flipped {
            // a Float32Array for an UNSIGNED_BYTE texture: WebGL rejects the upload
            Texture::new(&e.cgl.gl, wi as i32, hi as i32, filter, wrap, format, None)
        } else {
            let u: Vec<u8> = rows.iter().map(|v| *v as u8).collect();
            Texture::new(&e.cgl.gl, wi as i32, hi as i32, filter, wrap, format, Some(&u))
        };
        e.set_num(self.out_w, w);
        e.set_num(self.out_h, h);
        e.set_texture(self.tex_out, Some(tex));
        e.trigger(self.next);
        self.needs_update = false;
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ArrayToTexture_v2", array_to_texture_v2);
}
