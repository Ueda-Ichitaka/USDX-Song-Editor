//! About me: the pitch detection of the usdx-audio library (round R-13, plan
//! P7-12). It runs the pyin crate (probabilistic YIN, chosen by the
//! estimator comparison recorded in PROGRESS R-13) on the analysis
//! pipeline's 22050 Hz mono samples with a 10 ms hop (220 samples) between
//! 70 and 1000 Hz, and keeps per frame the MIDI pitch of a voiced frame and
//! its voiced probability. pyin works on the whole signal at once; to bound
//! its memory it runs on chunks of 30 s with 2 s of overlap on each side,
//! each chunk keeping only the frames of its own span, which reports the
//! progress per chunk and agrees with a run in one piece. Results go
//! through the cache like the waveform peaks, so a file is detected once
//! per file version.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::analysis::decode_mono;
use crate::cache;
use crate::player::AudioError;

/// The sample rate the detection runs at (the analysis pipeline's rate).
pub const ANALYSIS_RATE: i32 = crate::analysis::ANALYSIS_RATE;
/// The samples between two frames: 10 ms at the analysis rate.
pub const HOP_SAMPLES: usize = 220;
/// The pyin frame length in samples (93 ms); its autocorrelation window is
/// half of it.
const FRAME_SAMPLES: usize = 2048;
/// The detected range in Hz: a low male voice to a high soprano.
const MIN_HZ: f64 = 70.0;
const MAX_HZ: f64 = 1000.0;

/// The detected pitch of an audio file: one frame per hop, the first
/// centred on the first sample. `midi` holds the MIDI pitch of a voiced
/// frame (None for unvoiced), `probability` the voiced probability.
#[derive(Debug, Clone, PartialEq)]
pub struct Pitch {
    pub hop_ms: f64,
    pub midi: Vec<Option<f32>>,
    pub probability: Vec<f32>,
}

/// How the samples are split for pyin: chunks of `chunk_s` seconds, each
/// run with `overlap_s` seconds more on both sides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchChunking {
    pub chunk_s: f64,
    pub overlap_s: f64,
}

impl Default for PitchChunking {
    fn default() -> Self {
        PitchChunking {
            chunk_s: 30.0,
            overlap_s: 2.0,
        }
    }
}

/// The MIDI pitch of a frequency, None outside the detected range.
fn midi_of(hz: f32) -> Option<f32> {
    let hz = f64::from(hz);
    (hz.is_finite() && (MIN_HZ..=MAX_HZ).contains(&hz))
        .then(|| (69.0 + 12.0 * (hz / 440.0).log2()) as f32)
}

/// pitch_of_samples detects the pitch of mono samples at the analysis rate,
/// chunk by chunk; `progress` reports the fraction done after every chunk
/// and None means `cancel` stopped it.
pub fn pitch_of_samples(
    samples: &[f32],
    chunking: PitchChunking,
    cancel: &AtomicBool,
    progress: &dyn Fn(f32),
) -> Option<Pitch> {
    let rate = ANALYSIS_RATE as usize;
    let total = samples.len() / HOP_SAMPLES + 1;
    let chunk = ((chunking.chunk_s * rate as f64) as usize / HOP_SAMPLES).max(1);
    let overlap = (chunking.overlap_s * rate as f64) as usize / HOP_SAMPLES;
    let mut midi = vec![None; total];
    let mut probability = vec![0.0_f32; total];
    let mut executor = pyin::PYINExecutor::<f32>::new(
        MIN_HZ,
        MAX_HZ,
        ANALYSIS_RATE as u32,
        FRAME_SAMPLES,
        None,
        Some(HOP_SAMPLES),
        None,
    );
    let mut first = 0;
    while first < total {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let last = (first + chunk).min(total);
        let from = first.saturating_sub(overlap);
        let to = (last + overlap).min(total);
        // Frame k is centred on sample k * hop; the piece runs from the
        // centre of its first frame to the centre of its last one, padded
        // with zeros up to one pyin frame, and pyin centres its own frames.
        let start = from * HOP_SAMPLES;
        let end = ((to - 1) * HOP_SAMPLES + 1).min(samples.len());
        let mut piece =
            samples[start.min(samples.len())..end.max(start.min(samples.len()))].to_vec();
        piece.resize(piece.len().max(FRAME_SAMPLES), 0.0);
        let (_times, f0, voiced, voiced_probability) = executor.pyin(
            &piece,
            f32::NAN,
            pyin::Framing::Center(pyin::PadMode::Constant(0.0)),
        );
        for frame in first..last {
            let local = frame - from;
            if local < f0.len() {
                probability[frame] = voiced_probability[local];
                if voiced[local] {
                    midi[frame] = midi_of(f0[local]);
                }
            }
        }
        first = last;
        progress(first as f32 / total as f32);
    }
    Some(Pitch {
        hop_ms: HOP_SAMPLES as f64 * 1000.0 / rate as f64,
        midi,
        probability,
    })
}

/// analyze_pitch detects the pitch of an audio file, using the cache when
/// the file version matches; `progress` reports the fraction done (the
/// decoding counts for the first tenth) and `cancel` stops it.
pub fn analyze_pitch(
    path: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(f32),
) -> Result<Pitch, AudioError> {
    if !path.is_file() {
        return Err(AudioError::File(path.display().to_string()));
    }
    if let Some(cached) = cache::load_pitch(path) {
        return Ok(cached);
    }
    let mut samples = Vec::new();
    decode_mono(
        path,
        ANALYSIS_RATE,
        cancel,
        &|fraction| progress(0.1 * fraction),
        &mut |sample, _position_ms| samples.push(sample),
    )?;
    let pitch = pitch_of_samples(&samples, PitchChunking::default(), cancel, &|fraction| {
        progress(0.1 + 0.9 * fraction)
    })
    .ok_or(AudioError::Cancelled)?;
    cache::store_pitch(path, &pitch);
    Ok(pitch)
}
