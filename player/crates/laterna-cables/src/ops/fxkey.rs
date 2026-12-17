//! Shader-only ImageCompose effects (keying, masks, texture math, depth), described as
//! `imagecompose::Spec`s. Ports are listed in the JavaScript op's order.

use super::imagecompose::{Ctx, Spec, P, SRC, U};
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

pub static CHROMA_KEY_ALPHA: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ChromaKeyAlpha",
    frag: frag!("Ops.Gl.ImageCompose.ChromaKeyAlpha", "att_chromakey.frag"),
    ports: &[P::Trigger("Render"), P::Float("WeightMul", 0.6), P::Random("R"), P::Random("G"), P::Random("B"), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::F3("color", ["R", "G", "B"]), U::F("weightMul", "WeightMul")],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static LUMA_KEY_V3: Spec = Spec {
    name: "lumakey",
    frag: frag!("Ops.Gl.ImageCompose.LumaKey_v3", "att_lumakeyV2.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger"), P::Bool("Invert", false), P::Bool("Black White", false), P::Bool("Remove Alpha", true), P::Bool("Remap", true), P::Float("Threshold low ", 0.5), P::Float("Threshold high", 1.0)],
    uniforms: &[U::Tex("tex", 0), U::F("threshholdLow", "Threshold low "), U::F("threshholdHigh", "Threshold high")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        s.toggle_define("BLACKWHITE", c.bool("Black White"));
        s.toggle_define("INVERT", c.bool("Invert"));
        s.toggle_define("REMOVEALPHA", c.bool("Remove Alpha"));
        s.toggle_define("REMAP", c.bool("Remap"));
    },
    pre: no_pre,
};

pub static ALPHA_MASK_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.AlphaMask_v2",
    frag: frag!("Ops.Gl.ImageCompose.AlphaMask_v2", "att_alphamask.frag"),
    ports: &[P::Trigger("render"), P::Float("Amount", 1.0), P::Str("Method", "Override"), P::Bool("Invert", false), P::Texture("image"), P::OutTrigger("trigger"), P::Str("method", "luminance")],
    uniforms: &[U::Tex("tex", 0), U::Tex("image", 1), U::F("amount", "Amount")],
    textures: &[(1, "image")],
    blend: None,
    defines: |c, s| {
        let m = c.str("method");
        s.toggle_define("FROM_LUMINANCE", m == "luminance");
        s.toggle_define("FROM_ALPHA", m == "image alpha");
        s.toggle_define("FROM_RED", m == "red");
        s.toggle_define("FROM_GREEN", m == "green");
        // sic: the JavaScript op defines FROM_BLUR for "blue"
        s.toggle_define("FROM_BLUR", m == "blue");
        s.toggle_define("USE_TEXTURE", c.texture("image"));
        s.toggle_define("INVERT", c.bool("Invert"));
        let meth = c.str("Method");
        s.toggle_define("METH_MUL", meth == "Mul");
        s.toggle_define("METH_ADD", meth == "Add");
        s.toggle_define("METH_OVERRIDE", meth == "Override");
    },
    pre: no_pre,
};

pub static MIX: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Mix",
    frag: frag!("Ops.Gl.ImageCompose.Mix", "att_mix.frag"),
    // the JS names its variables crosswise: "Texture 2" goes to tex1, "Texture 1" to tex2
    ports: &[P::Trigger("Render"), P::Texture("Texture 1"), P::Float("Fade", 0.0), P::Texture("Texture 2"), P::OutTrigger("trigger")],
    // JS creates "tex1" twice (units 0 then 1): the last one wins
    uniforms: &[U::Tex("tex1", 1), U::Tex("tex2", 2), U::F("fade", "Fade")],
    textures: &[(1, "Texture 2"), (2, "Texture 1")],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static TEXTURE_DIFFERENCE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.TextureDifference_v2",
    frag: frag!("Ops.Gl.ImageCompose.TextureDifference_v2", "att_tex_difference.frag"),
    ports: &[P::Trigger("render"), P::Texture("Texture 1"), P::Texture("Texture 2"), P::Float("Threshold", 0.0), P::OutTrigger("Next")],
    uniforms: &[U::Tex("tex", 0), U::Tex("tex1", 1), U::Tex("tex2", 2), U::F("threshold", "Threshold")],
    textures: &[(1, "Texture 1"), (2, "Texture 2")],
    blend: None,
    defines: no_defines,
    pre: |c, _| c.texture("Texture 1") && c.texture("Texture 2"),
};

pub static PIXEL_DIFFERENCE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PixelDifference",
    frag: frag!("Ops.Gl.ImageCompose.PixelDifference", "att_slope.frag"),
    ports: &[P::Trigger("render"), P::Float("Strength", 4.0), P::Float("Step", 1.0), P::Str("Red", "Horizontal Difference Red"), P::Bool("Red Flip", false), P::Str("Green", "Vertical Difference Green"), P::Bool("Green Flip", false), P::Str("Blue", "Midpoint"), P::Bool("Blue Flip", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("strength", "Strength"), U::F("sstep", "Step"), U::Computed("pixel")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        for (ch, port) in [("R", "Red"), ("G", "Green"), ("B", "Blue")] {
            let m = c.str(port);
            s.toggle_define(&format!("DIR_{ch}_HORIZONTAL"), m.contains("Horizontal"));
            for (def, word) in [("DIFF", "Difference"), ("AVG", "Average"), ("R", "Red"), ("G", "Green"), ("B", "Blue"), ("LUMI", "Luminance"), ("MID", "Midpoint"), ("ZERO", "Zero"), ("ONE", "One")] {
                s.toggle_define(&format!("METH_{ch}_{def}"), m.contains(word));
            }
        }
        s.toggle_define("FLIP_R", c.bool("Red Flip"));
        s.toggle_define("FLIP_G", c.bool("Green Flip"));
        s.toggle_define("FLIP_B", c.bool("Blue Flip"));
    },
    pre: |c, s| {
        s.set_uniform("pixel", UniformValue::F2([1.0 / c.src.width as f32, 1.0 / c.src.height as f32]));
        true
    },
};

pub static MATH_ROUND: Spec = Spec {
    name: "texmodulo",
    frag: frag!("Ops.Gl.ImageCompose.Math.Round", "att_snap.frag"),
    ports: &[P::Trigger("render"), P::Float("Amount", 1.0), P::Float("Multiplier", 1.0), P::Str("name", "RGB"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("mul", "Multiplier")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        let ch = c.str("name");
        s.toggle_define("CHAN_R", ch == "R" || ch == "RGB");
        s.toggle_define("CHAN_G", ch == "G" || ch == "RGB");
        s.toggle_define("CHAN_B", ch == "B" || ch == "RGB");
        s.toggle_define("CHAN_A", ch == "A");
    },
    pre: no_pre,
};

pub static TEX_MATH_MODULO: Spec = Spec {
    name: "texmodulo",
    frag: frag!("Ops.Gl.ImageCompose.TexMathModulo", "att_invert.frag"),
    ports: &[P::Trigger("render"), P::Blend("Blend Mode"), P::Bool("Mask Invert", false), P::Texture("Mask"), P::Float("Amount", 1.0), P::Float("modulo", 1.0), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("amount", "Amount"), U::F("modulo", "modulo"), U::Tex("texMask", 1)],
    textures: &[(1, "Mask")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        s.toggle_define("USE_MASK", c.linked("Mask"));
        s.toggle_define("MASK_INVERT", c.bool("Mask Invert"));
    },
    pre: no_pre,
};

pub static TEX_MATH_COMPARE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.TexMathCompare",
    frag: frag!("Ops.Gl.ImageCompose.Math.TexMathCompare", "att_logic.frag"),
    ports: &[P::Trigger("Render"), P::Str("Comparison", ">"), P::Str("Result", "0,1"), P::Float("Number", 1.0), P::Bool("R Active", true), P::Bool("G Active", true), P::Bool("B Active", true), P::Bool("A Active", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0), U::F("val", "Number")],
    textures: &[],
    blend: None,
    defines: |c, s| {
        s.toggle_define("PASSVALUE", c.str("Result") == "0,pass");
        let comp = c.str("Comparison");
        s.toggle_define("COMP_GR", comp == ">");
        s.toggle_define("COMP_SM", comp == "<");
        s.toggle_define("COMP_EQ", comp == "==");
        s.toggle_define("MOD_CHAN_R", c.bool("R Active"));
        s.toggle_define("MOD_CHAN_G", c.bool("G Active"));
        s.toggle_define("MOD_CHAN_B", c.bool("B Active"));
        s.toggle_define("MOD_CHAN_A", c.bool("A Active"));
    },
    pre: no_pre,
};

pub static FLOAT32_TO_RGBE: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Float32ToRgbeTexture",
    frag: frag!("Ops.Gl.ImageCompose.Float32ToRgbeTexture", "att_rgbe2fp.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger")],
    uniforms: &[],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static RGBE_TO_FLOAT32: Spec = Spec {
    name: "Ops.Gl.ImageCompose.Math.RgbeToFloat32Texture",
    frag: frag!("Ops.Gl.ImageCompose.Math.RgbeToFloat32Texture", "att_rgbe2fp.frag"),
    ports: &[P::Trigger("render"), P::OutTrigger("trigger")],
    uniforms: &[],
    textures: &[],
    blend: None,
    defines: no_defines,
    pre: no_pre,
};

pub static DEPTH_TEXTURE_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.DepthTexture_v2",
    frag: frag!("Ops.Gl.ImageCompose.DepthTexture_v2", "att_depthtexture.frag"),
    ports: &[P::Trigger("render"), P::Texture("image"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("farplane", 50.0), P::Float("nearplane", 0.1), P::Bool("Invert", false), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("texDepth", 0), U::Tex("texBase", 1), U::F("amount", "Amount"), U::F("f", "farplane"), U::F("n", "nearplane")],
    textures: &[(0, "image"), (1, SRC)],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| s.toggle_define("INVERT", c.bool("Invert")),
    pre: |c, _| c.texture("image"),
};

pub static DEPTH_TEXTURE_FOCUS_V2: Spec = Spec {
    name: "Ops.Gl.ImageCompose.DepthTextureFocus_v2",
    frag: frag!("Ops.Gl.ImageCompose.DepthTextureFocus_v2", "att_depth_focus.frag"),
    ports: &[P::Trigger("render"), P::Texture("Depth Texture"), P::Float("Focus", 0.5), P::Float("Width", 0.2), P::Bool("Invert", false), P::Float("nearplane", 0.1), P::Float("farplane", 100.0), P::OutTrigger("trigger")],
    // the fragment shader samples `image` (unit 0) and has no aspectRatio uniform
    uniforms: &[U::Tex("depthTexture", 0), U::F("farPlane", "farplane"), U::F("nearPlane", "nearplane"), U::F("focus", "Focus"), U::F("width", "Width"), U::Computed("aspectRatio")],
    textures: &[(0, "Depth Texture")],
    blend: None,
    defines: |c, s| s.toggle_define("INVERT", c.bool("Invert")),
    pre: |c, s| {
        s.set_uniform("aspectRatio", UniformValue::F1(c.src.height as f32 / c.src.width as f32));
        c.texture("Depth Texture")
    },
};
