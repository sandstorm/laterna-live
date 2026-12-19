use laterna_algo_keyframes::{Anim, Key, easing};
use crate::engine::{Builder, PortId};

/// `new CABLES.Anim()`
pub(crate) fn new_anim(_b: &mut Builder) -> Anim {
    Anim::default()
}

/// Anim.easingFromString; unknown names (e.g. "Clip") leave the key linear.
pub(crate) fn easing_from_string(s: &str) -> u32 {
    use easing::*;
    match s {
        "absolute" => ABSOLUTE,
        "smoothstep" => SMOOTHSTEP,
        "smootherstep" => SMOOTHERSTEP,
        "Cubic In" => CUBIC_IN,
        "Cubic Out" => CUBIC_OUT,
        "Cubic In Out" => CUBIC_INOUT,
        "Expo In" => EXPO_IN,
        "Expo Out" => EXPO_OUT,
        "Expo In Out" => EXPO_INOUT,
        "Sin In" => SIN_IN,
        "Sin Out" => SIN_OUT,
        "Sin In Out" => SIN_INOUT,
        "Back In" => BACK_IN,
        "Back Out" => BACK_OUT,
        "Back In Out" => BACK_INOUT,
        "Elastic In" => ELASTIC_IN,
        "Elastic Out" => ELASTIC_OUT,
        "Bounce In" => BOUNCE_IN,
        "Bounce Out" => BOUNCE_OUT,
        "Quart In" => QUART_IN,
        "Quart Out" => QUART_OUT,
        "Quart In Out" => QUART_INOUT,
        "Quint In" => QUINT_IN,
        "Quint Out" => QUINT_OUT,
        "Quint In Out" => QUINT_INOUT,
        _ => LINEAR,
    }
}

/// Anim.setValue(time, value) on an Anim's keys, with its defaultEasing for new keys.
pub(crate) fn set_key(keys: &mut Vec<Key>, time: f64, value: f64, ease: u32) {
    if let Some(k) = keys.iter_mut().find(|k| k.time == time) {
        k.value = value;
        return;
    }
    keys.push(Key::new(time, value, ease));
    if keys.windows(2).any(|w| w[0].time > w[1].time) {
        keys.sort_by(|x, y| x.time.partial_cmp(&y.time).unwrap_or(std::cmp::Ordering::Equal));
    }
}

/// Port created by Anim.createPort(op, "easing"): a dropdown of easing names, "linear" by default.
pub(super) fn easing_port(b: &mut Builder) -> PortId {
    b.in_string("easing", "linear")
}
