//! GL state

use crate::engine::{Builder, Op};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use laterna_base_gl as gl;

pub fn face_culling_v2(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("render"), OT("trigger"), S("Discard", "Back Sides"), B("Active", true)], false, |c, ev| {
        if ev != Ev::Trigger(0) {
            return;
        }
        let face = match c.s(2).as_str() {
            "Front Sides" => gl::FRONT,
            "All" => gl::FRONT_AND_BACK,
            _ => gl::BACK,
        };
        let on = c.b(3);
        c.e.cgl.push_cull_face(on);
        c.e.cgl.push_cull_face_facing(face);
        c.trig(1);
        c.e.cgl.pop_cull_face();
        c.e.cgl.pop_cull_face_facing();
    })
}
