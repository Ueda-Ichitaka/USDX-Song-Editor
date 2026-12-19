//! About me: the tempo detection of the new-song timing step (plan section
//! 7.3, task P10-02). It decodes the song audio through the shared GStreamer
//! decoding at 44100 Hz mono and runs stratum-dsp's tempo and beat tracking
//! on it, giving the tempo in beats per minute and the beat times in
//! milliseconds; `tap_tempo` turns the user's Space presses on the beat into
//! a tempo. The rate is fixed at 44100 Hz because the corpus measurement of
//! 2026-12-19 gave another tempo on 15 of 86 songs at 22050 Hz. stratum-dsp
//! reports no progress, so the progress covers the decoding.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::analysis::decode_mono;
use crate::player::AudioError;

/// The sample rate the tempo detection decodes to.
pub const TEMPO_RATE: u32 = 44100;

/// How many presses on the beat tap tempo takes.
pub const TAP_TEMPO_PRESSES: usize = 8;

/// The detected tempo: beats per minute and the beat times in milliseconds
/// from the start of the audio.
#[derive(Debug, Clone, PartialEq)]
pub struct Tempo {
    pub bpm: f64,
    pub beats_ms: Vec<f64>,
}

/// tempo_of_samples detects the tempo of mono samples at the tempo rate;
/// None when stratum-dsp finds no tempo. Input it refuses (empty, or silent
/// after its trimming) is an `Analysis` error with its message.
pub fn tempo_of_samples(samples: &[f32]) -> Result<Option<Tempo>, AudioError> {
    let result =
        stratum_dsp::analyze_bpm(samples, TEMPO_RATE, &stratum_dsp::AnalysisConfig::default())
            .map_err(|error| AudioError::Analysis(error.to_string()))?;
    let bpm = f64::from(result.bpm);
    if !bpm.is_finite() || bpm <= 0.0 {
        return Ok(None);
    }
    let beats_ms = result
        .beat_grid
        .beats
        .iter()
        .map(|seconds| f64::from(*seconds) * 1000.0)
        .collect();
    Ok(Some(Tempo { bpm, beats_ms }))
}

/// decode_for_tempo decodes an audio file to mono samples at the tempo
/// rate; `progress` reports the fraction decoded and `cancel` stops it.
pub fn decode_for_tempo(
    path: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(f32),
) -> Result<Vec<f32>, AudioError> {
    if !path.is_file() {
        return Err(AudioError::File(path.display().to_string()));
    }
    let mut samples = Vec::new();
    decode_mono(
        path,
        TEMPO_RATE as i32,
        cancel,
        progress,
        &mut |sample, _| samples.push(sample),
    )?;
    Ok(samples)
}

/// detect_tempo detects the tempo of an audio file; `progress` reaches 0.9
/// with the decoding and 1.0 with the result, `cancel` stops the decoding.
pub fn detect_tempo(
    path: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(f32),
) -> Result<Option<Tempo>, AudioError> {
    let samples = decode_for_tempo(path, cancel, &|fraction| progress(0.9 * fraction))?;
    let tempo = tempo_of_samples(&samples)?;
    progress(1.0);
    Ok(tempo)
}

/// tap_tempo gives the tempo of the last `TAP_TEMPO_PRESSES` presses on the
/// beat (times in milliseconds): 60000 over the median interval. None with
/// fewer presses or with presses that are not in time order.
pub fn tap_tempo(presses_ms: &[f64]) -> Option<f64> {
    if presses_ms.len() < TAP_TEMPO_PRESSES {
        return None;
    }
    let last = &presses_ms[presses_ms.len() - TAP_TEMPO_PRESSES..];
    let mut intervals: Vec<f64> = last.windows(2).map(|pair| pair[1] - pair[0]).collect();
    if !intervals
        .iter()
        .all(|interval| interval.is_finite() && *interval > 0.0)
    {
        return None;
    }
    intervals.sort_by(f64::total_cmp);
    Some(60000.0 / intervals[intervals.len() / 2])
}
