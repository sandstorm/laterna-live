use crate::ops::gl::image_compose::effect::{P, Spec, U, no_pre};

pub static COLOR_CHANNEL_V3: Spec = Spec {
    name: "Ops.Gl.ImageCompose.ColorChannel_v3",
    frag: shader!("ops/Ops.Gl.ImageCompose.ColorChannel_v3/att_colorchannel.frag"),
    ports: &[P::Trigger("render"), P::Str("ChannelR", "R"), P::Str("ChannelG", "G"), P::Str("ChannelB", "B"), P::Str("ChannelA", "A"), P::OutTrigger("trigger")],
    uniforms: &[U::Tex("tex", 0)],
    textures: &[],
    blend: None,
    defines: |c, s| {
        for (ch, port) in [("R", "ChannelR"), ("G", "ChannelG"), ("B", "ChannelB"), ("A", "ChannelA")] {
            let v = c.str(port);
            for opt in ["0", "1", "R", "G", "B", "A"] {
                s.toggle_define(&format!("CHANNEL_{ch}_{opt}"), v == opt);
            }
        }
    },
    pre: no_pre,
};
