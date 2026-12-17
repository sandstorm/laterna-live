//! Shader-only ImageCompose filter effects (sharpen, denoise, emboss, lens effects, ...), declared
//! as `imagecompose::Spec`s. Ports are listed in the JavaScript op's order.

use super::imagecompose::{effect, Ctx, Spec, P, U};
use crate::cgl::{Shader, UniformValue};
use crate::engine::{Builder, Op};

macro_rules! frag {
    ($op:literal, $file:literal) => {
        include_str!(concat!("../../shaders/ops/", $op, "/", $file))
    };
}

macro_rules! ctors {
    ($( $f:ident => $spec:ident ),* $(,)?) => {
        $( pub fn $f(b: &mut Builder) -> Box<dyn Op> { effect(b, &$spec) } )*
    };
}

ctors!(
    sharpen => SHARPEN, denoise => DENOISE, emboss => EMBOSS, to_normal_map_v2 => TO_NORMAL_MAP_V2,
    fxaa => FXAA, dither_v2 => DITHER_V2, round_corners => ROUND_CORNERS, border_v2 => BORDER_V2,
    pseudo_lens_flares => PSEUDO_LENS_FLARES, lens_scratches_v2 => LENS_SCRATCHES_V2, lens_dirt_v2 => LENS_DIRT_V2,
    vignette_v3 => VIGNETTE_V3,
);

fn no_defines(_: &Ctx, _: &mut Shader) {}
fn no_pre(_: &Ctx, _: &mut Shader) -> bool {
    true
}
fn f1(s: &mut Shader, name: &str, v: f64) {
    s.set_uniform(name, UniformValue::F1(v as f32));
}

pub static SHARPEN: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Sharpen",
    frag: frag!("Ops.Gl.ImageCompose.Sharpen", "att_sharpen.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.Denoise", "att_denoise.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.Emboss", "att_emboss.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.ToNormalMap_v2", "att_tonormal.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.FXAA", "att_fxaa.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.Dither_v2", "att_dither.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.Vignette_v3", "att_vignette.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.RoundCorners", "att_roundcorners.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.Border_v2", "att_border.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.PseudoLensFlares", "att_lensflares.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.LensScratches_v2", "att_lensScratches.frag"),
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
    frag: frag!("Ops.Gl.ImageCompose.OnePassBlur", "att_blur.frag"),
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
    let vert = include_str!("../../shaders/ops/Ops.Gl.ImageCompose.OnePassBlur/att_blur.vert");
    let mut s = Shader::new(ONE_PASS_BLUR.name, vert, ONE_PASS_BLUR.frag);
    s.uniforms = std::mem::take(&mut b.e.cgl.shaders[id].uniforms);
    b.e.cgl.shaders[id] = s;
    op
}

pub static LENS_DIRT_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.LensDirt_v2",
    frag: frag!("Ops.Gl.ImageCompose.LensDirt_v2", "att_lensDirt.frag"),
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
