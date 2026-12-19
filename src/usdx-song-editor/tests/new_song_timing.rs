//! About me: tests for the timing step of the new-song page (task P10-07,
//! UI_SPEC 4.13 step 4): the detected tempo rounded to one decimal and
//! chosen, "no tempo found", the half / detected / double buttons and the
//! typed tempo, Tap tempo (eight presses, the buttons follow the tapped
//! tempo, user decision 2026-12-19 "Follow the tap"), the description line,
//! the note grid's labels and text, the 10 s strip (peaks, beat ticks with
//! every fourth full, time labels) and the clicks excerpt.

use usdx_audio::tempo::{TEMPO_RATE, Tempo};
use usdx_edit::new_song::Grid;
use usdx_song_editor::controller::new_song::NewSongDraft;
use usdx_song_editor::controller::new_song_timing::{
    TempoJob, Timing, grid_label, grid_text, tempo_text,
};

/// found runs a detection that finds `bpm` with the first beat at
/// `first_ms` over `seconds` of a constant 0.5 signal.
fn found(bpm: f64, first_ms: f64, seconds: f64) -> (Timing, NewSongDraft) {
    let mut timing = Timing::default();
    let mut draft = NewSongDraft::default();
    timing.begin();
    let samples = vec![0.5_f32; (seconds * f64::from(TEMPO_RATE)) as usize];
    let beat = 60000.0 / bpm;
    let beats_ms = (0..8).map(|k| first_ms + f64::from(k) * beat).collect();
    timing.finish(&mut draft, samples, Ok(Some(Tempo { bpm, beats_ms })));
    (timing, draft)
}

#[test]
fn a_new_timing_waits_for_its_detection() {
    let mut timing = Timing::default();
    assert_eq!(timing.job(), TempoJob::Idle);
    assert!(timing.needs_detection());
    timing.begin();
    timing.progress(0.4);
    assert_eq!(timing.job(), TempoJob::Running(0.4));
    assert!(!timing.needs_detection());
}

#[test]
fn the_detected_tempo_is_rounded_and_chosen() {
    let (timing, draft) = found(111.97, 250.0, 20.0);
    assert_eq!(timing.job(), TempoJob::Found);
    assert_eq!(timing.base(), Some(112.0));
    assert_eq!(draft.tempo, Some(112.0));
    assert_eq!(timing.first_beat_ms(), 250.0);
    assert_eq!(timing.choices(), Some([56.0, 112.0, 224.0]));
    assert_eq!(tempo_text(112.0), "112.0");
    assert_eq!(
        timing.description(&draft),
        "Check the tempo with the clicks before you go on."
    );
}

#[test]
fn a_chosen_tempo_survives_a_detection_that_comes_later() {
    let mut timing = Timing::default();
    let mut draft = NewSongDraft::default();
    draft.tempo = Some(98.5);
    timing.begin();
    timing.finish(
        &mut draft,
        vec![0.0; 10],
        Ok(Some(Tempo {
            bpm: 120.0,
            beats_ms: vec![0.0],
        })),
    );
    assert_eq!(draft.tempo, Some(98.5));
    assert_eq!(timing.base(), Some(120.0));
}

#[test]
fn no_tempo_found_leaves_the_buttons_empty() {
    for result in [Ok(None), Err(String::from("the audio is silent"))] {
        let mut timing = Timing::default();
        let mut draft = NewSongDraft::default();
        timing.begin();
        timing.finish(&mut draft, vec![0.0; 100], result);
        assert_eq!(timing.job(), TempoJob::NotFound);
        assert_eq!(timing.base(), None);
        assert_eq!(timing.choices(), None);
        assert_eq!(draft.tempo, None);
        assert_eq!(timing.first_beat_ms(), 0.0);
        assert_eq!(timing.description(&draft), "Tap the tempo or type it.");
    }
}

#[test]
fn a_typed_tempo_is_taken_between_30_and_300() {
    let (mut timing, mut draft) = found(112.0, 0.0, 12.0);
    assert!(timing.type_tempo(&mut draft, "118.44"));
    assert_eq!(draft.tempo, Some(118.4));
    assert!(timing.type_tempo(&mut draft, " 30 "));
    assert_eq!(draft.tempo, Some(30.0));
    for refused in ["29.9", "300.1", "", "fast", "NaN"] {
        assert!(!timing.type_tempo(&mut draft, refused), "{refused}");
    }
    assert_eq!(draft.tempo, Some(30.0));
    // The buttons keep the detected tempo.
    assert_eq!(timing.choices(), Some([56.0, 112.0, 224.0]));
}

#[test]
fn a_button_chooses_its_tempo() {
    let (mut timing, mut draft) = found(112.0, 0.0, 12.0);
    timing.choose(&mut draft, 224.0);
    assert_eq!(draft.tempo, Some(224.0));
}

#[test]
fn tap_tempo_counts_eight_presses_and_follows_the_tap() {
    let (mut timing, mut draft) = found(112.0, 250.0, 20.0);
    assert_eq!(timing.start_tap_tempo(), 250.0);
    assert!(timing.tapping());
    assert_eq!(
        timing.description(&draft),
        "Tap tempo: press Space on every beat · 0 of 8"
    );
    for press in 0..5 {
        assert!(!timing.tap_press(&mut draft, 1000.0 + f64::from(press) * 500.0));
    }
    assert_eq!(
        timing.description(&draft),
        "Tap tempo: press Space on every beat · 5 of 8"
    );
    for press in 5..7 {
        assert!(!timing.tap_press(&mut draft, 1000.0 + f64::from(press) * 500.0));
    }
    assert!(timing.tap_press(&mut draft, 4500.0));
    assert!(!timing.tapping());
    assert_eq!(draft.tempo, Some(120.0));
    assert_eq!(timing.base(), Some(120.0));
    assert_eq!(timing.choices(), Some([60.0, 120.0, 240.0]));
    // The ticks follow the tapped tempo from the first press.
    assert_eq!(timing.first_beat_ms(), 1000.0);
}

#[test]
fn a_cancelled_tap_tempo_changes_nothing() {
    let (mut timing, mut draft) = found(112.0, 250.0, 20.0);
    timing.start_tap_tempo();
    timing.tap_press(&mut draft, 1000.0);
    timing.tap_press(&mut draft, 1400.0);
    timing.cancel_tap_tempo();
    assert!(!timing.tapping());
    assert_eq!(draft.tempo, Some(112.0));
    assert_eq!(timing.first_beat_ms(), 250.0);
}

#[test]
fn tap_tempo_without_a_detected_tempo_starts_at_the_song_start() {
    let mut timing = Timing::default();
    let mut draft = NewSongDraft::default();
    timing.begin();
    timing.finish(&mut draft, vec![0.0; 10], Ok(None));
    assert_eq!(timing.start_tap_tempo(), 0.0);
    for press in 0..8 {
        timing.tap_press(&mut draft, 600.0 + f64::from(press) * 600.0);
    }
    assert_eq!(draft.tempo, Some(100.0));
    assert_eq!(timing.choices(), Some([50.0, 100.0, 200.0]));
    assert_eq!(
        timing.description(&draft),
        "Check the tempo with the clicks before you go on."
    );
}

#[test]
fn the_grid_labels_give_one_beat_at_the_tempo() {
    assert_eq!(grid_label(Some(112.0), Grid::Coarse), "Coarse · 133.9 ms");
    assert_eq!(grid_label(Some(112.0), Grid::Fine), "Fine · 67.0 ms");
    assert_eq!(
        grid_label(Some(112.0), Grid::VeryFine),
        "Very fine · 33.5 ms"
    );
    assert_eq!(grid_label(None, Grid::Fine), "Fine");
    // 31.25 ms is a tie; it rounds up as a reader expects.
    assert_eq!(
        grid_label(Some(120.0), Grid::VeryFine),
        "Very fine · 31.3 ms"
    );
}

#[test]
fn the_grid_text_names_the_bpm_written() {
    assert_eq!(
        grid_text(Some(112.0), Grid::Fine),
        "Writes #BPM:224 (two grid beats per sixteenth note). Fine suits most songs; very fine keeps fast syllables apart."
    );
    assert_eq!(
        grid_text(Some(112.0), Grid::Coarse),
        "Writes #BPM:112 (one grid beat per sixteenth note). Fine suits most songs; very fine keeps fast syllables apart."
    );
    assert_eq!(
        grid_text(Some(98.35), Grid::VeryFine),
        "Writes #BPM:393.4 (four grid beats per sixteenth note). Fine suits most songs; very fine keeps fast syllables apart."
    );
    assert_eq!(
        grid_text(None, Grid::Fine),
        "Fine suits most songs; very fine keeps fast syllables apart."
    );
}

#[test]
fn the_strip_shows_10_s_from_the_first_beat() {
    let (timing, draft) = found(120.0, 1000.0, 20.0);
    let strip = timing.strip(&draft, 100);
    assert_eq!(strip.peaks.len(), 100);
    assert!(strip.peaks.iter().all(|peak| (*peak - 0.5).abs() < 1e-6));
    // 120 BPM: a beat every 500 ms, 20 beats in 10 s, every fourth full.
    assert_eq!(strip.ticks.len(), 20);
    assert_eq!(strip.ticks[0].x, 0.0);
    assert!((strip.ticks[1].x - 0.05).abs() < 1e-9);
    let full: Vec<bool> = strip.ticks.iter().take(5).map(|tick| tick.full).collect();
    assert_eq!(full, [true, false, false, false, true]);
    // Labels every 2 s on even seconds: 0:02.0 to 0:10.0.
    let labels: Vec<&str> = strip.labels.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(labels, ["0:02.0", "0:04.0", "0:06.0", "0:08.0", "0:10.0"]);
    assert!((strip.labels[0].0 - 0.1).abs() < 1e-9);
}

#[test]
fn a_strip_starting_on_an_even_second_is_labelled_at_its_start() {
    // As in the mock: the strip from 0:12.0 starts with the label "0:12.0".
    let (timing, draft) = found(120.0, 12000.0, 30.0);
    let strip = timing.strip(&draft, 100);
    assert_eq!(strip.labels[0], (0.0, String::from("0:12.0")));
    assert_eq!(strip.labels.len(), 6);
}

#[test]
fn the_strip_ends_with_the_audio_and_has_no_ticks_without_a_tempo() {
    let mut timing = Timing::default();
    let mut draft = NewSongDraft::default();
    timing.begin();
    timing.finish(&mut draft, vec![0.25; TEMPO_RATE as usize * 5], Ok(None));
    let strip = timing.strip(&draft, 10);
    assert!(strip.ticks.is_empty());
    assert_eq!(strip.peaks[..5], [0.25; 5]);
    assert_eq!(strip.peaks[5..], [0.0; 5]);
}

#[test]
fn the_clicks_play_from_the_first_beat_at_the_chosen_tempo() {
    let (timing, draft) = found(120.0, 1000.0, 20.0);
    let excerpt = timing.click_samples(&draft);
    // 10 s at the tempo rate; the song at half level, a click on beat 0.
    assert_eq!(excerpt.len(), TEMPO_RATE as usize * 10);
    assert!((excerpt[TEMPO_RATE as usize / 4] - 0.25).abs() < 1e-6);
    assert!(
        excerpt[..100]
            .iter()
            .any(|sample| (*sample - 0.25).abs() > 0.01)
    );
}

#[test]
fn a_reset_forgets_the_detection() {
    let (mut timing, _draft) = found(120.0, 1000.0, 20.0);
    timing.reset();
    assert_eq!(timing.job(), TempoJob::Idle);
    assert_eq!(timing.base(), None);
    assert_eq!(timing.first_beat_ms(), 0.0);
}
