use laterna_base_media::audio;
use crate::engine::{Builder, Op, Value};
use crate::ops::func::P::*;
use crate::ops::func::{Cx, Ev, func};
use super::audio_nodes::node_value;

/// AudioInput_v2 / v3: in the browser the microphone opens on "Start"; a player has nobody to click,
/// so the input opens once the patch has loaded (and again on Start). Only live or with a sound to hear (`Engine::sound_inputs`): else silence.
fn audio_input(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    let ports = [S("Audio Input", if v3 { "Default" } else { "None" }), F("Volume", 1.0), B("Mute", false), OO("Audio Out"), T("Start"), ON("Listening", 0.0), OA("List of Input Devices"), OS("Error")];
    let ports = if v3 { &ports[..] } else { &ports[..7] };
    let mut input: Option<std::sync::Arc<audio::AudioIn>> = None;
    func(b, ports, false, move |c, ev| {
        let gain = |c: &Cx| if c.b(2) { 0.0 } else { c.n(1) };
        match ev {
            Ev::Loaded | Ev::Trigger(4) => {
                let label = c.s(0);
                input = if c.e.sound_inputs { laterna_base_gl::without_turn(|| audio::input(&label)) } else { None };
                let g = gain(c);
                c.setv(3, node_value(input.clone(), g));
                c.set_bool(5, input.is_some());
                if v3 && input.is_none() {
                    c.setv(7, Value::Str("No microphone found".into()));
                }
            }
            Ev::Change(1 | 2) if c.v(3).truthy() => {
                let g = gain(c);
                c.setv(3, node_value(input.clone(), g));
            }
            _ => {}
        }
    })
}

pub fn audio_input_v3(b: &mut Builder) -> Box<dyn Op> {
    audio_input(b, true)
}

pub fn audio_input_v2(b: &mut Builder) -> Box<dyn Op> {
    audio_input(b, false)
}
