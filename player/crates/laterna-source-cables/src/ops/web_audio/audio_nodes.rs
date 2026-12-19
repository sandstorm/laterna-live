//! Audio nodes on ports: the object an audio port carries.

use std::rc::Rc;
use laterna_base_media::audio::AudioNode;
use laterna_base_media::audio;
use crate::engine::Value;

pub(super) fn node_of(v: &Value) -> Option<Rc<AudioNode>> {
    match v {
        Value::Obj(o) => o.clone().downcast::<AudioNode>().ok(),
        _ => None,
    }
}

pub(super) fn node_value(input: Option<std::sync::Arc<audio::AudioIn>>, gain: f64) -> Value {
    Value::Obj(Rc::new(AudioNode { input, gain }))
}
