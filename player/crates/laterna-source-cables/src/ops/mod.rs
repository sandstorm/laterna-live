//! Native op implementations, registered under their cables objName (version included).
//!
//! The folders mirror the cables op namespaces, one file per op named after it (its versions together):
//! `Ops.Math.Compare.Equals` is `math/compare/equals.rs`; large namespaces have category folders
//! (`Ops.Gl.ImageCompose.Blur` is `gl/image_compose/filter/blur.rs`). Each folder's mod.rs registers its ops
//! in its `register` fn; parts several ops share have a file named after what they hold. Ops of the newer
//! `Ops.Graphics.*` namespace live with their `Ops.Gl.*` counterparts, old names (`Ops.Gl.TextureEffects.*`,
//! `Ops.Patch.*`, `Ops.Value.Number`) are registered next to the op they map to.
//! Shared helpers: `func` (the generic op type most small ops use), `multiport` (op.inMultiPort2 ops),
//! `js` (JavaScript number / string semantics).

pub(crate) mod anim;
pub(crate) mod array;
pub(crate) mod boolean;
pub(crate) mod cables;
pub(crate) mod color;
pub(crate) mod date;
pub(crate) mod devices;
pub(crate) mod func;
pub(crate) mod gl;
pub(crate) mod html;
pub(crate) mod js;
pub(crate) mod json;
pub(crate) mod math;
pub(crate) mod multiport;
pub(crate) mod number;
pub(crate) mod sidebar;
pub(crate) mod string;
pub(crate) mod timeline;
pub(crate) mod trigger;
pub(crate) mod ui;
pub(crate) mod value;
pub(crate) mod vars;
pub(crate) mod web_audio;

use crate::engine::Constructor;
use std::collections::HashMap;

/// Op constructors by cables objName (version included)
pub type Registry = HashMap<&'static str, Constructor>;

pub fn registry() -> Registry {
    let mut r = Registry::new();
    anim::register(&mut r);
    array::register(&mut r);
    boolean::register(&mut r);
    cables::register(&mut r);
    color::register(&mut r);
    date::register(&mut r);
    devices::register(&mut r);
    gl::register(&mut r);
    html::register(&mut r);
    json::register(&mut r);
    math::register(&mut r);
    number::register(&mut r);
    sidebar::register(&mut r);
    string::register(&mut r);
    timeline::register(&mut r);
    trigger::register(&mut r);
    ui::register(&mut r);
    value::register(&mut r);
    vars::register(&mut r);
    web_audio::register(&mut r);
    r
}
