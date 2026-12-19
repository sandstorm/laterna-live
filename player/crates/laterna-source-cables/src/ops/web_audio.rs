//! Ops.WebAudio.*: live input (AudioInput), Gain, AudioOutput (a sink: nothing is played) and
//! AudioAnalyzer_v2 (FFT / waveform arrays). Audio node ports carry `audio::AudioNode`; see
//! laterna-base-media's audio.rs for the device choice, laterna-algo-audio-spectrum for the analyser maths.

use laterna_base_media::audio::AudioNode;
use laterna_algo_audio_spectrum::{Analyser, AnalyserSettings};
use laterna_base_media::audio;
use crate::engine::{Builder, Engine, Op, PortId, Value};
use crate::ops::Registry;
use crate::ops::func::P::*;
use crate::ops::func::{Cx, Ev, func};
use std::rc::Rc;

fn node_of(v: &Value) -> Option<Rc<AudioNode>> {
    match v {
        Value::Obj(o) => o.clone().downcast::<AudioNode>().ok(),
        _ => None,
    }
}

fn node_value(input: Option<std::sync::Arc<audio::AudioIn>>, gain: f64) -> Value {
    Value::Obj(Rc::new(AudioNode { input, gain }))
}

/// AudioInput_v2 / v3: in the browser the microphone opens on "Start"; a player has nobody to click,
/// so the input opens once the patch has loaded (and again on Start). Only live: a render hears silence.
fn audio_input(b: &mut Builder, v3: bool) -> Box<dyn Op> {
    let ports = [S("Audio Input", if v3 { "Default" } else { "None" }), F("Volume", 1.0), B("Mute", false), OO("Audio Out"), T("Start"), ON("Listening", 0.0), OA("List of Input Devices"), OS("Error")];
    let ports = if v3 { &ports[..] } else { &ports[..7] };
    let mut input: Option<std::sync::Arc<audio::AudioIn>> = None;
    func(b, ports, false, move |c, ev| {
        let gain = |c: &Cx| if c.b(2) { 0.0 } else { c.n(1) };
        match ev {
            Ev::Loaded | Ev::Trigger(4) => {
                let label = c.s(0);
                input = if c.e.live { laterna_base_gl::without_turn(|| audio::input(&label)) } else { None };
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

pub fn gain(b: &mut Builder) -> Box<dyn Op> {
    func(b, &[O("audio in"), F("gain", 1.0), B("Mute", false), OO("audio out")], false, |c, ev| {
        if !ev.changed(&[0, 1, 2]) {
            return;
        }
        match node_of(&c.v(0)) {
            Some(n) => {
                let g = n.gain * if c.b(2) { 0.0 } else { c.n(1) };
                c.setv(3, node_value(n.input.clone(), g));
            }
            None => c.setv(3, Value::None),
        }
    })
}

/// No sound goes out (the input is live; playing it back would feed back): the op only reports a
/// running context.
pub fn audio_output_v2(b: &mut Builder) -> Box<dyn Op> {
    let ports = [O("Audio In"), F("Volume", 1.0), B("Mute", false), B("Show Audio Suspended Button", true), ON("Current Volume", 0.0), ON("Number Of Channels", 0.0), OS("Context State")];
    func(b, &ports, true, |c, ev| {
        if ev == Ev::Init {
            c.setv(6, Value::Str("running".into()));
            c.set(5, 2.0);
        }
        if ev == Ev::Init || ev.changed(&[1, 2]) {
            let v = if c.b(2) { 0.0 } else { c.n(1) };
            c.set(4, v);
        }
    })
}

// Ops.WebAudio.AudioAnalyzer_v2 --------------------------------------------------------------------

const MAX_DBFS_RANGE_24_BIT: f64 = -144.0;

struct AudioAnalyzerV2 {
    trigger_in: PortId,
    audio_in: PortId,
    fft_size: PortId,
    smoothing: PortId,
    range_min: PortId,
    range_max: PortId,
    trigger_out: PortId,
    audio_out: PortId,
    fft_out: PortId,
    amp_out: PortId,
    freq_out: PortId,
    fft_length: PortId,
    avg_peak: PortId,
    avg_amp: PortId,
    avg_rms: PortId,
    analyser: Analyser,
    settings: AnalyserSettings,
    updating: bool,
    /// fftBufferLength: the bin count the arrays were made for (frequencies are listed on changes only)
    buffer_len: usize,
    had_input: bool,
}

pub fn audio_analyzer_v2(b: &mut Builder) -> Box<dyn Op> {
    let trigger_in = b.in_trigger("Trigger In");
    let audio_in = b.in_object("Audio In");
    let fft_size = b.in_string("FFT size", "256");
    let smoothing = b.in_float("Smoothing", 0.3);
    let range_min = b.in_float("Min", -90.0);
    let range_max = b.in_float("Max", 0.0);
    let trigger_out = b.out_trigger("Trigger Out");
    let audio_out = b.out_object("Audio Out");
    let fft_out = b.out_array("FFT Array");
    let amp_out = b.out_array("Waveform Array");
    let freq_out = b.out_array("Frequencies by Index Array");
    let fft_length = b.out_number("Array Length");
    let avg_peak = b.out_number("Average Volume");
    let avg_amp = b.out_number("Average Volume Time-Domain");
    let avg_rms = b.out_number("RMS Volume");
    // createAnalyser(), then smoothingTimeConstant 0.3 and fftSize 256; the dB range stays at the
    // AnalyserNode defaults until a port changes
    let settings = AnalyserSettings { fft_size: 256, smoothing: 0.3, ..Default::default() };
    Box::new(AudioAnalyzerV2 {
        trigger_in, audio_in, fft_size, smoothing, range_min, range_max, trigger_out, audio_out, fft_out, amp_out, freq_out, fft_length, avg_peak, avg_amp, avg_rms,
        analyser: Analyser::default(), settings, updating: false, buffer_len: 128, had_input: false,
    })
}

impl AudioAnalyzerV2 {
    /// updateAnalyser: each setter that the browser would reject (throw) ends the update
    fn update_analyser(&mut self, e: &Engine) {
        let a = &mut self.settings;
        let size = e.num(self.fft_size);
        if !(size >= 32.0 && size <= 32768.0 && (size as usize).is_power_of_two() && size.fract() == 0.0) {
            return;
        }
        a.smoothing = e.num(self.smoothing).clamp(0.0, 1.0);
        a.fft_size = size as usize;
        let min_db = e.num(self.range_min).clamp(MAX_DBFS_RANGE_24_BIT, -0.0001);
        let max_db = e.num(self.range_max).max(a.min_db + 0.0001);
        if min_db >= a.max_db {
            return;
        }
        a.min_db = min_db;
        if max_db <= a.min_db {
            return;
        }
        a.max_db = max_db;
    }
}

impl Op for AudioAnalyzerV2 {
    fn changed(&mut self, e: &mut Engine, p: PortId) {
        if p == self.audio_in {
            let v = e.get(self.audio_in).clone();
            if node_of(&v).is_some() {
                e.set(self.audio_out, v);
                self.had_input = true;
            } else if self.had_input {
                e.set(self.audio_out, Value::None);
            }
        } else if [self.fft_size, self.smoothing, self.range_min, self.range_max].contains(&p) {
            if e.is_linked(self.trigger_in) {
                self.updating = true;
            } else {
                self.update_analyser(e);
            }
        }
    }
    fn triggered(&mut self, e: &mut Engine, p: PortId) {
        if p != self.trigger_in {
            return;
        }
        if self.updating {
            self.update_analyser(e);
            self.updating = false;
        }
        let node = node_of(e.get(self.audio_in));
        let bins = self.settings.bin_count();
        if self.buffer_len != bins {
            self.buffer_len = bins;
            let rate = node.as_ref().map_or(48000.0, |n| n.sample_rate());
            let fft = self.settings.fft_size as f64;
            let freqs = (0..bins).map(|i| (i as f64 * rate / (fft * 2.0) + 0.5).floor()).collect();
            e.set(self.freq_out, Value::None);
            e.set(self.freq_out, Value::Arr(Rc::new(freqs)));
        }
        let samples = match &node {
            Some(n) => n.samples(self.settings.fft_size).into_iter().map(|s| s * e.audio_level).collect(),
            None => vec![0.0; self.settings.fft_size],
        };
        let (fft, time) = self.analyser.analyse(self.settings, &samples);
        let (mut values, mut peak, mut amp_peak) = (0.0, 0.0, 0.0);
        for i in 0..bins {
            let a = time[i] as f64;
            values += a * a;
            peak += fft[i] as f64;
            amp_peak += a;
        }
        let n = bins as f64;
        e.set_num(self.avg_peak, peak / n / 128.0);
        e.set_num(self.avg_amp, amp_peak / n / 256.0);
        let rms = (values / n).sqrt();
        let rms = rms.max(rms * e.num(self.smoothing));
        e.set_num(self.avg_rms, rms / 256.0);
        e.set(self.fft_out, Value::Arr(Rc::new(fft.iter().map(|v| *v as f64).collect())));
        // getByteTimeDomainData into an array of frequencyBinCount: the first half of the window
        e.set(self.amp_out, Value::Arr(Rc::new(time[..bins].iter().map(|v| *v as f64).collect())));
        e.set_num(self.fft_length, bins as f64);
        e.trigger(self.trigger_out);
    }
}

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.WebAudio.AudioAnalyzer_v2", audio_analyzer_v2);
    r.insert("Ops.WebAudio.AudioInput_v2", audio_input_v2);
    r.insert("Ops.WebAudio.AudioInput_v3", audio_input_v3);
    r.insert("Ops.WebAudio.AudioOutput_v2", audio_output_v2);
    r.insert("Ops.WebAudio.Gain", gain);
}
