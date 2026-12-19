//! Ops.TimeLine.AutoPlay

use crate::engine::{Builder, Op};

struct AutoPlay;

pub fn auto_play(b: &mut Builder) -> Box<dyn Op> {
    b.e.timer.play();
    Box::new(AutoPlay)
}

impl Op for AutoPlay {}
