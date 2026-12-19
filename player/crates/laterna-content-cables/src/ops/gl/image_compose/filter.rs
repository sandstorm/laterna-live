//! Ops.Gl.ImageCompose.*: blurs, sharpening, edges, lens effects and other filters.

use crate::cgl::{Shader, ShaderId, Stage, UniformValue};
use crate::engine::{Builder, Engine, Op, PortId};
use crate::ops::Registry;
use crate::ops::gl::image_compose::effect::{Ctx, DEFAULT_VERT, effect, Effect, MAX_PASSES, new_effect_with_vert, no_defines, no_pre, P, Spec, U};

fn f1(s: &mut Shader, name: &str, v: f64) {
    s.set_uniform(name, UniformValue::F1(v as f32));
}

pub static SHARPEN: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Sharpen",
    frag: shader!("ops/Ops.Gl.ImageCompose.Sharpen/att_sharpen.frag"),
    ports: &[P::Trigger("Render"), P::OutTrigger("Trigger"), P::Float("amount", 0.5)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "amount"), U::Computed("pX"), U::Computed("pY")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        f1(s, "pX", 1.0 / c.src.width as f64);
        f1(s, "pY", 1.0 / c.src.height as f64);
        true
    },
};

pub static DENOISE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Denoise",
    frag: shader!("ops/Ops.Gl.ImageCompose.Denoise/att_denoise.frag"),
    ports: &[P::Trigger("render"), P::Float("Exponent", 0.6), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("exponent", "Exponent"), U::Computed("texSize")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("texSize", UniformValue::F2([c.src.width as f32, c.src.height as f32]));
        true
    },
};

pub static EMBOSS: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Emboss",
    frag: shader!("ops/Ops.Gl.ImageCompose.Emboss/att_emboss.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Float("Strength", 4.0), P::Bool("Clear", true)],
    uniforms: &[U::Tex("tex", 0), U::F("strength", "Strength"), U::Computed("texSizeX"), U::Computed("texSizeY")],
    textures: &[],
    blend: None,
    defines: |c, s| s.toggle_define("CLEAR", c.bool("Clear")),
    pre: |c, s| {
        f1(s, "texSizeX", 1.0 / c.src.width as f64);
        f1(s, "texSizeY", 1.0 / c.src.height as f64);
        true
    },
};

pub static TO_NORMAL_MAP_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ToNormalMap_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.ToNormalMap_v2/att_tonormal.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Float("Strength", 4.0), P::Float("Step Multiplier", 1.0)],
    uniforms: &[U::Tex("tex", 0), U::F("strength", "Strength"), U::F("sizeMul", "Step Multiplier"), U::Computed("size")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("size", UniformValue::F2([1.0 / c.src.width as f32, 1.0 / c.src.height as f32]));
        true
    },
};

/// The JS sets span/reduceMul/reduceMin from onChange (span 8, reduceMul 8, reduceMin 128 at
/// construction) and width/height from the viewport (or the width/height ports) on render.
pub static FXAA: Spec = Spec {
    name: "Ops.Gl.ImageCompose.FXAA",
    frag: shader!("ops/Ops.Gl.ImageCompose.FXAA/att_fxaa.frag"),
    ports: &[
        P::Trigger("render"), P::OutTrigger("trigger"), P::Str("span", "8"), P::Float("reduceMin", 128.0), P::Float("reduceMul", 8.0),
        P::Bool("use viewport size", true), P::Float("width", 0.0), P::Float("height", 0.0),
    ],
    uniforms: &[U::Tex("tex", 0), U::Computed("FXAA_SPAN_MAX"), U::Computed("FXAA_REDUCE_MUL"), U::Computed("FXAA_REDUCE_MIN"), U::Computed("width"), U::Computed("height")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        let span = c.str("span");
        let span = span.trim().split('.').next().unwrap_or("").parse::<i64>().map(|v| v as f64).unwrap_or(f64::NAN);
        f1(s, "FXAA_SPAN_MAX", span);
        f1(s, "FXAA_REDUCE_MUL", 1.0 / c.num("reduceMul"));
        f1(s, "FXAA_REDUCE_MIN", 1.0 / c.num("reduceMin"));
        let vp = c.e.cgl.viewport;
        let (w, h) = if c.bool("use viewport size") { (vp[2] as f64, vp[3] as f64) } else { (c.num("width"), c.num("height")) };
        f1(s, "width", w);
        f1(s, "height", h);
        true
    },
};

pub static DITHER_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Dither_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Dither_v2/att_dither.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("threshold", 0.35), P::Float("strength", 2.0),
        P::Texture("Mask"), P::Str("Mask Src", "R"), P::OutTrigger("Trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::Tex("texMask", 1), U::F("amount", "Amount"), U::F("strength", "strength"), U::Computed("width"), U::Computed("height"), U::F("threshold", "threshold")],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("MASK", c.linked("Mask"));
        s.toggle_define("MASK_SRC_R", c.str("Mask Src") == "R");
        s.toggle_define("MASK_SRC_1R", c.str("Mask Src") == "1-R");
    },
    pre: |c, s| {
        f1(s, "width", c.src.width as f64);
        f1(s, "height", c.src.height as f64);
        true
    },
};

pub static VIGNETTE_V3: Spec = Spec {
    name: "vignette",
    frag: shader!("ops/Ops.Gl.ImageCompose.Vignette_v3/att_vignette.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::OutTrigger("Trigger"),
        P::Float("Strength", 1.0), P::Float("Radius", 0.3), P::Float("Sharp", 0.25), P::Float("Aspect", 1.0),
        P::Float("r", 0.0), P::Float("g", 0.0), P::Float("b", 0.0), P::Bool("Alpha", false),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::F("lensRadius1", "Radius"), U::F("aspect", "Aspect"),
        U::F("strength", "Strength"), U::F("sharp", "Sharp"), U::F3("vcol", ["r", "g", "b"]),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| s.toggle_define("ALPHA", c.bool("Alpha")),
    pre: no_pre,
};

pub static ROUND_CORNERS: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RoundCorners",
    frag: shader!("ops/Ops.Gl.ImageCompose.RoundCorners/att_roundcorners.frag"),
    ports: &[P::Trigger("render"), P::Float("radius", 0.25), P::Float("r", 0.0), P::Float("g", 0.0), P::Float("b", 0.0), P::Float("a", 1.0), P::OutTrigger("next")],
    uniforms: &[U::Tex("tex", 0), U::F("radius", "radius"), U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::F("a", "a"), U::Computed("width"), U::Computed("height")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        f1(s, "width", c.src.width as f64);
        f1(s, "height", c.src.height as f64);
        true
    },
};

pub static BORDER_V2: Spec = Spec {
    name: "border",
    frag: shader!("ops/Ops.Gl.ImageCompose.Border_v2/att_border.frag"),
    ports: &[
        P::Trigger("render"), P::Float("width", 0.1), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::OutTrigger("trigger"),
        P::Bool("Smooth", false), P::Random("r"), P::Random("g"), P::Random("b"),
        P::Float("Side A", 1.0), P::Float("Side B", 1.0), P::Float("Side C", 1.0), P::Float("Side D", 1.0),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"), U::Computed("aspect"), U::Bool("smoothed", "Smooth"), U::Computed("width"),
        U::F("r", "r"), U::F("g", "g"), U::F("b", "b"), U::Computed("mulSides"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: |c, s| {
        f1(s, "aspect", c.src.height as f64 / c.src.width as f64);
        f1(s, "width", c.num("width") / 2.0);
        let m = ["Side A", "Side B", "Side C", "Side D"].map(|p| c.num(p) as f32);
        s.set_uniform("mulSides", UniformValue::F4(m));
        true
    },
};

pub static PSEUDO_LENS_FLARES: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PseudoLensFlares",
    frag: shader!("ops/Ops.Gl.ImageCompose.PseudoLensFlares/att_lensflares.frag"),
    ports: &[
        P::Trigger("render"), P::Float("Ghosts", 1.0), P::Float("Num Ghosts", 3.0), P::Float("Dispersal", 0.5), P::Float("Halo", 1.0),
        P::Float("Halo Width", 0.5), P::Texture("Color Lookup"), P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::Tex("texLookup", 1), U::F("haloWidth", "Halo Width"), U::Computed("numGhosts"), U::F("dispersal", "Dispersal"), U::F("amountGhosts", "Ghosts"), U::F("amountHalo", "Halo")],
    textures: &[(1, "Color Lookup")],
    blend: None,
    defines: |c, s| s.toggle_define("TEX_LOOPUP", c.texture("Color Lookup")),
    pre: |c, s| {
        s.set_uniform("numGhosts", UniformValue::I1(c.num("Num Ghosts") as i32));
        true
    },
};

pub static LENS_SCRATCHES_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.LensScratches_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.LensScratches_v2/att_lensScratches.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("Offset X", 0.0), P::Float("Offset Y", 0.0),
        P::Float("Wavyness", 0.5), P::Float("scale", 10.0), P::Float("Layers", 4.0), P::Float("AA iterations", 4.0), P::Float("Frequency", 0.5),
        P::Float("Frequency step size", 0.5), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("uOffsetX", "Offset X"), U::F("uOffsetY", "Offset Y"), U::F("uWavyness", "Wavyness"), U::F("uScale", "scale"),
        U::Computed("uLayers"), U::F("uAntiAliasIterations", "AA iterations"), U::F("uFrequency", "Frequency"), U::F("uFrequencyStep", "Frequency step size"),
        U::Computed("uResWidth"), U::Computed("uResHeight"), U::Computed("uAspect"), U::F("amount", "Amount"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("uLayers", UniformValue::I1(c.num("Layers") as i32));
        f1(s, "uAspect", c.src.width as f64 / c.src.height as f64);
        f1(s, "uResWidth", c.src.width as f64);
        f1(s, "uResHeight", c.src.height as f64);
        true
    },
};

pub static ONE_PASS_BLUR: Spec = Spec {
    name: "onepassblur",
    frag: shader!("ops/Ops.Gl.ImageCompose.OnePassBlur/att_blur.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::AlphaMask, P::Float("Amount", 1.0), P::Float("Radius", 3.0), P::Texture("Mask"),
        P::Bool("Mask Invert", false), P::OutTrigger("Next"),
    ],
    uniforms: &[U::Tex("tex", 0), U::Computed("width"), U::F("amount", "Amount"), U::Computed("height"), U::F("radius", "Radius"), U::Tex("texMask", 1)],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        s.toggle_define("USE_MASK", c.linked("Mask"));
        s.toggle_define("MASK_INVERT", c.bool("Mask Invert"));
    },
    pre: |c, s| {
        f1(s, "width", c.src.width as f64);
        f1(s, "height", c.src.height as f64);
        true
    },
};

/// OnePassBlur has its own vertex shader (the Spec always uses the default one): swap the
/// effect's freshly added shader for one built from att_blur.vert, keeping its uniforms.
pub fn one_pass_blur(b: &mut Builder) -> Box<dyn Op> {
    let op = effect(b, &ONE_PASS_BLUR);
    let id = b.e.cgl.shaders.len() - 1;
    let vert = shader!("ops/Ops.Gl.ImageCompose.OnePassBlur/att_blur.vert");
    let mut s = Shader::new(ONE_PASS_BLUR.name, vert, ONE_PASS_BLUR.frag);
    s.uniforms = std::mem::take(&mut b.e.cgl.shaders[id].uniforms);
    b.e.cgl.shaders[id] = s;
    op
}

pub static LENS_DIRT_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.LensDirt_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.LensDirt_v2/att_lensDirt.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::AlphaMask, P::Float("Offset X", 0.0), P::Float("Offset Y", 0.0),
        P::Float("Zoom", 5.0), P::Float("Iterations", 50.0), P::Float("Seed", 1.0), P::Float("Spot edge", 0.5), P::Float("Gamma", 0.75), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("uOffsetX", "Offset X"), U::F("uOffsetY", "Offset Y"), U::F("uZoom", "Zoom"), U::Computed("uRandomSeed"),
        U::F("uSpotEdge", "Spot edge"), U::F("uGamma", "Gamma"), U::Computed("uAspect"), U::F("amount", "Amount"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", true)),
    defines: |c, s| {
        let its = c.num("Iterations").max(1.0).min(300.0);
        s.define("ITERATIONS", &format!("{its}"));
    },
    pre: |c, s| {
        s.set_uniform("uRandomSeed", UniformValue::I1(c.num("Seed") as i32));
        f1(s, "uAspect", c.src.width as f64 / c.src.height as f64);
        true
    },
};

pub static EDGE_DETECTION_V4: Spec = Spec {
    name: "Ops.Gl.ImageCompose.EdgeDetection_v4",
    frag: shader!("ops/Ops.Gl.ImageCompose.EdgeDetection_v4/att_edgedetect.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Strength", 4.0), P::Float("Width", 0.1), P::Float("Mul Color", 0.0), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("strength", "Strength"), U::F("width", "Width"), U::Computed("texWidth"), U::Computed("texHeight"), U::F("mulColor", "Mul Color")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        s.set_uniform("texWidth", UniformValue::F1(c.src.width as f32));
        s.set_uniform("texHeight", UniformValue::F1(c.src.height as f32));
        true
    },
};

fn mask_source_defines(c: &Ctx, s: &mut Shader, tex: &str, source: &str, inv: &str) {
    s.toggle_define("HAS_MASK", c.linked(tex));
    let m = c.str(source);
    for (d, v) in [("MASK_SRC_R", "R"), ("MASK_SRC_G", "G"), ("MASK_SRC_B", "B"), ("MASK_SRC_A", "A"), ("MASK_SRC_LUM", "Lum")] {
        s.toggle_define(d, m == v);
    }
    s.toggle_define("MASK_INV", c.bool(inv));
}

pub static WOBBLE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Wobble_v2",
    frag: shader!("ops/Ops.Gl.ImageCompose.Wobble_v2/att_wobble.frag"),
    ports: &[P::Trigger("Render"), P::Float("time", 0.0), P::Float("SpeedX", 4.0), P::Float("SpeedY", 8.0), P::Float("RepeatX", 11.0), P::Float("RepeatY", 11.0), P::Float("Multiply", 0.01), P::Texture("Amount Map"), P::Str("Source Amount Map", "R"), P::Bool("Invert Amount Map", false), P::OutTrigger("Trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("time", "time"), U::F("speedX", "SpeedX"), U::F("speedY", "SpeedY"), U::F("repeatX", "RepeatX"), U::F("repeatY", "RepeatY"), U::F("mul", "Multiply"), U::Tex("texMask", 1)],
    textures: &[(1, "Amount Map")],
    blend: None,
    defines: |c, s| mask_source_defines(c, s, "Amount Map", "Source Amount Map", "Invert Amount Map"),
    pre: no_pre,
};

pub static ZOOM_BLUR_V2: Spec = Spec {
    name: "zoomblur",
    frag: shader!("ops/Ops.Gl.ImageCompose.ZoomBlur_v2/att_zoomblur.frag"),
    ports: &[P::Trigger("render"), P::Float("Strength", 0.5), P::Float("Samples", 40.0), P::Float("X", 0.0), P::Float("Y", 0.0), P::Texture("Strength Map"), P::Str("Source Strength Map", "R"), P::Bool("Invert Strength Map", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("texMask", 1), U::F("x", "X"), U::F("y", "Y"), U::F("strength", "Strength")],
    textures: &[(1, "Strength Map")],
    blend: None,
    defines: |c, s| {
        mask_source_defines(c, s, "Strength Map", "Source Strength Map", "Invert Strength Map");
        s.define("NUM_SAMPLES", &format!("{}.0", c.num("Samples")));
    },
    pre: |c, _| c.num("Strength") > 0.0,
};

/// direction switch ("both" / "horizontal" / "vertical") -> (vertical pass, horizontal pass)
fn blur_passes(dir: &str) -> (bool, bool) {
    match dir {
        "horizontal" => (false, true),
        "vertical" => (true, false),
        _ => (true, true),
    }
}

// Ops.Gl.ImageCompose.Blur

struct Blur {
    amount: PortId,
    direction: PortId,
    fast: PortId,
    mask: PortId,
    next: PortId,
    shader: ShaderId,
}

pub fn blur(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let amount = b.in_float("amount", 10.0); // inFloat("amount") followed by amount.set(10)
    let direction = b.in_string("direction", "both");
    let fast = b.in_bool("Fast", true);
    let mut s = Shader::new("blur", DEFAULT_VERT, shader!("ops/Ops.Gl.ImageCompose.Blur/att_blur.frag"));
    for (name, v) in [("tex", UniformValue::Tex(0)), ("dirX", UniformValue::F1(0.0)), ("dirY", UniformValue::F1(0.0)), ("width", UniformValue::F1(0.0)), ("height", UniformValue::F1(0.0)), ("amount", UniformValue::F1(10.0)), ("imageMask", UniformValue::Tex(1))] {
        s.add_uniform(Stage::Undeclared, name, v);
    }
    let shader = b.e.cgl.add_shader(s);
    let mask = b.in_texture("mask");
    Box::new(Blur { amount, direction, fast, mask, next, shader })
}

impl Op for Blur {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        let mask = e.texture(self.mask);
        let src = fx.borrow().current_source();
        let (fast, amount) = (e.bool(self.fast), e.num(self.amount) as f32);
        {
            let s = &mut e.cgl.shaders[self.shader];
            s.toggle_define("FASTBLUR", fast);
            s.toggle_define("HAS_MASK", mask.is_some());
            s.set_uniform("amount", UniformValue::F1(amount));
            s.set_uniform("width", UniformValue::F1(src.width as f32));
            s.set_uniform("height", UniformValue::F1(src.height as f32));
        }
        let (vertical, horizontal) = blur_passes(&e.get(self.direction).as_str());
        e.cgl.push_shader(self.shader);
        for (on, dir) in [(vertical, [0.0, 1.0]), (horizontal, [1.0, 0.0])] {
            if !on {
                continue;
            }
            e.cgl.effect_bind();
            let src = fx.borrow().current_source();
            e.cgl.set_texture(0, src.tex);
            if let Some(m) = &mask {
                e.cgl.set_texture(1, m.tex);
            }
            let s = &mut e.cgl.shaders[self.shader];
            s.set_uniform("dirX", UniformValue::F1(dir[0]));
            s.set_uniform("dirY", UniformValue::F1(dir[1]));
            e.cgl.effect_finish();
        }
        e.cgl.pop_shader();
        e.trigger(self.next);
    }
}

// Ops.Gl.ImageCompose.FastBlur_v2

struct FastBlurV2 {
    passes: PortId,
    clamp: PortId,
    direction: PortId,
    mask: PortId,
    mask_invert: PortId,
    next: PortId,
    shader: ShaderId,
}

pub fn fast_blur_v2(b: &mut Builder) -> Box<dyn Op> {
    b.in_trigger("render");
    let next = b.out_trigger("trigger");
    let passes = b.in_float("Passes", 3.0);
    let clamp = b.in_bool("Clamp", false);
    let direction = b.in_string("direction", "both");
    let mask = b.in_texture("Mask");
    let mask_invert = b.in_bool("Mask Invert", false);
    let mut s = Shader::new("fastblur", shader!("ops/Ops.Gl.ImageCompose.FastBlur_v2/att_blur.vert"), shader!("ops/Ops.Gl.ImageCompose.FastBlur_v2/att_blur.frag"));
    for (name, v) in [("tex", UniformValue::Tex(0)), ("dirX", UniformValue::F1(0.0)), ("dirY", UniformValue::F1(0.0)), ("width", UniformValue::F1(0.0)), ("height", UniformValue::F1(0.0)), ("pass", UniformValue::F1(0.0)), ("amount", UniformValue::F1(3.0)), ("texMask", UniformValue::Tex(1))] {
        s.add_uniform(Stage::Undeclared, name, v);
    }
    let shader = b.e.cgl.add_shader(s);
    Box::new(FastBlurV2 { passes, clamp, direction, mask, mask_invert, next, shader })
}

impl Op for FastBlurV2 {
    fn triggered(&mut self, e: &mut Engine, _p: PortId) {
        let Some(fx) = e.cgl.current_effect.clone() else { return };
        let src = fx.borrow().current_source();
        let num_passes = e.limit("FastBlur passes", e.num(self.passes), MAX_PASSES);
        let mask = e.texture(self.mask);
        {
            let (linked, clamp, inv) = (e.is_linked(self.mask), e.bool(self.clamp), e.bool(self.mask_invert));
            let s = &mut e.cgl.shaders[self.shader];
            s.toggle_define("CLAMP", clamp);
            s.toggle_define("USE_MASK", linked);
            s.toggle_define("MASK_INVERT", inv);
            s.set_uniform("width", UniformValue::F1(src.width as f32));
            s.set_uniform("height", UniformValue::F1(src.height as f32));
            s.set_uniform("amount", UniformValue::F1(num_passes as f32));
        }
        if let Some(m) = &mask {
            e.cgl.set_texture(1, m.tex);
        }
        let (vertical, horizontal) = blur_passes(&e.get(self.direction).as_str());
        let mut i = 0.0;
        while i < num_passes {
            e.cgl.push_shader(self.shader);
            e.cgl.shaders[self.shader].set_uniform("pass", UniformValue::F1((i / num_passes) as f32));
            let step = (1.0 + i * i) as f32;
            for (on, dir) in [(vertical, [0.0, step]), (horizontal, [step, 0.0])] {
                if !on {
                    continue;
                }
                e.cgl.effect_bind();
                let src = fx.borrow().current_source();
                e.cgl.set_texture(0, src.tex);
                let s = &mut e.cgl.shaders[self.shader];
                s.set_uniform("dirX", UniformValue::F1(dir[0]));
                s.set_uniform("dirY", UniformValue::F1(dir[1]));
                e.cgl.effect_finish();
            }
            e.cgl.pop_shader();
            i += 1.0;
        }
        e.trigger(self.next);
    }
}

pub static CLARITY: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Clarity",
    frag: shader!("ops/Ops.Gl.ImageCompose.Clarity/att_clarity.frag"),
    ports: &[P::Trigger("Render"), P::OutTrigger("Trigger"), P::Float("amount", 0.5)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "amount")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static FOG_V4: Spec = Spec {
    name: "Fog",
    frag: shader!("ops/Ops.Gl.ImageCompose.Fog_v4/att_fog.frag"),
    ports: &[
        P::Trigger("render"), P::Blend("blendMode"), P::Float("Amount", 1.0), P::Texture("Depth Texture"), P::Texture("Gradient Texture"),
        P::Texture("Background Texture"), P::Float("Fog Start", 1.0), P::Float("Fog End", 8.0), P::Float("Fog Density", 1.0),
        P::Bool("Ignore Infinity", false), P::Float("nearplane", 0.1), P::Float("farplane", 20.0),
        P::Float("Fog R", 0.6), P::Float("Fog G", 0.6), P::Float("Fog B", 0.6), P::Float("Fog A", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::F("inAmount", "Amount"), U::Tex("tex", 0), U::Tex("texDepth", 1), U::Tex("texGradient", 2), U::Tex("texBg", 3),
        U::F("farPlane", "farplane"), U::F("nearPlane", "nearplane"), U::Computed("aspectRatio"), U::Computed("inFogColor"),
        U::F("inFogDensity", "Fog Density"), U::F("inFogStart", "Fog Start"), U::F("inFogEnd", "Fog End"),
    ],
    textures: &[(1, "Depth Texture"), (2, "Gradient Texture"), (3, "Background Texture")],
    blend: Some(("blendMode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        if !c.texture("Depth Texture") {
            return false;
        }
        s.set_uniform("aspectRatio", UniformValue::F1((c.src.height as f64 / c.src.width as f64) as f32));
        s.set_uniform("inFogColor", UniformValue::F4(["Fog R", "Fog G", "Fog B", "Fog A"].map(|p| c.num(p) as f32)));
        true
    },
};

/// Fog_v4 only updates its defines (background / gradient texture, Ignore Infinity) on a render
/// after one of its two colour textures changed (the flag is never reset).
struct FogV4 {
    fx: Effect,
    textures_changed: bool,
}

pub fn fog_v4(b: &mut Builder) -> Box<dyn Op> {
    let fx = new_effect_with_vert(b, &FOG_V4, shader!("ops/Ops.Gl.ImageCompose.Fog_v4/att_fog.vert"));
    Box::new(FogV4 { fx, textures_changed: false })
}

impl Op for FogV4 {
    fn changed(&mut self, _e: &mut Engine, p: PortId) {
        if p == self.fx.ports["Gradient Texture"] || p == self.fx.ports["Background Texture"] {
            self.textures_changed = true;
        }
    }

    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if e.cgl.current_effect.is_none() {
            return;
        }
        if self.textures_changed {
            let bg = e.texture(self.fx.ports["Background Texture"]).is_some();
            let inf = e.bool(self.fx.ports["Ignore Infinity"]);
            let grad = e.texture(self.fx.ports["Gradient Texture"]).is_some();
            let s = &mut e.cgl.shaders[self.fx.shader];
            s.toggle_define("HAS_BG_TEX", bg);
            s.toggle_define("IGNORE_INF", inf);
            s.toggle_define("HAS_GRADIENT_TEX", grad);
        }
        self.fx.triggered(e, p);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.Gl.ImageCompose.Blur", blur);
    r.insert("Ops.Gl.ImageCompose.Border_v2", |b| effect(b, &BORDER_V2));
    r.insert("Ops.Gl.ImageCompose.Clarity", |b| effect(b, &CLARITY));
    r.insert("Ops.Gl.ImageCompose.Denoise", |b| effect(b, &DENOISE));
    r.insert("Ops.Gl.ImageCompose.Dither_v2", |b| effect(b, &DITHER_V2));
    r.insert("Ops.Gl.ImageCompose.EdgeDetection_v4", |b| effect(b, &EDGE_DETECTION_V4));
    r.insert("Ops.Gl.ImageCompose.Emboss", |b| effect(b, &EMBOSS));
    r.insert("Ops.Gl.ImageCompose.FastBlur_v2", fast_blur_v2);
    r.insert("Ops.Gl.ImageCompose.Fog_v4", fog_v4);
    r.insert("Ops.Gl.ImageCompose.FXAA", |b| effect(b, &FXAA));
    r.insert("Ops.Gl.ImageCompose.LensDirt_v2", |b| effect(b, &LENS_DIRT_V2));
    r.insert("Ops.Gl.ImageCompose.LensScratches_v2", |b| effect(b, &LENS_SCRATCHES_V2));
    r.insert("Ops.Gl.ImageCompose.OnePassBlur", one_pass_blur);
    r.insert("Ops.Gl.ImageCompose.PseudoLensFlares", |b| effect(b, &PSEUDO_LENS_FLARES));
    r.insert("Ops.Gl.ImageCompose.RoundCorners", |b| effect(b, &ROUND_CORNERS));
    r.insert("Ops.Gl.ImageCompose.Sharpen", |b| effect(b, &SHARPEN));
    r.insert("Ops.Gl.ImageCompose.ToNormalMap_v2", |b| effect(b, &TO_NORMAL_MAP_V2));
    r.insert("Ops.Gl.ImageCompose.Vignette_v3", |b| effect(b, &VIGNETTE_V3));
    r.insert("Ops.Gl.ImageCompose.Wobble_v2", |b| effect(b, &WOBBLE_V2));
    r.insert("Ops.Gl.ImageCompose.ZoomBlur_v2", |b| effect(b, &ZOOM_BLUR_V2));
    r.insert("Ops.Gl.TextureEffects.Blur", blur);
    r.insert("Ops.Gl.TextureEffects.EdgeDetection_v4", |b| effect(b, &EDGE_DETECTION_V4));
}
