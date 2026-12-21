//! Whether a patch's videos loop, as controls.

use laterna_source::{Param, ParamKind, ParamValue};
use crate::engine::Engine;

const VIDEO_OPS: [&str; 1] = ["Ops.Gl.Textures.VideoTexture_v4"];

/// The "loop" ports of a patch's video ops that nothing links: controls "port/<op id>/loop" (set through
/// `set_param`), labelled "loop" (numbered when there are several). Off: the video stops on its last picture.
pub(super) fn video_loops(e: &Engine) -> Vec<Param> {
    let loops: Vec<(String, bool)> = e
        .ops
        .iter()
        .filter(|o| VIDEO_OPS.contains(&o.name.as_str()))
        .filter_map(|o| {
            let p = o.ports.iter().copied().find(|&p| e.ports[p].name == "loop")?;
            e.ports[p].links.is_empty().then(|| (o.id.clone(), e.bool(p)))
        })
        .collect();
    let n = loops.len();
    loops
        .into_iter()
        .enumerate()
        .map(|(k, (op, on))| Param { name: format!("port/{}/loop", op), label: if n > 1 { format!("loop {}", k + 1) } else { "loop".into() }, kind: ParamKind::Bool, default: ParamValue::Bool(on) })
        .collect()
}
