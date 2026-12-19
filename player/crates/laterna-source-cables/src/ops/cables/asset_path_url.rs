use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

/// Ops.Cables.AssetPathURL: getFilePath(getAssetPath() + filename) of an exported patch ("assets/")
pub fn asset_path_url(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[S("Filename", ""), OS("Path")], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Change(0)) {
            let f = c.s(0);
            let p = if f.is_empty() { String::new() } else { format!("assets/{f}").replacen("//", "/", 1) };
            c.setv(1, Value::Str(p.into()));
        }
    })
}
