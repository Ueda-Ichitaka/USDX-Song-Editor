//! About me: tests for the detected pitch overlay's plain logic (round R-13,
//! controller::pitch_overlay). The curve folds each voiced frame by octaves
//! to the note sung at that time (the nearest note outside notes), breaks at
//! unvoiced frames and jumps, fades by the voiced probability down to 30 %
//! and thins out to one point per step when zoomed out. The pitch lane
//! state starts a detection only for the waveform track while the switch is
//! on, cancels it when the track changes or the switch goes off, takes only
//! the result of the job it still wants and reports the detecting badge.
//! The notes the curve folds to are the sung notes (normal and golden);
//! they reach the overlay item as a flat list of start, end and pitch.
//! It is tested without GStreamer on hand-built pitch frames.

use std::path::PathBuf;

use cxx_qt_lib::{QList, QVariant};
use usdx_audio::pitch::Pitch;
use usdx_song_editor::bridge::pitch_overlay::{fold_note_list, parse_fold_notes};
use usdx_song_editor::controller::notes::VisibleNote;
use usdx_song_editor::controller::pitch_overlay::{
    CurveView, FoldNote, MIN_ALPHA, PitchLane, curve_segments, fold_notes, fold_to, reference_pitch,
};

/// pitch builds 10 ms frames from (midi, probability) pairs.
fn pitch(frames: &[(Option<f32>, f32)]) -> Pitch {
    Pitch {
        hop_ms: 10.0,
        midi: frames.iter().map(|(midi, _)| *midi).collect(),
        probability: frames.iter().map(|(_, prob)| *prob).collect(),
    }
}

/// At 150 BPM and no gap a beat lasts 100 ms: ten frames per beat.
fn view() -> CurveView {
    CurveView {
        bpm: 150.0,
        gap_ms: 0.0,
        from_beat: 0.0,
        to_beat: 1000.0,
        step_beats: 0.0,
    }
}

fn note(start: f64, end: f64, pitch: i32) -> FoldNote {
    FoldNote {
        start_beat: start,
        end_beat: end,
        pitch,
    }
}

#[test]
fn a_pitch_folds_by_octaves_to_the_nearest_copy_of_the_reference() {
    assert_eq!(fold_to(69.0, 69), 69.0);
    assert!((fold_to(57.2, 69) - 69.2).abs() < 1e-4);
    assert_eq!(fold_to(81.0, 70), 69.0);
    assert_eq!(fold_to(45.0, 57), 57.0);
    // Exactly half an octave away stays on one side, never flips.
    assert_eq!(fold_to(63.0, 69), 63.0);
}

#[test]
fn the_reference_is_the_note_sung_at_that_time_or_the_nearest() {
    let notes = [note(0.0, 4.0, 60), note(10.0, 12.0, 67)];
    assert_eq!(reference_pitch(&notes, 2.0), Some(60));
    assert_eq!(reference_pitch(&notes, 11.0), Some(67));
    assert_eq!(
        reference_pitch(&notes, 6.0),
        Some(60),
        "2 beats after the first"
    );
    assert_eq!(
        reference_pitch(&notes, 9.0),
        Some(67),
        "1 beat before the second"
    );
    assert_eq!(reference_pitch(&notes, 50.0), Some(67));
    assert_eq!(reference_pitch(&notes, -5.0), Some(60));
    assert_eq!(reference_pitch(&[], 1.0), None);
}

#[test]
fn the_curve_maps_frames_to_beats_and_folds_them() {
    // A note on A4 over beats 0 to 4; the singer is detected an octave low.
    let notes = [note(0.0, 4.0, 69)];
    let frames = vec![(Some(57.0), 1.0); 5];
    let segments = curve_segments(&pitch(&frames), &notes, &view());
    assert_eq!(segments.len(), 1);
    let points = &segments[0];
    assert_eq!(points.len(), 5);
    assert_eq!(points[0].beat, 0.0);
    assert!((points[4].beat - 0.4).abs() < 1e-9);
    assert!(points.iter().all(|point| point.pitch == 69.0));
}

#[test]
fn the_gap_shifts_the_curve_on_the_beat_axis() {
    let frames = vec![(Some(60.0), 1.0); 3];
    let mut shifted = view();
    shifted.gap_ms = 1000.0;
    shifted.from_beat = -100.0;
    let segments = curve_segments(&pitch(&frames), &[], &shifted);
    assert!((segments[0][0].beat - -10.0).abs() < 1e-9);
}

#[test]
fn without_notes_the_curve_is_not_folded() {
    let frames = vec![(Some(57.5), 1.0); 2];
    let segments = curve_segments(&pitch(&frames), &[], &view());
    assert_eq!(segments[0][0].pitch, 57.5);
}

#[test]
fn unvoiced_frames_and_jumps_break_the_curve() {
    let frames = [
        (Some(60.0), 1.0),
        (Some(60.2), 1.0),
        (None, 0.1),
        (Some(60.0), 1.0),
        (Some(60.1), 1.0),
        // A jump of 5 semitones from one frame to the next.
        (Some(65.1), 1.0),
        (Some(65.0), 1.0),
    ];
    let segments = curve_segments(&pitch(&frames), &[], &view());
    let lengths: Vec<usize> = segments.iter().map(Vec::len).collect();
    assert_eq!(lengths, vec![2, 2, 2]);
}

#[test]
fn a_single_voiced_frame_draws_nothing() {
    let frames = [(None, 0.0), (Some(60.0), 0.9), (None, 0.0)];
    assert!(curve_segments(&pitch(&frames), &[], &view()).is_empty());
}

#[test]
fn the_alpha_follows_the_probability_with_a_floor() {
    let frames = [(Some(60.0), 0.05), (Some(60.0), 0.6), (Some(60.0), 1.0)];
    let segments = curve_segments(&pitch(&frames), &[], &view());
    let alphas: Vec<f32> = segments[0].iter().map(|point| point.alpha).collect();
    assert_eq!(alphas, vec![MIN_ALPHA, 0.6, 1.0]);
    assert_eq!(MIN_ALPHA, 0.3);
}

#[test]
fn only_frames_in_the_view_and_one_beyond_each_side_are_kept() {
    let frames = vec![(Some(60.0), 1.0); 100];
    let mut window = view();
    window.from_beat = 2.0;
    window.to_beat = 4.0;
    let segments = curve_segments(&pitch(&frames), &[], &window);
    let points = &segments[0];
    assert!((points.first().unwrap().beat - 1.9).abs() < 1e-9);
    assert!((points.last().unwrap().beat - 4.1).abs() < 1e-9);
}

#[test]
fn a_zoomed_out_view_keeps_one_point_per_step() {
    let frames = vec![(Some(60.0), 1.0); 41];
    let mut coarse = view();
    coarse.step_beats = 1.0;
    let segments = curve_segments(&pitch(&frames), &[], &coarse);
    let beats: Vec<f64> = segments[0].iter().map(|point| point.beat).collect();
    // Beats 0 to 4 at 0.1 apart: one point per beat, and the last frame.
    assert_eq!(beats.len(), 5);
    assert!((beats[4] - 4.0).abs() < 1e-9);
}

#[test]
fn no_bpm_draws_nothing() {
    let frames = vec![(Some(60.0), 1.0); 5];
    let mut broken = view();
    broken.bpm = 0.0;
    assert!(curve_segments(&pitch(&frames), &[], &broken).is_empty());
}

fn song_vocals() -> Option<PathBuf> {
    Some(PathBuf::from("/songs/a/vocals.opus"))
}

fn song_mix() -> Option<PathBuf> {
    Some(PathBuf::from("/songs/a/song.opus"))
}

fn detected() -> Pitch {
    pitch(&[(Some(60.0), 1.0), (Some(60.0), 1.0)])
}

#[test]
fn the_switch_on_starts_one_detection_of_the_track() {
    let mut lane = PitchLane::new();
    let change = lane.set_source(song_vocals(), true);
    let job = change.start.expect("a detection starts");
    assert_eq!(Some(job.path.clone()), song_vocals());
    assert!(change.cancel.is_none());
    assert!(lane.detecting());
    assert_eq!(lane.progress(), 0.0);
    lane.job_progress(job.id, 0.4);
    assert_eq!(lane.progress(), 0.4);
    // The same source again changes nothing.
    let again = lane.set_source(song_vocals(), true);
    assert!(again.start.is_none() && again.cancel.is_none());
    lane.job_finished(job.id, Ok(detected()));
    assert!(!lane.detecting());
    assert_eq!(lane.pitch(), Some(&detected()));
}

#[test]
fn the_switch_off_starts_nothing_and_cancels_a_running_detection() {
    let mut lane = PitchLane::new();
    assert!(lane.set_source(song_vocals(), false).start.is_none());
    assert!(!lane.detecting());
    let job = lane.set_source(song_vocals(), true).start.unwrap();
    let off = lane.set_source(song_vocals(), false);
    assert_eq!(off.cancel, Some(job.id));
    assert!(!lane.detecting());
    assert!(lane.pitch().is_none());
    // A late result of the cancelled job is ignored.
    lane.job_finished(job.id, Ok(detected()));
    assert!(lane.pitch().is_none());
}

#[test]
fn the_switch_off_hides_a_finished_result_and_on_shows_it_again() {
    let mut lane = PitchLane::new();
    let job = lane.set_source(song_vocals(), true).start.unwrap();
    lane.job_finished(job.id, Ok(detected()));
    lane.set_source(song_vocals(), false);
    assert!(lane.pitch().is_none());
    let on = lane.set_source(song_vocals(), true);
    assert!(on.start.is_none(), "the result is kept, no new detection");
    assert_eq!(lane.pitch(), Some(&detected()));
}

#[test]
fn a_new_track_cancels_the_old_detection_and_starts_its_own() {
    let mut lane = PitchLane::new();
    let first = lane.set_source(song_vocals(), true).start.unwrap();
    let change = lane.set_source(song_mix(), true);
    assert_eq!(change.cancel, Some(first.id));
    let second = change.start.expect("the mix is detected");
    assert_ne!(second.id, first.id);
    assert_eq!(Some(second.path), song_mix());
    lane.job_finished(first.id, Ok(detected()));
    assert!(lane.pitch().is_none(), "the vocals result is not the mix's");
}

#[test]
fn no_track_has_no_pitch_and_no_detection() {
    let mut lane = PitchLane::new();
    assert!(lane.set_source(None, true).start.is_none());
    assert!(!lane.detecting());
    assert!(lane.pitch().is_none());
}

#[test]
fn a_failed_detection_is_not_retried_for_the_same_track() {
    let mut lane = PitchLane::new();
    let job = lane.set_source(song_vocals(), true).start.unwrap();
    lane.job_finished(job.id, Err(String::from("broken file")));
    assert!(!lane.detecting());
    assert!(lane.pitch().is_none());
    lane.set_source(song_vocals(), false);
    assert!(lane.set_source(song_vocals(), true).start.is_none());
}

#[test]
fn the_held_badge_pins_the_detection_for_the_screenshots() {
    let mut lane = PitchLane::new();
    let job = lane.set_source(song_vocals(), true).start.unwrap();
    assert_eq!(lane.hold_detecting(0.42), Some(job.id));
    assert!(lane.detecting());
    assert_eq!(lane.progress(), 0.42);
    lane.job_finished(job.id, Ok(detected()));
    assert!(lane.detecting(), "the held badge stays");
}

fn visible(start: f64, length: i64, pitch: i32, kind: &'static str) -> VisibleNote {
    VisibleNote {
        row_id: usdx_format::rows::RowId(0),
        start,
        length,
        pitch,
        kind,
        text: String::new(),
        line_offset: 0,
    }
}

#[test]
fn the_fold_notes_are_the_sung_notes() {
    let notes = [
        visible(0.0, 4, 60, ":"),
        visible(4.0, 2, 62, "*"),
        visible(8.0, 2, 30, "F"),
        visible(10.0, 2, 30, "R"),
        visible(12.0, 2, 30, "G"),
    ];
    assert_eq!(
        fold_notes(&notes),
        vec![note(0.0, 4.0, 60), note(4.0, 6.0, 62)]
    );
}

#[test]
fn the_fold_notes_pass_through_a_flat_list() {
    let notes = vec![note(0.0, 4.0, 60), note(4.5, 6.0, 62)];
    let list = fold_note_list(&notes);
    assert_eq!(list.len(), 6);
    assert_eq!(parse_fold_notes(&list), notes);
    // A cut-off triple is dropped instead of read wrong.
    let mut cut = QList::<QVariant>::default();
    cut.append(QVariant::from(&1.0_f64));
    cut.append(QVariant::from(&2.0_f64));
    assert!(parse_fold_notes(&cut).is_empty());
}
