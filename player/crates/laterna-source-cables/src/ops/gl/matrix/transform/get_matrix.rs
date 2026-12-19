//! Ops.Gl.Matrix.GetViewMatrix / GetModelMatrix / GetProjectionMatrix.

use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};
use super::matrix_values::{identity_value, mat_value};

/// GetViewMatrix / GetModelMatrix / GetProjectionMatrix
fn get_matrix(b: &mut Builder, which: u8) -> Box<dyn Op> {
    func(b, &[T("render"), OT("trigger"), OA("matrix")], true, move |c, ev| match ev {
        Ev::Init => c.setv(2, identity_value()),
        Ev::Trigger(0) => {
            let m = match which {
                0 => c.e.cgl.v_matrix,
                1 => c.e.cgl.m_matrix,
                _ => c.e.cgl.p_matrix,
            };
            if which == 2 {
                c.setv(2, Value::None);
            }
            c.setv(2, mat_value(&m));
            c.trig(1);
        }
        _ => {}
    })
}

pub fn get_view_matrix(b: &mut Builder) -> Box<dyn Op> {
    get_matrix(b, 0)
}

pub fn get_model_matrix(b: &mut Builder) -> Box<dyn Op> {
    get_matrix(b, 1)
}

pub fn get_projection_matrix(b: &mut Builder) -> Box<dyn Op> {
    get_matrix(b, 2)
}
