//! The PhongMaterial shader: its sources and the per-light snippets put together for the lights in use.


pub(super) const PHONG_VERT: &str = shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_phong.vert");

pub(super) const PHONG_FRAG: &str = shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_phong.frag");

const SNIPPET_HEAD: &str = shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_head.frag");

fn phong_snippet(ty: &str) -> &'static str {
    match ty {
        "spot" => shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_spot.frag"),
        "ambient" => shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_ambient.frag"),
        "directional" => shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_directional.frag"),
        _ => shader!("ops/Ops.Gl.Phong.PhongMaterial_v7/att_snippet_body_point.frag"),
    }
}

/// createFragmentHead (String.replace: first occurrence) / createFragmentBody (global)
pub(super) fn phong_head(n: usize) -> String {
    SNIPPET_HEAD.replacen("{{LIGHT_INDEX}}", &n.to_string(), 1)
}

pub(super) fn phong_body(n: usize, ty: &str) -> String {
    phong_snippet(ty).replace("{{LIGHT_INDEX}}", &n.to_string())
}

pub(super) const LIGHT_KINDS: [&str; 4] = ["directional", "spot", "ambient", "point"];
