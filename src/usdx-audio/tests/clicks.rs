//! About me: tests for the click excerpt of the new-song timing step (task
//! P10-05, plan section 7.3) and the WAV writer that stores it. "Play with
//! clicks" plays 10 s of the song audio from the first beat with a 20 ms
//! 1 kHz click on every beat of the chosen tempo (user decision 2026-12-19,
//! "Pre-mixed 10 s WAV"); the song is mixed at half level and the click at
//! half level, so the sum never clips (user decision 2026-12-19, "Song at
//! half, click at half"). The WAV writer writes 16-bit mono PCM with the
//! canonical 44-byte header.

use usdx_audio::tempo::{
    CLICK_AMPLITUDE, CLICK_EXCERPT_MS, CLICK_HZ, CLICK_MS, SONG_LEVEL, TEMPO_RATE, click_excerpt,
};
use usdx_audio::wav::write_wav;

/// The samples of one millisecond at the tempo rate.
const PER_MS: f64 = TEMPO_RATE as f64 / 1000.0;

/// The samples of one click.
fn click_len() -> usize {
    (CLICK_MS * PER_MS).round() as usize
}

#[test]
fn the_click_is_20_ms_of_1_khz_at_half_level_over_the_song_at_half() {
    assert_eq!(CLICK_MS, 20.0);
    assert_eq!(CLICK_HZ, 1000.0);
    assert_eq!(CLICK_AMPLITUDE, 0.5);
    assert_eq!(SONG_LEVEL, 0.5);
    assert_eq!(CLICK_EXCERPT_MS, 10_000.0);
}

#[test]
fn the_excerpt_is_ten_seconds_of_the_song_from_the_first_beat() {
    // 20 s of a ramp; the excerpt starts at the sample of the first beat.
    let samples: Vec<f32> = (0..20 * TEMPO_RATE as usize)
        .map(|index| (index % 1000) as f32 / 2000.0)
        .collect();
    let excerpt = click_excerpt(&samples, 2000.0, 0.0);
    assert_eq!(excerpt.len(), 10 * TEMPO_RATE as usize);
    let first = (2000.0 * PER_MS) as usize;
    for (index, value) in excerpt.iter().enumerate().step_by(997) {
        assert_eq!(*value, samples[first + index] * 0.5, "sample {index}");
    }
}

#[test]
fn a_click_starts_on_every_beat_of_the_tempo() {
    // Silence, so only the clicks sound: 120 BPM is a beat every 500 ms.
    let samples = vec![0.0_f32; 30 * TEMPO_RATE as usize];
    let excerpt = click_excerpt(&samples, 1000.0, 120.0);
    assert_eq!(excerpt.len(), 10 * TEMPO_RATE as usize);
    let beat = (500.0 * PER_MS) as usize;
    for k in 0..20 {
        let start = k * beat;
        let click = &excerpt[start..start + click_len()];
        let peak = click.iter().fold(0.0_f32, |max, v| max.max(v.abs()));
        assert!((0.49..=0.5).contains(&peak), "beat {k}: peak {peak}");
        // The click is a sine starting at zero phase.
        assert_eq!(click[0], 0.0, "beat {k} starts at zero");
        assert!(
            excerpt[start + click_len()..start + beat]
                .iter()
                .all(|v| *v == 0.0),
            "beat {k}: silence after the click"
        );
    }
}

#[test]
fn the_clicks_follow_a_fractional_tempo_without_drift() {
    // 112.5 BPM: beat k at k x 533.33 ms, rounded to the nearest sample.
    let samples = vec![0.0_f32; 30 * TEMPO_RATE as usize];
    let excerpt = click_excerpt(&samples, 0.0, 112.5);
    let beat_ms = 60_000.0 / 112.5;
    for k in [1_usize, 7, 18] {
        let start = (k as f64 * beat_ms * PER_MS).round() as usize;
        assert_eq!(excerpt[start - 1], 0.0, "beat {k}: silent before");
        assert!(
            excerpt[start + 11].abs() > 0.4,
            "beat {k}: the click sounds"
        );
    }
}

#[test]
fn the_excerpt_ends_with_the_song() {
    let samples = vec![0.0_f32; 5 * TEMPO_RATE as usize];
    assert_eq!(
        click_excerpt(&samples, 1000.0, 120.0).len(),
        4 * TEMPO_RATE as usize
    );
    assert!(click_excerpt(&samples, 6000.0, 120.0).is_empty());
}

#[test]
fn a_negative_first_beat_starts_at_the_song_start() {
    let samples = vec![0.25_f32; 12 * TEMPO_RATE as usize];
    let excerpt = click_excerpt(&samples, -300.0, 0.0);
    assert_eq!(excerpt.len(), 10 * TEMPO_RATE as usize);
    assert_eq!(excerpt[0], 0.125);
}

#[test]
fn no_usable_tempo_gives_the_song_without_clicks() {
    let samples = vec![0.0_f32; 12 * TEMPO_RATE as usize];
    for bpm in [0.0, -60.0, f64::NAN, f64::INFINITY] {
        assert!(
            click_excerpt(&samples, 0.0, bpm).iter().all(|v| *v == 0.0),
            "{bpm}"
        );
    }
}

#[test]
fn the_wav_is_16_bit_mono_pcm_with_the_canonical_header() {
    let dir = tempfile::tempdir().expect("the temporary directory is created");
    let path = dir.path().join("clicks.wav");
    let samples = [0.0_f32, 0.5, -0.5, 1.0, -1.0, 2.0, -2.0];
    write_wav(&path, TEMPO_RATE, &samples).expect("the wav is written");
    let bytes = std::fs::read(&path).expect("the wav is read");
    let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let u32_at =
        |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    assert_eq!(bytes.len(), 44 + samples.len() * 2);
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(u32_at(4), 36 + samples.len() as u32 * 2);
    assert_eq!(&bytes[8..16], b"WAVEfmt ");
    assert_eq!(u32_at(16), 16);
    assert_eq!(u16_at(20), 1, "PCM");
    assert_eq!(u16_at(22), 1, "mono");
    assert_eq!(u32_at(24), TEMPO_RATE);
    assert_eq!(u32_at(28), TEMPO_RATE * 2, "bytes per second");
    assert_eq!(u16_at(32), 2, "block align");
    assert_eq!(u16_at(34), 16, "bits per sample");
    assert_eq!(&bytes[36..40], b"data");
    assert_eq!(u32_at(40), samples.len() as u32 * 2);
    let values: Vec<i16> = (0..samples.len())
        .map(|index| i16::from_le_bytes([bytes[44 + index * 2], bytes[45 + index * 2]]))
        .collect();
    // Full scale is 32767; values past it are clamped.
    assert_eq!(values, [0, 16384, -16384, 32767, -32767, 32767, -32767]);
}

#[test]
fn a_wav_in_a_missing_folder_is_an_error() {
    let dir = tempfile::tempdir().expect("the temporary directory is created");
    let path = dir.path().join("missing").join("clicks.wav");
    assert!(write_wav(&path, TEMPO_RATE, &[0.0]).is_err());
}
