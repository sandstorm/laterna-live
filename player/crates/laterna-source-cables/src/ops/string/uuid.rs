use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Ev, func};

thread_local! {
    static UUID_STATE: std::cell::Cell<u32> = const { std::cell::Cell::new(7654321) };
}

/// CABLES.uuid(): random ids that do not draw from Math.random (as on the reference page)
fn uuid() -> String {
    UUID_STATE.with(|st| {
        let next = || {
            let v = st.get().wrapping_mul(1664525).wrapping_add(1013904223);
            st.set(v);
            v as f64 / 4294967296.0
        };
        "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx"
            .chars()
            .map(|ch| match ch {
                'x' => std::char::from_digit((next() * 16.0) as u32, 16).unwrap(),
                'y' => std::char::from_digit(((next() * 16.0) as u32 & 0x3) | 0x8, 16).unwrap(),
                c => c,
            })
            .collect()
    })
}

/// Ops.String.UUID
pub fn uuid_op(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[T("Generate"), OS("Id")], true, |c, ev| {
        if matches!(ev, Ev::Init | Ev::Trigger(0)) {
            c.setv(1, Value::Str(uuid().into()));
        }
    })
}
