//! The inputs opened so far, one per device spec for the whole process, and which one every reader hears: a spec
//! for the process (`SPEC`), one selected from now on (`select`), else the label a reader asks for (`input`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

use parking_lot::Mutex;

use super::device::open;
use super::input::{AudioIn, WATCH};

/// A device spec for every reader, overriding the labels they ask for (set once at startup)
pub static SPEC: OnceLock<String> = OnceLock::new();

/// The inputs opened so far, by device spec: shared by all readers of the process. One that did not open is not kept
/// (the next reader that wants it tries again).
static OPENED: Mutex<Option<HashMap<String, Arc<AudioIn>>>> = Mutex::new(None);

/// The input every reader listens to, whatever label it asks for (`select`).
static SELECTED: Mutex<Option<String>> = Mutex::new(None);

/// What every reader's samples are multiplied by (`set_level`), as an f32's bits.
static LEVEL: AtomicU32 = AtomicU32::new(1.0f32.to_bits());

/// How loud every reader hears its input from now on: dB, 0 as it comes in.
pub fn set_level(decibels: f64) {
    LEVEL.store((10f64.powf(decibels / 20.0) as f32).to_bits(), Ordering::Relaxed);
}

/// The factor of `set_level`.
pub(super) fn level() -> f32 {
    f32::from_bits(LEVEL.load(Ordering::Relaxed))
}

/// The input for `spec`, opened now when it is not yet.
fn opened<'a>(all: &'a mut HashMap<String, Arc<AudioIn>>, spec: &str) -> Result<&'a Arc<AudioIn>, String> {
    if !all.contains_key(spec) {
        let of = spec.to_string();
        let known = OnceLock::new();
        all.insert(spec.to_string(), AudioIn::start(of.clone(), WATCH, move |writer| open(&of, &known, writer))?);
    }
    Ok(&all[spec])
}

/// `input` is the one for `spec` from now on.
pub(super) fn keep(spec: &str, input: Arc<AudioIn>) {
    OPENED.lock().get_or_insert_with(HashMap::new).insert(spec.to_string(), input);
}

/// Every reader listens to this device from now on, also those already reading; None: each to its own again. Returns it.
pub fn select(spec: Option<&str>) -> Result<Option<Arc<AudioIn>>, String> {
    let mut all = OPENED.lock();
    let all = all.get_or_insert_with(HashMap::new);
    let to = spec.map(|s| opened(all, s).cloned()).transpose();
    let one = to.as_ref().ok().and_then(|t| t.as_ref());
    *SELECTED.lock() = one.and(spec).map(String::from);
    for a in all.values() {
        *a.reads.lock() = one.unwrap_or(a).own.clone();
    }
    to
}

/// The input for a device label ("Default"/"None": the system input).
pub fn input(label: &str) -> Option<Arc<AudioIn>> {
    let selected = SELECTED.lock().clone();
    let forced = selected.as_ref().or(SPEC.get());
    let spec = match forced {
        Some(s) => s.clone(),
        None if label.is_empty() || label == "Default" || label == "None" => "default".into(),
        None => label.to_string(),
    };
    // held while it opens: two readers that ask at once open it once
    let mut all = OPENED.lock();
    let all = all.get_or_insert_with(HashMap::new);
    let mut get = |spec: &str| -> Option<Arc<AudioIn>> {
        match opened(all, spec) {
            Ok(a) => Some(a.clone()),
            Err(e) => {
                eprintln!("audio input \"{}\": {}", spec, e);
                None
            }
        }
    };
    // a label no device has: the default input
    get(&spec).or_else(|| (forced.is_none() && spec != "default").then(|| get("default")).flatten())
}
