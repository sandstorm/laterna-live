//! Ops.WebAudio.AudioAnalyzer_v2

use laterna_algo_audio_spectrum::{Analyser, AnalyserSettings, Follow, Follower};
use crate::engine::{Builder, Engine, Op, PortId, Value};
use std::rc::Rc;
use super::audio_nodes::node_of;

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
    /// live: the spectrum as the show's attack and release follow it (`Engine::sound_follow`)
    follower: Follower,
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
        analyser: Analyser::default(), follower: Follower::default(), settings, updating: false, buffer_len: 128, had_input: false,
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
        let (mut fft, time) = self.analyser.analyse(self.settings, &samples);
        if let Some(follow) = e.sound_follow {
            self.follower.follow(&mut fft, e.now, Follow { attack: follow.attack, release: follow.release });
        }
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
