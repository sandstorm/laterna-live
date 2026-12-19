//! Ops.WebAudio.*: live input (AudioInput), Gain, AudioOutput (a sink: nothing is played) and
//! AudioAnalyzer_v2 (FFT / waveform arrays). Audio node ports carry `audio::AudioNode`; see
//! laterna-base-media's audio.rs for the device choice, laterna-algo-audio-spectrum for the analyser maths.

mod audio_analyzer;
mod audio_input;
mod audio_nodes;
mod audio_output;
mod gain;

use crate::ops::Registry;
use audio_analyzer::audio_analyzer_v2;
use audio_input::{audio_input_v2, audio_input_v3};
use audio_output::audio_output_v2;
use gain::gain;

pub(crate) fn register(r: &mut Registry) {
    r.insert("Ops.WebAudio.AudioAnalyzer_v2", audio_analyzer_v2);
    r.insert("Ops.WebAudio.AudioInput_v2", audio_input_v2);
    r.insert("Ops.WebAudio.AudioInput_v3", audio_input_v3);
    r.insert("Ops.WebAudio.AudioOutput_v2", audio_output_v2);
    r.insert("Ops.WebAudio.Gain", gain);
}
