//! An op whose ports carry the values the JavaScript sets on load, with no logic after.

use crate::engine::Op;

pub(crate) struct NoLogic;

impl Op for NoLogic {}
