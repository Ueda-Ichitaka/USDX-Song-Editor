//! About me: tests for the tempo detection of the new-song timing step (task
//! P10-02, plan section 7.3). The pure part runs stratum-dsp on generated
//! click tracks at the tempo rate (44100 Hz): 120 and 90 BPM are found with
//! their beat times; silence and empty input are analysis errors (stratum-dsp
//! refuses them; the page then shows that no tempo was found). The file part
//! writes a click track as a WAV file and runs it through the GStreamer
//! decoding at 44100 Hz, with progress, cancel and a missing file. Tap tempo
//! takes the median interval of at least 8 presses.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use usdx_audio::AudioError;
use usdx_audio::tempo::{
    TAP_TEMPO_PRESSES, TEMPO_RATE, decode_for_tempo, detect_tempo, tap_tempo, tempo_of_samples,
};

/// click_track builds `seconds` of a click per beat at `bpm`: a 20 ms 1 kHz
/// burst that fades out, at the tempo rate, starting at `first_ms`.
fn click_track(bpm: f64, seconds: f64, first_ms: f64) -> Vec<f32> {
    let rate = f64::from(TEMPO_RATE);
    let mut samples = vec![0.0f32; (seconds * rate) as usize];
    let beat_ms = 60000.0 / bpm;
    let burst = (0.020 * rate) as usize;
    let mut beat = first_ms;
    while beat < seconds * 1000.0 {
        let start = (beat / 1000.0 * rate) as usize;
        for offset in 0..burst {
            if let Some(sample) = samples.get_mut(start + offset) {
                let fade = 1.0 - offset as f64 / burst as f64;
                let time = offset as f64 / rate;
                *sample = (0.8 * fade * (2.0 * std::f64::consts::PI * 1000.0 * time).sin()) as f32;
            }
        }
        beat += beat_ms;
    }
    samples
}

/// write_wav writes mono 32-bit float samples as a WAV file.
fn write_wav(path: &Path, samples: &[f32], rate: u32) {
    let data_len = (samples.len() * 4) as u32;
    let mut bytes = Vec::with_capacity(44 + samples.len() * 4);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * 4).to_le_bytes());
    bytes.extend_from_slice(&4u16.to_le_bytes());
    bytes.extend_from_slice(&32u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, bytes).expect("the test WAV is written");
}

#[test]
fn the_tempo_rate_is_44100() {
    // Measured 2026-12-19: 22050 Hz input changed the result on 15 of 86 songs.
    assert_eq!(TEMPO_RATE, 44100);
}

#[test]
fn a_click_track_at_120_bpm_reads_120() {
    let tempo = tempo_of_samples(&click_track(120.0, 20.0, 250.0))
        .expect("the analysis runs")
        .expect("a tempo is found");
    assert!((tempo.bpm - 120.0).abs() < 0.5, "{}", tempo.bpm);
}

#[test]
fn a_click_track_at_90_bpm_reads_90() {
    let tempo = tempo_of_samples(&click_track(90.0, 20.0, 0.0))
        .expect("the analysis runs")
        .expect("a tempo is found");
    assert!((tempo.bpm - 90.0).abs() < 0.5, "{}", tempo.bpm);
}

#[test]
fn the_beats_lie_one_beat_apart_in_milliseconds() {
    let tempo = tempo_of_samples(&click_track(120.0, 20.0, 250.0))
        .expect("the analysis runs")
        .expect("a tempo is found");
    assert!(tempo.beats_ms.len() >= 30, "{}", tempo.beats_ms.len());
    let mut gaps: Vec<f64> = tempo.beats_ms.windows(2).map(|w| w[1] - w[0]).collect();
    gaps.sort_by(f64::total_cmp);
    let median = gaps[gaps.len() / 2];
    assert!((median - 500.0).abs() < 10.0, "{median}");
    assert!(tempo.beats_ms.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn silence_and_empty_input_are_analysis_errors() {
    let silence = vec![0.0f32; TEMPO_RATE as usize * 10];
    let result = tempo_of_samples(&silence);
    assert!(
        matches!(&result, Err(AudioError::Analysis(message)) if message.contains("silent")),
        "{result:?}"
    );
    let result = tempo_of_samples(&[]);
    assert!(matches!(result, Err(AudioError::Analysis(_))), "{result:?}");
}

#[test]
fn a_wav_click_track_decodes_at_the_tempo_rate() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("clicks.wav");
    // The clicks are generated at 44100 Hz; labelled 48000 Hz they last
    // 11.025 s, which the decoding resamples back to 44100 Hz.
    let clicks = click_track(120.0, 12.0, 250.0);
    write_wav(&path, &clicks, 48000);
    let cancel = AtomicBool::new(false);
    let samples = decode_for_tempo(&path, &cancel, &|_| {}).expect("the WAV decodes");
    let expected = clicks.len() * TEMPO_RATE as usize / 48000;
    assert!(
        samples.len().abs_diff(expected) < 2000,
        "{} vs {expected}",
        samples.len()
    );
}

#[test]
fn a_wav_click_track_reads_its_tempo_with_progress_to_the_end() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("clicks.wav");
    write_wav(&path, &click_track(120.0, 20.0, 250.0), TEMPO_RATE);
    let cancel = AtomicBool::new(false);
    let steps = Mutex::new(Vec::new());
    let tempo = detect_tempo(&path, &cancel, &|fraction| {
        steps.lock().unwrap().push(fraction)
    })
    .expect("the file is analysed")
    .expect("a tempo is found");
    assert!((tempo.bpm - 120.0).abs() < 0.5, "{}", tempo.bpm);
    let steps = steps.into_inner().unwrap();
    assert_eq!(steps.last().copied(), Some(1.0));
    assert!(steps.windows(2).all(|w| w[0] <= w[1]), "{steps:?}");
}

#[test]
fn a_cancelled_detection_stops() {
    let dir = tempfile::tempdir().expect("a temp dir");
    let path = dir.path().join("clicks.wav");
    write_wav(&path, &click_track(120.0, 5.0, 0.0), TEMPO_RATE);
    let cancel = AtomicBool::new(true);
    let result = detect_tempo(&path, &cancel, &|_| {});
    assert!(matches!(result, Err(AudioError::Cancelled)), "{result:?}");
}

#[test]
fn a_missing_file_is_a_file_error() {
    let cancel = AtomicBool::new(false);
    let result = detect_tempo(Path::new("/nonexistent/song.opus"), &cancel, &|_| {});
    assert!(matches!(result, Err(AudioError::File(_))), "{result:?}");
}

#[test]
fn tap_tempo_needs_eight_presses() {
    assert_eq!(TAP_TEMPO_PRESSES, 8);
    let presses: Vec<f64> = (0..7).map(|beat| f64::from(beat) * 500.0).collect();
    assert_eq!(tap_tempo(&presses), None);
    assert_eq!(tap_tempo(&[]), None);
}

#[test]
fn tap_tempo_takes_the_median_interval() {
    let presses: Vec<f64> = (0..8)
        .map(|beat| 1000.0 + f64::from(beat) * 500.0)
        .collect();
    assert_eq!(tap_tempo(&presses), Some(120.0));
    // One late and one early press do not move the median of the intervals.
    let uneven = [0.0, 600.0, 1200.0, 1900.0, 2400.0, 3000.0, 3550.0, 4200.0];
    assert_eq!(tap_tempo(&uneven), Some(100.0));
}

#[test]
fn tap_tempo_uses_the_last_eight_presses() {
    let mut presses: Vec<f64> = (0..4).map(|beat| f64::from(beat) * 1000.0).collect();
    presses.extend((0..8).map(|beat| 5000.0 + f64::from(beat) * 400.0));
    assert_eq!(tap_tempo(&presses), Some(150.0));
}

#[test]
fn tap_tempo_ignores_presses_out_of_order() {
    let presses = [0.0, 500.0, 500.0, 1000.0, 1500.0, 2000.0, 2500.0, 3000.0];
    assert_eq!(tap_tempo(&presses), None);
}
