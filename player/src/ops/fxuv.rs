//! UV / geometry texture effects (Ops.Gl.ImageCompose.*): flip, mirror, polar coords, twirl,
//! repeat, rotate, scale, skew, displacement, RGB offset, pattern lookup, interlace.
//! Shader-only ops described as `imagecompose::Spec`s, ports in the JavaScript order.

use super::imagecompose::{Ctx, Spec, P, U};
use crate::cgl::{Shader, UniformValue};

macro_rules! frag {
    ($op:literal, $file:literal) => {
        include_str!(concat!("../../shaders/ops/", $op, "/", $file))
    };
}

fn no_defines(_: &Ctx, _: &mut Shader) {}
fn no_pre(_: &Ctx, _: &mut Shader) -> bool {
    true
}

fn f1(s: &mut Shader, name: &str, v: f64) {
    s.set_uniform(name, UniformValue::F1(v as f32));
}

pub static FLIP: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Flip",
    frag: frag!("Ops.Gl.ImageCompose.Flip", "att_flip.frag"),
    ports: &[P::Trigger("render"), P::Bool("X", false), P::Bool("Y", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("x", "X"), U::F("y", "Y")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static BULGE_PINCH: Spec = Spec {
    name: "bulgepinch",
    frag: frag!("Ops.Gl.ImageCompose.BulgePinch", "att_bulgepinch.frag"),
    ports: &[P::Trigger("render"), P::Float("Radius", 0.5), P::Float("Strength", 1.0), P::Float("Center X", 0.5), P::Float("Center Y", 0.5), P::OutTrigger("trigger")],
    uniforms: &[U::F("radius", "Radius"), U::F("strength", "Strength"), U::F("centerX", "Center X"), U::F("centerY", "Center Y"), U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static POLAR_COORDS: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PolarCoords",
    frag: frag!("Ops.Gl.ImageCompose.PolarCoords", "att_polarcoords.frag"),
    ports: &[P::Trigger("render"), P::Float("Radius Inner", 0.0), P::Float("Radius Outer", 1.0), P::Bool("Crop", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("inner", "Radius Inner"), U::F("outer", "Radius Outer")],
    textures: &[],
    blend: None,
    defines: |c, s| s.toggle_define("CROP_IMAGE", c.bool("Crop")),
    pre: no_pre,
};

pub static TWIRL_V4: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Twirl_v4",
    frag: frag!("Ops.Gl.ImageCompose.Twirl_v4", "att_twirl.frag"),
    ports: &[P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Twist amount", 500.0), P::Float("Radius", 0.5), P::Float("Center X", 0.0), P::Float("Center Y", 0.0), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::Computed("twistAmount"), U::F("radius", "Radius"), U::Computed("aspect"), U::F("centerX", "Center X"), U::F("centerY", "Center Y")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        f1(s, "twistAmount", c.num("Twist amount") * (1.0 / c.src.width as f64));
        f1(s, "aspect", c.aspect as f64);
        true
    },
};

pub static MIRROR: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Mirror",
    frag: frag!("Ops.Gl.ImageCompose.Mirror", "att_mirror.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Str("axis", "X"), P::Float("width", 0.5), P::Float("offset", 0.0), P::Bool("flip", false)],
    uniforms: &[U::Tex("tex", 0), U::Computed("axis"), U::F("width", "width"), U::F("offset", "offset"), U::F("flip", "flip")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: |c, s| {
        // axis.onChange: only "X"/"Y" change the uniform; anything else keeps the last value
        match c.str("axis").as_str() {
            "X" => f1(s, "axis", 0.0),
            "Y" => f1(s, "axis", 1.0),
            _ => {}
        }
        true
    },
};

pub static REPEAT_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RepeatTexture_v2",
    frag: frag!("Ops.Gl.ImageCompose.RepeatTexture_v2", "att_repeat.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("x", 3.0), P::Float("y", 3.0), P::OutTrigger("trigger"), P::Bool("Clear", true), P::Texture("Multiply")],
    uniforms: &[U::Tex("tex", 0), U::Tex("mulTex", 2), U::F("amount", "Amount"), U::F("amountX", "x"), U::F("amountY", "y")],
    textures: &[(2, "Multiply")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        // updateDefines is not called at construction, only when Clear or Multiply change:
        // with the default Clear=true and no Multiply link CLEAR stays undefined.
        s.toggle_define("CLEAR", c.bool("Clear") && c.linked("Multiply"));
        s.toggle_define("HAS_MASK", c.texture("Multiply"));
    },
    pre: no_pre,
};

pub static ROTATE_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.RotateTexture_v2",
    frag: frag!("Ops.Gl.ImageCompose.RotateTexture_v2", "att_rotate.frag"),
    ports: &[P::Trigger("render"), P::Texture("Multiplier"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Rotate", 0.125), P::Bool("Crop", true), P::Bool("Clear", true), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::Tex("multiplierTex", 1), U::F("amount", "Amount"), U::F("rotate", "Rotate")],
    textures: &[(1, "Multiplier")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("CLEAR", c.bool("Clear"));
        s.toggle_define("CROP_IMAGE", c.bool("Crop"));
        s.toggle_define("ROTATE_TEXTURE", c.linked("Multiplier"));
    },
    pre: no_pre,
};

pub static SKEW_STRETCH_IMAGE_V2: Spec = Spec {
    name: "skewstrechimage",
    frag: frag!("Ops.Gl.ImageCompose.SkewStretchImage_v2", "att_invert.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Bool("Clamp", true), P::OutTrigger("trigger"), P::Float("Stretch Top", 1.0), P::Float("Stretch Bottom", 1.0), P::Float("Stretch Left", 1.0), P::Float("Stretch Right", 1.0)],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("stretchTopX", "Stretch Top"), U::F("stretchBotX", "Stretch Bottom"), U::F("stretchLeft", "Stretch Left"), U::F("stretchRight", "Stretch Right")],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| s.toggle_define("CLAMP", c.bool("Clamp")),
    pre: no_pre,
};

pub static SCALE_TEXTURE_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ScaleTexture_v3",
    frag: frag!("Ops.Gl.ImageCompose.ScaleTexture_v3", "att_scale.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Multiplier"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("Scale X", 1.5), P::Float("Scale Y", 1.5),
        P::Float("offset X", 0.0), P::Float("offset Y", 0.0), P::Float("center X", 0.5), P::Float("center Y", 0.5), P::Bool("Clear", true), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("multiplierTex", 1), U::F("amount", "Amount"), U::F("uScaleX", "Scale X"), U::F("uScaleY", "Scale Y"),
        U::F("centerX", "center X"), U::F("centerY", "center Y"), U::F("offsetX", "offset X"), U::F("offsetY", "offset Y"),
    ],
    textures: &[(1, "Multiplier")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("MASK_SCALE", c.linked("Multiplier"));
        s.toggle_define("CLEAR", c.bool("Clear"));
    },
    pre: no_pre,
};

pub static PIXEL_DISPLACEMENT_V4: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PixelDisplacement_v4",
    frag: frag!("Ops.Gl.ImageCompose.PixelDisplacement_v4", "att_pixeldisplace3.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("displaceTex"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("amount X", 0.2), P::Float("amount Y", 0.2),
        P::Str("Wrap", "Mirror"), P::Str("Input", "Luminance"), P::Str("Zero Displace", "Grey"), P::Str("Pixel Mapping", "Stretch"), P::Bool("MSAA", false), P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::Tex("displaceTex", 1), U::F("amountX", "amount X"), U::F("amountY", "amount Y"), U::Computed("repeat"), U::F("amount", "Amount"), U::Computed("psize")],
    textures: &[(1, "displaceTex")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        // same remove/define sequence as updateDefines (INPUT_GREEN/BLUE are never removed)
        s.toggle_define("MAPPING_REPEAT", c.str("Pixel Mapping") == "Repeat");
        s.toggle_define("ZERO_BLACK", false);
        s.toggle_define("ZERO_GREY", false);
        s.toggle_define(&format!("ZERO_{}", c.str("Zero Displace").to_uppercase()), true);
        for d in ["WRAP_CLAMP", "WRAP_REPEAT", "WRAP_MIRROR"] {
            s.toggle_define(d, false);
        }
        s.toggle_define(&format!("WRAP_{}", c.str("Wrap").to_uppercase()), true);
        for d in ["INPUT_LUMINANCE", "INPUT_REDGREEN", "INPUT_RED"] {
            s.toggle_define(d, false);
        }
        s.toggle_define(&format!("INPUT_{}", c.str("Input").to_uppercase()), true);
        s.toggle_define("USE_MSAA", c.bool("MSAA"));
    },
    pre: |c, s| {
        let Some(d) = c.e.texture(c.ports["displaceTex"]) else { return false };
        let (w, h) = (c.src.width as f32, c.src.height as f32);
        s.set_uniform("repeat", UniformValue::F2([w / d.width as f32, h / d.height as f32]));
        // uniPSize starts at (0,0) and is only updated with MSAA on
        let psize = if c.bool("MSAA") { [(1.0 / w) * (1.0 / 16.0), (1.0 / h) * (1.0 / 16.0)] } else { [0.0, 0.0] };
        s.set_uniform("psize", UniformValue::F2(psize));
        true
    },
};

pub static RGB_OFFSET_V2: Spec = Spec {
    name: "RGB offset",
    frag: frag!("Ops.Gl.ImageCompose.RGBOffset_v2", "att_offsetrgb.frag"),
    ports: &[
        P::Trigger("Render"), P::Blend("Blend Mode"), P::Float("Amount", 1.0),
        P::Float("Red offset X", 0.05), P::Float("Red offset Y", 0.1), P::Float("Red amount", 1.0),
        P::Float("Green offset X", 0.0), P::Float("Green offset Y", 0.0), P::Float("Green amount", 1.0),
        P::Float("Blue offset X", 0.0), P::Float("Blue offset Y", 0.0), P::Float("Blue amount", 1.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::F("amount", "Amount"),
        U::F("offsetRedX", "Red offset X"), U::F("offsetRedY", "Red offset Y"), U::F("redAmount", "Red amount"),
        U::F("offsetGreenX", "Green offset X"), U::F("offsetGreenY", "Green offset Y"), U::F("greenAmount", "Green amount"),
        U::F("offsetBlueX", "Blue offset X"), U::F("offsetBlueY", "Blue offset Y"), U::F("blueAmount", "Blue amount"),
    ],
    textures: &[],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: no_pre,
};

pub static PATTERN_LOOKUP_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PatternLookup_v2",
    frag: frag!("Ops.Gl.ImageCompose.PatternLookup_v2", "att_patternlookup.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("Atlas"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::OutTrigger("trigger"), P::Float("Parts", 5.0), P::Float("Columns", 80.0),
        P::Bool("Invert", false), P::Bool("Flip Atlas Y", false), P::Float("Atlas Inset", 0.02), P::Bool("Crossfade", false),
    ],
    uniforms: &[
        U::Tex("tex", 0), U::Tex("atlasTex", 1), U::F("amount", "Amount"), U::F("parts", "Parts"), U::F("columns", "Columns"), U::F("invert", "Invert"),
        U::F("flipY", "Flip Atlas Y"), U::F("inset", "Atlas Inset"), U::Computed("aspect"), U::Computed("cellAspect"), U::F("crossfade", "Crossfade"),
    ],
    textures: &[(1, "Atlas")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: no_defines,
    pre: |c, s| {
        let Some(atlas) = c.e.texture(c.ports["Atlas"]) else { return false };
        f1(s, "aspect", c.src.width as f64 / (c.src.height.max(1)) as f64);
        let parts = c.num("Parts").max(1.0);
        f1(s, "cellAspect", atlas.width as f64 / parts / (atlas.height.max(1)) as f64);
        true
    },
};

pub static INTERLACE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Interlace",
    frag: frag!("Ops.Gl.ImageCompose.Interlace", "att_interlace.frag"),
    ports: &[
        P::Trigger("render"), P::Float("amount", 0.5), P::Float("Lumi Scale", 0.9), P::Bool("X or Y", false), P::Float("Line Size", 4.0), P::Float("Displacement", 0.0),
        P::Float("Add", 0.02), P::Float("scroll", 0.0), P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "amount"), U::F("lum", "Lumi Scale"), U::F("lineSize", "Line Size"), U::F("add", "Add"), U::F("displace", "Displacement"), U::F("scroll", "scroll")],
    textures: &[],
    blend: None,
    defines: |c, s| s.toggle_define("DIRECTION", c.bool("X or Y")),
    pre: no_pre,
};
