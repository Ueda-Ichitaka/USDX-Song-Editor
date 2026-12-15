//! About me: tests for the pitch detection of the usdx-audio library (round
//! R-13, plan P7-12). The pure part runs pyin on generated sine signals at
//! the analysis rate, so it needs no GStreamer: a 440 Hz tone reads MIDI 69,
//! silence reads nothing, a 440 to 660 Hz step changes within 50 ms of the
//! step, the chunked run agrees with a run in one piece, the cancel flag
//! stops it and the progress climbs to 1. The file part decodes the generated
//! test tone through GStreamer and reads its tone and silence, and a second
//! run comes from the cache.

use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use usdx_audio::pitch::{
    ANALYSIS_RATE, HOP_SAMPLES, Pitch, PitchChunking, analyze_pitch, pitch_of_samples,
};

/// sine builds `seconds` of a sine at `hz` (silence for 0 Hz) at the
/// analysis rate, amplitude 0.5.
fn sine(hz: f64, seconds: f64) -> Vec<f32> {
    let count = (seconds * f64::from(ANALYSIS_RATE)) as usize;
    (0..count)
        .map(|index| {
            if hz == 0.0 {
                0.0
            } else {
                let time = index as f64 / f64::from(ANALYSIS_RATE);
                (0.5 * (2.0 * std::f64::consts::PI * hz * time).sin()) as f32
            }
        })
        .collect()
}

fn run(samples: &[f32], chunking: PitchChunking) -> Pitch {
    let cancel = AtomicBool::new(false);
    pitch_of_samples(samples, chunking, &cancel, &|_| {}).expect("the detection is not cancelled")
}

/// frame_at returns the frame index centred nearest to `ms`.
fn frame_at(pitch: &Pitch, ms: f64) -> usize {
    (ms / pitch.hop_ms).round() as usize
}

#[test]
fn the_hop_is_ten_milliseconds() {
    let pitch = run(&sine(440.0, 1.0), PitchChunking::default());
    assert_eq!(HOP_SAMPLES, 220);
    assert!((pitch.hop_ms - 220.0 * 1000.0 / 22050.0).abs() < 1e-9);
    // One frame per hop, the first centred on the first sample.
    assert_eq!(pitch.midi.len(), 22050 / 220 + 1);
    assert_eq!(pitch.probability.len(), pitch.midi.len());
}

#[test]
fn a_440_hz_tone_reads_midi_69() {
    let pitch = run(&sine(440.0, 3.0), PitchChunking::default());
    for ms in [500.0, 1500.0, 2500.0] {
        let frame = frame_at(&pitch, ms);
        let midi = pitch.midi[frame].expect("the tone is voiced");
        assert!((midi - 69.0).abs() < 0.3, "{ms} ms read {midi}");
        assert!(pitch.probability[frame] > 0.5, "{ms} ms is confident");
    }
}

#[test]
fn silence_reads_nothing() {
    let pitch = run(&sine(0.0, 2.0), PitchChunking::default());
    assert!(pitch.midi.iter().all(Option::is_none));
}

#[test]
fn a_step_from_440_to_660_hz_changes_within_50_ms() {
    let mut samples = sine(440.0, 1.5);
    // The second tone continues in phase from the step.
    let offset = samples.len();
    samples.extend((0..(1.5 * 22050.0) as usize).map(|index| {
        let time = (offset + index) as f64 / 22050.0;
        (0.5 * (2.0 * std::f64::consts::PI * 660.0 * time).sin()) as f32
    }));
    let pitch = run(&samples, PitchChunking::default());
    let high = 69.0 + 12.0 * (1.5_f32).log2();
    let before = pitch.midi[frame_at(&pitch, 1450.0)].expect("voiced before the step");
    let after = pitch.midi[frame_at(&pitch, 1550.0)].expect("voiced after the step");
    assert!((before - 69.0).abs() < 0.3, "before the step read {before}");
    assert!((after - high).abs() < 0.3, "after the step read {after}");
}

#[test]
fn the_chunked_run_agrees_with_one_piece() {
    // A gliding tone over 4 s, chunked in 1 s pieces with 0.3 s overlap.
    let samples: Vec<f32> = (0..4 * 22050)
        .map(|index| {
            // 220 Hz rising one octave over the 4 s: the phase is the
            // integral of 220 * 2^(t / 4).
            let time = index as f64 / 22050.0;
            let phase = 2.0 * std::f64::consts::PI * 220.0 * 4.0 / std::f64::consts::LN_2
                * (2f64.powf(time / 4.0) - 1.0);
            (0.5 * phase.sin()) as f32
        })
        .collect();
    let whole = run(
        &samples,
        PitchChunking {
            chunk_s: 100.0,
            overlap_s: 0.0,
        },
    );
    let chunked = run(
        &samples,
        PitchChunking {
            chunk_s: 1.0,
            overlap_s: 0.3,
        },
    );
    assert_eq!(whole.midi.len(), chunked.midi.len());
    let agreeing = whole
        .midi
        .iter()
        .zip(&chunked.midi)
        .filter(|(a, b)| match (a, b) {
            (Some(a), Some(b)) => (a - b).abs() < 0.5,
            (None, None) => true,
            _ => false,
        })
        .count();
    assert!(
        agreeing * 100 >= whole.midi.len() * 98,
        "{agreeing} of {} frames agree",
        whole.midi.len()
    );
}

#[test]
fn the_cancel_flag_stops_the_detection() {
    let cancel = AtomicBool::new(true);
    let result = pitch_of_samples(
        &sine(440.0, 2.0),
        PitchChunking::default(),
        &cancel,
        &|_| {},
    );
    assert!(result.is_none());
}

#[test]
fn the_progress_climbs_to_one() {
    let seen = Mutex::new(Vec::new());
    let cancel = AtomicBool::new(false);
    pitch_of_samples(
        &sine(440.0, 3.0),
        PitchChunking {
            chunk_s: 1.0,
            overlap_s: 0.2,
        },
        &cancel,
        &|fraction| seen.lock().unwrap().push(fraction),
    )
    .expect("not cancelled");
    let seen = seen.into_inner().unwrap();
    assert!(seen.len() >= 3, "one report per chunk: {seen:?}");
    assert!(seen.windows(2).all(|pair| pair[0] <= pair[1]), "{seen:?}");
    assert_eq!(seen.last().copied(), Some(1.0));
}

#[test]
fn a_decoded_file_reads_its_tone_and_silence_and_comes_from_the_cache() {
    // The test tone: 2 s of 440 Hz, 1 s of silence, 2 s of 440 Hz.
    let dir = tempfile::tempdir().expect("the temporary directory is created");
    let path = dir.path().join("tone.opus");
    usdx_audio::testmedia::tone_opus(&path).expect("the test tone is generated");
    let cancel = AtomicBool::new(false);
    let pitch = analyze_pitch(&path, &cancel, &|_| {}).expect("the detection succeeds");
    let tone = pitch.midi[frame_at(&pitch, 1000.0)].expect("the tone is voiced");
    assert!((tone - 69.0).abs() < 0.3, "the tone read {tone}");
    assert!(
        pitch.midi[frame_at(&pitch, 2500.0)].is_none(),
        "the silence is unvoiced"
    );
    let again = analyze_pitch(&path, &cancel, &|_| {}).expect("the cached detection succeeds");
    assert_eq!(again, pitch);
}

#[test]
fn a_missing_file_is_a_file_error() {
    let cancel = AtomicBool::new(false);
    let result = analyze_pitch(
        std::path::Path::new("/nonexistent/x.opus"),
        &cancel,
        &|_| {},
    );
    assert!(matches!(result, Err(usdx_audio::AudioError::File(_))));
}
