use crate::engine::{Builder, Op, Value};
use crate::glm;
use crate::ops::func::P::*;
use crate::ops::func::func;
use super::matrix_values::{mat_of, mat_value};

pub fn invert_matrix(b: &mut Builder) -> Box<dyn Op> {
    let mut m = glm::identity();
    func(b, &[A("Matrix"), OA("Result")], false, move |c, ev| {
        if ev.changed(&[0]) {
            let Some(a) = mat_of(c, 0) else { return };
            if let Some(inv) = glm::invert(&a) {
                m = inv; // mat4.invert leaves `out` alone when the determinant is 0
            }
            c.setv(1, Value::None);
            c.setv(1, mat_value(&m));
        }
    })
}
