use crate::engine::{Builder, Op};
use crate::ops::trigger::TriggerOnChange;

pub fn trigger_on_change_number(b: &mut Builder) -> Box<dyn Op> {
    let input = b.in_float("Value", 0.0);
    Box::new(TriggerOnChange { input, next: b.out_trigger("Next"), out: b.out_number("Number") })
}
