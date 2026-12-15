//! About me: tests for the #GAP shift of the timing repair (round R-11,
//! UI_SPEC 4.12). The user sets the true time of the first note of a range
//! of lines; the distance to its old time moves the range. The whole voice
//! of a one-voice song moves through `#GAP` alone (exact to the
//! millisecond, the notes keep their beats); a part of a voice, or a duet
//! voice, moves its notes by whole beats and keeps `#GAP`. A moved line
//! that would overlap a staying line is refused. The fixtures use BPM 300
//! (one beat is 50 ms) and GAP 1000 (beat 0 at 1 s), so
//! `ms(beat) = 1000 + beat * 50`.

use usdx_edit::EditError;
use usdx_edit::gap_shift::{ShiftKind, plan_shift, shift_patch};
use usdx_format::bytes::decode;
use usdx_format::rows::{Document, classify};
use usdx_format::serialize::serialize;
use usdx_format::song::Song;

/// loaded classifies a song text.
fn loaded(text: &str) -> (Document, Song) {
    let doc = classify(decode(text.as_bytes()).expect("the text decodes"));
    let song = Song::from_document(&doc);
    (doc, song)
}

/// ms_of returns the millisecond position of a beat in the fixtures.
fn ms_of(beat: f64) -> f64 {
    1000.0 + beat * 50.0
}

/// standard builds the standard fixture: `lines` lines, line i with two
/// 4-beat notes at beats i*12 and i*12+6 (texts a1/a2, b1/b2, ...) and a
/// phrase end at i*12+11 for every line but the last. Line i ends at beat
/// i*12+10, line i+1 starts at beat i*12+12.
fn standard(lines: usize) -> String {
    let mut text = String::from("#TITLE:T\n#BPM:300\n#GAP:1000\n");
    for i in 0..lines {
        let letter = char::from(b'a' + i as u8);
        text += &format!(
            ": {} 4 0 {letter}1 \n: {} 4 0 {letter}2 \n",
            i * 12,
            i * 12 + 6
        );
        if i + 1 < lines {
            text += &format!("- {}\n", i * 12 + 11);
        }
    }
    text += "E\n";
    text
}

/// shifted applies the shift and returns the written text.
fn shifted(text: &str, voice: u8, from: usize, to: usize, target_ms: f64) -> String {
    let (doc, song) = loaded(text);
    let patch = shift_patch(&doc, &song, voice, from..to, target_ms).expect("the shift plans");
    let mut out = doc.clone();
    patch.apply(&mut out).expect("the patch applies");
    String::from_utf8(serialize(&out).expect("the song serializes")).expect("utf-8")
}

/// starts lists the start beat of every note of `voice` in row order.
fn starts(text: &str, voice: usize) -> Vec<i64> {
    let (doc, song) = loaded(text);
    song.voices[voice]
        .lines
        .iter()
        .flat_map(|line| &line.notes)
        .filter_map(|id| song.note(&doc, *id))
        .map(|note| note.start as i64)
        .collect()
}

#[test]
fn the_whole_song_moves_through_gap_alone() {
    let text = standard(4);
    let out = shifted(&text, 0, 0, 4, ms_of(0.0) + 817.4);
    assert!(
        out.contains("#GAP:1817\n"),
        "the gap moved by the rounded distance:\n{out}"
    );
    assert_eq!(
        starts(&out, 0),
        starts(&text, 0),
        "the notes keep their beats"
    );
    assert_eq!(
        out.replace("#GAP:1817\n", "#GAP:1000\n"),
        text,
        "nothing but the gap changed"
    );
}

#[test]
fn the_whole_song_plan_names_the_old_and_new_gap() {
    let (doc, song) = loaded(&standard(4));
    let plan = plan_shift(&doc, &song, 0, 0..4, ms_of(0.0) - 120.4).expect("the shift plans");
    assert_eq!(plan.old_first_ms, ms_of(0.0));
    assert!((plan.wanted_ms - -120.4).abs() < 1e-9);
    assert_eq!(plan.applied_ms, -120.0);
    assert_eq!(
        plan.kind,
        ShiftKind::Gap {
            old_gap_ms: 1000.0,
            new_gap_ms: 880.0
        }
    );
    assert_eq!(plan.neighbour, None, "no line stays");
}

#[test]
fn a_part_of_the_song_moves_its_notes_by_whole_beats() {
    let text = standard(4);
    // 60 ms is 1.2 beats: the notes move by 1 beat.
    let out = shifted(&text, 0, 0, 2, ms_of(0.0) + 60.0);
    assert_eq!(starts(&out, 0), vec![1, 7, 13, 19, 24, 30, 36, 42]);
    assert!(out.contains("#GAP:1000\n"), "the gap stays:\n{out}");
}

#[test]
fn a_part_plan_rounds_to_whole_beats_and_names_the_nearest_staying_line() {
    let (doc, song) = loaded(&standard(4));
    let plan = plan_shift(&doc, &song, 0, 0..2, ms_of(0.0) + 60.0).expect("the shift plans");
    assert_eq!(plan.kind, ShiftKind::Notes { beats: 1 });
    assert_eq!(plan.applied_ms, 50.0);
    assert!((plan.wanted_ms - 60.0).abs() < 1e-9);
    let neighbour = plan.neighbour.expect("line 2 stays");
    assert_eq!(neighbour.line, 2);
    // Line 1 ends at beat 23 after the move, line 2 starts at 24.
    assert_eq!(neighbour.gap_ms, 50.0);
}

#[test]
fn a_range_that_starts_later_carries_the_anchor_on_its_first_line() {
    let text = standard(4);
    // Line 2 starts at beat 24; the new start 22 touches line 1's end.
    let out = shifted(&text, 0, 2, 4, ms_of(22.0));
    assert_eq!(starts(&out, 0), vec![0, 6, 12, 18, 22, 28, 34, 40]);
    let (doc, song) = loaded(&text);
    let plan = plan_shift(&doc, &song, 0, 2..4, ms_of(22.0)).expect("the shift plans");
    assert_eq!(plan.old_first_ms, ms_of(24.0));
    let neighbour = plan.neighbour.expect("line 1 stays");
    assert_eq!(neighbour.line, 1);
    assert_eq!(neighbour.gap_ms, 0.0, "touching is no overlap");
}

#[test]
fn an_overlap_with_a_staying_line_is_refused() {
    let text = standard(4);
    let (doc, song) = loaded(&text);
    // +3 beats: line 1 ends at beat 25, line 2 starts at 24.
    let target = ms_of(3.0);
    let plan = plan_shift(&doc, &song, 0, 0..2, target).expect("the shift plans");
    let neighbour = plan.neighbour.expect("line 2 stays");
    assert_eq!(neighbour.line, 2);
    assert_eq!(neighbour.gap_ms, -50.0);
    assert_eq!(
        shift_patch(&doc, &song, 0, 0..2, target),
        Err(EditError::ShiftOverlaps(2))
    );
}

#[test]
fn a_first_note_below_beat_zero_is_refused() {
    let text = standard(4);
    let (doc, song) = loaded(&text);
    assert!(matches!(
        shift_patch(&doc, &song, 0, 0..2, ms_of(-2.0)),
        Err(EditError::NeedsGapShift(_))
    ));
}

#[test]
fn a_duet_voice_moves_its_notes_even_as_a_whole() {
    let text = "#TITLE:T\n#BPM:300\n#GAP:1000\nP1\n: 0 4 0 a\n- 6\n: 8 4 0 b\nP2\n: 2 4 0 c\nE\n";
    let (doc, song) = loaded(text);
    let plan = plan_shift(&doc, &song, 0, 0..2, ms_of(2.0)).expect("the shift plans");
    assert_eq!(plan.kind, ShiftKind::Notes { beats: 2 });
    let out = shifted(text, 0, 0, 2, ms_of(2.0));
    assert_eq!(starts(&out, 0), vec![2, 10]);
    assert_eq!(starts(&out, 1), vec![2], "the other voice stays");
    assert!(out.contains("#GAP:1000\n"));
}

#[test]
fn no_distance_is_an_empty_patch() {
    let text = standard(3);
    let (doc, song) = loaded(&text);
    let whole = shift_patch(&doc, &song, 0, 0..3, ms_of(0.0) + 0.3).expect("the shift plans");
    assert!(whole.ops.is_empty(), "less than half a millisecond");
    let part = shift_patch(&doc, &song, 0, 0..2, ms_of(0.0) + 20.0).expect("the shift plans");
    assert!(part.ops.is_empty(), "less than half a beat");
}

#[test]
fn a_relative_song_is_refused() {
    let text = "#TITLE:T\n#BPM:300\n#GAP:1000\n#RELATIVE:yes\n: 0 4 0 a\n- 6 6\n: 2 4 0 b\nE\n";
    let (doc, song) = loaded(text);
    assert_eq!(
        plan_shift(&doc, &song, 0, 0..2, ms_of(2.0)).map(|_| ()),
        Err(EditError::RelativeModeIsReadOnly)
    );
}

#[test]
fn a_range_the_voice_does_not_have_is_stale() {
    let (doc, song) = loaded(&standard(3));
    assert!(matches!(
        plan_shift(&doc, &song, 0, 1..4, ms_of(0.0)),
        Err(EditError::StalePatch(_))
    ));
    assert!(matches!(
        plan_shift(&doc, &song, 0, 2..2, ms_of(0.0)),
        Err(EditError::StalePatch(_))
    ));
    assert_eq!(
        plan_shift(&doc, &song, 0, 0..3, f64::NAN).map(|_| ()),
        Err(EditError::InvalidHeaderValue)
    );
}
