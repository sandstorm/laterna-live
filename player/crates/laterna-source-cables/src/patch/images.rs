//! The image files of texture ops as controls.

use laterna_source::{Param, ParamKind, ParamValue};
use crate::engine::Engine;

/// Ops showing an image file (their port "File").
pub(super) const IMAGE_OPS: [&str; 2] = ["Ops.Gl.Texture_v3", "Ops.Gl.Texture_v2"];

/// The image files of a patch's texture ops whose File port nothing links: controls "port/<op id>/File" (set
/// through `set_param`), labelled "image" (numbered when there are several).
pub(super) fn images(e: &Engine) -> Vec<Param> {
    let ports: Vec<(String, ParamValue)> = e
        .ops
        .iter()
        .filter(|o| IMAGE_OPS.contains(&o.name.as_str()))
        .filter_map(|o| {
            let p = o.ports.iter().copied().find(|&p| e.ports[p].name == "File")?;
            e.ports[p].links.is_empty().then(|| (o.id.clone(), ParamValue::Text(e.ports[p].value.as_str())))
        })
        .collect();
    let n = ports.len();
    ports
        .into_iter()
        .enumerate()
        .map(|(k, (op, default))| Param { name: format!("port/{}/File", op), label: if n > 1 { format!("image {}", k + 1) } else { "image".into() }, kind: ParamKind::Image, default })
        .collect()
}
