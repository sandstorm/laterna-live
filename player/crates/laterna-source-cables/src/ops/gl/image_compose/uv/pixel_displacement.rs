use crate::cgl::UniformValue;
use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static PIXEL_DISPLACEMENT_V4: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PixelDisplacement_v4",
    frag: shader!("ops/Ops.Gl.ImageCompose.PixelDisplacement_v4/att_pixeldisplace3.frag"),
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

pub static PIXEL_DISPLACEMENT_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.PixelDisplacement_v3",
    frag: shader!("ops/Ops.Gl.ImageCompose.PixelDisplacement_v3/att_pixeldisplace3.frag"),
    ports: &[
        P::Trigger("render"), P::Texture("displaceTex"), P::Blend("Blend Mode"), P::Float("Amount", 1.0), P::Float("amount X", 0.2),
        P::Float("amount Y", 0.2), P::Str("Wrap", "Mirror"), P::Str("Input", "Luminance"), P::Str("Zero Displace", "Grey"), P::OutTrigger("trigger"),
    ],
    uniforms: &[U::Tex("tex", 0), U::Tex("displaceTex", 1), U::F("amountX", "amount X"), U::F("amountY", "amount Y"), U::F("amount", "Amount")],
    textures: &[(1, "displaceTex")],
    blend: Some(("Blend Mode", "Amount", false)),
    defines: |c, s| {
        // updateZero / updateWrap / updateInput: remove a fixed list, define "<PREFIX>_" + value.
        // updateInput does not remove INPUT_GREEN / INPUT_BLUE, so those stay once set.
        for (prefix, port, removed) in [
            ("ZERO_", "Zero Displace", &["ZERO_BLACK", "ZERO_GREY"][..]),
            ("WRAP_", "Wrap", &["WRAP_CLAMP", "WRAP_REPEAT", "WRAP_MIRROR"][..]),
            ("INPUT_", "Input", &["INPUT_LUMINANCE", "INPUT_REDGREEN", "INPUT_RED"][..]),
        ] {
            let def = format!("{prefix}{}", c.str(port).to_uppercase());
            for r in removed {
                if *r != def {
                    s.toggle_define(r, false);
                }
            }
            s.toggle_define(&def, true);
        }
    },
    pre: no_pre,
};
